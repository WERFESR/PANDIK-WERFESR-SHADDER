//! `LARP_DSTORAGE_DIRECT=1`: the game's files are read past Windows' cache of files, as the console reads them (docs/PC_SYSTEM.md, "Files").
//!
//! While one drives or walks, the engine reads 60 to 100 MB a second, and through the cache every byte takes a page of the PC's memory on its way, for
//! one read that never comes again. Where memory is full those pages come from what was set aside a moment ago: the game's own, which then goes to a
//! disk and is read back. On a PC with 16 GiB that was 3.6 s of standing still in a drive of four minutes, and 0.2 to 0.5 s without the cache
//! (2026-12-25, in the port this comes from).
//!
//! Such a read begins and ends at whole blocks of the disk, and so does its place in memory: each thread has a piece of its own for that ([`PIECE`]),
//! from which the bytes that were asked for are copied. What cannot be read so is read as before.
//!
//! A disk with moving parts keeps the cache: what is asked for twice would come from it twice. And nothing is asked for ahead of its time
//! ([`super::ahead`]) from a file that is read so, for that goes through the cache.
//!
//! From PANDİK's port (`crates/larp-hle/src/modules/dstorage/direct.rs`, GPL-3.0-or-later).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAG_NO_BUFFERING, FILE_SHARE_READ, FILE_SHARE_WRITE, GetFinalPathNameByHandleW, OPEN_EXISTING};
use windows_sys::Win32::System::IO::DeviceIoControl;

/// The blocks of any disk (512 bytes, or 4 KiB) fit into it, and a page.
const BLOCK: usize = 4096;
/// The most that is read at once.
const PIECE: usize = 1 << 20;

/// How many bytes came so, in how many reads, and how many reads were refused.
static BYTES: AtomicU64 = AtomicU64::new(0);
static READS: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// Whether the player wants it.
pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_DSTORAGE_DIRECT").is_ok_and(|v| ["1", "on", "true"].iter().any(|w| v.trim().eq_ignore_ascii_case(w)));
        if on {
            tracing::info!("files: the game's files are read past Windows' cache (LARP_DSTORAGE_DIRECT)");
        }
        on
    })
}

/// The drive a file is on.
fn drive(file: HANDLE) -> Option<char> {
    use std::os::windows::ffi::OsStringExt;
    let mut name = [0u16; 2048];
    // SAFETY: an open file, and room of that length.
    let n = unsafe { GetFinalPathNameByHandleW(file, name.as_mut_ptr(), name.len() as u32, 0) } as usize;
    let path = PathBuf::from(std::ffi::OsString::from_wide(name.get(..n).filter(|name| !name.is_empty())?));
    letter(&path)
}

/// Whether a drive's disk has moving parts. Nothing: it does not say.
fn seeks(drive: char) -> Option<bool> {
    const PROPERTY: u32 = 0x002D_1400;
    const SEEK_PENALTY: u32 = 7;
    let volume: Vec<u16> = format!(r"\\.\{drive}:").encode_utf16().chain([0]).collect();
    // SAFETY: a volume that is opened to be asked something and closed again; the question and the answer have the sizes that are named.
    unsafe {
        let volume = CreateFileW(volume.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
        if volume == INVALID_HANDLE_VALUE {
            return None;
        }
        // (STORAGE_PROPERTY_QUERY and DEVICE_SEEK_PENALTY_DESCRIPTOR.)
        let ask = [SEEK_PENALTY, 0, 0];
        let (mut answer, mut got) = ([0u32; 3], 0u32);
        let ok = DeviceIoControl(volume, PROPERTY, ask.as_ptr().cast(), 12, answer.as_mut_ptr().cast(), 12, &mut got, std::ptr::null_mut());
        CloseHandle(volume);
        (ok != 0 && got >= 9).then_some(answer[2] & 0xFF != 0)
    }
}

fn letter(path: &std::path::Path) -> Option<char> {
    use std::path::{Component, Prefix};
    match path.components().next()? {
        Component::Prefix(p) => match p.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => Some(char::from(d)),
            _ => None,
        },
        _ => None,
    }
}

/// Whether a folder is on a disk with moving parts, as far as that says so.
pub(super) fn moves(folder: &std::path::Path) -> bool {
    letter(folder).and_then(seeks) == Some(true)
}

/// Whether a file may be read so, by the disk it is on. (Each drive is asked once: the game's files and what is kept unpacked may lie on two.)
fn fits(file: HANDLE) -> bool {
    static KNOWN: Mutex<BTreeMap<char, Option<bool>>> = Mutex::new(BTreeMap::new());
    let Some(drive) = drive(file) else { return true };
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let seeks = *known.entry(drive).or_insert_with(|| {
        let seeks = seeks(drive);
        if seeks == Some(true) {
            tracing::info!("files: {drive}: is a hard disk, so what lies there is read through Windows' cache all the same");
        }
        seeks
    });
    seeks != Some(true)
}

/// A file opened for such reads: nothing if the player does not want them, or its disk is none for them.
/// `open` opens it with one more of Windows' flags.
pub(super) fn opened(open: impl FnOnce(u32) -> io::Result<HANDLE>) -> Option<Past> {
    if !on() {
        return None;
    }
    let past = Past(open(FILE_FLAG_NO_BUFFERING).ok()?);
    fits(past.0).then_some(past)
}

