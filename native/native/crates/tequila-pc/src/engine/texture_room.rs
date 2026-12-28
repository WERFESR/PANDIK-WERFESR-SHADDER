//! How much room there is for textures that were in view a moment ago (`larp_loader::texture_keep`), told to it every few frames.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use larp_loader::texture_keep::{self, Room};

/// Every so many frames.
const EVERY: u32 = 8;

/// Of `budget` bytes `used` are in use, `free` of them for nothing that is shown: how many more there may be. (As much is left to everybody else as
/// by the textures nobody shows, `render::files`.)
fn card([used, budget]: [u64; 2], free: u64) -> i64 {
    let all = |bytes: u64| i64::try_from(bytes).unwrap_or(i64::MAX);
    all(budget) - all(crate::render::files::kept_reserve(budget)) - all(used.saturating_sub(free))
}

pub(super) fn frame() {
    static FRAMES: AtomicU32 = AtomicU32::new(0);
    if !texture_keep::wants_room() || !FRAMES.fetch_add(1, Relaxed).is_multiple_of(EVERY) {
        return;
    }
    let card = match crate::render::card_memory_used() {
        _ if crate::render::card_memory_short() => Some(0),
        said => said.map(|said| card(said, crate::render::files::free_on_demand())),
    };
    let waits = crate::system::read_waits().as_millis().try_into().unwrap_or(u32::MAX);
    let drawn = crate::render::upscaler::drawn_part().unwrap_or(0.0);
    texture_keep::frame(Room { card, memory: crate::render::limit::ordinary_left(), waits, drawn });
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
    }
}
