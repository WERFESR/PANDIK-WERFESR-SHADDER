//! WERFESR (opt-in, `LARP_RAM_PREFETCH=1`, launcher `ram_prefetch`): memory of the game that Windows
//! took out of RAM is read back in the background while there is free RAM, before the game asks for it.
//!
//! Why: on a 16 GB PC Windows wrote 955 MB to a page file on a hard disk in five minutes of play, part
//! of it with 1.8 GB free, and 17 of the 25 stalls of 150 ms or more fell on the 12 seconds that disk
//! was busy (2026-12-22): the title's thread waited for single pages at 5 MB/s.
//!
//! How: every [`EVERY`] the process's private committed pages are looked at (`QueryWorkingSetEx`, about
//! 0.03 us a page). A page seen in RAM before and gone now is handed to `PrefetchVirtualMemory`, which
//! reads it from the page file in large parallel reads. It lands on the standby list: not in the working
//! set, still counted as available, so nothing is pinned and Windows may take it back. Each loss is
//! read back once; the page counts again only after the game has used it. Pages never used are left
//! alone. No byte of the game's memory is changed.
//!
//! `LARP_RAM_PREFETCH=report` only logs what was lost.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, PrefetchVirtualMemory, VirtualQuery,
    WIN32_MEMORY_RANGE_ENTRY,
};
use windows_sys::Win32::System::ProcessStatus::{K32QueryWorkingSetEx, PSAPI_WORKING_SET_EX_INFORMATION};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};

const EVERY: Duration = Duration::from_secs(4);
/// Nothing is read back with less available RAM than this: it would push other pages out.
const FLOOR: u64 = 1 << 30;
/// At most this much is read back in one pass, in at most [`PASS_TIME`]; the rest waits for the next.
const PASS_BYTES: usize = 256 << 20;
const PASS_TIME: Duration = Duration::from_secs(4);
const PAGE: usize = 4096;
const WORDS: usize = 8;
/// Pages of one chunk, and of one read: 2 MiB.
const CHUNK_PAGES: usize = WORDS * 64;
const CHUNK: usize = CHUNK_PAGES * PAGE;
/// A read that took longer than this came from a disk, not from RAM (64 MB in RAM take 2 ms).
const FROM_DISK: Duration = Duration::from_millis(3);

/// One bit a page of a chunk.
type Bits = [u64; WORDS];

/// Pages known to have been in RAM and not read back since they left it, by chunk number.
#[derive(Default)]
struct Seen(HashMap<usize, Bits>);

/// A chunk's pages that were in RAM and are not any more.
struct Lost {
    chunk: usize,
    pages: Bits,
}

fn count(bits: &Bits) -> usize {
    bits.iter().map(|w| w.count_ones() as usize).sum()
}

/// The runs of set bits: first page and number of pages.
fn runs(bits: &Bits) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for page in (0..CHUNK_PAGES).filter(|p| bits[p / 64] >> (p % 64) & 1 != 0) {
        match out.last_mut() {
            Some((start, n)) if *start + *n == page => *n += 1,
            _ => out.push((page, 1)),
        }
    }
    out
}

impl Seen {
    /// Takes in one look at `committed` pages of a chunk, `resident` of them in RAM; `old` is what the
    /// last pass knew. Two regions may share a chunk. Pages no longer committed are forgotten.
    fn look(&mut self, chunk: usize, committed: &Bits, resident: &Bits, old: &Seen, lost: &mut Vec<Lost>) {
        let before = old.0.get(&chunk).copied().unwrap_or_default();
        let gone: Bits = std::array::from_fn(|i| before[i] & committed[i] & !resident[i]);
        if count(resident) + count(&gone) != 0 {
            let now = self.0.entry(chunk).or_default();
            for i in 0..WORDS {
                now[i] |= resident[i] | gone[i];
            }
        }
        if count(&gone) != 0 {
            lost.push(Lost { chunk, pages: gone });
        }
    }

    /// `lost` was read back: not again until it was seen in RAM.
    fn read_back(&mut self, lost: &Lost) {
        if let Some(bits) = self.0.get_mut(&lost.chunk) {
            for i in 0..WORDS {
                bits[i] &= !lost.pages[i];
            }
        }
    }
}

