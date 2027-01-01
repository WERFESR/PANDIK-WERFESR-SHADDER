// SPDX-License-Identifier: GPL-3.0-or-later

//! The title's thread that brings the world in, kept on time.
//!
//! One thread of the title goes round after round through what the world needs next, and it asks for the rank below everybody
//! else's: on the console it has a processor to itself. On a PC with six cores all of them are busy with the frame, so this
//! thread waits for its turn, and with it trees, the parts of cars and the finer levels of everything the title has read
//! already.
//!
//! With this it has the rank of the others from the moment a round has lasted a frame of the console's (33 ms), and one more
//! after three of them, until it has nothing left to do. A thread that is on time keeps the rank it asked for.
//!
//! Whose work this is: the two places in the title, their meaning and the rule of the 33 ms are of Coroq 1.5.1
//! (`hooks/world_loader.rs`, GPL-3.0-or-later). Written anew here, with the second step, and at the two calls themselves.
//!
//! `LARP_WORLD_LOADER=late`: the above; `all`: always the rank of the others, and one more when very late; `early`: always the rank of the others, and one
//! more after those 33 ms already; `auto`: `early` with twelve processors or fewer (six cores, all of them busy with the frame), `late` with more; unset
//! or 0: as the title has it.

use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, GetLastError, HANDLE, SetLastError};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetThreadPriority, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_NORMAL,
};

/// The image these places were read in.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const SWITCH: &str = "LARP_WORLD_LOADER";

/// The call of a round, and that of the wait for more to do; and the two functions they call.
const ROUND_CALL: (usize, [u8; 5]) = (0x259_324F, [0xE8, 0xAC, 0xF8, 0xC1, 0xFD]);
const REST_CALL: (usize, [u8; 5]) = (0x259_33D5, [0xE8, 0x96, 0x61, 0xC8, 0xFF]);
const ROUND: (usize, [u8; 5]) = (0x1B_2B00, [0x56, 0x48, 0x83, 0xEC, 0x20]);
const REST: (usize, [u8; 9]) = (0x221_9570, [0x48, 0x83, 0xEC, 0x28, 0xBA, 0xFF, 0xFF, 0xFF, 0xFF]);

/// A round that lasts longer is late, and one that lasts so long very late.
const LATE: Duration = Duration::from_millis(33);
const VERY_LATE: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Rule {
    Title,
    Late,
    All,
    Early,
}

/// So many processors are few.
const FEW: usize = 12;

impl Rule {
    fn asked(value: Option<&str>, processors: usize) -> Option<Rule> {
        Some(match value.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
            None | Some("" | "0" | "off" | "false" | "no") => Rule::Title,
            Some("late" | "1" | "on" | "true" | "yes") => Rule::Late,
            Some("all") => Rule::All,
            Some("early") => Rule::Early,
            Some("auto") => if processors <= FEW { Rule::Early } else { Rule::Late },
            Some(_) => return None,
        })
    }

    /// The rank of a thread that asked for `own` and is `behind` in so many steps.
    fn rank(self, own: i32, behind: u8) -> i32 {
        let wanted = match (self, behind) {
            (Rule::Title, _) | (Rule::Late, 0) => return own,
            (_, 0) | (Rule::Late | Rule::All, 1) => THREAD_PRIORITY_NORMAL,
            _ => THREAD_PRIORITY_ABOVE_NORMAL,
        };
        own.max(wanted)
    }
}

/// The thread, and how it stands with its work.
struct Loader {
    /// A handle of it for other threads (0: there is none), the rank it asked for, and the one it has.
    thread: usize,
    own: i32,
    has: i32,
    /// When its round began, and since when it rests.
    began: Instant,
    rests: Option<Instant>,
    behind: u8,
    told: Told,
}

/// What happened since the last line.
struct Told {
    since: Instant,
    rounds: u32,
    late: u32,
    longest: Duration,
    rested: Duration,
    raised: [u32; 2],
}

impl Told {
    fn new(since: Instant) -> Told {
        Told { since, rounds: 0, late: 0, longest: Duration::ZERO, rested: Duration::ZERO, raised: [0; 2] }
    }
}

impl Loader {
    fn new(thread: usize, own: i32, now: Instant) -> Loader {
        Loader { thread, own, has: own, began: now, rests: None, behind: 0, told: Told::new(now) }
    }

