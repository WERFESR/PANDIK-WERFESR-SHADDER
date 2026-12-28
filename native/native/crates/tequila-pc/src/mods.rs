//! Native mods: every `.dll` and `.asi` in Tequila's `mods` folder (beside `tequila.exe`, or beside this program), and before it in `LARP_MODS_DIR`,
//! is loaded before the title starts. Ported from Tequila's `apps/larp/src/mods.rs` and Darner's. `LARP_NO_MODS=1` turns it off.
//!
//! The folder is managed with `larp-modman` (`tequila-mods`, the launcher): `load-order.txt` in a mods folder sets the order, the mods in `disabled\`
//! are reported and never loaded, and `all-off.txt` turns mods off.
//!
//! A `winmm.dll` proxy beside `tequila.exe`, one folder up from this program,
//! is loaded by its full path before them ([`load_winmm`]).
//! `LARP_HOST_NAME=<file name>` ([`host_name`]): the main module goes by that
//! name while all of this loads.
//!
//! The `.asi` files beside a plugin host ([`ASI_HOSTS`], ViceHook) are left
//! to that host, which loads them itself once it has loaded; if it fails to
//! load, they are loaded here as without it.
//!
//! With a mod loaded, our changes to how the engine's threads wait and wake are left out ([`JOB_HOOKS`]): most `.asi` mods clash with them, as Tequila's
//! testers found (0.4.3). `LARP_MODS_KEEP_JOB_HOOKS=1` keeps them, and so does a switch of theirs that the player sets for that one;
//! `LARP_MODS_DISABLE_JOB_HOOKS=<name>,..` leaves out only those, to find the one that clashes.
//!
//! The game's program is there already when a mod loads, so the order counts. Ours come first and the mods last, just before the game begins
//! ([`load_mods`]): then our changes find the program as they know it, and a mod's change goes on top of ours, as in the console version of the port, for
//! which most mods are made. The other way round a mod that changes the program on a thread of its own (ViceHook does) works on it at the same time as
//! we do. `LARP_MODS_FIRST=1` asks for that all the same, for a mod that has to be there before anything else; if one then changes a place that we change
//! too, ours finds other bytes there and the game does not start: [`blamed`] names the mods.
//!
//! `LARP_MODS_HOME=<folder>`: the working folder while the game runs with mods. Many keep their files under a path like `mods\Name`, which is meant
//! from the folder the port's launcher starts the game in ([`go_home`]).
//!
//! [`compat`]: the game by the names mods know it by. [`check`]: a look at what the mods change, without playing (`LARP_MODS_CHECK=1`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

mod check;
mod compat;
mod host_name;
#[cfg(test)]
pub(crate) use compat::say_the_consoles_size;

/// Those that were loaded, by their files' names, and those left to a plugin host.
static LOADED: OnceLock<Vec<String>> = OnceLock::new();

/// Plugin hosts that load the `.asi` files beside them themselves.
const ASI_HOSTS: &[&str] = &["vicehook.dll"];

/// What happened to one mod file in [`load_folders`].
#[derive(Debug, PartialEq, Eq)]
enum ModEvent {
    /// Loaded.
    Loaded(PathBuf),
    /// `LoadLibraryW` failed with this Windows error.
    Failed(PathBuf, u32),
    /// An `.asi` beside a plugin host that loaded: the host loads it. Loaded
    /// here as well, it would run twice, or fail with error 126 when it sorts
    /// before the host DLL it imports.
    LeftToHost { asi: PathBuf, host: PathBuf },
    /// In `disabled\`: not loaded.
    Disabled(PathBuf),
    /// Mods are off: this marker file exists.
    Off(PathBuf),
    /// The counts, after all of the above; none when there were no mods.
    Summary { loaded: usize, failed: usize, disabled: usize },
}

