//! A look at the mods without playing (`LARP_MODS_CHECK=1`): everything is made ready as for the game, the mods are loaded and given time to change the
//! game's program, and then it is written down which places they changed, whose code runs there now, and where one changed a place that we had changed
//! too. The game itself does not begin.
use std::path::Path;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery};

/// How long the mods are given at least, how long nothing may change before it counts as done, and how long at most.
const AT_LEAST: Duration = Duration::from_secs(8);
const QUIET: Duration = Duration::from_secs(4);
const AT_MOST: Duration = Duration::from_secs(40);
/// Changed bytes so near to each other are one place.
const NEAR: usize = 8;
/// More places than this are only counted.
const SAID: usize = 400;

pub(super) fn wanted() -> bool {
    std::env::var("LARP_MODS_CHECK").is_ok_and(|v| v.trim() == "1")
}

/// The game's own instructions in memory.
struct Code {
    base: usize,
    at: usize,
    len: usize,
}

impl Code {
    /// The first section, as the file's headers have it.
    fn of(base: usize, file: &[u8]) -> Option<(Code, usize)> {
        let u32_at = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?) as usize);
        let pe = u32_at(0x3c)?;
        let section = pe + 24 + u16::from_le_bytes(file.get(pe + 20..pe + 22)?.try_into().ok()?) as usize;
        (file.get(section..section + 5)? == b".text").then_some(())?;
        let (len, at, from) = (u32_at(section + 8)?.min(u32_at(section + 16)?), u32_at(section + 12)?, u32_at(section + 20)?);
        file.get(from..from.checked_add(len)?)?;
        Some((Code { base, at, len }, from))
    }

    fn now(&self) -> Vec<u8> {
        // SAFETY: the program's instructions, which stay readable; whoever changes them meanwhile leaves one or the other.
        unsafe { std::slice::from_raw_parts((self.base + self.at) as *const u8, self.len) }.to_vec()
    }
}

/// The places in which `now` differs from `before`: where each begins, and how long it is.
fn changed(before: &[u8], now: &[u8]) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    const STEP: usize = 4096;
    for (page, (a, b)) in before.chunks(STEP).zip(now.chunks(STEP)).enumerate() {
        if a == b {
            continue;
        }
        for at in (0..a.len()).filter(|&i| a[i] != b[i]).map(|i| page * STEP + i) {
            match found.last_mut() {
                Some((from, len)) if at <= *from + *len + NEAR => *len = at + 1 - *from,
                _ => found.push((at, 1)),
            }
        }
    }
    found
}

/// Whether `len` bytes at `at` can be read.
fn readable(at: usize, len: usize) -> bool {
    // SAFETY: a plain structure, filled in by Windows.
    unsafe {
        let mut of: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
        VirtualQuery(at as *const _, &mut of, size_of::<MEMORY_BASIC_INFORMATION>()) != 0
            && of.State == MEM_COMMIT
            && of.Protect & (PAGE_NOACCESS | PAGE_GUARD) == 0
            && of.Protect != 0
            && of.BaseAddress as usize + of.RegionSize >= at + len
    }
}

/// Where a jump at `at` (`bytes`: what stands there) goes; none if it is no jump.
fn jump(at: usize, bytes: &[u8], read: &impl Fn(usize) -> Option<usize>) -> Option<usize> {
    let near = |from: usize| Some(i32::from_le_bytes(bytes.get(from..from + 4)?.try_into().ok()?) as isize);
    match bytes {
        [0xe9, ..] => Some(at.wrapping_add(5).wrapping_add_signed(near(1)?)),
        [0xff, 0x25, ..] => read(at.wrapping_add(6).wrapping_add_signed(near(2)?)),
        [0x48, 0xb8, address @ ..] if address.get(8..10) == Some(&[0xff, 0xe0]) => Some(u64::from_le_bytes(address[..8].try_into().ok()?) as usize),
        _ => None,
    }
}

/// Whose code runs in the end where a jump at `at` leads: up to four jumps are followed.
fn leads_to(at: usize) -> Option<String> {
    // SAFETY: just asked whether it can be read.
    let read = |at: usize| readable(at, 8).then(|| unsafe { (at as *const usize).read_unaligned() });
    let mut here = at;
    for _ in 0..4 {
        if !readable(here, 16) {
            break;
        }
        // SAFETY: just asked.
        let bytes = unsafe { (here as *const [u8; 16]).read_unaligned() };
        let Some(next) = jump(here, &bytes, &read) else { break };
        here = next;
    }
    (here != at).then(|| larp_loader::locate(here))
}

