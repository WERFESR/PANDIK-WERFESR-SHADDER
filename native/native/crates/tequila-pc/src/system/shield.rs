//! Reads the engine waits for, on a processor that has much to do ("Files" in docs/PC_SYSTEM.md).
//!
//! The threads that read have the rank of any other thread, and the engine's own are many: whoever has unpacked half a texture may be put aside for
//! some milliseconds while a frame waits for it. So the first two of them have a higher rank while they do what is urgent. That is for 60 ms in any
//! 100 at the most, and time spent waiting for the disk does not count. On a processor with 16 threads or fewer the frame's own threads would pay
//! for it: there only the first one is lifted, by one step, and only for a read that has waited too long already.
//!
//! From Tequila's `crates/larp-hle/src/modules/dstorage/shield.rs` (GPL-3.0-or-later), which has it from VODKA v0.9.1.
//! `LARP_DSTORAGE_SHIELD`: 1 on any processor, 0 on none.
//!
//! With helpers (`LARP_READ_HELPERS`, [`super::reads::help`]) a read is late sooner, and the first two are lifted for it on any processor, as in
//! SHADDER v12.0 (`ReadBoost`, GPL-3.0-or-later).
//!
//! With the world first (`LARP_WORLD_READS=1`) and a processor of six cores or fewer the others that always read are lifted by one step as well for
//! what is late, but only out of those 60 ms in any 100 ([`spare`]): the frame's threads never lose more than that to them.

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_NORMAL,
};

const LIMIT: Duration = Duration::from_millis(60);
const WINDOW: Duration = Duration::from_millis(100);
/// So many of the threads that read.
const READERS: usize = 2;
/// A read that has waited so long is late, and one that is urgent is late sooner.
const LATE: Duration = Duration::from_millis(30);
const LATE_URGENT: Duration = Duration::from_millis(10);
/// The same with helpers.
const LATE_HELPED: Duration = Duration::from_millis(12);
const LATE_URGENT_HELPED: Duration = Duration::from_millis(5);

/// What a read is lifted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lift {
    No,
    /// By one step.
    Step,
    /// By one step, while there is time left for that.
    Spare,
    /// As far as it goes, while there is time left for that.
    Most,
}

/// What is known of a read when its turn comes: whether it is of an urgent kind, whether it is a texture's, and how long it has waited.
pub(super) fn lift(on: bool, large: bool, helped: bool, reader: usize, urgent: bool, texture: bool, waited: Duration) -> Lift {
    let [any, soon] = if helped { [LATE_HELPED, LATE_URGENT_HELPED] } else { [LATE, LATE_URGENT] };
    let late = waited >= any || urgent && waited >= soon;
    if on && reader < READERS && (urgent || texture || late) {
        Lift::Most
    } else if late && (reader == 0 || (large || helped) && reader < READERS) {
        Lift::Step
    } else {
        Lift::No
    }
}

/// The same for a thread that is not lifted by that, on a small processor.
pub(super) fn spare(waited: Duration) -> Lift {
    if waited >= LATE_HELPED { Lift::Spare } else { Lift::No }
}

/// Whether the first is on: as the player says, else by how many threads the processor has for frames.
pub(super) fn on(asked: Option<&str>, large: bool) -> bool {
    let is = |words: [&str; 4]| asked.is_some_and(|v| words.iter().any(|w| v.trim().eq_ignore_ascii_case(w)));
    if large { !is(["0", "off", "false", "no"]) } else { is(["1", "on", "true", "yes"]) }
}

/// What was used of the time there is.
struct Budget {
    spent: Duration,
    charges: VecDeque<(Instant, Duration)>,
}

impl Budget {
    fn available(&mut self, now: Instant) -> bool {
        while let Some(&(end, cost)) = self.charges.front()
            && now.saturating_duration_since(end) >= WINDOW
        {
            self.charges.pop_front();
            self.spent -= cost;
        }
        self.spent < LIMIT
    }

    fn charge(&mut self, now: Instant, all: Duration, disk: Duration) {
        let cost = all.saturating_sub(disk);
        self.available(now);
        self.spent += cost;
        self.charges.push_back((now, cost));
    }
}

static BUDGET: Mutex<Budget> = Mutex::new(Budget { spent: Duration::ZERO, charges: VecDeque::new() });

fn budget() -> MutexGuard<'static, Budget> {
    BUDGET.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    /// This thread has a higher rank: since when, if that counts, and how much of it it waited for the disk.
    static ACTIVE: Cell<Option<(Option<Instant>, Duration)>> = const { Cell::new(None) };
}

/// The disk's part of a read.
pub(super) fn disk<T>(read: impl FnOnce() -> T) -> T {
    let Some((since @ Some(_), disk)) = ACTIVE.get() else { return read() };
    let before = Instant::now();
    let result = read();
    // (It may have ended meanwhile: [`end`].)
    if ACTIVE.get().is_some() {
        ACTIVE.set(Some((since, disk + before.elapsed())));
    }
    result
}

fn rank(rank: i32) -> bool {
    // SAFETY: this thread's own.
    unsafe { SetThreadPriority(GetCurrentThread(), rank) != 0 }
}

