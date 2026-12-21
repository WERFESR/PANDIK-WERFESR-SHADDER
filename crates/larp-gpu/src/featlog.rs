//! WERFESR: a log file of its own for each opt-in feature, so a test run shows what each one did.
//!
//! With `LARP_FEATURE_LOG_DIR` set (the launch script sets it to `logs\ozellikler`), every line a
//! feature writes goes to `<dir>\<feature>.log`, with the time since the start and the frame, and
//! [`tick`] (from the host's once-a-second maintenance) writes each enabled feature's summary every
//! 10 seconds, plus `vram.log`: the card's use against its budget. Without the variable nothing is
//! written. Files are opened once and appended to; a write that fails is dropped.
//!
//! The lines are written by a thread of their own: some features log under the host's submission
//! lock, and a write to a busy hard disk there would hold a frame. Lines still queued when the
//! process ends are lost.

use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;
use std::sync::mpsc::Sender;
use std::time::Instant;

/// The log directory, if the launch asked for feature logs.
fn dir() -> Option<&'static std::path::Path> {
    static DIR: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::path::PathBuf::from(std::env::var_os("LARP_FEATURE_LOG_DIR")?);
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
    })
    .as_deref()
}

fn start() -> Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(Instant::now)
}

type Line = (&'static str, String);

/// The writer thread's queue; `None` where the thread could not be started (nothing is written).
fn writer() -> Option<&'static Sender<Line>> {
    static WRITER: OnceLock<Option<Sender<Line>>> = OnceLock::new();
    WRITER
        .get_or_init(|| {
            let dir = dir()?;
            let (send, lines) = std::sync::mpsc::channel::<Line>();
            std::thread::Builder::new()
                .name("werfesr-featlog".into())
                .spawn(move || {
                    let mut files = HashMap::new();
                    for (feature, text) in lines {
                        write(dir, &mut files, feature, &text);
                    }
                })
                .ok()?;
            Some(send)
        })
        .as_ref()
}

/// Queues `text` as one line of `feature`'s log (`<dir>\<feature>.log`).
pub(crate) fn line(feature: &'static str, text: std::fmt::Arguments<'_>) {
    let Some(writer) = writer() else { return };
    let t = start().elapsed().as_secs_f64();
    let frame = crate::frame::current();
    let _ = writer.send((feature, format!("[{t:9.2} s | frame {frame:7}] {text}")));
}

fn write(dir: &std::path::Path, files: &mut HashMap<&'static str, std::fs::File>, feature: &'static str, text: &str) {
    if !files.contains_key(feature) {
        let path = dir.join(format!("{feature}.log"));
        let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) else { return };
        let _ = writeln!(
            file,
            "==== {} - new run (process {}) ====",
            chrono_like_now(),
            std::process::id()
        );
        files.insert(feature, file);
    }
    if let Some(file) = files.get_mut(feature) {
        let _ = writeln!(file, "{text}");
    }
}

/// Local wall-clock time as `YYYY-MM-DD HH:MM:SS` without a date crate.
fn chrono_like_now() -> String {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: the call fills the struct.
    let st = unsafe {
        let mut st = std::mem::zeroed();
        GetLocalTime(&mut st);
        st
    };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond)
}

/// `featlog!("name", "format", args...)`: one line of a feature's log.
#[macro_export]
macro_rules! featlog {
    ($feature:expr, $($arg:tt)*) => {
        $crate::featlog::line($feature, format_args!($($arg)*))
    };
}

/// Counters the features bump; the summaries print them.
pub(crate) static GROW_REFUSED_BY_COPIES: AtomicU64 = AtomicU64::new(0);
pub(crate) static GROW_CHECKS: AtomicU64 = AtomicU64::new(0);
pub(crate) static TRIM_SWEEPS: AtomicU64 = AtomicU64::new(0);
pub(crate) static TRIM_CHUNKS: AtomicU64 = AtomicU64::new(0);
pub(crate) static TRIM_BYTES: AtomicU64 = AtomicU64::new(0);
pub(crate) static FPS_CLAMPED: AtomicU64 = AtomicU64::new(0);
pub(crate) static SPARSE_PRESSURE_LOOKS: AtomicU64 = AtomicU64::new(0);
pub(crate) static SPARSE_FAST_UNMAPS: AtomicU64 = AtomicU64::new(0);
pub(crate) static ELASTIC_PACK_SHRINKS: AtomicU64 = AtomicU64::new(0);
pub(crate) static GEOMETRY_HEAPS: AtomicU64 = AtomicU64::new(0);
pub(crate) static SLAB_CLEARS: AtomicU64 = AtomicU64::new(0);
pub(crate) static SLAB_CLEAR_BYTES: AtomicU64 = AtomicU64::new(0);
pub(crate) static SLAB_REUSED: AtomicU64 = AtomicU64::new(0);
pub(crate) static SLAB_FRESH: AtomicU64 = AtomicU64::new(0);
pub(crate) static SLAB_FALLBACK: AtomicU64 = AtomicU64::new(0);
pub(crate) static MEMORY_SAVER_SHORT: AtomicU64 = AtomicU64::new(0);

