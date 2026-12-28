//! The title's cap on finer texture levels in one frame, made one a second and raised while the card has room for them (`LARP_FAST_TEXTURES=1`,
//! `larp_gpu::fast_textures`).
//!
//! The title asks for 5 a frame at most. On its console that is 150 a second; at 20 frames a second it is 100, and what comes into view on a
//! drive stays coarse for seconds. So the cap follows how fast frames come, and the card's memory: with ample room four times the console's
//! pace, with some three times, on smaller cards the console's own, and the title's 5 as soon as memory narrows or is short. A value the
//! player gave always wins, and `LARP_TITLE_TEX_UPGRADES=1` keeps the title's. How many bytes of them leave in one frame is bounded apart
//! (`larp_gpu` `mips/pace.rs`).
//!
//! The native version follows the same rule (`native/crates/tequila-pc/src/settings/held/tex_upgrades.rs`). The memory's part is Tequila's
//! (a58164b5), GPL-3.0-or-later.

use std::sync::atomic::{AtomicU8, AtomicU16, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

pub(super) const KEY: &str = "max_tex_upgrades_per_frame";

/// A 12 GB card reports about 11.7 GiB, one of 16 about 15.7.
const MIN_VRAM: u64 = 11 << 30;
const AMPLE_VRAM: u64 = 15 << 30;

/// How much of the target (%) may be used for the highest pace, and for any but the title's.
const AMPLE_USE: u64 = 70;
const CALM_USE: u64 = 90;
/// A pace is left at its limit, and taken again only this many points below it.
const GAP: u64 = 4;

/// What the title asks for a second on its console: 5 a frame, 30 frames.
const CONSOLE: f32 = 150.0;
/// Never more in a frame, however long that takes.
const MOST: f32 = 40.0;
/// So long stays what was given last, unless memory narrows: each change goes through the engine's settings.
const STAYS: Duration = Duration::from_secs(8);

/// What there is room for: so many times the console's pace, and so many a frame at least.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Room {
    /// None: the title's own cap.
    #[default]
    None,
    Small,
    Calm,
    Ample,
}

impl Room {
    fn pace(self) -> (f32, f32) {
        match self {
            Room::None => (0.0, 0.0),
            Room::Small => (1.0, 0.0),
            Room::Calm => (3.0, 10.0),
            Room::Ample => (4.0, 20.0),
        }
    }

    /// The cap for frames that take so many seconds, in fives; 0: the title's own.
    fn cap(self, frame: f32) -> u8 {
        let (times, least) = self.pace();
        let wanted = (times * CONSOLE * frame).max(least).min(MOST);
        (wanted / 5.0 - 0.02).ceil().max(0.0) as u8 * 5
    }
}

/// What the card says of its memory, in bytes.
#[derive(Clone, Copy, Debug)]
struct Card {
    dedicated: u64,
    /// What is needed: without the textures nobody shows, which go as soon as there is something else to hold.
    used: u64,
    /// What may be used before memory is given back; 0 while nothing is known of it.
    target: u64,
    /// Little of it is left, or some was refused lately.
    short: bool,
}

fn card() -> Card {
    let (used, target, short) = larp_gpu::cardmem::room().unwrap_or_default();
    let used = used.saturating_sub(larp_gpu::cardmem::free_on_demand());
    Card { dedicated: larp_gpu::card_memory().unwrap_or(0), used, target, short }
}

/// The room after `was` for what the card says now: less at once, more again only past [`GAP`].
fn room(was: Room, card: Card) -> Room {
    if card.short || card.target == 0 || card.dedicated == 0 {
        return Room::None;
    }
    let under = |most: u64, held: bool| card.used * 100 < card.target * if held { most } else { most - GAP };
    if card.dedicated >= AMPLE_VRAM && under(AMPLE_USE, was >= Room::Ample) {
        Room::Ample
    } else if !under(CALM_USE, was > Room::None) {
        Room::None
    } else if card.dedicated >= MIN_VRAM {
        Room::Calm
    } else {
        Room::Small
    }
}

/// How things stand.
#[derive(Clone, Copy, Debug, Default)]
struct Now {
    room: Room,
    /// The cap in force; 0: the title's own.
    cap: u8,
    /// When it was given.
    given: Option<Instant>,
    /// When a frame began last, and how long they take, in seconds.
    begun: Option<Instant>,
    frame: f32,
}

