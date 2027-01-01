// SPDX-License-Identifier: GPL-3.0-or-later

//! Nobody waits for the disk of what can be had without it as well: the textures that are kept unpacked.
//!
//! They may lie on another disk than the game, and that one may stand still: a small SSD that is nearly full took a fifth of a second for each read for
//! three or four seconds on end, some times in every drive. Every thread that reads sat in it, so the game's own disk, which was idle, was not asked for
//! anything either, and textures waited for up to 4.3 s (2026-12-28 and 29). So a read of it is given up when it does not end in time ([`Late`]): the
//! texture is read as the game has it, and unpacked. Then that disk is left alone until what was given up has ended and a pause is over. Not one with
//! moving parts: that is slow all the time.
//!
//! `LARP_STORE_PATIENCE`: how many thousandths of a second such a read has (25); `0`: it is waited for, however long it takes.
//!
//! The same file in both versions: `tequila-pc` `system/pulse.rs`, `larp-hle` `modules/dstorage/pulse.rs`.

use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_NO_BUFFERING, FILE_FLAG_OVERLAPPED, ReadFile};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How long a read may take before it is given up, however little it reads; nothing: as long as it likes.
pub(super) fn patience(asked: Option<&str>) -> Option<Duration> {
    const USUAL: u64 = 25;
    let asked = asked.map(|v| v.trim().to_ascii_lowercase());
    match asked.as_deref() {
        Some("0" | "off" | "false" | "no") => None,
        Some(ms) => Some(Duration::from_millis(ms.parse::<u64>().map_or(USUAL, |ms| ms.clamp(5, 1000)))),
        None => Some(Duration::from_millis(USUAL)),
    }
}

pub(super) struct Pulse {
    began: Instant,
    /// Nothing: the player did not ask for it, or it is no disk for that.
    late: Option<Late>,
    patience: Duration,
    state: Mutex<Beat>,
    /// So many were not asked of it since the last line.
    passed: AtomicU64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Beat {
    /// Reads that go on.
    inside: u32,
    /// It is left alone until then, for so long; and how often that was.
    until: Duration,
    pause: Duration,
    times: u32,
}

impl Beat {
    /// So many threads at once, and no more.
    const MOST: u32 = 8;
    const PAUSES: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(8)];

    /// Whether another read may begin, which it does then. (After a pause one of them looks whether the disk is back.)
    fn begins(&mut self, now: Duration) -> bool {
        let most = if self.pause.is_zero() { Self::MOST } else { 1 };
        let may = now >= self.until && self.inside < most;
        self.inside += u32::from(may);
        may
    }

    fn ends(&mut self, now: Duration, given_up: bool) {
        self.inside -= 1;
        // (Those that began before it was found slow say nothing new.)
        if now < self.until {
            return;
        }
        if given_up {
            self.pause = (self.pause * 2).clamp(Self::PAUSES[0], Self::PAUSES[1]);
            self.until = now + self.pause;
            self.times += 1;
        } else {
            self.pause = Duration::ZERO;
        }
    }
}

impl Pulse {
    /// For the file at `path`, if there is a bound to the time. `past`: it is read past Windows' cache.
    pub(super) fn new(path: &Path, past: bool, patience: Option<Duration>) -> Pulse {
        let late = patience.and_then(|_| {
            Late::open(path, past).inspect_err(|why| tracing::warn!(%why, "files: reads of {} cannot be given up", path.display())).ok()
        });
        Pulse { began: Instant::now(), late, patience: patience.unwrap_or_default(), state: Mutex::default(), passed: AtomicU64::new(0) }
    }

    /// Whether it may be left alone at all.
    pub(super) fn is_on(&self) -> bool {
        self.late.is_some()
    }

    /// It is left alone from now on for so long, counted from the beginning.
    #[cfg(test)]
    pub(super) fn rests(&self, until: Duration) {
        lock(&self.state).until = until;
    }

    /// Fills `out` from the file's byte `at` on. Nothing: this is no time to ask that disk for anything. `false`: it cannot be read so.
    pub(super) fn read(&self, at: u64, out: &mut [u8]) -> Option<bool> {
        let Some(late) = &self.late else { return Some(false) };
        if late.stands() || !lock(&self.state).begins(self.began.elapsed()) {
            self.passed.fetch_add(1, Relaxed);
            return None;
        }
        // (Much takes longer, and is not slow for that: 100 MB a second.)
        let got = late.read(at, out, self.patience + Duration::from_nanos(10 * out.len() as u64));
        lock(&self.state).ends(self.began.elapsed(), got.is_none());
        got
    }

    /// How it went since the last line, if anything did.
    pub(super) fn line(&self) -> String {
        match (self.passed.swap(0, Relaxed), std::mem::take(&mut lock(&self.state).times)) {
            (0, 0) => String::new(),
            (passed, times) => format!(" ({passed} of them not asked for, as their disk was slow or busy; left alone {times} times)"),
        }
    }
}

/// The blocks of any disk fit into it, and a page.
const BLOCK: usize = 4096;