/// Watches what the mods do and says it. `file`: the game's program as it lies on the disk; `before`: its instructions with our changes, before the mods.
pub(super) struct Check {
    file: Vec<u8>,
    before: Vec<u8>,
    code: Code,
    from: usize,
}

impl Check {
    pub(super) fn begin(base: usize, file: &Path) -> Result<Check, String> {
        let file = std::fs::read(file).map_err(|e| format!("the mods' check: {}: {e}", file.display()))?;
        let (code, from) = Code::of(base, &file).ok_or("the mods' check: the game's program has no such instructions")?;
        Ok(Check { before: code.now(), file, code, from })
    }

    pub(super) fn end(self) {
        let began = Instant::now();
        let (mut last, mut since) = (self.code.now(), Instant::now());
        while began.elapsed() < AT_MOST && (began.elapsed() < AT_LEAST || since.elapsed() < QUIET) {
            std::thread::sleep(Duration::from_millis(500));
            let now = self.code.now();
            if now != last {
                (last, since) = (now, Instant::now());
            }
        }
        super::compat::say();
        let original = &self.file[self.from..self.from + self.code.len];
        let places = changed(&self.before, &last);
        let mut both = 0;
        for (n, &(at, len)) in places.iter().enumerate() {
            let ours = self.before[at..at + len] != original[at..at + len];
            both += usize::from(ours);
            if n >= SAID && !ours {
                continue;
            }
            let to = leads_to(self.code.base + self.code.at + at);
            let also = if ours { "; WE CHANGED IT TOO" } else { "" };
            tracing::info!("mods check: game+{:#x}, {len} bytes: {}{also}", self.code.at + at, to.as_deref().unwrap_or("other instructions, no jump"));
        }
        tracing::info!(places = places.len(), ours_too = both, seconds = began.elapsed().as_secs(), "mods check: done; the game does not begin");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_near_each_other_are_one_place() {
        let before = vec![0u8; 10_000];
        let mut now = before.clone();
        for at in [5, 6, 9, 4095, 4096, 9999] {
            now[at] = 1;
        }
        assert_eq!(changed(&before, &now), [(5, 5), (4095, 2), (9999, 1)]);
        assert!(changed(&before, &before).is_empty());
    }

    #[test]
    fn jumps_are_read_as_the_processor_reads_them() {
        let read = |at: usize| (at == 0x2006).then_some(0x9999);
        assert_eq!(jump(0x1000, &[0xe9, 0xfb, 0x0f, 0, 0], &read), Some(0x2000));
        assert_eq!(jump(0x2000, &[0xe9, 0xfb, 0xef, 0xff, 0xff], &read), Some(0x1000));
        assert_eq!(jump(0x2000, &[0xff, 0x25, 0, 0, 0, 0], &read), Some(0x9999));
        assert_eq!(jump(0x3000, &[0xff, 0x25, 0, 0, 0, 0], &read), None);
        assert_eq!(jump(0, &[0x48, 0xb8, 1, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0], &read), Some(1));
        assert_eq!(jump(0, &[0x90, 0x90], &read), None);
        assert_eq!(jump(0, &[0xe9, 1], &read), None);
    }

    #[test]
    fn the_instructions_are_those_the_headers_name() {
        let mut file = vec![0u8; 0x600];
        let mut put = |at: usize, bytes: &[u8]| file[at..at + bytes.len()].copy_from_slice(bytes);
        put(0x3c, &0x80u32.to_le_bytes());
        put(0x80 + 20, &0xf0u16.to_le_bytes());
        let section = 0x80 + 24 + 0xf0;
        put(section, b".text\0\0\0");
        for (at, value) in [(8, 0x180u32), (12, 0x1000), (16, 0x200), (20, 0x400)] {
            put(section + at, &value.to_le_bytes());
        }
        let (code, from) = Code::of(0x10000, &file).unwrap();
        assert_eq!((code.base, code.at, code.len, from), (0x10000, 0x1000, 0x180, 0x400));
        assert!(Code::of(0, &file[..0x500]).is_none() && Code::of(0, &[]).is_none());
    }
}