impl Now {
    /// A frame begins. Whether the title has to be given another cap.
    fn turn(&mut self, card: Card, now: Instant) -> bool {
        if let Some(before) = self.begun.replace(now) {
            // (One that took a quarter of a second says nothing of the next.)
            let took = now.duration_since(before).as_secs_f32().min(0.25);
            self.frame = if self.frame == 0.0 { took } else { self.frame + (took - self.frame) * (took / 2.0).min(1.0) };
        }
        let was = self.room;
        self.room = room(was, card);
        let cap = self.room.cap(self.frame);
        // (Fewer only once clearly fewer are enough.)
        let cap = if self.room == was && cap < self.cap { self.room.cap(self.frame * 1.2).min(self.cap) } else { cap };
        let due = self.room < was || self.given.is_none_or(|at| now.duration_since(at) >= STAYS);
        if cap == self.cap || !due {
            return false;
        }
        (self.cap, self.given) = (cap, Some(now));
        true
    }
}

static NOW: Mutex<Now> = Mutex::new(Now { room: Room::None, cap: 0, given: None, begun: None, frame: 0.0 });
/// The cap in force ([`Now::cap`]), and those that ever were (a bit for each five).
static CAP: AtomicU8 = AtomicU8::new(0);
static GIVEN: AtomicU16 = AtomicU16::new(0);

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| larp_gpu::fast_textures() && !std::env::var("LARP_TITLE_TEX_UPGRADES").is_ok_and(|v| v.trim() == "1"))
}

/// Once a frame: whether the cap moved, so that the title has to be given it again.
pub(super) fn turns() -> bool {
    if !on() {
        return false;
    }
    let card = card();
    let mut now = NOW.lock().unwrap_or_else(PoisonError::into_inner);
    if !now.turn(card, Instant::now()) {
        return false;
    }
    CAP.store(now.cap, Relaxed);
    GIVEN.fetch_or(1 << (now.cap / 5), Relaxed);
    let what = if now.cap == 0 { "the title's own".to_owned() } else { now.cap.to_string() };
    tracing::info!(
        "settings: {KEY} follows the frames and the card's memory: {what} at {:.0} ms a frame, with {} of {} MiB in use{}",
        now.frame * 1000.0,
        card.used >> 20,
        card.target >> 20,
        if card.short { " and memory short" } else { "" }
    );
    true
}

fn raised(key: &str, written: Option<f64>, title: Option<f64>, cap: u8) -> Option<f64> {
    let cap = f64::from(cap);
    (key == KEY && written.is_none() && title.is_some_and(|t| t < cap)).then_some(cap)
}

/// The cap in place of the title's own, for what is in force.
pub(super) fn floor(key: &str, written: Option<f64>, title: Option<f64>) -> Option<f64> {
    raised(key, written, title, CAP.load(Relaxed))
}

/// Whether the value found in the title's settings is one of ours, not one the title chose.
pub(super) fn ours(key: &str, found: f64, title: Option<f64>) -> bool {
    key == KEY && is_ours(found, title, GIVEN.load(Relaxed))
}