#[cfg(windows)]
fn load_library(path: &Path) -> Result<(), u32> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut std::ffi::c_void;
        fn GetLastError() -> u32;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: a NUL-terminated UTF-16 path; the module stays loaded for the process.
    let handle = unsafe { LoadLibraryW(wide.as_ptr()) };
    if handle.is_null() {
        // SAFETY: plain query of this thread's last error.
        Err(unsafe { GetLastError() })
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn load_library(_path: &Path) -> Result<(), u32> {
    Err(0)
}

fn has_ext(path: &Path, ext: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn file_stem(path: &Path) -> String {
    path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Loads the mods of `folders` (each one's load order and its `.dll` and
/// `.asi` files, the folders in search order) with `load`, within a folder in
/// load order and then by file name, a file name already seen in an earlier folder skipped, and tells `event` what
/// happened to each. In a folder with a plugin host, the `.asi` files wait
/// for the host's result: left to the host once it has loaded, else loaded
/// after it, as without a host.
fn load_folders(folders: Vec<(Vec<String>, Vec<PathBuf>)>, mut load: impl FnMut(&Path) -> Result<(), u32>, mut event: impl FnMut(ModEvent)) {
    let lower = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase());
    let mut seen: HashSet<String> = HashSet::new();
    let mut load_one = |path: PathBuf, event: &mut dyn FnMut(ModEvent)| -> bool {
        match load(&path) {
            Ok(()) => {
                event(ModEvent::Loaded(path));
                true
            }
            Err(code) => {
                event(ModEvent::Failed(path, code));
                false
            }
        }
    };
    for (order, mut files) in folders {
        larp_modman::apply_order(&order, &mut files);
        let host = files
            .iter()
            .find(|p| lower(p).is_some_and(|n| ASI_HOSTS.contains(&n.as_str()) && !seen.contains(&n)))
            .cloned();
        let mut waiting: Vec<PathBuf> = Vec::new();
        let mut host_loaded = false;
        for path in files {
            let Some(name) = lower(&path) else { continue };
            if !seen.insert(name) {
                continue;
            }
            if host.is_some() && has_ext(&path, "asi") {
                waiting.push(path);
            } else if host.as_ref() == Some(&path) {
                host_loaded = load_one(path, &mut event);
            } else {
                load_one(path, &mut event);
            }
        }
        for asi in waiting {
            match &host {
                Some(host) if host_loaded => event(ModEvent::LeftToHost { asi, host: host.clone() }),
                _ => {
                    load_one(asi, &mut event);
                }
            }
        }
    }
}

/// Loads the mods of the mods folders `dirs` ([`load_folders`]), then reports
/// the disabled ones and the counts. An `all-off.txt` in any of the folders
/// turns all of them off. Folders that are missing or empty report nothing.
fn load_from(dirs: &[PathBuf], load: impl FnMut(&Path) -> Result<(), u32>, mut event: impl FnMut(ModEvent)) {
    if let Some(dir) = dirs.iter().find(|dir| larp_modman::is_all_off(dir)) {
        event(ModEvent::Off(dir.join(larp_modman::OFF_MARKER)));
        return;
    }
    let files_in = |dir: &Path| larp_modman::mod_files(dir).unwrap_or_default();
    let folders = dirs.iter().map(|dir| (larp_modman::read_order(dir), files_in(dir))).collect();
    let (mut loaded, mut failed, mut left, mut disabled) = (0, 0, 0, 0);
    load_folders(folders, load, |e| {
        match e {
            ModEvent::Loaded(_) => loaded += 1,
            ModEvent::Failed(..) => failed += 1,
            ModEvent::LeftToHost { .. } => left += 1,
            _ => {}
        }
        event(e);
    });
    for dir in dirs {
        let mut files = files_in(&dir.join(larp_modman::DISABLED_DIR));
        files.sort();
        for path in files {
            disabled += 1;
            event(ModEvent::Disabled(path));
        }
    }
    if loaded + failed + left + disabled > 0 {
        event(ModEvent::Summary { loaded, failed, disabled });
    }
}

/// What the usual `LoadLibraryW` errors mean for a mod.
fn error_meaning(code: u32) -> Option<&'static str> {
    match code {
        126 => Some("a DLL it depends on was not found"),
        127 => Some("a function it needs is missing from a DLL it depends on"),
        193 => Some("not a valid 64-bit Windows DLL"),
        _ => None,
    }
}

/// The folder of this program's parts beside `tequila.exe`.
const NATIVE: &str = "native";

/// The folder `tequila.exe` is in: the one above `program`, this program's, if that is called [`NATIVE`]; else this program stands where it would.
fn tequilas(program: &Path) -> Option<&Path> {
    if program.file_name().is_some_and(|name| name.eq_ignore_ascii_case(NATIVE)) { program.parent() } else { Some(program) }
}

/// The folder `name` that lies beside `tequila.exe`, or else beside this program; where neither has it, the first.
pub(crate) fn beside(name: &str) -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?.parent()?.to_owned();
    Some(beside_of(&program, name, Path::is_dir))
}

fn beside_of(program: &Path, name: &str, there: impl Fn(&Path) -> bool) -> PathBuf {
    let [tequilas, own] = [tequilas(program).unwrap_or(program), program].map(|dir| dir.join(name));
    if !there(&tequilas) && there(&own) { own } else { tequilas }
}

/// The folders mods are read from, in order, each once: `named` (`LARP_MODS_DIR`); `mods` beside `tequila.exe`; and `mods` beside this program, whose
/// folder is `program`.
fn dirs_of(named: Option<PathBuf>, program: Option<&Path>) -> Vec<PathBuf> {
    let beside = [program.and_then(tequilas), program].into_iter().flatten().map(|dir| dir.join("mods"));
    let mut dirs: Vec<PathBuf> = Vec::new();
    for dir in named.into_iter().chain(beside) {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// Loads a `winmm.dll` that lies beside `tequila.exe`, if this program runs from the folder below it. (One beside this program is Windows' to load.)
fn load_winmm(program: &Path) {
    let Some(proxy) = tequilas(program).filter(|&dir| dir != program).map(|dir| dir.join("winmm.dll")) else { return };
    if !proxy.is_file() || program.join("winmm.dll").is_file() {
        return;
    }
    match load_library(&proxy) {
        Ok(()) => tracing::info!(path = %proxy.display(), "mods: the winmm.dll beside tequila.exe is loaded"),
        Err(code) => tracing::warn!(path = %proxy.display(), error = code, "mods: the winmm.dll beside tequila.exe did not load"),
    }
}

/// What was found out about the mods at the start.
#[derive(Default)]
pub struct Found {
    dirs: Vec<PathBuf>,
    /// Whether they are still to be loaded.
    waiting: bool,
}

/// The files that will be loaded out of `dirs`, by us or by a plugin host: none if mods are off.
fn to_load(dirs: &[PathBuf]) -> Vec<PathBuf> {
    if dirs.iter().any(|dir| larp_modman::is_all_off(dir)) {
        return Vec::new();
    }
    dirs.iter().flat_map(|dir| larp_modman::mod_files(dir).unwrap_or_default()).collect()
}

/// The first step, before anything of ours goes into the game's program: loads a `winmm.dll` proxy, sees which mods there are and leaves out what clashes
/// with them. With `LARP_MODS_FIRST=1` it loads them too ([`load_mods`] else). `game`: where the game's program is.
pub fn begin(game: usize) -> Found {
    let program = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_owned()));
    let folder = |variable: &str| std::env::var_os(variable).filter(|value| !value.is_empty()).map(PathBuf::from);
    {
        let _name = host_name::apply();
        if let Some(program) = &program {
            load_winmm(program);
        }
    }
    if larp_modman::env_off() {
        tracing::info!("mods: off (LARP_NO_MODS=1)");
        return Found::default();
    }
    let dirs = dirs_of(folder("LARP_MODS_DIR"), program.as_deref());
    let there: Vec<String> = dirs.iter().filter(|dir| dir.is_dir()).map(|dir| dir.display().to_string()).collect();
    tracing::info!("mods: folders read: {}", if there.is_empty() { "none is there".to_owned() } else { there.join(", ") });
    let files = to_load(&dirs);
    if !files.is_empty() {
        let is = |path: &PathBuf, names: &[&str]| path.file_name().is_some_and(|name| names.iter().any(|known| name.eq_ignore_ascii_case(known)));
        if files.iter().any(|path| is(path, &tequila_input::DUALSENSE_MOD)) {
            tequila_input::defer_haptics_to_mod();
        }
        let said = |name: &str| std::env::var(name).ok();
        for name in quiet_job_hooks(said, said("LARP_MODS_KEEP_JOB_HOOKS").as_deref(), said("LARP_MODS_DISABLE_JOB_HOOKS").as_deref()) {
            // SAFETY: Windows guards its environment block; the switches are read later, when our changes go in.
            unsafe { std::env::set_var(name, "0") };
        }
        compat::begin(&dirs, game, check::wanted());
    }
    let found = Found { waiting: true, dirs };
    if std::env::var("LARP_MODS_FIRST").is_ok_and(|v| v.trim() == "1") && !check::wanted() {
        tracing::info!("mods: loaded before our own changes (LARP_MODS_FIRST=1)");
        load(&found.dirs);
        return Found { waiting: false, ..found };
    }
    found
}

/// The last step before the game begins: loads the `.dll` and `.asi` mods ([`dirs_of`], [`load_folders`]). Whether it may begin: not if this was only
/// to look at the mods ([`check`]). `game`, `file`: the game's program in memory and on the disk.
pub fn load_mods(found: &Found, game: usize, file: &Path) -> Result<bool, String> {
    if check::wanted() {
        let look = check::Check::begin(game, file)?;
        if found.waiting {
            load(&found.dirs);
        }
        look.end();
        return Ok(false);
    }
    if found.waiting {
        load(&found.dirs);
    }
    Ok(true)
}

/// Makes `home` the working folder, if it is a whole path to a folder that is there. Whether it did.
fn go_home(home: Option<PathBuf>) -> bool {
    let Some(home) = home.filter(|home| !home.as_os_str().is_empty()) else { return false };
    let went = home.is_absolute() && std::env::set_current_dir(&home).is_ok();
    if went {
        tracing::info!("mods: working folder {}", home.display());
    } else {
        tracing::warn!("mods: LARP_MODS_HOME is no folder that is there ({}): the working folder stays", home.display());
    }
    went
}

fn load(dirs: &[PathBuf]) {
    let began = std::time::Instant::now();
    if !to_load(dirs).is_empty() {
        go_home(std::env::var_os("LARP_MODS_HOME").map(PathBuf::from));
    }
    let _name = host_name::apply();
    let mut loaded = Vec::new();
    // (Said before each one: if a mod takes the whole program down with it, the log's last line names it.)
    let one = |path: &Path| {
        tracing::info!("mods: loading {}", path.file_name().unwrap_or_default().to_string_lossy());
        load_library(path)
    };
    load_from(dirs, one, |event| {
        if let ModEvent::Loaded(path) | ModEvent::LeftToHost { asi: path, .. } = &event {
            loaded.extend(path.file_name().map(|name| name.to_string_lossy().into_owned()));
        }
        report(event);
    });
    compat::say();
    if !loaded.is_empty() {
        tracing::info!(count = loaded.len(), ms = began.elapsed().as_millis() as u64, "mods: in place");
    }
    let _ = LOADED.set(loaded);
}

/// To an error while the game starts: that a mod may be behind it, if there is one.
pub fn blamed(why: String) -> String {
    with_mods(why, LOADED.get().map_or(&[], Vec::as_slice))
}

fn with_mods(why: String, loaded: &[String]) -> String {
    if loaded.is_empty() {
        return why;
    }
    format!("{why}. These mods were loaded before, and one may have changed the game's program first: {}. Try without them", loaded.join(", "))
}

/// Our changes that clash with most `.asi` mods. (Of Tequila's list `LARP_PHASE_AWARE_SPIN` is missing: there is no such change here.)
const JOB_HOOKS: &[&str] = &["LARP_JOB_FUTEX", "LARP_PC_JOB_LOOK", "LARP_TTAS_SPINFIX", "LARP_JOIN_WAKE", "LARP_JOINWAKE_5DF640", "LARP_SYSDEP_LINKED_RECHECK"];

/// Those that act only through another: to ask for the first keeps the second.
const JOB_HOOK_PARENTS: &[(&str, &str)] = &[("LARP_JOINWAKE_5DF640", "LARP_JOIN_WAKE")];

/// Which [`JOB_HOOKS`] a list names, with or without their `LARP_`, in any case. `None`: all of them (no list, an empty one, or `all`).
fn named_job_hooks(list: Option<&str>) -> Option<Vec<&'static str>> {
    let list = list.map(str::trim).filter(|l| !l.is_empty() && !l.eq_ignore_ascii_case("all"))?;
    let mut named = Vec::new();
    for item in list.split(',').map(str::trim).filter(|i| !i.is_empty()) {
        let bare = item.get(..5).filter(|p| p.eq_ignore_ascii_case("LARP_")).map_or(item, |_| &item[5..]);
        match JOB_HOOKS.iter().copied().find(|key| key[5..].eq_ignore_ascii_case(bare)) {
            Some(key) if !named.contains(&key) => named.push(key),
            Some(_) => {}
            None => tracing::warn!("mods: LARP_MODS_DISABLE_JOB_HOOKS names {item}, which is none of {}", JOB_HOOKS.join(", ")),
        }
    }
    Some(named)
}

