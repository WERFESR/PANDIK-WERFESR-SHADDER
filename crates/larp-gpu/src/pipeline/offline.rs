//! What of the title's pipelines is ready, and making the rest without the title: `shaders`, which the launcher runs.
//!
//! The title is not changed by any of this: it makes at its start, and in play, whatever it does not find. What is made here is
//! what it would make: the pipelines its earlier runs created (`super::created`), by the same workers, under the same names
//! (`super::blobs`), so that its start finds them. An install the title never ran in takes the list of one it did
//! ([`Known`]: hashes of programs and draw states, no program), and the programs from the player's own game files.
//!
//! What stands for "ready" is a pipeline's blob on disk under the name this build has for it (`super::manifest`). Two things
//! can still spoil that, and both are looked at: another build of this program or another setting its programs are translated
//! with, after which the names are not known until each pipeline is described again (a minute or so, nothing is compiled that is
//! there); and another version of the card's driver, which refuses every blob an earlier one made. [`FILE`] says which driver
//! the blobs were made with: the title's start writes it when its queue ran empty, and [`make`] at its end.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::{blobs, created, make, manifest};

const FILE: &str = "ready.txt";
/// The names made again so far, where [`make`] was stopped at making all again: the next one goes on from there.
const AGAIN_FILE: &str = "made-again.txt";
/// The programs listed pipelines name that the game's files do not hold: a search through all of them takes a minute or more.
const NOWHERE_FILE: &str = "not-in-game.txt";

/// Pipelines are made without the title: none is kept, a compute pipeline neither.
static OFFLINE: AtomicBool = AtomicBool::new(false);
/// No blob on disk counts until this process has made it.
static AGAIN: AtomicBool = AtomicBool::new(false);
/// The names of those it has made.
static ANEW: Mutex<Option<HashSet<String>>> = Mutex::new(None);

pub(super) fn on() -> bool {
    OFFLINE.load(Ordering::Relaxed)
}

/// Whether the blob of this name is to be made again, whatever lies on disk.
pub(super) fn stale(name: &str) -> bool {
    AGAIN.load(Ordering::Relaxed) && !ANEW.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|made| made.contains(name))
}

/// The pipeline of this name was made.
pub(super) fn made(name: &str) {
    if AGAIN.load(Ordering::Relaxed) {
        ANEW.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(name.to_owned());
    }
}

/// What [`FILE`] says: with which card, driver, program and settings the blobs were made, and how it ended.
#[derive(Clone, Debug, Default, PartialEq)]
struct Stamp {
    adapter: String,
    driver: String,
    /// `super::manifest::said`.
    engine: String,
    settings: String,
    /// Pipelines the driver would not make. (They are no shortcoming of the cache: it refuses them each time.)
    refused: usize,
}

impl Stamp {
    /// Of this run; `None` without a device.
    fn now(refused: u64) -> Option<Stamp> {
        let (adapter, driver) = driver()?;
        let (engine, settings) = manifest::said().unwrap_or_default();
        Some(Stamp { adapter, driver, engine, settings, refused: refused as usize })
    }

    fn read(dir: &Path) -> Option<Stamp> {
        let text = std::fs::read_to_string(dir.join(FILE)).ok()?;
        let of = |key: &str| text.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == key)).map(|(_, v)| v.trim().to_owned());
        Some(Stamp {
            adapter: of("adapter")?,
            driver: of("driver")?,
            engine: of("engine").unwrap_or_default(),
            settings: of("settings").unwrap_or_default(),
            refused: of("refused").and_then(|v| v.parse().ok()).unwrap_or(0),
        })
    }

    fn write(&self, dir: &Path) -> std::io::Result<()> {
        let Stamp { adapter, driver, engine, settings, refused } = self;
        let text = format!("adapter = {adapter}\ndriver = {driver}\nengine = {engine}\nsettings = {settings}\nrefused = {refused}\n");
        let new = dir.join(format!("{FILE}.new"));
        std::fs::write(&new, text)?;
        std::fs::rename(new, dir.join(FILE))
    }

    fn same_driver(&self, other: &Stamp) -> bool {
        (&self.adapter, &self.driver) == (&other.adapter, &other.driver)
    }
}

