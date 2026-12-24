//! WERFESR (opt-in, `LARP_FRESH_WRITES=1`, launcher `fresh_writes`): memory about to be overwritten whole is
//! not read back from the page file first.
//!
//! Why: memory used before may have been paged out, and the first byte written to such a page waits for its old
//! content from the page file, which the write then replaces. On a 16 GB PC with the page file on a hard disk,
//! 10 ms a page: the title's two streaming threads stood 17 s of an 80 s run that way (2026-12-24), and what they
//! were to bring came that much later.
//!
//! What: before the write, the whole pages of the range that are not in RAM are given back to the system
//! (`DiscardVirtualMemory`): they stay committed, and the write finds an empty page instead. Pages in RAM are
//! left alone, as are the pages the range only shares. A refusal changes nothing. It is asked for where the title
//! streams (`larp_hle` dstorage).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use windows_sys::Win32::System::Memory::DiscardVirtualMemory;
use windows_sys::Win32::System::ProcessStatus::{K32QueryWorkingSetEx, PSAPI_WORKING_SET_EX_INFORMATION};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const PAGE: usize = 4096;
/// Pages looked at in one call.
const LOOK: usize = 128;

/// Pages Windows would not give up.
static REFUSED: AtomicU64 = AtomicU64::new(0);

pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_FRESH_WRITES").is_ok_and(|v| v.trim() == "1");
        if on {
            tracing::info!("memory to be overwritten is not read back from the page file (LARP_FRESH_WRITES)");
        }
        on
    })
}

/// The whole pages within `len` bytes at `at`: first address and the end.
fn whole(at: usize, len: usize) -> (usize, usize) {
    let end = at.saturating_add(len) & !(PAGE - 1);
    (at.next_multiple_of(PAGE).min(end), end)
}

/// Gives up the pages of the range that are not in RAM; how many.
///
/// # Safety
/// Nothing needs the range's content any more: all of it is written before it is read.
unsafe fn give_up(at: usize, len: usize) -> usize {
    let (mut at, end) = whole(at, len);
    let mut given = 0;
    // SAFETY: plain integers; all zero is a valid value.
    let mut info: [PSAPI_WORKING_SET_EX_INFORMATION; LOOK] = unsafe { std::mem::zeroed() };
    while at < end {
        let pages = ((end - at) / PAGE).min(LOOK);
        for (i, one) in info[..pages].iter_mut().enumerate() {
            one.VirtualAddress = (at + i * PAGE) as *mut _;
            one.VirtualAttributes.Flags = 0;
        }
        let bytes = (pages * size_of::<PSAPI_WORKING_SET_EX_INFORMATION>()) as u32;
        // SAFETY: our own process and an array of the length given; no address in it is dereferenced.
        if unsafe { K32QueryWorkingSetEx(GetCurrentProcess(), info.as_mut_ptr().cast(), bytes) } == 0 {
            return given;
        }
        // SAFETY: the call filled the flags; bit 0 is `Valid`.
        let gone = |i: usize| unsafe { info[i].VirtualAttributes.Flags } & 1 == 0;
        let mut i = 0;
        while i < pages {
            let first = i;
            while i < pages && gone(i) {
                i += 1;
            }
            // SAFETY: whole pages of the range, whose content the caller does not need; refused where they are
            // not committed, writable memory.
            if i > first {
                if unsafe { DiscardVirtualMemory((at + first * PAGE) as *mut _, (i - first) * PAGE) } == 0 {
                    given += i - first;
                } else {
                    REFUSED.fetch_add((i - first) as u64, Relaxed);
                }
            }
            i = i.max(first + 1);
        }
        at += pages * PAGE;
    }
    given
}

/// `len` bytes at `at` are about to be written, all of them, before anything reads them.
///
/// # Safety
/// As said: their content is lost.
pub unsafe fn overwritten(at: *mut u8, len: usize) {
    if len < PAGE || !on() {
        return;
    }
    static GIVEN: AtomicU64 = AtomicU64::new(0);
    // SAFETY: the caller's word.
    let given = unsafe { give_up(at as usize, len) } as u64;
    let before = GIVEN.fetch_add(given, Relaxed);
    // Every 256 MB.
    if (before + given) >> 16 != before >> 16 {
        tracing::info!(mb = (before + given) >> 8, refused_mb = REFUSED.load(Relaxed) >> 8, "pages overwritten without being read back so far (LARP_FRESH_WRITES)");
    }
}

/// `size` zeroes, in memory whose old content is not read back.
pub fn zeroes(size: usize) -> Vec<u8> {
    if !on() {
        return vec![0; size];
    }
    let mut bytes = Vec::with_capacity(size);
    // SAFETY: the vector's own room, nothing in it yet.
    unsafe { overwritten(bytes.as_mut_ptr(), size) };
    bytes.resize(size, 0);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree, VirtualUnlock,
    };

    #[test]
    fn only_whole_pages_count() {
        assert_eq!(whole(PAGE, PAGE), (PAGE, 2 * PAGE));
        assert_eq!(whole(PAGE + 1, 3 * PAGE), (2 * PAGE, 4 * PAGE));
        let (first, end) = whole(PAGE + 1, PAGE);
        assert!(first >= end);
    }

    #[test]
    fn pages_out_of_ram_are_given_up_and_the_neighbours_keep_their_bytes() {
        const PAGES: usize = 300;
        // SAFETY: a block of our own, used within its size and released once.
        unsafe {
            let at = VirtualAlloc(std::ptr::null(), PAGES * PAGE, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE).cast::<u8>();
            assert!(!at.is_null());
            at.write_bytes(7, PAGES * PAGE);
            // In RAM: nothing is given up.
            assert_eq!(give_up(at as usize, PAGES * PAGE), 0);
            // Unlocking pages that are not locked takes them out of the working set.
            VirtualUnlock(at.cast(), PAGES * PAGE);
            let given = give_up(at as usize + 10, (PAGES - 1) * PAGE);
            assert!(given >= PAGES - 8, "{given}");
            let all = std::slice::from_raw_parts_mut(at, PAGES * PAGE);
            assert!(all[..PAGE].iter().all(|&b| b == 7), "the first page is shared");
            assert!(all[(PAGES - 1) * PAGE..].iter().all(|&b| b == 7), "so is the last");
            all[PAGE..(PAGES - 1) * PAGE].fill(9);
            assert!(all[PAGE..(PAGES - 1) * PAGE].iter().all(|&b| b == 9));
            assert_ne!(VirtualFree(at.cast(), 0, MEM_RELEASE), 0);
        }
    }

    #[test]
    fn zeroes_are_zeroes() {
        for size in [0, 5, 3 * PAGE + 7] {
            assert_eq!(zeroes(size), vec![0; size]);
        }
    }
}
