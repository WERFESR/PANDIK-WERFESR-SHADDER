//! Measuring build only (`--features heapprof`): which code holds the Rust heap's live bytes.
//!
//! One allocation in every [`STEP`] bytes a thread asks for is remembered with its call stack
//! until it is freed. Every 30 s the live samples are summed by stack and written to
//! `heapprof.txt` in the log folder's place (`PANDIK_HEAPPROF_FILE`), as module-relative
//! addresses that `addr2line`-like tools read with the build's PDB.

use std::alloc::{GlobalAlloc, Layout};
use std::cell::Cell;
use std::collections::HashMap;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

const STEP: usize = 256 << 10;
const FRAMES: usize = 24;
/// Pointer filter: samples whose address falls in each bucket, so a free looks no further
/// unless its bucket holds one.
const BUCKETS: usize = 1 << 20;
static FILTER: [AtomicU32; BUCKETS] = [const { AtomicU32::new(0) }; BUCKETS];
static LIVE: Mutex<Option<HashMap<usize, Sample>>> = Mutex::new(None);
static ASKED: AtomicU64 = AtomicU64::new(0);
static FREED: AtomicU64 = AtomicU64::new(0);

struct Sample {
    weight: u64,
    size: u64,
    stack: [usize; FRAMES],
}

thread_local! {
    static LEFT: Cell<usize> = const { Cell::new(STEP) };
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn RtlCaptureStackBackTrace(skip: u32, count: u32, out: *mut *mut std::ffi::c_void, hash: *mut u32) -> u16;
    fn GetModuleHandleW(name: *const u16) -> usize;
}
unsafe extern "C" {
    fn mi_collect(force: bool);
}

pub struct Profiled<A>(pub A);

fn bucket(at: usize) -> usize {
    (at >> 4).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - 20)
}

fn made(at: *mut u8, size: usize) {
    if at.is_null() {
        return;
    }
    ASKED.fetch_add(size as u64, Relaxed);
    let due = LEFT.try_with(|left| {
        let l = left.get();
        if size < l {
            left.set(l - size);
            false
        } else {
            left.set(STEP);
            true
        }
    });
    if due != Ok(true) || INSIDE.try_with(|i| i.replace(true)) != Ok(false) {
        return;
    }
    let mut stack = [0usize; FRAMES];
    // SAFETY: the buffer holds FRAMES pointers.
    unsafe { RtlCaptureStackBackTrace(2, FRAMES as u32, stack.as_mut_ptr().cast(), std::ptr::null_mut()) };
    FILTER[bucket(at as usize)].fetch_add(1, Relaxed);
    let sample = Sample { weight: size.max(STEP) as u64, size: size as u64, stack };
    let old = LIVE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(at as usize, sample);
    if old.is_some() {
        FILTER[bucket(at as usize)].fetch_sub(1, Relaxed);
    }
    let _ = INSIDE.try_with(|i| i.set(false));
}

fn gone(at: *mut u8, size: usize) {
    FREED.fetch_add(size as u64, Relaxed);
    if FILTER[bucket(at as usize)].load(Relaxed) == 0 || INSIDE.try_with(|i| i.replace(true)) != Ok(false) {
        return;
    }
    if let Some(live) = LIVE.lock().unwrap_or_else(|e| e.into_inner()).as_mut()
        && live.remove(&(at as usize)).is_some()
    {
        FILTER[bucket(at as usize)].fetch_sub(1, Relaxed);
    }
    let _ = INSIDE.try_with(|i| i.set(false));
}

// SAFETY: every call goes to the inner allocator unchanged; only records are kept beside it.
unsafe impl<A: GlobalAlloc> GlobalAlloc for Profiled<A> {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let at = unsafe { self.0.alloc(l) };
        made(at, l.size());
        at
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        // SAFETY: as above.
        let at = unsafe { self.0.alloc_zeroed(l) };
        made(at, l.size());
        at
    }
    unsafe fn dealloc(&self, at: *mut u8, l: Layout) {
        gone(at, l.size());
        // SAFETY: as above.
        unsafe { self.0.dealloc(at, l) };
    }
    unsafe fn realloc(&self, at: *mut u8, l: Layout, size: usize) -> *mut u8 {
        gone(at, l.size());
        // SAFETY: as above.
        let moved = unsafe { self.0.realloc(at, l, size) };
        if moved.is_null() { made(at, l.size()) } else { made(moved, size) }
        moved
    }
}

/// Writes the live samples by stack every 30 s; `PANDIK_HEAPPROF_COLLECT_S` runs one forced
/// collection that many seconds after the start, to see what it gives back.
pub fn start() {
    let Ok(path) = std::env::var("PANDIK_HEAPPROF_FILE") else { return };
    let collect_at = std::env::var("PANDIK_HEAPPROF_COLLECT_S").ok().and_then(|v| v.parse::<u64>().ok());
    let _ = std::thread::Builder::new().name("heapprof".into()).spawn(move || {
        INSIDE.with(|i| i.set(true));
        // SAFETY: a null name asks for the executable's own base.
        let base = unsafe { GetModuleHandleW(std::ptr::null()) };
        let began = std::time::Instant::now();
        let mut collected = false;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            let mut by: HashMap<[usize; FRAMES], (u64, u64, u64)> = HashMap::new();
            if let Some(live) = LIVE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                for s in live.values() {
                    let e = by.entry(s.stack).or_default();
                    e.0 += s.weight;
                    e.1 += 1;
                    e.2 = e.2.max(s.size);
                }
            }
            let mut all: Vec<_> = by.into_iter().collect();
            all.sort_unstable_by_key(|(_, v)| std::cmp::Reverse(v.0));
            let live = ASKED.load(Relaxed).wrapping_sub(FREED.load(Relaxed));
            let sum: u64 = all.iter().map(|(_, v)| v.0).sum();
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                let _ = writeln!(f, "== {} s live_mb={} sampled_mb={} stacks={}", began.elapsed().as_secs(), live >> 20, sum >> 20, all.len());
                for (stack, (bytes, n, most)) in all.iter().take(400) {
                    let _ = write!(f, "{} {n} {most}", bytes >> 10);
                    for a in stack.iter().take_while(|a| **a != 0) {
                        let _ = write!(f, " {:x}", a.wrapping_sub(base));
                    }
                    let _ = writeln!(f);
                }
            }
            if !collected && collect_at.is_some_and(|s| began.elapsed().as_secs() >= s) {
                collected = true;
                // SAFETY: mimalloc's own entry point; collects this thread's heap and purges the arenas.
                unsafe { mi_collect(true) };
                if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&path) {
                    let _ = writeln!(f, "== collected at {} s", began.elapsed().as_secs());
                }
            }
        }
    });
}