/// The card and its driver's version, once there is a device.
fn driver() -> Option<(String, String)> {
    let (name, version) = crate::host::driver()?;
    let part = |by: u32| *version >> by & 0xffff;
    Some((name.clone(), format!("{}.{}.{}.{}", part(48), part(32), part(16), part(0))))
}

/// `LARP_DRIVER_CHECK=1`: a start after the card's driver changed makes every pipeline again, with the count at the top of the
/// picture. (Else each blob is found refused at its pipeline's first draw, and compiled there, with the picture stopped.)
pub(super) fn before_the_start() {
    if on() || !std::env::var("LARP_DRIVER_CHECK").is_ok_and(|v| v.trim() == "1") {
        return;
    }
    let (Some(dir), Some(now)) = (blobs::dir(), Stamp::now(0)) else { return };
    if let Some(was) = Stamp::read(dir)
        && !was.same_driver(&now)
    {
        tracing::info!(was = %format!("{} {}", was.adapter, was.driver), now = %format!("{} {}", now.adapter, now.driver), "pipelines: another driver than the cache was made with, all are made again");
        AGAIN.store(true, Ordering::Relaxed);
    }
}

/// The title's start has made all that was queued.
pub(super) fn at_the_end_of_the_start(refused: u64) {
    if on() {
        return;
    }
    let (Some(dir), Some(now)) = (blobs::dir(), Stamp::now(refused)) else { return };
    // Another driver's blobs that were only passed over stay that driver's.
    let was = Stamp::read(dir);
    let others = was.as_ref().is_some_and(|was| !was.same_driver(&now)) && !AGAIN.load(Ordering::Relaxed);
    let refused = was.filter(|was| (&was.engine, &was.settings) == (&now.engine, &now.settings)).map_or(0, |was| was.refused);
    if !others && let Err(e) = (Stamp { refused: refused.max(now.refused), ..now }).write(dir) {
        tracing::debug!(error = %e, "pipelines: the note of what they were made with is not written");
    }
    // What was made anew is on disk now.
    AGAIN.store(false, Ordering::Relaxed);
}

/// Another install's list of the title's pipelines, packed (`pack-list`): what an install starts from that has none yet.
pub struct Known(Vec<u8>);

impl Known {
    const TAG: &[u8; 8] = b"PNDLIST1";

    pub fn read(path: &Path) -> std::io::Result<Known> {
        Known::unpack(&std::fs::read(path)?).ok_or_else(|| std::io::ErrorKind::InvalidData.into())
    }

    fn unpack(packed: &[u8]) -> Option<Known> {
        let packed = packed.strip_prefix(Known::TAG)?;
        let (len, packed) = packed.split_first_chunk::<8>()?;
        let len = usize::try_from(u64::from_le_bytes(*len)).ok().filter(|&len| len <= 512 << 20)?;
        let mut list = vec![0; len];
        let (whole, rc) = zlib_rs::decompress_slice(&mut list, packed, zlib_rs::InflateConfig::default());
        (rc == zlib_rs::ReturnCode::Ok && whole.len() == len).then_some(())?;
        Some(Known(list))
    }

    pub fn pack(list: &[u8]) -> Vec<u8> {
        let mut packed = vec![0; zlib_rs::compress_bound(list.len())];
        let (body, _) = zlib_rs::compress_slice(&mut packed, list, zlib_rs::DeflateConfig::new(9));
        [Known::TAG.as_slice(), &(list.len() as u64).to_le_bytes(), body].concat()
    }
}