/// This thread's rank is a higher one until this goes.
pub(super) struct Raised(std::marker::PhantomData<*mut ()>);

pub(super) fn raise(lift: Lift) -> Option<Raised> {
    let most = lift == Lift::Most && budget().available(Instant::now()) && rank(THREAD_PRIORITY_HIGHEST);
    let spare = lift == Lift::Spare && budget().available(Instant::now());
    let raised = most || (spare || matches!(lift, Lift::Most | Lift::Step)) && rank(THREAD_PRIORITY_ABOVE_NORMAL);
    raised.then(|| {
        ACTIVE.set(Some(((most || spare).then(Instant::now), Duration::ZERO)));
        Raised(std::marker::PhantomData)
    })
}

/// This thread has its own rank again, if it was raised: also before it sleeps for longer.
pub(super) fn end() {
    let Some((since, disk)) = ACTIVE.take() else { return };
    // (The clock is stopped first: with its own rank it may be put aside at once.)
    let all = since.map(|since| since.elapsed());
    rank(THREAD_PRIORITY_NORMAL);
    if let Some(all) = all {
        budget().charge(Instant::now(), all, disk);
    }
}

impl Drop for Raised {
    fn drop(&mut self) {
        end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Threading::GetThreadPriority;

    fn mine() -> i32 {
        // SAFETY: this thread's own.
        unsafe { GetThreadPriority(GetCurrentThread()) }
    }

    #[test]
    fn a_rank_is_given_back() {
        let one = || {
            {
                let _raised = raise(Lift::Most);
                assert_eq!(disk(mine), THREAD_PRIORITY_HIGHEST);
                // (Before a pause.)
                end();
                assert_eq!(mine(), THREAD_PRIORITY_NORMAL);
            }
            for lift in [Lift::Step, Lift::Spare] {
                let _raised = raise(lift);
                assert_eq!(mine(), THREAD_PRIORITY_ABOVE_NORMAL);
            }
            assert_eq!(mine(), THREAD_PRIORITY_NORMAL);
            assert!(raise(Lift::No).is_none() && mine() == THREAD_PRIORITY_NORMAL);
            // (Whoever was not raised, one of the engine's threads that reads for itself, keeps the rank it has.)
            assert!(rank(THREAD_PRIORITY_ABOVE_NORMAL));
            end();
            assert_eq!(mine(), THREAD_PRIORITY_ABOVE_NORMAL);
            assert!(rank(THREAD_PRIORITY_NORMAL));
            let gone = std::panic::catch_unwind(|| {
                let _raised = raise(Lift::Step);
                panic!("on purpose");
            });
            assert!(gone.is_err() && mine() == THREAD_PRIORITY_NORMAL);
        };
        std::thread::spawn(one).join().unwrap();
    }

    #[test]
    fn the_time_there_is_runs_out_and_comes_back() {
        let mut b = Budget { spent: Duration::ZERO, charges: VecDeque::new() };
        let (at, ms) = (Instant::now(), Duration::from_millis);
        b.charge(at, ms(90), ms(50));
        assert!(b.spent == ms(40) && b.available(at + ms(20)));
        b.charge(at + ms(30), ms(24), ms(3));
        assert!(b.spent == ms(61) && !b.available(at + ms(99)));
        assert!(b.available(at + ms(100)) && b.spent == ms(21));
        assert!(b.available(at + ms(130)) && b.spent == Duration::ZERO);
    }

    #[test]
    fn who_is_lifted() {
        let ms = Duration::from_millis;
        // What is urgent, a texture, or late, by the first two.
        assert_eq!(lift(true, true, false, 0, true, false, ms(0)), Lift::Most);
        assert_eq!(lift(true, true, false, 1, false, true, ms(0)), Lift::Most);
        assert_eq!(lift(true, true, false, 1, false, false, ms(30)), Lift::Most);
        assert_eq!(lift(true, true, false, 0, false, false, ms(29)), Lift::No);
        assert_eq!(lift(true, true, false, 2, true, true, ms(500)), Lift::No);
        // Off: only what is late, and on a small processor only by the first.
        assert_eq!(lift(false, false, false, 0, true, true, ms(9)), Lift::No);
        assert_eq!(lift(false, false, false, 0, true, false, ms(10)), Lift::Step);
        assert_eq!((lift(false, false, false, 1, true, false, ms(99)), lift(false, true, false, 1, true, false, ms(99))), (Lift::No, Lift::Step));
        // With helpers sooner, by the first two on any processor, and by no other.
        assert_eq!([(0, 5), (1, 5), (0, 4), (2, 90)].map(|(reader, waited)| lift(false, false, true, reader, true, false, ms(waited))), [Lift::Step, Lift::Step, Lift::No, Lift::No]);
        assert_eq!([11, 12].map(|waited| lift(false, false, true, 1, false, true, ms(waited))), [Lift::No, Lift::Step]);
        assert_eq!([11, 12].map(|waited| spare(ms(waited))), [Lift::No, Lift::Spare]);
        assert!(on(None, true) && !on(None, false) && on(Some(" 1 "), false) && !on(Some("OFF"), true) && on(Some("?"), true) && !on(Some("?"), false));
    }
}
