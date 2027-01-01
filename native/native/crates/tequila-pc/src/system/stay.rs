//! What Windows leaves of the game in the PC's memory when that is short (`LARP_WORKING_SET_MIN_MB`).
//!
//! From the Port (`larp-hle/src/runtime.rs`, `protect_working_set`): 16 GB with a browser and a chat beside the game, 485 MB free, and Windows took 1.4 GB
//! of the game's pages back to the disk; every picture that needed one of them waited for it. With a floor under the game it takes those of programs that
//! do nothing first. Nothing is allocated for it. The engine's own pools and the sound's waves have holds of their own; this is for all the rest.
//!
//! **The limits are set once, before there is a game.** Every call that sets them throws all of the process out of its working set but what is locked
//! (measured on Windows 11, 12-31: 478 MB before, 65 after, each time, whatever the numbers are). [`hold`] used to raise the floor by each piece it held, a
//! thousand times in a row in the middle of a drive: the game went from 7.9 GB to 0.7, took a million page faults a second for three minutes, and a third of its
//! frames with them. So there is room for what is held from the start on ([`ROOM`]), and a piece that finds none is not held.
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows::Win32::Security::{AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::w;
use windows_sys::Win32::System::Memory::{GetProcessWorkingSetSizeEx, SetProcessWorkingSetSizeEx, VirtualLock};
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

/// So much may be held ([`hold`]): what the next pipelines are made of (`crate::render`, near), the sound's waves, and a little that Windows wants for itself.
const ROOM: usize = (384 + 448 + 64) << 20;

/// The room for a PC with so many MB: a sixteenth of them at the most.
fn room(total: u64) -> usize {
    ROOM.min((total as usize) << 20 >> 4)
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

/// Sets the limits, once and for all (above), while there is next to nothing in the working set.
pub(super) fn begin() {
    before_others();
    // SAFETY: plain numbers.
    let mut memory: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    memory.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: a struct of its size.
    let total = if unsafe { GlobalMemoryStatusEx(&raw mut memory) } != 0 { memory.ullTotalPhys >> 20 } else { 0 };
    let asked = std::env::var("LARP_WORKING_SET_MIN_MB").unwrap_or_default();
    // SAFETY: this process's own right.
    let _ = unsafe { may() };
    let Some(mb) = floor(&asked.to_ascii_lowercase(), total) else {
        if !make_room(room(total)) {
            tracing::warn!("memory: Windows gives the game no room to hold anything in memory: {}", std::io::Error::last_os_error());
        }
        return;
    };
    let least = (mb as usize) << 20;
    // SAFETY: this process; the most only has to be more than the least.
    let done = unsafe { SetProcessWorkingSetSizeEx(GetCurrentProcess().0, least, least + (1 << 30), KEPT) };
    match done {
        1.. => tracing::info!("memory: Windows leaves the game {mb} of {total} MB when it is short"),
        _ => tracing::warn!("memory: Windows promised the game no {mb} MB: {}", std::io::Error::last_os_error()),
    }
}

/// Lets the process hold so many bytes ([`hold`]): Windows holds no more for it than it leaves it anyway. (Not a promise as the floor is: all else may go.)
fn make_room(bytes: usize) -> bool {
    let (mut least, mut most, mut how) = (0, 0, 0);
    // SAFETY: plain questions about this process, with room for the answers.
    unsafe {
        GetProcessWorkingSetSizeEx(GetCurrentProcess().0, &raw mut least, &raw mut most, &raw mut how) != 0
            && (least >= bytes || SetProcessWorkingSetSizeEx(GetCurrentProcess().0, bytes, most.max(bytes + (64 << 20)), how) != 0)
    }
}

/// Keeps so many bytes at `at` in the PC's memory for as long as they are there: Windows gives them to nobody else and nothing of them goes to a disk.
/// False: there is no more room for such, and they may go like all else. It never changes the limits (above), so it costs the game nothing.
///
/// # Safety
/// They are memory of this process, or a view of a file, that can be read.
pub(crate) unsafe fn hold(at: *const u8, bytes: usize) -> bool {
    // SAFETY: the caller's bytes.
    bytes == 0 || unsafe { VirtualLock(at.cast_mut().cast(), bytes) } != 0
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
    use super::{ROOM, floor, hold, make_room, room};

    /// What this process has in memory.
    fn has() -> usize {
        use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        let mut said = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        // SAFETY: a question about this process, with room for the answer.
        assert!(unsafe { K32GetProcessMemoryInfo(super::GetCurrentProcess(), &mut said, said.cb) }.as_bool());
        said.WorkingSetSize
    }

    #[test]
    fn what_is_held_costs_the_rest_nothing() {
        const MIB: usize = 1 << 20;
        assert!(make_room(96 * MIB));
        // The game's memory, and pieces as the pipelines' are.
        let game = vec![1u8; 200 * MIB];
        let pieces: Vec<Vec<u8>> = (0..256).map(|i| vec![i as u8; 64 << 10]).collect();
        let before = has();
        // SAFETY: bytes of ours.
        let held = pieces.iter().filter(|piece| unsafe { hold(piece.as_ptr(), piece.len()) }).count();
        assert_eq!(held, pieces.len());
        // (Other tests of this program take and give memory meanwhile.)
        assert!(has() + 40 * MIB > before, "{} of {} MiB are left", has() / MIB, before / MIB);
        // More than there is room for is not held, and nothing goes for it either.
        let large = vec![1u8; 160 * MIB];
        let before = has();
        // SAFETY: as above.
        assert!(!unsafe { hold(large.as_ptr(), large.len()) });
        assert!(has() + 40 * MIB > before, "{} of {} MiB are left", has() / MIB, before / MIB);
        assert_eq!((game[5 * MIB], large[7]), (1, 1));
    }

    #[test]
    fn the_room_goes_with_the_memory() {
        assert_eq!([16_300, 65_000].map(room), [ROOM; 2]);
        assert_eq!((room(8192), room(0)), (512 << 20, 0));
    }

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
