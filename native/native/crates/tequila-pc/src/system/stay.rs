//! What Windows leaves of the game in the PC's memory when that is short (`LARP_WORKING_SET_MIN_MB`).
//!
//! From the Port (`larp-hle/src/runtime.rs`, `protect_working_set`): 16 GB with a browser and a chat beside the game, 485 MB free, and Windows took 1.4 GB
//! of the game's pages back to the disk; every picture that needed one of them waited for it. With a floor under the game it takes those of programs that
//! do nothing first. Nothing is allocated for it. The engine's own pools and the sound's waves have holds of their own; this is for all the rest.
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows::Win32::Security::{AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::w;
use windows_sys::Win32::System::Memory::SetProcessWorkingSetSizeEx;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// `QUOTA_LIMITS_HARDWS_MIN_ENABLE` and `QUOTA_LIMITS_HARDWS_MAX_DISABLE`: the least is kept, the most is not.
const KEPT: u32 = 0x1 | 0x8;

/// How many MB are kept, of so many the PC has: `auto` is 45 in 100, from 2 to 8 GB; a number is itself, up to 60 in 100.
fn floor(asked: &str, total: u64) -> Option<u64> {
    match asked.trim() {
        "" | "0" | "off" => None,
        _ if total < 4096 => None,
        "auto" | "1" | "on" => Some((total * 45 / 100).clamp(2048, 8192)),
        number => number.parse().ok().map(|mb: u64| mb.clamp(512, total * 6 / 10)),
    }
}

/// `LARP_ABOVE_NORMAL=1`: Windows gives the game's threads a processor before those of the programs beside it (as the Port's launcher does).
fn before_others() {
    use windows_sys::Win32::System::Threading::{ABOVE_NORMAL_PRIORITY_CLASS, SetPriorityClass};
    if !std::env::var("LARP_ABOVE_NORMAL").is_ok_and(|v| v.trim() == "1") {
        return;
    }
    // SAFETY: this process.
    match unsafe { SetPriorityClass(GetCurrentProcess().0, ABOVE_NORMAL_PRIORITY_CLASS) } {
        1.. => tracing::info!("process: the game comes before the programs beside it (LARP_ABOVE_NORMAL)"),
        _ => tracing::warn!("process: the game does not come before others: {}", std::io::Error::last_os_error()),
    }
}

pub(super) fn begin() {
    before_others();
    let Ok(asked) = std::env::var("LARP_WORKING_SET_MIN_MB") else { return };
    // SAFETY: plain numbers.
    let mut memory: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    memory.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: a struct of its size.
    let total = if unsafe { GlobalMemoryStatusEx(&raw mut memory) } != 0 { memory.ullTotalPhys >> 20 } else { 0 };
    let Some(mb) = floor(&asked.to_ascii_lowercase(), total) else { return };
    let least = (mb as usize) << 20;
    // SAFETY: this process; the most only has to be more than the least.
    let done = unsafe {
        let _ = may();
        SetProcessWorkingSetSizeEx(GetCurrentProcess().0, least, least + (1 << 30), KEPT)
    };
    match done {
        1.. => tracing::info!("memory: Windows leaves the game {mb} of {total} MB when it is short"),
        _ => tracing::warn!("memory: Windows promised the game no {mb} MB: {}", std::io::Error::last_os_error()),
    }
}

/// Asks for the right to raise the floor, which a user has but which is off at first.
unsafe fn may() -> windows::core::Result<()> {
    let (mut token, mut right) = (HANDLE::default(), LUID::default());
    // SAFETY: this process's token, closed again.
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &raw mut token)?;
        let done = LookupPrivilegeValueW(None, w!("SeIncreaseWorkingSetPrivilege"), &raw mut right).and_then(|()| {
            let on = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: right, Attributes: SE_PRIVILEGE_ENABLED }] };
            AdjustTokenPrivileges(token, false, Some(&raw const on), 0, None, None)
        });
        let _ = CloseHandle(token);
        done
    }
}

#[cfg(test)]
mod tests {
    use super::floor;

    #[test]
    fn the_floor_goes_with_the_memory() {
        assert_eq!(floor("auto", 16_300), Some(7335));
        assert_eq!(floor("auto", 8000), Some(3600));
        assert_eq!(floor("auto", 65_000), Some(8192));
        assert_eq!(floor("6000", 16_000), Some(6000));
        assert_eq!(floor("99999", 16_000), Some(9600));
        for off in ["", "0", "off", "nonsense"] {
            assert_eq!(floor(off, 16_000), None, "{off}");
        }
    }
}