    /// Its round has lasted so long by now.
    fn lasts(&mut self, now: Instant) -> Duration {
        let took = now.saturating_duration_since(self.began);
        self.behind = self.behind.max(u8::from(took > LATE) + u8::from(took > VERY_LATE));
        took
    }

    /// The rank to give it now, if that is another one.
    fn settles(&mut self, rule: Rule) -> Option<i32> {
        let wanted = rule.rank(self.own, self.behind);
        if wanted == self.has {
            return None;
        }
        if wanted > self.has {
            self.told.raised[usize::from(wanted > THREAD_PRIORITY_NORMAL)] += 1;
        }
        self.has = wanted;
        Some(wanted)
    }

    /// Another round begins.
    fn round(&mut self, now: Instant, rule: Rule) -> Option<i32> {
        let took = self.lasts(now);
        self.told.rounds += 1;
        self.told.late += u32::from(took > LATE);
        self.told.longest = self.told.longest.max(took);
        self.began = now;
        self.settles(rule)
    }

    /// Everything is done.
    fn rests(&mut self, now: Instant, rule: Rule) -> Option<i32> {
        self.rests = Some(now);
        self.behind = 0;
        self.settles(rule)
    }

    fn wakes(&mut self, now: Instant) {
        if let Some(since) = self.rests.take() {
            let rested = now.saturating_duration_since(since);
            self.began += rested;
            self.told.rested += rested;
        }
    }

    /// Another thread looks, once a frame.
    fn seen(&mut self, now: Instant, rule: Rule) -> Option<i32> {
        if self.rests.is_none() {
            self.lasts(now);
        }
        self.settles(rule)
    }

    fn line(&mut self, now: Instant, rule: Rule) -> Option<String> {
        let told = std::mem::replace(&mut self.told, Told::new(now));
        let seconds = now.saturating_duration_since(told.since).as_secs_f64();
        if told.rounds == 0 || seconds < 1.0 {
            return None;
        }
        Some(format!(
            "world loader: the title's thread that brings the world in went round {:.1} times a second for {seconds:.1} s, the longest round {:.0} ms, {} of {} \
             longer than {}; at rest {:.0} % of the time; it asked for the rank {} and {}",
            f64::from(told.rounds) / seconds,
            told.longest.as_secs_f64() * 1e3,
            told.late,
            told.rounds,
            LATE.as_millis(),
            100.0 * told.rested.as_secs_f64() / seconds,
            self.own,
            match rule {
                Rule::Title => "has it".into(),
                _ => format!("was raised {} times to that of the others, {} times above it", told.raised[0], told.raised[1]),
            }
        ))
    }
}

static BASE: AtomicUsize = AtomicUsize::new(0);
static RULE: AtomicU8 = AtomicU8::new(Rule::Title as u8);
static LOADER: Mutex<Option<Loader>> = Mutex::new(None);

fn rule() -> Rule {
    [Rule::Title, Rule::Late, Rule::All, Rule::Early][usize::from(RULE.load(Relaxed)).min(3)]
}

fn give(loader: &Loader, rank: Option<i32>) {
    if let Some(rank) = rank
        && loader.thread != 0
    {
        // SAFETY: a handle of ours that stays open.
        unsafe { SetThreadPriority(loader.thread as HANDLE, rank) };
    }
}

/// On the loader's own thread. (The title's code after it finds the last error it left.)
fn with(does: impl FnOnce(&mut Loader, Instant) -> Option<i32>) {
    // SAFETY: the calling thread's own.
    let error = unsafe { GetLastError() };
    let now = Instant::now();
    let mut loader = LOADER.lock().unwrap_or_else(PoisonError::into_inner);
    let loader = loader.get_or_insert_with(|| {
        let mut thread: HANDLE = std::ptr::null_mut();
        // SAFETY: the calling thread, for which this makes a handle that others may use.
        let own = unsafe {
            let process = GetCurrentProcess();
            DuplicateHandle(process, GetCurrentThread(), process, &mut thread, 0, 0, DUPLICATE_SAME_ACCESS);
            GetThreadPriority(GetCurrentThread())
        };
        Loader::new(thread as usize, own, now)
    });
    let rank = does(loader, now);
    give(loader, rank);
    // SAFETY: as above.
    unsafe { SetLastError(error) };
}

extern "system" fn round() {
    with(|loader, now| loader.round(now, rule()));
    // SAFETY: the function this call was of ([`place`]).
    unsafe { std::mem::transmute::<usize, extern "system" fn()>(BASE.load(Relaxed) + ROUND.0)() };
}

