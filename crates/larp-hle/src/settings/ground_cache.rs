//! The size of the ground's own cache where the player says nothing (`crate::ground`), with `LARP_FAST_TEXTURES=1`: the largest takes 80 MB
//! more of the card than the title's own, the next one 24 MB. `LARP_TITLE_GROUND_CACHE=1` keeps the title's.
//!
//! The native version decides the same way (`native/crates/tequila-pc/src/settings/held.rs`, `ground_cache`).

use std::sync::OnceLock;

pub(super) const KEY: &str = "ground_cache";

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| larp_gpu::fast_textures() && !std::env::var("LARP_TITLE_GROUND_CACHE").is_ok_and(|v| v.trim() == "1"))
}

/// What a card of so many bytes has room for. (One of 6 GB reports about 5.8 GiB, one of 4 about 3.9.)
fn room(card: u64) -> f64 {
    match card >> 20 {
        5_500.. => 2.0,
        3_500.. => 1.0,
        _ => 0.0,
    }
}

fn raised(title: Option<f64>, card: u64) -> Option<f64> {
    let room = room(card);
    title.is_some_and(|t| t < room).then_some(room)
}

/// The size in place of the title's own.
pub(super) fn floor(key: &str, title: Option<f64>) -> Option<f64> {
    if key != KEY || !on() {
        return None;
    }
    raised(title, larp_gpu::card_memory().unwrap_or(0))
}

/// Whether the value found in the title's settings is the one put there, not one the title chose.
pub(super) fn ours(key: &str, found: f64, title: Option<f64>) -> bool {
    floor(key, title) == Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_decides_and_the_titles_own_is_never_made_smaller() {
        let gib = |hundredths: u64| (hundredths << 30) / 100;
        assert_eq!([0, 195, 390, 580, 1170].map(|v| raised(Some(0.0), gib(v))), [None, None, Some(1.0), Some(2.0), Some(2.0)]);
        assert_eq!(raised(Some(2.0), gib(390)), None);
        assert_eq!(raised(None, gib(1170)), None);
        // Without the switch, and for any other setting, nothing is ours.
        assert_eq!((floor("texture_quality", Some(0.0)), floor(KEY, Some(0.0)), ours(KEY, 2.0, Some(0.0))), (None, None, false));
    }
}
