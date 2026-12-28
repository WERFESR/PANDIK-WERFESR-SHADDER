//! Long frames that come like a clock (`LARP_HITCH_RHYTHM=<file>`; `0`: not looked for).
//!
//! A frame that is late now and then has a hundred causes. Late frames at even distances have one: something does its work on the
//! title's threads every so many seconds. In a player's log it was 0.2 to 0.45 s every 2.1 s for seven minutes, none of it in any
//! wait of ours, with four mods loaded that others do not have. The log could not say which, so this finds out: once the late
//! frames are seen to come evenly ([`Rhythm`]), the next [`LOOKS`] of them are looked at while they last (every thread's stack,
//! `crate::hitchstacks`), and whose code ran inside the title's own threads is counted ([`inside`]). Once a run; the stacks go to
//! the file as well. A look stops each thread for the moment its stack is read, in a frame that is late already.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// Only frames this long count.
pub(crate) const LONG: Duration = Duration::from_millis(150);
/// Distances between them that are looked at, how many of those have to be alike, and how far from the middle one is alike.
const GAPS: usize = 8;
const ALIKE: usize = 6;
const WITHIN: f64 = 0.12;
/// A rhythm slower or faster than this is none a player would call one.
const FASTEST: f64 = 0.8;
const SLOWEST: f64 = 12.0;
/// Late frames whose stacks are read.
pub(crate) const LOOKS: u32 = 6;
/// The looks are given up when there is no late frame for so long.
pub(crate) const GIVE_UP: Duration = Duration::from_secs(90);

/// When the last long frames began, in seconds.
#[derive(Default)]
struct Rhythm(VecDeque<f64>);

impl Rhythm {
    /// A long frame began at `at`: the distance between them, if they come evenly.
    fn long(&mut self, at: f64) -> Option<f64> {
        self.0.push_back(at);
        if self.0.len() > GAPS + 1 {
            self.0.pop_front();
        }
        if self.0.len() < GAPS + 1 {
            return None;
        }
        let mut gaps: Vec<f64> = self.0.iter().zip(self.0.iter().skip(1)).map(|(a, b)| b - a).collect();
        gaps.sort_unstable_by(f64::total_cmp);
        // (One between two others halves a distance and one left out doubles it: the middle one stands.)
        let middle = gaps[GAPS / 2];
        let alike = gaps.iter().filter(|gap| (*gap / middle - 1.0).abs() <= WITHIN).count();
        (alike >= ALIKE && (FASTEST..=SLOWEST).contains(&middle)).then_some(middle)
    }
}

/// The file for the stacks; none: only the log. `Err`: switched off.
fn file() -> Result<Option<&'static str>, ()> {
    static FILE: OnceLock<Result<Option<String>, ()>> = OnceLock::new();
    match FILE.get_or_init(|| match std::env::var("LARP_HITCH_RHYTHM") {
        Ok(v) if matches!(v.trim(), "0" | "off") => Err(()),
        Ok(v) if !v.trim().is_empty() && v.trim() != "1" => Ok(Some(v)),
        _ => Ok(None),
    }) {
        Ok(file) => Ok(file.as_deref()),
        Err(()) => Err(()),
    }
}

/// A frame of this length has just ended, in the world.
pub(crate) fn frame(took: Duration) {
    static FOUND: AtomicBool = AtomicBool::new(false);
    static SEEN: Mutex<Option<Rhythm>> = Mutex::new(None);
    if took < LONG || FOUND.load(Relaxed) {
        return;
    }
    let Ok(file) = file() else { return };
    let began = crate::hitchstacks::since().elapsed().saturating_sub(took).as_secs_f64();
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(every) = seen.get_or_insert_default().long(began) else { return };
    FOUND.store(true, Relaxed);
    tracing::warn!(
        every_s = format_args!("{every:.2}"),
        last_ms = took.as_millis() as u64,
        "hitch rhythm: the long frames come evenly: something works on the title's threads each time; the next ones are looked at (LARP_HITCH_RHYTHM)"
    );
    crate::hitchstacks::look_at(file, LOOKS, GIVE_UP);
}

/// The module of one place in a stack (`name+0x12ab`), none for an address outside every module.
fn module(place: &str) -> Option<&str> {
    place.trim().split_once("+0x").map(|(module, _)| module)
}

/// Whose code ran inside the title's own threads in one dump (`larp_loader::stack_lines`): the modules that are neither the title's
/// nor Windows' nor ours, in threads that also stand in the title.
fn inside(dump: &str, own: &str, windows: &impl Fn(&str) -> bool) -> BTreeSet<String> {
    let title = |module: &str| module.to_ascii_lowercase().starts_with("larp-image-");
    let mut found = BTreeSet::new();
    for thread in dump.lines() {
        // (`<number> "<name>" <where it began> | <where it is> | <who called that> | ..`)
        let places = thread.rsplit_once("\" ").map_or("", |(_, places)| places);
        let modules: BTreeSet<&str> = places.split(" | ").filter_map(module).collect();
        if modules.iter().any(|m| title(m)) {
            found.extend(modules.into_iter().filter(|m| !title(m) && !m.eq_ignore_ascii_case(own) && !windows(m)).map(str::to_owned));
        }
    }
    found
}