fn asks_off(value: &str) -> bool {
    matches!(value.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")
}

/// Which of [`JOB_HOOKS`] are left out because a mod is loaded: those the player did not set, unless all are kept (`keep`) or only some are to go
/// (`only`). `value` reads a switch.
fn quiet_job_hooks(value: impl Fn(&str) -> Option<String>, keep: Option<&str>, only: Option<&str>) -> Vec<&'static str> {
    if keep.is_some_and(|v| v.trim() == "1") {
        tracing::info!("mods: our changes to the engine's jobs are kept (LARP_MODS_KEEP_JOB_HOOKS=1)");
        return Vec::new();
    }
    let given = |key: &str| value(key).filter(|v| !v.trim().is_empty());
    let mut needed: Vec<&'static str> = Vec::new();
    for &(child, parent) in JOB_HOOK_PARENTS {
        if !given(child).is_some_and(|v| !asks_off(&v)) {
            continue;
        }
        match given(parent) {
            None => needed.push(parent),
            Some(v) if asks_off(&v) => tracing::warn!("mods: {child} does nothing without {parent}, which is off"),
            Some(_) => {}
        }
    }
    let named = named_job_hooks(only);
    let goes = |key: &&'static str| given(key).is_none() && !needed.contains(key) && named.as_ref().is_none_or(|n| n.contains(key));
    let off: Vec<&'static str> = JOB_HOOKS.iter().copied().filter(goes).collect();
    if !off.is_empty() {
        tracing::info!("mods: left out, as they clash with most mods: {} (LARP_MODS_KEEP_JOB_HOOKS=1 keeps them, a name set to 1 that one)", off.join(", "));
    }
    off
}