/// Looks at the committed pages from `start` to `end`.
fn scan(start: usize, end: usize, old: &Seen, now: &mut Seen, lost: &mut Vec<Lost>) {
    // SAFETY: plain integers; all zero is a valid value.
    let mut info: [PSAPI_WORKING_SET_EX_INFORMATION; CHUNK_PAGES] = unsafe { std::mem::zeroed() };
    let mut at = start;
    while at < end {
        let chunk = at / CHUNK;
        let stop = end.min((chunk + 1) * CHUNK);
        let pages = (stop - at) / PAGE;
        for (i, one) in info[..pages].iter_mut().enumerate() {
            one.VirtualAddress = (at + i * PAGE) as *mut _;
            one.VirtualAttributes.Flags = 0;
        }
        let bytes = (pages * size_of::<PSAPI_WORKING_SET_EX_INFORMATION>()) as u32;
        // SAFETY: our own process and an array of the length given; no address in it is dereferenced.
        let ok = unsafe { K32QueryWorkingSetEx(GetCurrentProcess(), info.as_mut_ptr().cast(), bytes) } != 0;
        if ok {
            let (mut committed, mut resident) = (Bits::default(), Bits::default());
            for one in &info[..pages] {
                let page = (one.VirtualAddress as usize % CHUNK) / PAGE;
                committed[page / 64] |= 1 << (page % 64);
                // SAFETY: the call filled the flags; bit 0 is `Valid`.
                resident[page / 64] |= ((unsafe { one.VirtualAttributes.Flags } & 1) as u64) << (page % 64);
            }
            now.look(chunk, &committed, &resident, old, lost);
        }
        at = stop;
    }
}

/// The private committed regions the program may read.
fn regions() -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0usize;
    loop {
        // SAFETY: plain integers; all zero is a valid value.
        let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a query of our own address space into a struct of the size given.
        if unsafe { VirtualQuery(at as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
            return out;
        }
        let (base, size) = (m.BaseAddress as usize, m.RegionSize);
        if m.State == MEM_COMMIT && m.Type == MEM_PRIVATE && m.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0 {
            out.push((base, base + size));
        }
        let Some(next) = base.checked_add(size).filter(|&n| n > at) else { return out };
        at = next;
    }
}

fn available() -> u64 {
    // SAFETY: a struct of the layout the call fills, with its length set.
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status) != 0 { status.ullAvailPhys } else { 0 }
    }
}

/// Reads the pages back into RAM; whether Windows took the request.
fn prefetch(lost: &Lost) -> bool {
    let base = lost.chunk * CHUNK;
    let ranges: Vec<_> = runs(&lost.pages)
        .into_iter()
        .map(|(page, n)| WIN32_MEMORY_RANGE_ENTRY { VirtualAddress: (base + page * PAGE) as *mut _, NumberOfBytes: n * PAGE })
        .collect();
    // SAFETY: our own process and an array of the length given. The call only reads pages in: a range
    // released since the look is refused or passed over, not touched.
    unsafe { PrefetchVirtualMemory(GetCurrentProcess(), ranges.len(), ranges.as_ptr(), 0) != 0 }
}

#[derive(Default)]
struct Sums {
    lost: usize,
    back: usize,
    slow: usize,
    refused: usize,
    took: Duration,
    longest: Duration,
}

/// Reads `lost` back within the pass's limits while `room` holds.
fn read_back(now: &mut Seen, lost: &[Lost], sums: &mut Sums, room: impl Fn() -> bool) {
    let began = Instant::now();
    let mut bytes = 0;
    for one in lost {
        if bytes >= PASS_BYTES || began.elapsed() >= PASS_TIME || !room() {
            return;
        }
        let size = count(&one.pages) * PAGE;
        let start = Instant::now();
        let ok = prefetch(one);
        let took = start.elapsed();
        now.read_back(one);
        bytes += size;
        sums.took += took;
        sums.longest = sums.longest.max(took);
        if ok {
            sums.back += size;
        } else {
            sums.refused += size;
        }
        if took >= FROM_DISK {
            sums.slow += size;
            // Leave the disk to the game's own reads half of the time.
            std::thread::sleep(took.min(Duration::from_millis(250)));
        }
    }
}

/// `Some(true)`: read back, `Some(false)`: only report.
fn asked(value: Option<&str>) -> Option<bool> {
    match value?.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" => Some(true),
        "report" => Some(false),
        _ => None,
    }
}

pub fn start() {
    let Some(load) = asked(std::env::var("LARP_RAM_PREFETCH").ok().as_deref()) else { return };
    match std::thread::Builder::new().name("werfesr-ram-geri".into()).spawn(move || run(load)) {
        Ok(_) => tracing::info!(load, "RAM read-back: on, memory Windows pages out is read back while RAM is free (LARP_RAM_PREFETCH)"),
        Err(error) => tracing::warn!(%error, "RAM read-back: the thread could not be started; off"),
    }
}