fn is_ours(found: f64, title: Option<f64>, given: u16) -> bool {
    let fives = found / 5.0;
    title.is_some_and(|t| t < found) && fives.fract() == 0.0 && (1.0..16.0).contains(&fives) && given & 1 << fives as u32 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A calm card, in hundredths of a GiB.
    fn calm(dedicated: u64, used: u64, target: u64) -> Card {
        let bytes = |hundredths: u64| (hundredths << 30) / 100;
        Card { dedicated: bytes(dedicated), used: bytes(used), target: bytes(target), short: false }
    }

    /// The room a card has as its use changes, from none.
    fn rooms(dedicated: u64, target: u64, used: &[u64]) -> Vec<Room> {
        let mut now = Room::None;
        used.iter()
            .map(|&used| {
                now = room(now, calm(dedicated, used, target));
                now
            })
            .collect()
    }

    #[test]
    fn as_many_a_second_come_however_long_a_frame_takes() {
        // 60, 30, 25, 20, 17 and 10 frames a second.
        let caps = |room: Room| [16.7, 33.3, 40.0, 50.0, 58.8, 100.0].map(|ms| room.cap(ms / 1000.0));
        assert_eq!(caps(Room::None), [0; 6]);
        assert_eq!(caps(Room::Small), [5, 5, 10, 10, 10, 15]);
        assert_eq!(caps(Room::Calm), [10, 15, 20, 25, 30, 40]);
        assert_eq!(caps(Room::Ample), [20, 20, 25, 30, 40, 40]);
        // Nothing known of the frames yet.
        assert_eq!([Room::Small, Room::Calm, Room::Ample].map(|r| r.cap(0.0)), [0, 10, 20]);
    }

    #[test]
    fn a_card_has_room_until_its_memory_narrows() {
        use Room::*;
        assert_eq!(rooms(780, 680, &[0, 500, 580, 620, 600, 580]), [Small, Small, Small, None, None, Small]);
        // What DXGI reports on a 12 GB card: 11.7 GiB dedicated, a budget of about 11.
        assert_eq!(rooms(1170, 1065, &[0, 700, 900, 950, 970, 930, 900]), [Calm, Calm, Calm, Calm, None, None, Calm]);
        assert_eq!(rooms(1570, 1453, &[800, 1000, 1100, 1000, 950, 1320, 1270, 1240, 950]), [Ample, Ample, Calm, Calm, Ample, None, None, Calm, Ample]);
    }

    #[test]
    fn pressure_or_an_unknown_target_gives_the_title_its_cap_back() {
        let roomy = calm(1570, 100, 1453);
        for card in [Card { short: true, ..roomy }, Card { used: 0, target: 0, ..roomy }, Card { dedicated: 0, ..roomy }, calm(1570, 1500, 1453)] {
            assert_eq!(room(Room::Ample, card), Room::None, "{card:?}");
        }
    }

    #[test]
    fn it_moves_seldom_but_gives_way_at_once() {
        let (start, roomy) = (Instant::now(), calm(1170, 700, 1065));
        let (mut now, mut at, mut given) = (Now::default(), start, Vec::new());
        let mut frames = |now: &mut Now, seconds: f32, ms: u64, card: Card| {
            for _ in 0..(seconds * 1000.0 / ms as f32) as u32 {
                at += Duration::from_millis(ms);
                if now.turn(card, at) {
                    given.push(now.cap);
                }
            }
            std::mem::take(&mut given)
        };
        assert_eq!(frames(&mut now, 20.0, 50, roomy), [10, 25]);
        // A little faster or slower: it stays.
        assert_eq!(frames(&mut now, 20.0, 46, roomy), []);
        assert_eq!(frames(&mut now, 20.0, 50, roomy), []);
        // Much faster; then memory narrows a moment later.
        assert_eq!(frames(&mut now, 12.0, 25, roomy).last(), Some(&15));
        assert_eq!(frames(&mut now, 1.0, 25, Card { short: true, ..roomy }), [0]);
        assert_eq!(frames(&mut now, 4.0, 25, roomy), []);
        assert_eq!(frames(&mut now, 6.0, 25, roomy), [15]);
    }

    #[test]
    fn a_value_the_player_gave_always_wins() {
        for written in [1.0, 5.0, 10.0, 40.0] {
            assert_eq!(raised(KEY, Some(written), Some(5.0), 20), None, "{written}");
        }
    }

    #[test]
    fn only_a_lower_cap_of_the_title_is_raised() {
        assert_eq!(raised("lod_scale", None, Some(5.0), 20), None);
        assert_eq!(raised(KEY, None, None, 20), None);
        assert_eq!(raised(KEY, None, Some(5.0), 0), None);
        assert_eq!(raised(KEY, None, Some(5.0), 5), None);
        assert_eq!(raised(KEY, None, Some(10.0), 25), Some(25.0));
        assert_eq!(raised(KEY, None, Some(40.0), 20), None);
    }

    #[test]
    fn one_found_back_is_not_taken_for_the_titles_own() {
        let given = 1 << 2 | 1 << 5;
        assert!(is_ours(10.0, Some(5.0), given) && is_ours(25.0, Some(5.0), given));
        for (found, title) in [(5.0, Some(5.0)), (15.0, Some(5.0)), (12.0, Some(5.0)), (25.0, None), (25.0, Some(25.0)), (1000.0, Some(5.0))] {
            assert!(!is_ours(found, title, given), "{found} {title:?}");
        }
    }
}