fn on(var: &str) -> bool {
    std::env::var(var).is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true" | "auto"))
}

/// From the host's maintenance (about once a second): every 10 s, each enabled feature's summary
/// and the card's memory.
pub(crate) fn tick() {
    if dir().is_none() {
        return;
    }
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = start().elapsed().as_secs();
    let last = LAST.load(Relaxed);
    if now < last + 10 || LAST.compare_exchange(last, now, Relaxed, Relaxed).is_err() {
        return;
    }
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| {
        let names = [
            "LARP_DXCACHE_WARM", "LARP_MEMORY_SAVER", "LARP_GROW_COUNTS_COPIES", "LARP_TRIM_LIST_BUFFERS",
            "LARP_FPS_CAP_KEEP", "LARP_VRAM_PACK", "LARP_COPY_SLAB_REUSE", "LARP_RT_COMPACT",
        ];
        let set: Vec<String> = names.iter().map(|n| format!("{n}={}", std::env::var(n).unwrap_or_else(|_| "-".into()))).collect();
        crate::featlog!("vram", "features at start: {}", set.join(" "));
    });
    let mb = |b: u64| b >> 20;
    if let Some(f) = crate::cardmem::figures() {
        crate::featlog!(
            "vram",
            "card used {} MB / budget {} MB (target {} MB, system budget {} MB), streaming pressure level {}",
            mb(f.used), mb(f.budget), mb(f.target()), mb(f.system), crate::cardmem::pressure_level()
        );
    }
    let r = |a: &AtomicU64| a.load(Relaxed);
    if on("LARP_MEMORY_SAVER") {
        crate::featlog!("memory_saver", "summary: shorter idle times applied {} times so far", r(&MEMORY_SAVER_SHORT));
    }
    if on("LARP_GROW_COUNTS_COPIES") {
        crate::featlog!(
            "grow_counts_copies",
            "summary: texture heap growth checks {}, refused only because of the frame's copies {}",
            r(&GROW_CHECKS), r(&GROW_REFUSED_BY_COPIES)
        );
    }
    if on("LARP_TRIM_LIST_BUFFERS") {
        crate::featlog!(
            "trim_list_buffers",
            "summary: sweeps that freed something {}, chunks let go {}, {} MB",
            r(&TRIM_SWEEPS), r(&TRIM_CHUNKS), mb(r(&TRIM_BYTES))
        );
    }
    if on("LARP_FPS_CAP_KEEP") {
        crate::featlog!("fps_cap_keep", "summary: title's faster frame requests held at the cap {} times", r(&FPS_CLAMPED));
    }
    if on("LARP_VRAM_PACK") {
        crate::featlog!(
            "vram_pack",
            "summary: geometry tile heaps made {}, sparse idle looks under pressure {}, chunks unmapped on the short timer {}, elastic shrinks only the pack allowed {}",
            r(&GEOMETRY_HEAPS), r(&SPARSE_PRESSURE_LOOKS), r(&SPARSE_FAST_UNMAPS), r(&ELASTIC_PACK_SHRINKS)
        );
    }
    if on("LARP_COPY_SLAB_REUSE") {
        let (live, kept) = crate::slabreuse::stats();
        crate::featlog!(
            "copy_slab_reuse",
            "summary: copies alive {} MB in heaps of {} MB; placed fresh {}, reused {}, fell back {}; clears {} ({} MB)",
            mb(live), mb(kept), r(&SLAB_FRESH), r(&SLAB_REUSED), r(&SLAB_FALLBACK), r(&SLAB_CLEARS), mb(r(&SLAB_CLEAR_BYTES))
        );
    }
    if on("LARP_RT_COMPACT") {
        crate::featlog!("rt_compact", "summary: {}", crate::rt::compaction_summary());
    }
}