fn run(load: bool) {
    // SAFETY: the calling thread's own pseudo-handle.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) };
    let mut seen = Seen::default();
    loop {
        std::thread::sleep(EVERY);
        let start = Instant::now();
        let (mut now, mut lost, mut sums) = (Seen::default(), Vec::new(), Sums::default());
        for (from, to) in regions() {
            scan(from, to, &seen, &mut now, &mut lost);
        }
        let look = start.elapsed();
        sums.lost = lost.iter().map(|l| count(&l.pages) * PAGE).sum();
        let free = available();
        if load {
            read_back(&mut now, &lost, &mut sums, || available() >= FLOOR);
        } else {
            lost.iter().for_each(|l| now.read_back(l));
        }
        seen = now;
        // A few pages always come and go.
        if sums.lost >= 4 << 20 {
            tracing::info!(
                lost_mb = sums.lost >> 20,
                read_back_mb = sums.back >> 20,
                from_disk_mb = sums.slow >> 20,
                refused_mb = sums.refused >> 20,
                read_ms = sums.took.as_millis() as u64,
                longest_ms = sums.longest.as_millis() as u64,
                look_ms = look.as_millis() as u64,
                free_ram_mb = free >> 20,
                "RAM read-back: memory of the game left RAM (LARP_RAM_PREFETCH)"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Memory::{MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree, VirtualUnlock};

    fn bits(pages: &[usize]) -> Bits {
        let mut b = Bits::default();
        pages.iter().for_each(|p| b[p / 64] |= 1 << (p % 64));
        b
    }

    const ALL: Bits = [u64::MAX; WORDS];

    #[test]
    fn off_unless_asked() {
        assert_eq!([None, Some(""), Some("0"), Some("off"), Some("x")].map(asked), [None; 5]);
        assert_eq!([Some(" 1 "), Some("on"), Some("Report")].map(asked), [Some(true), Some(true), Some(false)]);
    }

    #[test]
    fn runs_join_across_words() {
        assert_eq!(runs(&bits(&[0, 1, 63, 64, 65, 511])), [(0, 2), (63, 3), (511, 1)]);
        assert_eq!(runs(&ALL), [(0, CHUNK_PAGES)]);
        assert!(runs(&Bits::default()).is_empty());
    }

    #[test]
    fn a_loss_is_read_back_once_until_the_page_is_used_again() {
        let step = |old: &Seen, committed: &Bits, resident: &Bits| {
            let (mut now, mut lost) = (Seen::default(), Vec::new());
            now.look(7, committed, resident, old, &mut lost);
            (now, lost)
        };
        // Never seen in RAM: never lost.
        let (s, lost) = step(&Seen::default(), &ALL, &bits(&[3, 4]));
        assert!(lost.is_empty());
        let (mut s, lost) = step(&s, &ALL, &bits(&[4]));
        assert_eq!(lost[0].pages, bits(&[3]));
        // Not read back for want of room: still wanted at the next look.
        let (_, again) = step(&s, &ALL, &bits(&[4]));
        assert_eq!(again[0].pages, bits(&[3]));
        s.read_back(&lost[0]);
        let (s, lost) = step(&s, &ALL, &bits(&[4]));
        assert!(lost.is_empty(), "on the standby list, not lost again");
        let (s, _) = step(&s, &ALL, &bits(&[3, 4]));
        // Released memory is forgotten.
        let (s, lost) = step(&s, &bits(&[3]), &Bits::default());
        assert_eq!(lost[0].pages, bits(&[3]));
        assert_eq!(s.0[&7], bits(&[3]));
    }

    #[test]
    fn pages_put_out_of_ram_are_found_and_their_bytes_kept() {
        const SIZE: usize = 3 * CHUNK;
        // SAFETY: a block of our own, written and read within its size, released once.
        unsafe {
            let p = VirtualAlloc(std::ptr::null(), SIZE, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE).cast::<u8>();
            assert!(!p.is_null());
            let (start, end) = (p as usize, p as usize + SIZE);
            let used = SIZE / 2;
            std::ptr::write_bytes(p, 0xa5, used);
            assert!(regions().iter().any(|&(a, b)| a <= start && start < b));
            let (mut first, mut lost) = (Seen::default(), Vec::new());
            scan(start, end, &Seen::default(), &mut first, &mut lost);
            assert!(lost.is_empty());
            // Not locked, so this takes the pages out of the working set.
            VirtualUnlock(p.cast(), SIZE);
            let mut second = Seen::default();
            scan(start, end, &first, &mut second, &mut lost);
            assert_eq!(lost.iter().map(|l| count(&l.pages) * PAGE).sum::<usize>(), used, "only the used half");
            let mut sums = Sums::default();
            read_back(&mut second, &lost, &mut sums, || false);
            assert_eq!(sums.back, 0, "no room, nothing read");
            read_back(&mut second, &lost, &mut sums, || true);
            assert_eq!((sums.back, sums.refused), (used, 0));
            let (mut third, mut lost) = (Seen::default(), Vec::new());
            scan(start, end, &second, &mut third, &mut lost);
            assert!(lost.is_empty(), "read back once");
            assert!(std::slice::from_raw_parts(p, used).iter().all(|&b| b == 0xa5));
            assert_ne!(VirtualFree(p.cast(), 0, MEM_RELEASE), 0);
            // Released memory: refused or passed over, no fault.
            prefetch(&Lost { chunk: start / CHUNK + 1, pages: ALL });
        }
    }
}
