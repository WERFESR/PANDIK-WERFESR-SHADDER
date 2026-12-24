//! WERFESR (opt-in, `LARP_DRAWN_RUNS=N`, launcher `recent_pipelines`): the start preloads the pipelines the last N
//! runs drew, not all that any run ever drew.
//!
//! Why: the list of drawn pipelines (`super::created`) only grows, by every place ever visited, and the driver keeps
//! some 0.3 MB of RAM for each one preloaded: 1.3 GB for 4,356 of them (2026-12-24, after ten days). What of that no
//! draw uses is paged out as the world loads, at a hard disk's speed, while the title waits for the same disk.
//!
//! What: beside that list, `drawn-recent.txt` holds the number of the last run that drew each pipeline, a line each.
//! A run counts once it has drawn [`ENOUGH`], so starts that end in the menu do not age the list. Until N runs are
//! counted, all are preloaded as before. Nothing is forgotten: a pipeline left out is made at its first draw from
//! the driver's and our own cache, as one never drawn before is, and is preloaded again from the next run on.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

const FILE: &str = "drawn-recent.txt";
/// The pipelines a run has to draw to be counted.
const ENOUGH: usize = 300;

/// How many runs back a pipeline is preloaded; `None` where not asked for.
fn runs() -> Option<u32> {
    static RUNS: OnceLock<Option<u32>> = OnceLock::new();
    *RUNS.get_or_init(|| std::env::var("LARP_DRAWN_RUNS").ok()?.trim().parse().ok().filter(|&n| n > 0))
}

/// The last run that drew each pipeline, and what this run drew.
#[derive(Default)]
struct Recent {
    /// Runs counted before this one.
    last: u32,
    by_key: HashMap<String, u32>,
    now: HashSet<String>,
}

impl Recent {
    fn read(dir: &Path) -> Self {
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
        let line = |l: &str| l.split_once(' ').and_then(|(key, run)| Some((key.to_owned(), run.parse().ok()?)));
        let by_key: HashMap<String, u32> = text.lines().filter_map(line).collect();
        Self { last: by_key.values().copied().max().unwrap_or(0), by_key, now: HashSet::new() }
    }

    /// Of `drawn`, those of the last `runs` counted runs; all until there are as many.
    fn keep(&self, drawn: HashSet<String>, runs: u32) -> HashSet<String> {
        if self.last < runs {
            return drawn;
        }
        drawn.into_iter().filter(|key| self.by_key.get(key).is_some_and(|run| run + runs > self.last)).collect()
    }

    /// This run drew these too; the file is written anew once the run counts. A file cut short by a crash is not
    /// possible: the old one is replaced by a whole one.
    fn used(&mut self, dir: &Path, keys: &[String]) -> std::io::Result<()> {
        let before = self.now.len();
        self.now.extend(keys.iter().cloned());
        if self.now.len() < ENOUGH || self.now.len() == before {
            return Ok(());
        }
        let run = self.last + 1;
        self.by_key.extend(self.now.iter().map(|key| (key.clone(), run)));
        let new = dir.join(FILE).with_extension("new");
        let mut out = std::io::BufWriter::new(std::fs::File::create(&new)?);
        for (key, run) in &self.by_key {
            writeln!(out, "{key} {run}")?;
        }
        out.into_inner()?.sync_data()?;
        std::fs::rename(&new, dir.join(FILE))
    }
}

static RECENT: Mutex<Option<Recent>> = Mutex::new(None);

/// What to preload of the pipelines `drawn` in earlier runs.
pub(super) fn keep(dir: &Path, drawn: HashSet<String>) -> HashSet<String> {
    let Some(runs) = runs() else { return drawn };
    let mut recent = RECENT.lock().unwrap_or_else(PoisonError::into_inner);
    let recent = recent.get_or_insert_with(|| Recent::read(dir));
    let all = drawn.len();
    let kept = recent.keep(drawn, runs);
    tracing::info!(all, kept = kept.len(), runs, counted = recent.last, "pipelines: only those the last runs drew are preloaded (LARP_DRAWN_RUNS)");
    kept
}

/// The pipelines this run drew since the last call.
pub(super) fn used(dir: &Path, keys: &[String]) {
    if runs().is_none() {
        return;
    }
    let mut recent = RECENT.lock().unwrap_or_else(PoisonError::into_inner);
    let recent = recent.get_or_insert_with(|| Recent::read(dir));
    match recent.used(dir, keys) {
        Ok(()) => tracing::info!(drawn = recent.now.len(), run = recent.last + 1, "pipelines: drawn by this run so far (LARP_DRAWN_RUNS)"),
        Err(error) => tracing::warn!(%error, "pipelines: the list of what the last runs drew could not be written"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(range: std::ops::Range<usize>) -> Vec<String> {
        range.map(|i| format!("{i:032x}")).collect()
    }

    #[test]
    fn what_the_last_runs_did_not_draw_is_left_out_once_enough_runs_are_counted() {
        let dir = std::env::temp_dir().join(format!("werfesr-recent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _ = std::fs::remove_file(dir.join(FILE));
        let all: HashSet<String> = keys(0..2000).into_iter().collect();
        let run = |drawn: &[std::ops::Range<usize>]| {
            let mut recent = Recent::read(&dir);
            let kept = recent.keep(all.clone(), 2).len();
            drawn.iter().for_each(|r| recent.used(&dir, &keys(r.clone())).unwrap());
            kept
        };
        assert_eq!(run(&[0..100, 100..1000]), 2000, "no run counted");
        assert_eq!(run(&[0..ENOUGH - 1]), 2000, "one counted; this one ends in the menu");
        assert_eq!(run(&[0..500]), 2000, "one counted");
        assert_eq!(run(&[0..400, 1500..1600]), 1000, "both runs");
        assert_eq!(run(&[0..400]), 600, "500 of the second, 100 more of the third");
        assert_eq!(run(&[0..400]), 500, "400 and the 100 of the third");
        assert_eq!(run(&[]), 400);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