/// What there is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    /// The pipelines the title is known to create, those of draws that fade included.
    pub listed: usize,
    /// Of them with a blob; `None`: not known, this build or these settings have not named them yet.
    pub ready: Option<usize>,
    /// Those an earlier run drew with, and how many of them have no blob.
    pub drawn: usize,
    pub drawn_missing: usize,
    /// Listed ones whose program is not stored here: the game's files have it.
    pub without_program: usize,
    /// Those only [`Known`] has.
    pub more_known: usize,
    /// Those the driver would not make the last time.
    pub refused: usize,
    /// Blobs on disk, of whatever build.
    pub blobs: usize,
    pub adapter: String,
    pub driver: String,
    /// The driver the blobs were made with, where that is known.
    pub made_with: Option<String>,
    pub same_driver: bool,
    /// Whether the names were given by this program, and with these settings.
    pub same_engine: bool,
    pub same_settings: bool,
}

/// What the launcher says of a [`Look`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing is there yet.
    Nothing,
    /// The driver is another one: what is there will not be taken.
    Driver,
    /// This build or these settings have to name the pipelines first; what is there still counts.
    Unchecked,
    NotReady,
    /// A few are missing.
    Small,
    Ready,
}

impl Verdict {
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Nothing => "nothing",
            Verdict::Driver => "driver",
            Verdict::Unchecked => "unchecked",
            Verdict::NotReady => "not_ready",
            Verdict::Small => "small",
            Verdict::Ready => "ready",
        }
    }
}

impl Look {
    /// Listed or known, and without a blob though the driver would take it.
    pub fn missing(&self) -> usize {
        (self.listed + self.more_known).saturating_sub(self.ready.unwrap_or(0) + self.refused)
    }

    pub fn verdict(&self) -> Verdict {
        let all = self.listed + self.more_known;
        if self.blobs == 0 {
            Verdict::Nothing
        } else if !self.same_driver {
            Verdict::Driver
        } else if self.ready.is_none() {
            Verdict::Unchecked
        } else if self.missing() == 0 {
            Verdict::Ready
        } else if self.missing() <= (all / 50).max(100) {
            Verdict::Small
        } else {
            Verdict::NotReady
        }
    }
}

/// Makes the device, as the title's run does but for what shows pictures.
fn device() -> Result<(), String> {
    crate::host::offline_host().ok_or("no graphics card that runs Direct3D 12 was found")?;
    crate::descriptor::host::probe_view_limit();
    OFFLINE.store(true, Ordering::Relaxed);
    Ok(())
}

/// What is ready of what the title creates.
pub fn look(known: Option<&Known>) -> Result<Look, String> {
    device()?;
    Ok(look_again(known))
}

fn look_again(known: Option<&Known>) -> Look {
    manifest::load();
    let mut look = Look { blobs: blobs::count(), more_known: known.map_or(0, |k| created::count_more_in(&k.0)), ..Look::default() };
    let now = Stamp::now(0).unwrap_or_default();
    (look.adapter, look.driver) = (now.adapter.clone(), now.driver.clone());
    let stamp = blobs::dir().and_then(|dir| Stamp::read(dir));
    look.same_driver = stamp.as_ref().is_none_or(|s| s.same_driver(&now));
    look.refused = stamp.as_ref().map_or(0, |s| s.refused);
    let named = manifest::entries() > 0;
    look.same_engine = named || stamp.as_ref().is_some_and(|s| s.engine == now.engine);
    look.same_settings = named || stamp.as_ref().is_some_and(|s| s.settings == now.settings);
    look.made_with = stamp.as_ref().map(|s| s.driver.clone());
    let mut ready = 0;
    let (_, without) = make::each_listed(|p, drawn| {
        let there = manifest::expected(p.key()).is_some_and(|name| blobs::on_disk(&name));
        look.listed += 1;
        ready += usize::from(there);
        look.drawn += usize::from(drawn);
        look.drawn_missing += usize::from(drawn && !there);
    });
    look.without_program = without as usize;
    look.listed += look.without_program;
    // (A pass that was stopped has not named the rest: what lies on disk beyond the named ones may be theirs.)
    let whole = stamp.is_some_and(|s| (&s.engine, &s.settings) == (&now.engine, &now.settings));
    look.ready = (look.listed == 0 || named && (whole || look.blobs <= ready)).then_some(ready);
    look
}