/// A file whose reads can be left behind while they go on.
struct Late {
    file: OwnedHandle,
    /// Places for the next ones.
    idle: Mutex<Vec<Box<Place>>>,
    /// Those that were given up: Windows still writes into them.
    left: Mutex<Vec<Box<Place>>>,
}

/// Where a read goes, which stays there until Windows is done with it.
struct Place {
    how: OVERLAPPED,
    /// Set when it has ended.
    ended: HANDLE,
    bytes: NonNull<u8>,
    room: usize,
}

// SAFETY: its own memory and event, which any thread may use.
unsafe impl Send for Place {}

impl Place {
    fn layout(room: usize) -> Option<std::alloc::Layout> {
        std::alloc::Layout::from_size_align(room, BLOCK).ok().filter(|l| l.size() != 0)
    }

    fn new(room: usize) -> Option<Box<Place>> {
        let layout = Self::layout(room)?;
        // SAFETY: a layout that is not empty; a new event, which is set by hand and is not yet.
        let (bytes, ended) = unsafe { (NonNull::new(std::alloc::alloc_zeroed(layout))?, CreateEventW(std::ptr::null(), 1, 0, std::ptr::null())) };
        // SAFETY: a structure of numbers and nothing.
        let place = Box::new(Place { how: unsafe { std::mem::zeroed() }, ended, bytes, room });
        (!ended.is_null()).then_some(place)
    }

    fn has_ended(&self, within: Duration) -> bool {
        // SAFETY: its own event.
        unsafe { WaitForSingleObject(self.ended, within.as_millis() as u32) == WAIT_OBJECT_0 }
    }
}

impl Drop for Place {
    /// (Only of one that Windows does not write into.)
    fn drop(&mut self) {
        // SAFETY: its own, made in `new`.
        unsafe {
            if !self.ended.is_null() {
                CloseHandle(self.ended);
            }
            if let Some(layout) = Self::layout(self.room) {
                std::alloc::dealloc(self.bytes.as_ptr(), layout);
            }
        }
    }
}

impl Late {
    /// So many places wait for the next reads, none larger than that.
    const IDLE: usize = 8;
    const LARGEST: usize = 4 << 20;

    fn open(path: &Path, past: bool) -> std::io::Result<Late> {
        let flags = FILE_FLAG_OVERLAPPED | if past { FILE_FLAG_NO_BUFFERING } else { 0 };
        let file = std::fs::OpenOptions::new().read(true).custom_flags(flags).open(path)?;
        Ok(Late { file: file.into(), idle: Mutex::default(), left: Mutex::default() })
    }

    /// Whether one that was given up has not ended yet.
    fn stands(&self) -> bool {
        let mut left = lock(&self.left);
        let mut i = 0;
        while i < left.len() {
            if left[i].has_ended(Duration::ZERO) {
                self.done(left.swap_remove(i));
            } else {
                i += 1;
            }
        }
        !left.is_empty()
    }

    fn done(&self, place: Box<Place>) {
        let mut idle = lock(&self.idle);
        if idle.len() < Self::IDLE && place.room <= Self::LARGEST {
            idle.push(place);
        }
    }

    /// A place with so much room.
    fn place(&self, room: usize) -> Option<Box<Place>> {
        let mut idle = lock(&self.idle);
        let fits = idle.iter().position(|place| place.room >= room);
        if let Some(fits) = fits {
            return Some(idle.swap_remove(fits));
        }
        // (One that is too small makes way.)
        let small = if idle.len() == Self::IDLE { idle.pop() } else { None };
        drop(idle);
        drop(small);
        Place::new(room.checked_next_multiple_of(256 << 10)?)
    }

    /// Fills `out` from the file's byte `at` on. Nothing: it took longer than that and is given up. `false`: it cannot be read.
    fn read(&self, at: u64, out: &mut [u8], within: Duration) -> Option<bool> {
        if out.is_empty() {
            return Some(true);
        }
        // (Whole blocks: Windows wants them of what is read past its cache.)
        let skip = (at % BLOCK as u64) as usize;
        let Some(all) = skip.checked_add(out.len()).and_then(|n| n.checked_next_multiple_of(BLOCK)).filter(|&n| n < 1 << 30) else { return Some(false) };
        let Some(mut place) = self.place(all) else { return Some(false) };
        let (from, file) = (at - skip as u64, self.file.as_raw_handle());
        // SAFETY: a structure of numbers and nothing.
        place.how = unsafe { std::mem::zeroed() };
        place.how.Anonymous.Anonymous.Offset = from as u32;
        place.how.Anonymous.Anonymous.OffsetHigh = (from >> 32) as u32;
        place.how.hEvent = place.ended;
        // SAFETY: the file's handle, opened for this; the place has as much room, and stays where it is until the read has ended: here, or in `left`.
        let begins = unsafe { ReadFile(file, place.bytes.as_ptr(), all as u32, std::ptr::null_mut(), &mut place.how) != 0 || GetLastError() == ERROR_IO_PENDING };
        if !begins {
            self.done(place);
            return Some(false);
        }
        if !place.has_ended(within) {
            // SAFETY: the read above. (What the disk has not begun with yet need not be read any more.)
            unsafe { CancelIoEx(file, &place.how) };
            lock(&self.left).push(place);
            return None;
        }
        let mut n = 0;
        // SAFETY: the read above, which has ended.
        let right = unsafe { GetOverlappedResult(file, &place.how, &mut n, 0) } != 0 && n as usize >= skip + out.len();
        if right {
            // SAFETY: Windows wrote so many bytes there, and is done with them.
            out.copy_from_slice(unsafe { std::slice::from_raw_parts(place.bytes.as_ptr().add(skip), out.len()) });
        }
        self.done(place);
        Some(right)
    }
}