/// Logs one mod event.
fn report(event: ModEvent) {
    match event {
        ModEvent::Loaded(dll) => {
            let name = file_stem(&dll);
            tracing::info!(mod_name = %name, path = %dll.display(), "mod loaded");
        }
        ModEvent::Failed(dll, code) => {
            let name = file_stem(&dll);
            let meaning = error_meaning(code).unwrap_or("Windows says no more");
            tracing::warn!(mod_name = %name, path = %dll.display(), error = code, "mod failed to load: {meaning}");
        }
        ModEvent::LeftToHost { asi, host } => {
            let name = file_stem(&asi);
            tracing::info!(mod_name = %name, path = %asi.display(), host = %host.display(), "mod left to its plugin host");
        }
        ModEvent::Disabled(dll) => {
            let name = file_stem(&dll);
            tracing::info!(mod_name = %name, path = %dll.display(), "mod skipped (disabled)");
        }
        ModEvent::Off(marker) => {
            tracing::info!(marker = %marker.display(), "mods: off");
        }
        ModEvent::Summary { loaded, failed, disabled } => {
            tracing::info!(loaded, failed, disabled, "mods summary");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{JOB_HOOKS, ModEvent, dirs_of, error_meaning, go_home, load_folders, load_from, quiet_job_hooks, to_load, with_mods};
    use std::path::{Path, PathBuf};

    #[test]
    fn the_folders_are_tequilas_wherever_this_program_lies() {
        let below = dirs_of(None, Some(Path::new("root/bin/native")));
        assert_eq!(below, ["root/bin/mods", "root/bin/native/mods"].map(PathBuf::from));
        // Where `tequila.exe` would be: beside it is its own, once.
        let beside = dirs_of(Some("mine".into()), Some(Path::new("root/bin")));
        assert_eq!(beside, ["mine", "root/bin/mods"].map(PathBuf::from));
        assert!(dirs_of(None, None).is_empty());
    }

    #[test]
    fn what_lies_beside_tequila_is_found_from_the_folder_below_it() {
        let of = |program: &str, there: &[&str]| {
            let there: Vec<PathBuf> = there.iter().map(PathBuf::from).collect();
            super::beside_of(Path::new(program), "ultrawide", |dir| there.contains(&dir.to_owned()))
        };
        assert_eq!(of("bin/native", &[]), Path::new("bin/ultrawide"));
        assert_eq!(of("bin/native", &["bin/native/ultrawide"]), Path::new("bin/native/ultrawide"));
        assert_eq!(of("bin/native", &["bin/native/ultrawide", "bin/ultrawide"]), Path::new("bin/ultrawide"));
        assert_eq!(of("bin", &[]), Path::new("bin/ultrawide"));
    }

    #[test]
    fn a_mod_leaves_out_what_clashes_with_mods_and_no_more() {
        let env = |set: &'static [(&str, &str)]| move |name: &str| set.iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_string());
        assert_eq!(quiet_job_hooks(env(&[]), None, None), JOB_HOOKS);
        assert!(quiet_job_hooks(env(&[]), Some(" 1 "), None).is_empty());
        // One that the player set stays as it is set, and empty is not set.
        let off = quiet_job_hooks(env(&[("LARP_JOB_FUTEX", "1"), ("LARP_TTAS_SPINFIX", " ")]), None, None);
        assert!(!off.contains(&"LARP_JOB_FUTEX") && off.contains(&"LARP_TTAS_SPINFIX"));
        assert!(!quiet_job_hooks(env(&[("LARP_JOB_FUTEX", "0")]), None, None).contains(&"LARP_JOB_FUTEX"));
        // One that needs another keeps that too, unless the player says no.
        let off = quiet_job_hooks(env(&[("LARP_JOINWAKE_5DF640", "on")]), None, None);
        assert!(!off.contains(&"LARP_JOIN_WAKE") && !off.contains(&"LARP_JOINWAKE_5DF640") && off.len() == JOB_HOOKS.len() - 2);
        assert!(!quiet_job_hooks(env(&[("LARP_JOINWAKE_5DF640", "1"), ("LARP_JOIN_WAKE", "0")]), None, None).contains(&"LARP_JOIN_WAKE"));
        assert!(quiet_job_hooks(env(&[("LARP_JOINWAKE_5DF640", "off")]), None, None).contains(&"LARP_JOIN_WAKE"));
        // Only some.
        assert_eq!(quiet_job_hooks(env(&[]), None, Some(" ttas_spinfix , LARP_JOB_FUTEX,bogus,TTAS_SPINFIX ")), ["LARP_JOB_FUTEX", "LARP_TTAS_SPINFIX"]);
        assert_eq!(quiet_job_hooks(env(&[]), None, Some(" ALL ")), JOB_HOOKS);
        assert!(quiet_job_hooks(env(&[]), None, Some("bogus")).is_empty());
    }

    /// Every name in the list is one that something here reads.
    #[test]
    fn what_a_mod_leaves_out_is_there() {
        let read = [include_str!("engine/futex.rs"), include_str!("engine/joinwake.rs"), include_str!("engine/spins.rs"), include_str!("engine/jobs.rs")].concat();
        assert!(JOB_HOOKS.iter().all(|name| read.contains(&format!("var(\"{name}\")"))));
    }

    #[test]
    fn an_error_at_the_start_names_the_mods() {
        assert_eq!(with_mods("it is another at +1".into(), &[]), "it is another at +1");
        let said = with_mods("it is another at +1".into(), &["a.dll".into(), "b.asi".into()]);
        assert!(said.starts_with("it is another at +1. ") && said.contains("a.dll, b.asi"));
    }

    fn run(folders: Vec<Vec<&str>>, fail: &[&str]) -> Vec<ModEvent> {
        let folders = folders.into_iter().map(|f| (Vec::new(), f.into_iter().map(PathBuf::from).collect())).collect();
        let mut events = Vec::new();
        load_folders(
            folders,
            |p| if fail.iter().any(|f| p.ends_with(f)) { Err(126) } else { Ok(()) },
            |e| events.push(e),
        );
        events
    }

    #[test]
    fn loads_dlls_and_asis_and_skips_duplicate_names() {
        let events = run(vec![vec!["a/menu.dll", "a/trainer.asi"], vec!["b/MENU.dll", "b/other.dll"]], &[]);
        assert_eq!(
            events,
            vec![
                ModEvent::Loaded("a/menu.dll".into()),
                ModEvent::Loaded("a/trainer.asi".into()),
                ModEvent::Loaded("b/other.dll".into()),
            ]
        );
    }

    #[test]
    fn asis_beside_vicehook_are_left_to_it_unless_it_fails() {
        let events = run(vec![vec!["m/x.asi", "m/ViceHook.dll"]], &[]);
        assert_eq!(
            events,
            vec![
                ModEvent::Loaded("m/ViceHook.dll".into()),
                ModEvent::LeftToHost { asi: "m/x.asi".into(), host: "m/ViceHook.dll".into() },
            ]
        );
        let events = run(vec![vec!["m/x.asi", "m/ViceHook.dll"]], &["ViceHook.dll"]);
        assert_eq!(
            events,
            vec![ModEvent::Failed("m/ViceHook.dll".into(), 126), ModEvent::Loaded("m/x.asi".into())]
        );
    }

    /// A temporary folder, removed when dropped.
    struct Temp(PathBuf);

    impl Temp {
        fn new(test: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("tequila-mods-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }

        fn write(&self, name: &str, text: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn from(dirs: &[&Path], fail: &[&str]) -> Vec<ModEvent> {
        let dirs: Vec<PathBuf> = dirs.iter().map(|d| d.to_path_buf()).collect();
        let mut events = Vec::new();
        load_from(&dirs, |p| if fail.iter().any(|f| p.ends_with(f)) { Err(193) } else { Ok(()) }, |e| events.push(e));
        events
    }

    #[test]
    fn a_missing_or_empty_mods_folder_reports_nothing() {
        let temp = Temp::new("empty");
        assert_eq!(from(&[&temp.0.join("mods")], &[]), vec![]);
        temp.write("mods/readme.txt", "");
        temp.write("mods/load-order.txt", "gone.dll\n");
        std::fs::create_dir_all(temp.0.join("mods/disabled")).unwrap();
        assert_eq!(from(&[&temp.0.join("mods")], &[]), vec![]);
    }

    #[test]
    fn follows_the_load_order_skips_disabled_and_counts() {
        let temp = Temp::new("order");
        let a = temp.write("mods/a.dll", "");
        let b = temp.write("mods/b.asi", "");
        let c = temp.write("mods/c.dll", "");
        let off = temp.write("mods/disabled/d.dll", "");
        temp.write("mods/removed/e.dll", "");
        temp.write("mods/load-order.txt", "# first\r\n\r\nC.DLL\r\nunknown.dll\r\nd.dll\r\nc.dll\r\n");
        assert_eq!(
            from(&[&temp.0.join("mods")], &["a.dll"]),
            vec![
                ModEvent::Loaded(c),
                ModEvent::Failed(a, 193),
                ModEvent::Loaded(b),
                ModEvent::Disabled(off),
                ModEvent::Summary { loaded: 2, failed: 1, disabled: 1 },
            ]
        );
    }

    #[test]
    fn the_off_marker_of_any_folder_turns_every_folder_off() {
        let temp = Temp::new("off");
        temp.write("one/a.dll", "");
        temp.write("two/b.dll", "");
        let marker = temp.write("two/all-off.txt", "");
        assert_eq!(from(&[&temp.0.join("one"), &temp.0.join("two")], &[]), vec![ModEvent::Off(marker)]);
    }

    /// What is left out for the mods is decided before they load, by what will be loaded.
    #[test]
    fn what_will_be_loaded_is_known_before() {
        let temp = Temp::new("before");
        let (one, two) = (temp.0.join("one"), temp.0.join("two"));
        assert!(to_load(&[one.clone(), two.clone()]).is_empty());
        temp.write("one/disabled/a.dll", "");
        temp.write("one/readme.txt", "");
        assert!(to_load(&[one.clone(), two.clone()]).is_empty());
        let b = temp.write("two/b.asi", "");
        assert_eq!(to_load(&[one.clone(), two.clone()]), [b]);
        temp.write("one/all-off.txt", "");
        assert!(to_load(&[one, two]).is_empty());
    }

    /// (Nothing here changes the working folder: the other tests run in it.)
    #[test]
    fn the_working_folder_is_a_whole_path_that_is_there() {
        for home in [None, Some(""), Some("mods"), Some(r"Q:\no\such\folder")] {
            assert!(!go_home(home.map(PathBuf::from)), "{home:?}");
        }
        assert!(go_home(Some(std::env::current_dir().unwrap())));
    }

    #[test]
    fn names_the_usual_load_errors() {
        for code in [126, 127, 193] {
            assert!(error_meaning(code).is_some());
        }
        assert_eq!(error_meaning(5), None);
    }
}
