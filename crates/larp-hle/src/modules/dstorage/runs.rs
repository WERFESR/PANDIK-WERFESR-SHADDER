// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads that lie one behind the other in a file are read together.
//!
//! The title asks for a texture's finer level, or a model, in pieces of some 36 KB, one request each: the console's hardware wanted them so. A SATA disk
//! gives 4,400 of those a second whoever asks, 160 MB, where they lie apart, and a fast drive asks for more. In reads of up to half a megabyte the same
//! disk gives 300 to 340 MB (2026-12-29). So a worker takes the requests behind its own as well (`Lanes::start_run`), reads the bytes of all of them at
//! once and serves one after the other from there. If that read does not work each is read alone, which says why.
//!
//! `LARP_READ_RUNS=0`: each alone. The same as in the native version (`tequila-pc` `system/reads.rs`).

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::{BCPACK, File, Instance, MEMORY_SOURCE, PAGE_DESTINATION, Request, ZLIB};

/// The most that is read together.
const MOST: u64 = 512 << 10;
/// Between two pieces there are up to 255 bytes that belong to neither.
const BETWEEN: u64 = 4096;

/// How often several were read together, and how many those were.
static COUNTS: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

fn asked(value: Option<&str>) -> u64 {
    if value.is_some_and(|v| ["0", "off", "false", "no"].iter().any(|w| v.trim().eq_ignore_ascii_case(w))) { 0 } else { MOST }
}

/// The most bytes that are read together; nought: each alone.
pub(super) fn most() -> u64 {
    static ASKED: OnceLock<u64> = OnceLock::new();
    *ASKED.get_or_init(|| asked(std::env::var("LARP_READ_RUNS").ok().as_deref()))
}

/// Whether a request's bytes come from a file, and for certain. (What the store may have does not: it would be read for nothing.)
fn plain(request: &Request) -> bool {
    request.options & (BCPACK | MEMORY_SOURCE | PAGE_DESTINATION) == 0 && request.options & !ZLIB == 0 && !request.source.is_null() && request.source_size != 0
}

fn end(request: &Request) -> u64 {
    request.offset.saturating_add(request.source_size.into())
}

/// Whether `next` lies right behind `last` in the same file.
pub(super) fn follows(last: &Request, next: &Request) -> bool {
    plain(last) && plain(next) && last.source == next.source && next.offset.checked_sub(end(last)).is_some_and(|between| between <= BETWEEN)
}

/// How many bytes there are in the file from where `first` begins to where `last` ends.
pub(super) fn span(first: &Request, last: &Request) -> u64 {
    end(last).saturating_sub(first.offset)
}

/// Where a request's bytes are.
pub(super) struct Piece {
    source: *const c_void,
    from: u64,
    to: u64,
}

impl Piece {
    pub(super) fn of(request: &Request) -> Piece {
        Piece { source: request.source, from: request.offset, to: end(request) }
    }
}

/// Bytes of a file that this worker has read for several requests.
struct Run {
    /// Nothing: there are none.
    source: *const c_void,
    from: u64,
    bytes: Vec<u8>,
    /// So many of them are right.
    n: usize,
}

thread_local! {
    static RUN: RefCell<Run> = const { RefCell::new(Run { source: std::ptr::null(), from: 0, bytes: Vec::new(), n: 0 }) };
}

/// Reads the bytes of these requests, which the caller holds with their files until [`forget`].
pub(super) fn read(pieces: &[Piece]) {
    let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else { return };
    RUN.with_borrow_mut(|run| {
        run.source = std::ptr::null();
        // SAFETY: a file object we created; the requests hold it.
        let file = &unsafe { &*first.source.cast::<Instance<File>>() }.state;
        let n = (last.to - first.from) as usize;
        if file.length.is_none_or(|length| length < last.to) {
            return;
        }
        if run.bytes.len() < n {
            if run.bytes.try_reserve_exact(n - run.bytes.len()).is_err() {
                return;
            }
            run.bytes.resize(n, 0);
        }
        if file.read(&mut run.bytes[..n], first.from).is_ok() {
            (run.source, run.from, run.n) = (first.source, first.from, n);
            COUNTS[0].fetch_add(1, Relaxed);
            COUNTS[1].fetch_add(pieces.len() as u64, Relaxed);
        }
    });
}

/// The bytes of a request, if this worker has them; false: they are to be read.
pub(super) fn fill(request: &Request, out: &mut [u8]) -> bool {
    RUN.with_borrow(|run| {
        let there = || {
            if run.source.is_null() || run.source != request.source {
                return None;
            }
            let at = usize::try_from(request.offset.checked_sub(run.from)?).ok()?;
            run.bytes[..run.n].get(at..)?.get(..out.len())
        };
        there().map(|bytes| out.copy_from_slice(bytes)).is_some()
    })
}

/// The files behind them may close from here on.
pub(super) fn forget() {
    RUN.with_borrow_mut(|run| run.source = std::ptr::null());
}

/// How often since the last line, and how many requests.
pub(super) fn counts() -> [u64; 2] {
    COUNTS.each_ref().map(|n| n.swap(0, Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_unless_the_player_says_no() {
        assert_eq!([None, Some("1"), Some("0"), Some(" Off ")].map(asked), [MOST, MOST, 0, 0]);
    }
}