/// Adds to the title's list what `known` has more. How many.
pub fn take(known: &Known) -> std::io::Result<usize> {
    created::take_list(&known.0)
}

/// The programs listed pipelines name and the store lacks, by their hash.
pub fn missing_programs() -> HashSet<String> {
    let have: HashSet<String> = created::containers().into_keys().collect();
    let named = created::list().into_iter().flat_map(|l| l.shaders).map(|(_, hash)| hash);
    named.filter(|hash| !have.contains(hash)).collect()
}

/// The programs an earlier search through the same files did not find: `files` is how many they are and how large.
pub fn not_in_the_game(files: (usize, u64)) -> HashSet<String> {
    let text = blobs::dir().and_then(|dir| std::fs::read_to_string(dir.join(NOWHERE_FILE)).ok()).unwrap_or_default();
    let mut lines = text.lines();
    if lines.next() != Some(format!("{} {}", files.0, files.1).as_str()) {
        return HashSet::new();
    }
    lines.map(str::to_owned).collect()
}

/// Writes down what a whole search through `files` did not find.
pub fn keep_not_in_the_game(files: (usize, u64), programs: &HashSet<String>) {
    let Some(dir) = blobs::dir() else { return };
    let mut text = format!("{} {}\n", files.0, files.1);
    programs.iter().for_each(|hash| text.extend([hash.as_str(), "\n"]));
    if let Err(e) = std::fs::write(dir.join(NOWHERE_FILE), text) {
        tracing::debug!(error = %e, "pipelines: what the game's files lack is not written down");
    }
}

/// Puts programs found in the game's files into the store. How many.
pub fn keep_programs(found: &[Vec<u8>]) -> std::io::Result<usize> {
    created::store_containers(found)
}

/// How far [`make`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    pub made: u64,
    pub of: u64,
    /// Of `made`: compiled now, not found on disk.
    pub compiled: u64,
}

/// The names in [`AGAIN_FILE`], if it is of this driver, program and settings.
fn made_before(dir: &Path, now: &Stamp) -> HashSet<String> {
    let text = std::fs::read_to_string(dir.join(AGAIN_FILE)).unwrap_or_default();
    let mut lines = text.lines();
    if lines.next() != Some(again_of(now).as_str()) {
        return HashSet::new();
    }
    lines.map(str::to_owned).collect()
}

fn again_of(now: &Stamp) -> String {
    format!("{} | {} | {} | {}", now.adapter, now.driver, now.engine, now.settings)
}