extern "system" fn rest(signal: usize) -> usize {
    with(|loader, now| loader.rests(now, rule()));
    // SAFETY: as above, with its argument.
    let done = unsafe { std::mem::transmute::<usize, extern "system" fn(usize) -> usize>(BASE.load(Relaxed) + REST.0)(signal) };
    with(|loader, now| {
        loader.wakes(now);
        None
    });
    done
}

/// Once a frame, on any other thread: it never waits.
pub fn frame() {
    if RULE.load(Relaxed) == Rule::Title as u8 {
        return;
    }
    if let Ok(mut loader) = LOADER.try_lock()
        && let Some(loader) = loader.as_mut()
    {
        let rank = loader.seen(Instant::now(), rule());
        give(loader, rank);
    }
}

/// How it went since the last line, for the log.
pub fn line() -> Option<String> {
    LOADER.lock().unwrap_or_else(PoisonError::into_inner).as_mut()?.line(Instant::now(), rule())
}

/// # Safety
/// `base` is a mapped image that has these places, and nothing of it runs yet.
unsafe fn place(base: usize) -> Result<(), String> {
    for (rva, bytes) in [(ROUND_CALL.0, &ROUND_CALL.1[..]), (REST_CALL.0, &REST_CALL.1), (ROUND.0, &ROUND.1), (REST.0, &REST.1)] {
        // SAFETY: inside the image, by contract.
        if unsafe { std::slice::from_raw_parts((base + rva) as *const u8, bytes.len()) } != bytes {
            return Err(format!("title+{rva:#x} is not the code this was written for"));
        }
    }
    BASE.store(base, Relaxed);
    for ((rva, bytes), ours) in [(ROUND_CALL, round as *const () as usize), (REST_CALL, rest as *const () as usize)] {
        // SAFETY: direct calls, just compared; ours take what theirs take.
        unsafe { crate::call_site(base + rva, &bytes, ours) }.map_err(|e| format!("title+{rva:#x}: {e}"))?;
    }
    Ok(())
}