/// Counts over all looks.
#[derive(Default)]
pub(crate) struct Inside {
    looks: u32,
    of: BTreeMap<String, u32>,
}

impl Inside {
    pub(crate) fn look(&mut self, dump: &str) {
        static OWN: OnceLock<String> = OnceLock::new();
        let own = OWN.get_or_init(|| {
            std::env::current_exe().ok().and_then(|exe| Some(exe.file_name()?.to_string_lossy().into_owned())).unwrap_or_default()
        });
        self.looks += 1;
        for module in inside(dump, own, &of_windows) {
            *self.of.entry(module).or_default() += 1;
        }
    }

    /// Says what was found; the launcher reads these lines.
    pub(crate) fn say(&self) {
        if self.looks == 0 {
            tracing::warn!("hitch rhythm: no more late frames came to look at");
            return;
        }
        if self.of.is_empty() {
            tracing::warn!(looks = self.looks, "hitch rhythm: no mod ran inside the title's threads in the late frames");
        }
        for (module, seen) in &self.of {
            tracing::warn!(module = %module, seen, looks = self.looks, "hitch rhythm: this ran inside the title's threads in the late frames");
        }
    }
}

/// Whether the module of this name is one of Windows' own files. (One nobody finds any more is not: better named than left out.)
fn of_windows(name: &str) -> bool {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
    use windows_sys::Win32::System::SystemInformation::GetWindowsDirectoryW;
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let (mut path, mut folder) = ([0u16; 512], [0u16; 260]);
    // SAFETY: a text with an end, and buffers with their lengths.
    let (path, folder) = unsafe {
        let module = GetModuleHandleW(wide.as_ptr());
        if module.is_null() {
            return false;
        }
        let n = GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) as usize;
        let m = GetWindowsDirectoryW(folder.as_mut_ptr(), folder.len() as u32) as usize;
        (String::from_utf16_lossy(&path[..n.min(path.len())]), String::from_utf16_lossy(&folder[..m.min(folder.len())]))
    };
    !folder.is_empty() && path.to_ascii_lowercase().starts_with(&format!("{}\\", folder.to_ascii_lowercase().trim_end_matches('\\')))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(times: &[f64]) -> Vec<Option<f64>> {
        let mut rhythm = Rhythm::default();
        times.iter().map(|&at| rhythm.long(at)).collect()
    }

    /// The beginnings of long frames in the player's log it was made for (seconds, from 21:43:49).
    #[test]
    fn the_players_rhythm_is_found_at_the_ninth_long_frame() {
        let found = all(&[0.56, 2.56, 4.63, 6.71, 8.72, 10.91, 13.11, 15.16, 17.25, 19.37]);
        assert!(found[..8].iter().all(Option::is_none));
        assert!((2.0..2.2).contains(&found[8].unwrap()));
        // One that comes in between belongs to something else and hides nothing.
        let found = all(&[0.0, 2.1, 4.2, 6.3, 7.0, 8.4, 10.5, 12.6, 14.7, 16.8, 18.9]);
        assert!(found.last().unwrap().is_some());
    }

    #[test]
    fn long_frames_here_and_there_are_no_rhythm() {
        assert!(all(&[0.0, 0.4, 3.0, 9.5, 10.0, 17.0, 19.0, 30.0, 31.0, 45.0, 46.2]).iter().all(Option::is_none));
        // Every frame long, or one a minute: neither.
        assert!(all(&(0..20).map(|i| f64::from(i) * 0.2).collect::<Vec<_>>()).iter().all(Option::is_none));
        assert!(all(&(0..20).map(|i| f64::from(i) * 60.0).collect::<Vec<_>>()).iter().all(Option::is_none));
    }

    #[test]
    fn a_mod_counts_only_inside_the_titles_threads() {
        let windows = |module: &str| module.eq_ignore_ascii_case("ntdll.dll") || module.eq_ignore_ascii_case("KERNEL32.DLL");
        let dump = "1 \"main\" GTA6.exe+0x10 | ntdll.dll+0x1 | ViceHook.dll+0x4 | larp-image-b99f876b74d4a77f.dll+0x4504480 | KERNEL32.DLL+0x2\n\
                    2 \"\" homestead.dll+0x18 | ntdll.dll+0x166 | homestead.dll+0x18b30a\n\
                    3 \"x\" GTA6.exe+0x1 | 0x7ff712345678 | larp-image-b99f876b74d4a77f.dll+0x1\n\n";
        let found = inside(dump, "gta6.exe", &windows);
        assert_eq!(found.iter().map(String::as_str).collect::<Vec<_>>(), ["ViceHook.dll"]);
        let dump = dump.replace("| ViceHook.dll", "| EnhancedGore.asi+0x22 | ViceHook.dll");
        assert_eq!(inside(&dump, "gta6.exe", &windows).into_iter().collect::<Vec<_>>(), ["EnhancedGore.asi", "ViceHook.dll"]);
        assert!(inside("", "a", &windows).is_empty());
    }

    #[test]
    fn windows_files_are_known_by_where_they_lie() {
        assert!(of_windows("ntdll.dll") && of_windows("KERNEL32.DLL"));
        assert!(!of_windows("no-such-mod.asi"));
    }
}