/// A thread's piece of memory, which begins on a page.
struct Room(NonNull<u8>);

impl Room {
    const LAYOUT: std::alloc::Layout = match std::alloc::Layout::from_size_align(PIECE, BLOCK) {
        Ok(layout) => layout,
        Err(_) => panic!("a piece is whole blocks"),
    };

    fn new() -> Option<Room> {
        // SAFETY: a layout that is not empty.
        NonNull::new(unsafe { std::alloc::alloc_zeroed(Self::LAYOUT) }).map(Room)
    }

    fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: what `new` made, all of it noughts, and ours alone.
        unsafe { std::slice::from_raw_parts_mut(self.0.as_ptr(), PIECE) }
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        // SAFETY: made in `new` with this layout.
        unsafe { std::alloc::dealloc(self.0.as_ptr(), Self::LAYOUT) };
    }
}

thread_local! {
    static ROOM: RefCell<Option<Room>> = const { RefCell::new(None) };
}

/// The next bytes of `out`, from the file's byte `at` on: how many there are now ([`super::files`] asks for the rest). `whole` reads whole blocks into
/// its piece. Nothing: it is not to be had so.
pub(super) fn some(at: u64, out: &mut [u8], whole: impl FnOnce(u64, &mut [u8]) -> io::Result<usize>) -> Option<usize> {
    let n = ROOM.with(|room| {
        let mut room = room.try_borrow_mut().ok()?;
        if room.is_none() {
            *room = Room::new();
        }
        let piece = room.as_mut()?.bytes();
        let skip = (at % BLOCK as u64) as usize;
        let wanted = skip.checked_add(out.len())?.checked_next_multiple_of(BLOCK)?.min(PIECE);
        let n = whole(at - skip as u64, &mut piece[..wanted]).ok()?.checked_sub(skip).filter(|&n| n != 0)?.min(out.len());
        out[..n].copy_from_slice(&piece[skip..skip + n]);
        Some(n)
    });
    match n {
        Some(n) => {
            BYTES.fetch_add(n as u64, Relaxed);
            READS.fetch_add(1, Relaxed);
        }
        None => {
            if REFUSED.fetch_add(1, Relaxed) == 0 {
                tracing::warn!("files: {} bytes at {at:#x} could not be read past Windows' cache; they are read through it (counted from here on)", out.len());
            }
        }
    }
    n
}

/// How much that was, for the log; nothing if it is off.
pub(super) fn line() -> String {
    if !on() {
        return String::new();
    }
    let n = |count: &AtomicU64| count.load(Relaxed);
    format!("; past Windows' cache so far {} MiB in {} reads, {} refused", n(&BYTES) >> 20, n(&READS), n(&REFUSED))
}

/// A handle of a file for such reads, which closes with it.
pub(super) struct Past(HANDLE);
// SAFETY: Windows' handle, which any thread may use.
unsafe impl Send for Past {}
unsafe impl Sync for Past {}

impl Past {
    pub(super) fn handle(&self) -> HANDLE {
        self.0
    }

    /// The handle for somebody else to close.
    pub(super) fn given(self) -> HANDLE {
        std::mem::ManuallyDrop::new(self).0
    }
}

impl Drop for Past {
    fn drop(&mut self) {
        // SAFETY: its own.
        unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::{FileExt, OpenOptionsExt};
    use std::os::windows::io::AsRawHandle;

    #[test]
    fn any_range_has_the_same_bytes_as_through_the_cache() {
        let path = std::env::temp_dir().join(format!("pandik-direct-{}.bin", std::process::id()));
        // (Longer than two pieces, and no whole number of blocks.)
        let bytes: Vec<u8> = (0..2 * PIECE + 12_345).map(|i| (i as u32).wrapping_mul(2_654_435_761).to_be_bytes()[0]).collect();
        std::fs::write(&path, &bytes).unwrap();
        let file = std::fs::OpenOptions::new().read(true).custom_flags(FILE_FLAG_NO_BUFFERING).open(&path).unwrap();
        assert!(file.seek_read(&mut [0; 100], 1).is_err(), "a read that begins within a block is refused");
        let drive = drive(file.as_raw_handle()).expect("a drive");
        assert!(drive.is_ascii_alphabetic() && seeks(drive).is_some(), "{drive}");
        let read = |mut at: u64, mut out: &mut [u8]| {
            while !out.is_empty() {
                let Some(n) = some(at, out, |at, piece| file.seek_read(piece, at)) else { return false };
                out = &mut out[n..];
                at += n as u64;
            }
            true
        };
        let end = bytes.len();
        for (at, n) in [
            (0, 0), (0, 1), (0, BLOCK), (1, BLOCK), (BLOCK - 1, 2), (511, 513), (BLOCK, PIECE), (3, PIECE), (PIECE - 5, 10),
            (100, 2 * PIECE), (end - 1, 1), (end - 5_000, 5_000), (0, end),
        ] {
            let mut out = vec![0xA5; n];
            assert!(read(at as u64, &mut out) && out == bytes[at..at + n], "{n} bytes at {at}");
        }
        for (at, n) in [(end - 1, 2), (end, 1), (end + BLOCK, 1), (0, end + 1)] {
            assert!(!read(at as u64, &mut vec![0; n]), "{n} bytes at {at} go past the end");
        }
        drop(file);
        std::fs::remove_file(path).unwrap();
    }
}
