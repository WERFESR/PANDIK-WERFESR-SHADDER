//! What pipelines are made of, read before a draw wants them (`docs/PC_RENDER.md`, "Pipelines before play"; `LARP_PIPELINES_NEAR`).
//!
//! Not all that was ever drawn with is made at a start ([`super::pipelines::KEPT`]): it would take more memory than most PCs have to spare. The rest is made
//! when a draw wants it, which takes the driver two thousandths of a second. But first its programs and what is kept of it have to be read, from some four
//! places of the pack and one of the kept ones; a hard disk takes 14 ms for each of them and now and then 80, some solid state disks half a second when they
//! tidy up. The frame waits for all of that: 26 seconds of a drive of seven minutes went there on a PC with the pack on a hard disk (12-29).
//!
//! So a thread reads it all behind the start, in the disk's own order, and it stays in memory: some 80 KB for a pipeline, a quarter of what the driver has
//! for one that is made. Only as much of it as the PC has to spare, and only while it has.
//!
//! Large compute programs are made there and then. With everything in memory a pipeline that draws takes the driver 2.8 ms and a compute program 8.4, but
//! one of those the driver has [`LARGE`] and more for 17 and up to 100 (1,051 of a player's 6,307, GeForce RTX 3060 with driver 610.88, 12-29); in play twice
//! that. And the engine wants up to ten of them one after the other where a place is new: that was a frame of 233 ms in the middle of a drive.
use std::time::{Duration, Instant};

use super::ahead::Wanted;
use super::limit::ordinary_left;
use super::pipelines::Pipelines;

/// `0`: nothing is read before it is wanted. A number: so many MiB at the most.
const ASKED: &str = "LARP_PIPELINES_NEAR";
/// So much at the most, if nobody says otherwise.
const MOST: usize = 384 << 20;
/// So much of the PC's memory has to be left for the next ones.
const LEFT: u64 = 1536 << 20;
/// So many pipelines at a time.
pub(super) const TOGETHER: usize = 256;
/// Whoever has had no memory to spare for so long will not have any.
const PATIENCE: Duration = Duration::from_secs(20 * 60);

fn most(asked: Option<&str>) -> usize {
    match asked.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => 0,
        Some(number) => number.parse::<usize>().ok().filter(|&mb| mb > 1).map_or(MOST, |mb| mb.min(4096) << 20),
        None => MOST,
    }
}

/// What the driver made of a compute program is large from so many bytes on.
pub(super) const LARGE: u64 = 128 << 10;

/// What came of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Brought {
    pub pipelines: usize,
    /// Of what the driver made of them, and of their programs.
    pub bytes: usize,
    /// So many bytes Windows did not promise to leave there.
    pub loose: usize,
    /// Large compute programs that are made now, and not read before they are wanted.
    pub large: usize,
}

impl Brought {
    pub(super) fn and(self, more: Brought) -> Brought {
        let Brought { pipelines, bytes, loose, large } = more;
        Brought { pipelines: self.pipelines + pipelines, bytes: self.bytes + bytes, loose: self.loose + loose, large: self.large + large }
    }
}

/// Reads what `these` are made of, the first of them first. (What a thread of its own does.)
pub(super) fn work(pipelines: &Pipelines, these: &[Wanted]) {
    let most = most(std::env::var(ASKED).ok().as_deref());
    if most == 0 || these.is_empty() {
        return;
    }
    let began = Instant::now();
    let (mut all, mut waited) = (Brought::default(), Duration::ZERO);
    for some in these.chunks(TOGETHER) {
        while ordinary_left().is_none_or(|left| left < LEFT) {
            if waited >= PATIENCE {
                break;
            }
            const LOOK: Duration = Duration::from_secs(2);
            std::thread::sleep(LOOK);
            waited += LOOK;
        }
        if waited >= PATIENCE || all.bytes >= most {
            break;
        }
        // (An eighth of all that may stay: as much is left for what is new, before anything has to go.)
        all = all.and(pipelines.bring(some, most - all.bytes, (pipelines.most() / 8).saturating_sub(all.large)));
    }
    tracing::info!(
        "PC renderer: of {} more pipelines that were drawn with in earlier runs {} are read from disk before a draw wants them, and {} large compute programs \
         are made: {} MiB in memory ({} of them Windows may take away), after {:.1} s, {:.0} of them without memory to spare",
        these.len(),
        all.pipelines,
        all.large,
        all.bytes >> 20,
        all.loose >> 20,
        began.elapsed().as_secs_f64(),
        waited.as_secs_f64()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_says_how_much_is_read_before() {
        assert_eq!([None, Some("0"), Some("off"), Some("1"), Some("on"), Some(" 200 "), Some("99999")].map(most), [MOST, 0, 0, MOST, MOST, 200 << 20, 4096 << 20]);
    }
}