impl Drop for Late {
    fn drop(&mut self) {
        // (What Windows still writes into stays for good.)
        for place in lock(&self.left).drain(..) {
            if !place.has_ended(Duration::ZERO) {
                std::mem::forget(place);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_says_how_long_it_is_waited_for() {
        let ms = |ms| Some(Duration::from_millis(ms));
        assert_eq!([None, Some("0"), Some(" off "), Some("40"), Some("1"), Some("on"), Some("9999")].map(patience), [ms(25), None, None, ms(40), ms(5), ms(25), ms(1000)]);
    }

    /// A disk that stands still is left alone for two seconds, four, eight at the most; one looks whether it is back.
    #[test]
    fn a_disk_that_stands_still_is_left_alone() {
        let ms = Duration::from_millis;
        let mut beat = Beat::default();
        // It answers: eight at a time.
        assert!((0..8).all(|n| beat.begins(ms(n))) && !beat.begins(ms(8)));
        (0..8).for_each(|n| beat.ends(ms(8 + n), false));
        assert_eq!(beat, Beat::default());
        // Two are given up: that is one pause.
        assert!(beat.begins(ms(100)) && beat.begins(ms(101)));
        beat.ends(ms(125), true);
        beat.ends(ms(126), true);
        assert_eq!((beat.until, beat.times, beat.inside), (ms(2125), 1, 0));
        assert!(!beat.begins(ms(2124)));
        // Still slow, and again: only one tries each time.
        for (at, until) in [(2125, 6150), (6150, 14_175), (14_175, 22_200)] {
            assert!(beat.begins(ms(at)) && !beat.begins(ms(at)));
            beat.ends(ms(at + 25), true);
            assert_eq!(beat.until, ms(until), "{at}");
        }
        assert!(beat.begins(ms(22_200)));
        beat.ends(ms(22_201), false);
        assert!(beat.pause.is_zero() && beat.begins(ms(22_202)) && beat.begins(ms(22_202)) && beat.times == 4);
    }

    #[test]
    fn a_read_that_takes_too_long_is_left_behind_and_lands_beside() {
        let path = std::env::temp_dir().join(format!("pandik-late-{}.bin", std::process::id()));
        let bytes: Vec<u8> = (0..(24 << 20) + 777).map(|i| (i as u32).wrapping_mul(2_654_435_761).to_be_bytes()[0]).collect();
        std::fs::write(&path, &bytes).unwrap();
        for past in [false, true] {
            let late = Late::open(&path, past).unwrap();
            let soon = Duration::from_secs(20);
            let end = bytes.len();
            for (at, n) in [(0, 0), (0, 1), (1, BLOCK), (BLOCK - 1, 2), (5000, 300_000), (end - 5, 5), (end - 1_000_000, 1_000_000)] {
                let mut out = vec![0xA5; n];
                assert_eq!(late.read(at as u64, &mut out, soon), Some(true), "{n} bytes at {at}, {past}");
                assert!(out == bytes[at..at + n]);
            }
            assert_eq!([(end - 1, 2), (end + BLOCK, 1)].map(|(at, n)| late.read(at as u64, &mut vec![0; n], soon)), [Some(false); 2]);
            assert!(!late.stands() && lock(&late.idle).len() <= Late::IDLE);
        }
        // Many bytes past the cache are not there at once: nothing is written to the caller's place, now or later.
        let late = Late::open(&path, true).unwrap();
        let mut out = vec![0xA5; 20 << 20];
        assert_eq!(late.read(3, &mut out, Duration::ZERO), None);
        let began = Instant::now();
        while late.stands() {
            assert!(began.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(out.iter().all(|&b| b == 0xA5) && lock(&late.left).is_empty());
        // And one that goes while a read of it still runs.
        assert_eq!(late.read(3, &mut out, Duration::ZERO), None);
        drop(late);
        // Asked for by the rules: without a bound it is not read so at all.
        let pulse = Pulse::new(&path, true, None);
        assert!(!pulse.is_on() && pulse.read(0, &mut [0; 9]) == Some(false));
        let pulse = Pulse::new(&path, true, Some(Duration::from_secs(20)));
        assert!(pulse.is_on() && pulse.read(7, &mut out) == Some(true) && out[..] == bytes[7..7 + out.len()] && pulse.line().is_empty());
        drop(pulse);
        std::fs::remove_file(path).unwrap();
    }
}
