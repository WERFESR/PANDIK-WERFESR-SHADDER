//! WERFESR (opt-in, `LARP_DSTORAGE_DIRECT=1`): the title's files read past Windows' file cache.
//!
//! Why: the title streams 60 to 100 MB a second from its files while one drives or walks, and through the file
//! cache every byte takes a page of RAM on its way, one read once and never again. Where RAM is full those pages
//! come from what was set aside a moment ago: the title's own memory, which is then written to a disk and read
//! back. In a run of four minutes (2026-12-25, 16 GB of RAM) 8 GB of the title's files went through RAM, and
//! 0.25 GB of its memory was written out, up to 290 MB in 5 s; an SSD without memory of its own then answered a
//! read in 50 to 200 ms for the next 10 s, with 15 threads waiting. The console reads its files past the cache too.
//!
//! What: the workers' own handles on a file are opened with `FILE_FLAG_NO_BUFFERING`. Such a read starts and
//! ends at whole blocks of the disk, into a buffer that lies on one: a piece of [`PIECE`] of each worker's own,
//! from which the bytes asked for are copied. Where a file cannot be opened or read so, it is read as before.
//!
//! The decoded-result store (`super::store`) is read the same way: its records too are asked for once in a while.
//!
//! What is asked for a second time comes from the disk again: a file on a hard disk is read through the cache ([`fits`]).

use std::cell::RefCell;
use std::fs::File;
use std::os::windows::fs::FileExt;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Blocks of every disk there is (512 bytes or 4 KB) fit in it, and a page.
const BLOCK: usize = 4096;
/// The most read at once.
const PIECE: usize = 1 << 20;

/// Whether files are read past the cache.
pub(super) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_DSTORAGE_DIRECT").is_ok_and(|v| v.trim() == "1");
        if on {
            tracing::info!("dstorage: the title's files are read past Windows' file cache (LARP_DSTORAGE_DIRECT)");
        }
        on
    })
}

/// Whether a file's disk is one for it: not one with moving parts.
pub(super) fn fits(file: &File) -> bool {
    static SAID: std::sync::Once = std::sync::Once::new();
    let seeks = larp_gpu::file_seeks(file) == Some(true);
    if seeks {
        SAID.call_once(|| tracing::info!("dstorage: a file on a hard disk is read through the cache (LARP_DSTORAGE_DIRECT)"));
    }
    !seeks
}

/// A worker's piece of memory, on a page.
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
        // SAFETY: the piece allocated in `new`, zeroed, ours alone.
        unsafe { std::slice::from_raw_parts_mut(self.0.as_ptr(), PIECE) }
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        // SAFETY: allocated in `new` with this layout.
        unsafe { std::alloc::dealloc(self.0.as_ptr(), Self::LAYOUT) };
    }
}

thread_local! {
    static ROOM: RefCell<Option<Room>> = const { RefCell::new(None) };
}

/// Fills `out` from `offset` of a file opened past the cache; false (whatever `out` then holds) if it ends early
/// or refuses: the caller reads it as before, which says why.
pub(super) fn read(file: &File, out: &mut [u8], offset: u64) -> bool {
    let read = ROOM.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            *cell = Room::new();
        }
        let room = cell.as_mut()?.bytes();
        let mut done = 0;
        while done < out.len() {
            let at = offset.checked_add(done as u64)?;
            let skip = (at % BLOCK as u64) as usize;
            let want = (skip + out.len() - done).next_multiple_of(BLOCK).min(PIECE);
            let n = file.seek_read(&mut room[..want], at - skip as u64).ok()?;
            let new = n.checked_sub(skip).filter(|&n| n > 0)?.min(out.len() - done);
            out[done..done + new].copy_from_slice(&room[skip..skip + new]);
            done += new;
        }
        Some(())
    });
    count(out.len(), read.is_some());
    read.is_some()
}

/// Says in the log how much came this way, each time it doubles, and the first refusal.
fn count(len: usize, read: bool) {
    static BYTES: AtomicU64 = AtomicU64::new(0);
    static READS: AtomicU64 = AtomicU64::new(0);
    static REFUSED: AtomicU64 = AtomicU64::new(0);
    if !read {
        if REFUSED.fetch_add(1, Relaxed) == 0 {
            tracing::warn!(len, "dstorage: a file could not be read past the cache; read through it (LARP_DSTORAGE_DIRECT)");
        }
        return;
    }
    let reads = READS.fetch_add(1, Relaxed) + 1;
    let before = BYTES.fetch_add(len as u64, Relaxed) >> 28;
    let now = BYTES.load(Relaxed) >> 28;
    if before.checked_ilog2() != now.checked_ilog2() {
        tracing::info!(mb = now << 8, reads, refused = REFUSED.load(Relaxed), "dstorage: read past the cache so far (LARP_DSTORAGE_DIRECT)");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_NO_BUFFERING;

    #[test]
    fn any_range_reads_the_same_bytes_as_through_the_cache() {
        let path = std::env::temp_dir().join(format!("larp-dstorage-direct-{}.bin", std::process::id()));
        // Longer than two pieces, and no whole number of blocks.
        let bytes: Vec<u8> = (0..2 * PIECE + 12_345).map(|i| (i as u32).wrapping_mul(2_654_435_761).to_be_bytes()[0]).collect();
        std::fs::write(&path, &bytes).unwrap();
        let file = std::fs::OpenOptions::new().read(true).custom_flags(FILE_FLAG_NO_BUFFERING).open(&path).unwrap();
        // The flag holds: a read that does not start on a block is refused.
        assert!(file.seek_read(&mut [0; 100], 1).is_err());
        let end = bytes.len();
        for (at, len) in [
            (0, 0), (0, 1), (0, BLOCK), (1, BLOCK), (BLOCK - 1, 2), (511, 513), (BLOCK, PIECE), (3, PIECE), (PIECE - 5, 10),
            (100, 2 * PIECE), (end - 1, 1), (end - 5_000, 5_000), (0, end),
        ] {
            let mut out = vec![0xa5; len];
            assert!(read(&file, &mut out, at as u64), "{len} bytes at {at}");
            assert!(out == bytes[at..at + len], "{len} bytes at {at}");
        }
        for (at, len) in [(end - 1, 2), (end, 1), (end + BLOCK, 1), (0, end + 1)] {
            assert!(!read(&file, &mut vec![0; len], at as u64), "{len} bytes at {at} run past the end");
        }
        assert!(!read(&file, &mut [0; 1], u64::MAX));
        drop(file);
        std::fs::remove_file(path).unwrap();
    }
}
