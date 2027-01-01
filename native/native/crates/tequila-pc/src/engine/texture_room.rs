//! How much room there is for textures that were in view a moment ago (`larp_loader::texture_keep`), told to it every few frames.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use larp_loader::texture_keep::{self, Room};

/// Every so many frames.
const EVERY: u32 = 8;
/// Of the card's memory, what the textures of what is in view leave to everybody else: past that it is short (`render::card`).
const BESIDE: u64 = 768 << 20;
/// The most there is for them while it is short: enough for what they have, and not for anything finer.
const SHORT: i64 = 256 << 20;

/// Of `budget` bytes `used` are in use, `free` of them for nothing that is shown: how many more there may be. (As much is left to everybody else as
/// by the textures nobody shows, `render::files`.)
fn card([used, budget]: [u64; 2], free: u64) -> i64 {
    beside(crate::render::files::kept_reserve(budget), [used, budget], free)
}

/// The same with `reserve` left to everybody else.
fn beside(reserve: u64, [used, budget]: [u64; 2], free: u64) -> i64 {
    let all = |bytes: u64| i64::try_from(bytes).unwrap_or(i64::MAX);
    all(budget) - all(reserve) - all(used.saturating_sub(free))
}

/// What there is of the PC's memory for textures, where `left` bytes of it are free. They take none ("The files' textures" in docs/PC_RENDER.md): it lies
/// on the card, and there is only what a read needs on its way. A quarter of what an engine wants that has them in both is plenty therefore.
///
/// It was the same number as there once. On a PC with 16 GB there are some 700 MB free all the time in play, and in 11 minutes of it textures went 0.6 to
/// 5 s after they had been in view, not 15, the 120 metres around were 23 to 90, and the way ahead of a drive was not looked at at all, in nearly every frame
/// for the PC's memory, with 2 GB of the card's unused (2027-01-01).
fn for_textures(left: u64) -> u64 {
    left.saturating_mul(4)
}

pub(super) fn frame() {
    static FRAMES: AtomicU32 = AtomicU32::new(0);
    if !texture_keep::wants_room() {
        return;
    }
    let waits = crate::system::read_waits().as_millis().try_into().unwrap_or(u32::MAX);
    let world = crate::system::world_waits().as_millis().try_into().unwrap_or(u32::MAX);
    if !FRAMES.fetch_add(1, Relaxed).is_multiple_of(EVERY) {
        return texture_keep::reads(waits, world);
    }
    let (used, free, short) = (crate::render::card_memory_used(), crate::render::files::free_on_demand(), crate::render::card_memory_short());
    let card = if short { Some(0) } else { used.map(|used| card(used, free)) };
    let seen = used.map(|used| beside(BESIDE, used, free)).map(|seen| if short { seen.min(SHORT) } else { seen });
    let left = crate::render::limit::ordinary_left();
    let drawn = crate::render::upscaler::drawn_part().unwrap_or(0.0);
    texture_keep::frame(Room { card, seen, memory: left.map(for_textures), things: left, waits, world, drawn });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_nobody_shows_is_room() {
        let mib = |mib: u64| mib << 20;
        // What the log of a drive says of a card of 12 GB: 8,497 of 10,716 MiB, 768 of them textures nobody showed.
        assert_eq!(card([mib(8497), mib(10_716)], mib(768)) >> 20, 1456);
        assert!(card([mib(7600), mib(7400)], 0) < 0);
        assert_eq!(card([0, 0], mib(5)), -(1 << 30));
        // (The evening of 2027-01-01: 535 MB of the PC's memory left at the least.)
        assert!(for_textures(mib(535)) >= mib(2048) && for_textures(mib(100)) < mib(512));
        // For what is in view there is more. (At 176 km/h, where the log says that what was in view got none.)
        let drive = [mib(9557), mib(10_805)];
        assert_eq!((card(drive, mib(700)) >> 20, beside(BESIDE, drive, mib(700)) >> 20), (404, 1180));
    }
}