/// Makes every listed pipeline that has no blob (`again`: all of them, whatever is there), until `goes_on` says no. What there
/// is then, and whether it came to its end.
pub fn make(again: bool, known: Option<&Known>, mut goes_on: impl FnMut(Progress) -> bool) -> Result<(Look, bool), String> {
    device()?;
    manifest::load();
    let dir = blobs::dir().ok_or("no cache folder")?;
    let now = Stamp::now(0).ok_or("the graphics card's driver is not known")?;
    // (Blobs of another driver are refused by this one.)
    let again = again || Stamp::read(dir).is_some_and(|was| !was.same_driver(&now));
    if again {
        let before = made_before(dir, &now);
        tracing::info!(made_before = before.len(), "pipelines: all are made again");
        *ANEW.lock().unwrap_or_else(|e| e.into_inner()) = Some(before);
    }
    AGAIN.store(again, Ordering::Relaxed);
    let compiled = || blobs::MADE.load(Ordering::Relaxed);
    let before = compiled();
    make::listed_only();
    let ended = loop {
        let (made, of, queued) = make::so_far();
        if !goes_on(Progress { made, of, compiled: compiled() - before }) {
            break false;
        }
        if queued && made >= of {
            break true;
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    if !ended {
        make::stop_making();
    }
    // The writers have what was made last.
    let began = Instant::now();
    while (make::making() || blobs::writing()) && began.elapsed() < Duration::from_secs(120) {
        std::thread::sleep(Duration::from_millis(50));
    }
    blobs::save_created();
    AGAIN.store(false, Ordering::Relaxed);
    let not_written = |e: std::io::Error| format!("{FILE} was not written: {e}");
    let redone = dir.join(AGAIN_FILE);
    if ended {
        let _ = std::fs::remove_file(&redone);
        Stamp { refused: make::refused() as usize, ..now.clone() }.write(dir).map_err(not_written)?;
        // What a whole pass left without a blob is not to be had, whatever the reason.
        let look = look_again(known);
        if look.missing() > 0 {
            Stamp { refused: look.refused + look.missing(), ..now }.write(dir).map_err(not_written)?;
        }
    } else if again {
        let names = ANEW.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
        let lines: Vec<String> = std::iter::once(again_of(&now)).chain(names).collect();
        std::fs::write(redone, lines.join("\n")).map_err(not_written)?;
    }
    Ok((look_again(known), ended))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(driver: &str) -> Stamp {
        let engine = "0123456789abcdef".to_owned();
        Stamp { adapter: "NVIDIA GeForce RTX 3060".into(), driver: driver.into(), engine: engine.clone(), settings: engine, refused: 2 }
    }

    #[test]
    fn the_note_reads_back_and_tells_drivers_apart() {
        let dir = std::env::temp_dir().join(format!("larp-ready-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(Stamp::read(&dir), None);
        let was = stamp("32.0.16.1088");
        was.write(&dir).unwrap();
        assert_eq!(Stamp::read(&dir), Some(was.clone()));
        assert!(was.same_driver(&stamp("32.0.16.1088")) && !was.same_driver(&stamp("32.0.16.1100")));
        // What a stopped run had made again counts for the same driver only.
        std::fs::write(dir.join(AGAIN_FILE), format!("{}\naa\nbb", again_of(&was))).unwrap();
        assert_eq!(made_before(&dir, &was).len(), 2);
        assert!(made_before(&dir, &stamp("32.0.16.1100")).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn with_nothing_asked_no_blob_is_stale() {
        assert!(!stale("0123"));
        made("0123");
        assert!(ANEW.lock().unwrap().is_none());
    }

    #[test]
    fn a_packed_list_unpacks() {
        let list: Vec<u8> = (0..100_000u32).flat_map(|i| (i / 7).to_le_bytes()).collect();
        let packed = Known::pack(&list);
        assert!(packed.len() < list.len() / 2);
        assert_eq!(Known::unpack(&packed).unwrap().0, list);
        assert!(Known::unpack(&packed[..packed.len() / 2]).is_none() && Known::unpack(b"PNDLIST1").is_none() && Known::unpack(b"x").is_none());
    }

    #[test]
    fn the_verdicts() {
        let ready = Look { listed: 94_671, ready: Some(94_669), refused: 2, blobs: 80_000, same_driver: true, ..Look::default() };
        let v = |change: fn(&mut Look)| {
            let mut look = ready.clone();
            change(&mut look);
            look.verdict()
        };
        assert_eq!(v(|_| ()), Verdict::Ready);
        assert_eq!(v(|l| l.ready = Some(94_000)), Verdict::Small);
        assert_eq!(v(|l| l.ready = Some(50_000)), Verdict::NotReady);
        assert_eq!(v(|l| l.more_known = 30_000), Verdict::NotReady);
        assert_eq!(v(|l| l.ready = None), Verdict::Unchecked);
        assert_eq!(v(|l| l.same_driver = false), Verdict::Driver);
        assert_eq!(v(|l| *l = Look { more_known: 94_000, same_driver: true, ready: Some(0), ..Look::default() }), Verdict::Nothing);
    }
}
