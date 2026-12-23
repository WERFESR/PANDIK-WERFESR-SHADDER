//! Where every thread is while a frame is late (`LARP_HITCH_STACKS=<file>`):
//! once [`LATE`] has passed since the last present, and again [`AGAIN`] later
//! if the frame still has not come, every thread's stack goes to the file, a
//! line per thread. The hitch line (`crate::host`) says how long a frame took
//! and which of the layer's waits were in it; this says what the title's own
//! threads and ours stood at meanwhile. Off unless asked for: a dump suspends
//! each thread for the time its stack is unwound.

use std::io::Write;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// A frame this long after the one before is late.
const LATE: Duration = Duration::from_millis(110);
/// The second dump of a late frame, after the first.
const AGAIN: Duration = Duration::from_millis(90);
/// How often the watching thread looks.
const LOOK: Duration = Duration::from_millis(5);
/// Dumps of a run at most (some 40 KB each).
const MOST: u32 = 400;

static DUMP: OnceLock<fn() -> String> = OnceLock::new();
/// Presents so far, and when the last returned (microseconds since [`since`]).
static FRAME: AtomicU64 = AtomicU64::new(0);
static AT: AtomicU64 = AtomicU64::new(0);

fn since() -> Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(Instant::now)
}

fn file() -> Option<&'static str> {
    static FILE: OnceLock<Option<String>> = OnceLock::new();
    FILE.get_or_init(|| std::env::var("LARP_HITCH_STACKS").ok().filter(|v| !v.trim().is_empty())).as_deref()
}

/// Keeps `dump`, which gives every thread's stack as lines.
pub fn dump_with(dump: fn() -> String) {
    let _ = DUMP.set(dump);
}

/// Which dump of a frame is due `late` after the last present, `made` of
/// them being made (0 to 2).
fn due(late: Duration, made: u32) -> bool {
    match made {
        0 => late >= LATE,
        1 => late >= LATE + AGAIN,
        _ => false,
    }
}

/// The title presented a frame.
pub(crate) fn presented() {
    if file().is_none() {
        return;
    }
    AT.store(since().elapsed().as_micros() as u64, Relaxed);
    if FRAME.fetch_add(1, Relaxed) == 0 {
        let _ = std::thread::Builder::new().name("larp-hitch-stacks".into()).spawn(watch);
    }
}

fn watch() {
    let (Some(path), Some(dump)) = (file(), DUMP.get()) else { return };
    let mut out = match std::fs::File::create(path) {
        Ok(out) => out,
        Err(e) => {
            tracing::warn!("hitch stacks: {path} not made ({e}); none are written");
            return;
        }
    };
    // SAFETY: this thread's own priority. The processor is full when a frame
    // is late: a thread of the usual priority would look too late.
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
    tracing::info!(late_ms = LATE.as_millis() as u64, "hitch stacks: every thread's stack while a frame is late (LARP_HITCH_STACKS)");
    let (mut frame, mut made, mut all) = (0, 0, 0);
    while all < MOST {
        std::thread::sleep(LOOK);
        let now = FRAME.load(Relaxed);
        if now != frame {
            (frame, made) = (now, 0);
        }
        let late = since().elapsed().saturating_sub(Duration::from_micros(AT.load(Relaxed)));
        if !due(late, made) || crate::pipeline::startup_active() {
            continue;
        }
        let begun = Instant::now();
        let text = dump();
        let taken = begun.elapsed();
        made += 1;
        all += 1;
        let utc = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let s = utc.as_secs() % 86_400;
        let _ = writeln!(
            out,
            "== {:02}:{:02}:{:02}.{:03} frame {frame} late {} ms dump {made} taken {:.1} ms\n{text}",
            s / 3600,
            s / 60 % 60,
            s % 60,
            utc.subsec_millis(),
            late.as_millis(),
            taken.as_secs_f64() * 1e3,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_frame_gets_two_dumps_and_no_more() {
        let ms = Duration::from_millis;
        assert!(!due(ms(109), 0));
        assert!(due(ms(110), 0));
        assert!(!due(ms(150), 1));
        assert!(due(ms(200), 1));
        assert!(!due(ms(5000), 2));
    }
}
