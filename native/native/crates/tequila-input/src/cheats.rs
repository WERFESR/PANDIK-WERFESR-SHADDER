//! The game's own cheats, entered as a player enters them: directions of the pad, one after another. The menu asks for a code ([`enter`]), and once the
//! game has the input again its pad presses it ([`pad`]). Nothing of the game is changed.
//!
//! From the Port's `werfesr/cheats.rs`, but counted by frames too: at 15 pictures a second, or over a picture that took long, a press that only had its
//! time could begin and end between two of the game's looks.
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::pad::{DOWN, LEFT, PadState, RIGHT, UP};

/// A direction is held so long, and nothing is pressed for so long after it; each for so many frames at the least.
const PRESS: Duration = Duration::from_millis(120);
const GAP: Duration = Duration::from_millis(100);
const FRAMES: u32 = 2;
/// Before a code: the button that asked for it is let go first.
const LEAD: Duration = Duration::from_millis(350);
/// Without the input for longer than this (a menu was opened), a code begins again.
const BROKEN: Duration = Duration::from_millis(600);
/// So many codes wait at the most.
const MOST: usize = 4;

/// Where a code is: before its first direction, or at one of them, held or let go.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    Lead,
    Held(usize),
    Gap(usize),
}

#[derive(Default)]
struct Typist {
    waiting: VecDeque<&'static str>,
    /// Where the first of them is, since when, for how many frames, and when it was asked last.
    at: Option<(At, Instant, u32, Instant)>,
}

impl Typist {
    const fn new() -> Self {
        Self { waiting: VecDeque::new(), at: None }
    }

    /// The button to hold in this frame. Nothing: no code is being entered (0: one is, and nothing is held).
    fn frame(&mut self, now: Instant) -> Option<u32> {
        let code = self.waiting.front()?.as_bytes();
        let (at, since, frames, asked) = self.at.unwrap_or((At::Lead, now, 0, now));
        let (mut at, mut since, mut frames) = if now.duration_since(asked) > BROKEN { (At::Lead, now, 0) } else { (at, since, frames) };
        let (long, next) = match at {
            At::Lead => (LEAD, At::Held(0)),
            At::Held(i) => (PRESS, At::Gap(i)),
            At::Gap(i) => (GAP, At::Held(i + 1)),
        };
        if frames >= FRAMES && now.duration_since(since) >= long {
            (at, since, frames) = (next, now, 0);
        }
        if let At::Held(i) = at
            && i >= code.len()
        {
            let code = self.waiting.pop_front();
            tracing::info!(code, "cheats: entered");
            self.at = None;
            return Some(0);
        }
        self.at = Some((at, since, frames + 1, now));
        let At::Held(i) = at else { return Some(0) };
        Some(match code[i] {
            b'U' => UP,
            b'D' => DOWN,
            b'L' => LEFT,
            _ => RIGHT,
        })
    }
}

static TYPIST: Mutex<Typist> = Mutex::new(Typist::new());

fn lock() -> MutexGuard<'static, Typist> {
    TYPIST.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Has a code (of `U`, `D`, `L` and `R`) entered so many times; `false` when too many wait already.
pub fn enter(code: &'static str, times: usize) -> bool {
    let mut typist = lock();
    let room = MOST - typist.waiting.len().min(MOST);
    typist.waiting.extend(std::iter::repeat_n(code, times.min(room)));
    room > 0
}

/// How many wait, the one being entered among them.
pub fn waiting() -> usize {
    lock().waiting.len()
}

/// The game's pad of a frame that is the game's: with the code's direction in the place of the player's own.
pub(crate) fn pad(pad: PadState) -> PadState {
    let mut typist = lock();
    if typist.waiting.is_empty() {
        return pad;
    }
    match typist.frame(Instant::now()) {
        Some(held) => PadState { buttons: pad.buttons & !(UP | DOWN | LEFT | RIGHT) | held, ..pad },
        None => pad,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the game sees of a code at so many milliseconds a frame: a letter for each press it can tell from the one before.
    fn seen(code: &'static str, frame: impl Fn(u32) -> u64) -> (String, u32) {
        let (mut typist, mut now, mut before, mut out) = (Typist::new(), Instant::now(), 0, String::new());
        typist.waiting.push_back(code);
        for n in 0..10_000 {
            let Some(held) = typist.frame(now) else { return (out, n) };
            if held != before && held != 0 {
                assert_eq!(before, 0, "let go before the next one");
                out.push(match held {
                    UP => 'U',
                    DOWN => 'D',
                    LEFT => 'L',
                    _ => 'R',
                });
            }
            before = held;
            now += Duration::from_millis(frame(n));
        }
        panic!("it never ends");
    }

    #[test]
    fn the_game_sees_the_whole_code_at_any_speed() {
        for ms in [4, 16, 66, 180, 400] {
            assert_eq!(seen("URDLULDR", |_| ms).0, "URDLULDR", "{ms} ms");
            assert_eq!(seen("DULUUUUUDD", |_| ms).0, "DULUUUUUDD", "{ms} ms");
        }
        // One picture takes half a second now and then.
        assert_eq!(seen("DULUUUUUDD", |n| if n % 7 == 3 { 500 } else { 50 }).0, "DULUUUUUDD");
    }

    #[test]
    fn a_code_begins_again_after_a_menu() {
        let (mut typist, mut now) = (Typist::new(), Instant::now());
        typist.waiting.push_back("UD");
        while typist.frame(now) != Some(UP) {
            now += Duration::from_millis(16);
        }
        now += Duration::from_secs(5);
        assert_eq!(typist.frame(now), Some(0));
        assert!(matches!(typist.at, Some((At::Lead, ..))));
    }
}