/// Puts this in the image at `base`, if it is asked for and it is the build it was written for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    let asked = std::env::var(SWITCH).ok();
    let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
    let rule = Rule::asked(asked.as_deref(), processors).unwrap_or_else(|| {
        tracing::warn!("world loader: {SWITCH}={} is none of 0, late, all, early and auto: as the title has it", asked.unwrap_or_default());
        Rule::Title
    });
    if rule == Rule::Title {
        return;
    }
    if !blake3_hex.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("world loader: not known for this build: as the title has it ({SWITCH})");
        return;
    }
    // SAFETY: the mapped image of the build, before any title thread runs.
    match unsafe { place(base) } {
        Ok(()) => {
            RULE.store(rule as u8, Relaxed);
            tracing::info!(
                "world loader: the title's thread that brings the world in has the rank of the others {}, and one more after {} ms, until it has caught up ({SWITCH})",
                if rule == Rule::Late { format!("once a round has lasted {} ms", LATE.as_millis()) } else { "all the time".into() },
                if rule == Rule::Early { LATE } else { VERY_LATE }.as_millis()
            );
        }
        Err(why) => tracing::warn!("world loader: as the title has it: {why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn what_can_be_asked_for() {
        for (value, rule) in [("", Rule::Title), (" 0 ", Rule::Title), ("OFF", Rule::Title), ("late", Rule::Late), ("1", Rule::Late), ("All", Rule::All)] {
            assert_eq!(Rule::asked(Some(value), 12), Some(rule), "{value:?}");
        }
        assert_eq!((Rule::asked(None, 12), Rule::asked(Some("2"), 12), Rule::asked(Some("high"), 12)), (Some(Rule::Title), None, None));
        assert_eq!([4, 12, 16].map(|processors| Rule::asked(Some("auto"), processors)), [Some(Rule::Early), Some(Rule::Early), Some(Rule::Late)]);
        assert_eq!(Rule::asked(Some("early"), 32), Some(Rule::Early));
    }

    #[test]
    fn it_is_raised_in_two_steps_while_it_is_late_and_goes_back_once_it_has_caught_up() {
        let start = Instant::now();
        let at = |ms: u32| start + ms * MS;
        let mut l = Loader::new(0, -1, start);
        assert_eq!(l.seen(at(33), Rule::Late), None, "one frame of the console's");
        assert_eq!(l.seen(at(34), Rule::Late), Some(0));
        assert_eq!(l.seen(at(100), Rule::Late), None, "once");
        assert_eq!(l.seen(at(101), Rule::Late), Some(1));
        assert_eq!(l.round(at(120), Rule::Late), None, "there is more to do");
        assert_eq!(l.round(at(125), Rule::Late), None);
        assert_eq!(l.rests(at(126), Rule::Late), Some(-1));
        assert_eq!(l.seen(at(900), Rule::Late), None, "a rest is not late");
        l.wakes(at(900));
        assert_eq!(l.seen(at(930), Rule::Late), None);
        assert_eq!(l.seen(at(933), Rule::Late), Some(0), "one before its rest and 33 after it");
        // Where no frame is made a round that has ended is enough.
        assert_eq!(l.round(at(2000), Rule::Late), Some(1));
    }

    #[test]
    fn the_other_rules() {
        let start = Instant::now();
        let mut l = Loader::new(0, -1, start);
        for k in 1..50 {
            assert_eq!(l.seen(start + k * 200 * MS, Rule::Title), None);
        }
        let mut l = Loader::new(0, -1, start);
        assert_eq!((l.round(start + MS, Rule::All), l.rests(start + 2 * MS, Rule::All)), (Some(0), None));
        l.wakes(start + 3 * MS);
        assert_eq!((l.seen(start + 150 * MS, Rule::All), l.rests(start + 151 * MS, Rule::All)), (Some(1), Some(0)));
        // On few processors it does not wait for the 100 ms, and never has less than the others.
        let mut l = Loader::new(0, -1, start);
        assert_eq!((l.seen(start + MS, Rule::Early), l.seen(start + 33 * MS, Rule::Early), l.seen(start + 34 * MS, Rule::Early)), (Some(0), None, Some(1)));
        assert_eq!((l.seen(start + 200 * MS, Rule::Early), l.rests(start + 201 * MS, Rule::Early)), (None, Some(0)));
        // Never lower than it asked for.
        assert_eq!((Rule::Late.rank(2, 1), Rule::Late.rank(2, 2), Rule::All.rank(1, 0)), (2, 2, 1));
    }

    #[test]
    fn the_line_says_how_it_went() {
        let start = Instant::now();
        let mut l = Loader::new(0, -1, start);
        for k in 0..100 {
            let from = start + 100 * k * MS;
            l.seen(from + 40 * MS, Rule::Late);
            l.round(from + 50 * MS, Rule::Late);
            l.rests(from + 50 * MS, Rule::Late);
            l.wakes(from + 100 * MS);
        }
        let line = l.line(start + 10_000 * MS, Rule::Late).unwrap();
        assert!(line.contains("went round 10.0 times a second for 10.0 s, the longest round 50 ms, 100 of 100 longer than 33; at rest 50 % of the time"), "{line}");
        assert!(line.ends_with("the rank -1 and was raised 100 times to that of the others, 0 times above it"), "{line}");
        assert_eq!(l.line(start + 10_500 * MS, Rule::Late), None, "nothing happened");
    }

    #[test]
    fn the_calls_are_those_of_the_two_functions() {
        for ((at, code), (to, _)) in [(ROUND_CALL, (ROUND.0, 0)), (REST_CALL, (REST.0, 0))] {
            let far = i32::from_le_bytes(code[1..].try_into().unwrap());
            assert_eq!((code[0], (at + 5).wrapping_add_signed(far as isize)), (0xE8, to));
        }
    }

    /// The thread itself is raised by another one, and gets its own rank back.
    #[test]
    fn a_thread_is_raised_from_outside() {
        std::thread::spawn(|| {
            // SAFETY: the test's own thread.
            let mine = || unsafe { GetThreadPriority(GetCurrentThread()) };
            // SAFETY: as above.
            unsafe { SetThreadPriority(GetCurrentThread(), -1) };
            RULE.store(Rule::Late as u8, Relaxed);
            with(|l, now| l.round(now, Rule::Late));
            assert_eq!(mine(), -1);
            std::thread::sleep(LATE + 5 * MS);
            std::thread::spawn(frame).join().unwrap();
            assert!(mine() >= 0);
            // SAFETY: as above.
            unsafe { SetLastError(1234) };
            with(|l, now| l.rests(now, Rule::Late));
            // SAFETY: as above.
            assert_eq!((mine(), unsafe { GetLastError() }), (-1, 1234));
            RULE.store(Rule::Title as u8, Relaxed);
        })
        .join()
        .unwrap();
    }
}
