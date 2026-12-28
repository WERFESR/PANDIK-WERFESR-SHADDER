//! The game under the names mods know it by.
//!
//! In the console version of the port the game is a library of its own, `larp-image-<build>.dll`, mapped beside the port's program, and some mods ask
//! Windows for it by that name (`GetModuleHandleW`). Here it is the program itself, so Windows says "no such module" and the mod stays off, although
//! everything it looks for is there: the same build, at the same places. So the answer to that one question is put right, and only for the files of
//! the mods folders: when Windows has loaded one and before anything of it runs (`LdrRegisterDllNotification`), the places through which it calls the
//! four functions are filled with ours. They ask Windows first; only if that knows no such module and the name is that of this build, they answer with
//! the program.
//!
//! Many mods also look whether what they found is their build of the game, by the date and the size in its headers. The date is the console version's;
//! the size is larger here, by the sections this program adds at its end, and such a mod takes the program for another game and stays off. So the
//! headers in memory say the console version's size ([`console_size`]). Windows has read them by then and keeps the true size elsewhere.
//!
//! `LARP_MODS_NAMES=0` leaves it all as it is.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GetModuleFileNameA, GetModuleFileNameW, GetModuleHandleA, GetModuleHandleExA, GetModuleHandleExW, GetModuleHandleW, GetProcAddress,
};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

/// The mods folders, in small letters and with a separator at the end.
static FOLDERS: OnceLock<Vec<String>> = OnceLock::new();
/// The game's program in memory.
static GAME: AtomicUsize = AtomicUsize::new(0);
/// Whether it is noted who asks where the program lies (only a check asks for it).
static NOTES: AtomicBool = AtomicBool::new(false);
/// What there is to say. (Windows' lock on libraries is held while it is found out: it is written down later, by [`say`].)
static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn note(line: String) {
    let mut said = SAID.lock().unwrap_or_else(PoisonError::into_inner);
    if said.len() < 200 && !said.contains(&line) {
        said.push(line);
    }
}

/// Writes down what was found since the last time.
pub(super) fn say() {
    let lines = std::mem::take(&mut *SAID.lock().unwrap_or_else(PoisonError::into_inner));
    for line in lines {
        tracing::info!("mods: {line}");
    }
}

/// Whether `asked` (a file's name, with or without a folder) is one the game goes by where it is a library of its own. `build`: the first sixteen
/// digits of this build's hash; the name of another build is none of ours.
fn names_the_game(asked: &str, build: &str) -> bool {
    let name = asked.rsplit(['\\', '/']).next().unwrap_or(asked).to_ascii_lowercase();
    if name == "game_scarlett_master.exe" {
        return true;
    }
    let bare = name.strip_suffix(".dll").unwrap_or(&name);
    ["larp-image-", "victory-image-", "darner-image-"].iter().any(|kind| bare.strip_prefix(kind) == Some(build))
}

fn ours(asked: &str) -> Option<HMODULE> {
    let game = GAME.load(Ordering::Relaxed);
    (game != 0 && names_the_game(asked, &crate::title::BUILD[..16])).then(|| {
        note(format!("one asked for {asked}: it was given the game's program"));
        game as HMODULE
    })
}

/// The text at `at`, up to a length no name has.
unsafe fn wide(at: *const u16) -> Option<String> {
    if at.is_null() {
        return None;
    }
    // SAFETY: a text with an end, as the caller of Windows' function has to give it.
    let len = (0..1024).find(|&i| unsafe { *at.add(i) } == 0)?;
    // SAFETY: so many were just read.
    Some(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(at, len) }))
}

unsafe fn narrow(at: *const u8) -> Option<String> {
    if at.is_null() {
        return None;
    }
    // SAFETY: as in `wide`.
    let len = (0..1024).find(|&i| unsafe { *at.add(i) } == 0)?;
    // SAFETY: so many were just read.
    Some(String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(at, len) }).into_owned())
}

unsafe extern "system" fn handle_w(name: *const u16) -> HMODULE {
    // SAFETY: the caller's own arguments.
    let found = unsafe { GetModuleHandleW(name) };
    if !found.is_null() || name.is_null() {
        return found;
    }
    // SAFETY: a name as Windows wants it.
    unsafe { wide(name) }.and_then(|name| ours(&name)).unwrap_or(found)
}

unsafe extern "system" fn handle_a(name: *const u8) -> HMODULE {
    // SAFETY: the caller's own arguments.
    let found = unsafe { GetModuleHandleA(name) };
    if !found.is_null() || name.is_null() {
        return found;
    }
    // SAFETY: a name as Windows wants it.
    unsafe { narrow(name) }.and_then(|name| ours(&name)).unwrap_or(found)
}

unsafe extern "system" fn handle_ex_w(flags: u32, name: *const u16, to: *mut HMODULE) -> i32 {
    // SAFETY: the caller's own arguments.
    let found = unsafe { GetModuleHandleExW(flags, name, to) };
    if found != 0 || to.is_null() || flags & GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS != 0 {
        return found;
    }
    // SAFETY: without that flag it is a name; `to` was just given to Windows as a place for the answer.
    unsafe { wide(name).and_then(|name| ours(&name)).map_or(found, |game| { *to = game; 1 }) }
}

unsafe extern "system" fn handle_ex_a(flags: u32, name: *const u8, to: *mut HMODULE) -> i32 {
    // SAFETY: the caller's own arguments.
    let found = unsafe { GetModuleHandleExA(flags, name, to) };
    if found != 0 || to.is_null() || flags & GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS != 0 {
        return found;
    }
    // SAFETY: as in `handle_ex_w`.
    unsafe { narrow(name).and_then(|name| ours(&name)).map_or(found, |game| { *to = game; 1 }) }
}

unsafe extern "system" fn file_name_w(module: HMODULE, to: *mut u16, room: u32) -> u32 {
    if module.is_null() || module as usize == GAME.load(Ordering::Relaxed) {
        note("one asked where the program lies (it lies in another folder than the port's)".into());
    }
    // SAFETY: the caller's own arguments.
    unsafe { GetModuleFileNameW(module, to, room) }
}

unsafe extern "system" fn file_name_a(module: HMODULE, to: *mut u8, room: u32) -> u32 {
    if module.is_null() || module as usize == GAME.load(Ordering::Relaxed) {
        note("one asked where the program lies (it lies in another folder than the port's)".into());
    }
    // SAFETY: the caller's own arguments.
    unsafe { GetModuleFileNameA(module, to, room) }
}

/// Ours in the place of `name`.
fn instead(name: &[u8], notes: bool) -> Option<usize> {
    Some(match name {
        b"GetModuleHandleW" => handle_w as *const () as usize,
        b"GetModuleHandleA" => handle_a as *const () as usize,
        b"GetModuleHandleExW" => handle_ex_w as *const () as usize,
        b"GetModuleHandleExA" => handle_ex_a as *const () as usize,
        b"GetModuleFileNameW" if notes => file_name_w as *const () as usize,
        b"GetModuleFileNameA" if notes => file_name_a as *const () as usize,
        _ => return None,
    })
}

/// Where in a library, as Windows maps it (`image`), the addresses of the functions stand that `want` takes: the offset, and what goes there. Reads
/// nothing outside `image`; a library whose tables do not hold together has none.
fn places(image: &[u8], want: impl Fn(&[u8]) -> Option<usize>) -> Vec<(usize, usize)> {
    let u16_at = |at: usize| Some(u16::from_le_bytes(image.get(at..at.checked_add(2)?)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(image.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize);
    let u64_at = |at: usize| Some(u64::from_le_bytes(image.get(at..at.checked_add(8)?)?.try_into().ok()?));
    let text_at = |at: usize| Some(&image[at..at + image.get(at..)?.iter().take(256).position(|&byte| byte == 0)?]);
    let mut found = Vec::new();
    let table = (|| {
        let pe = u32_at(0x3c)?;
        // ("PE", for 64 bits, and with a table of what it imports.)
        (image.get(pe..pe + 4)? == b"PE\0\0" && u16_at(pe + 24)? == 0x20b && u32_at(pe + 24 + 108)? > 1).then_some(())?;
        u32_at(pe + 24 + 112 + 8).filter(|&at| at != 0)
    })();
    let Some(table) = table else { return found };
    for library in 0..1024 {
        let entry = table + library * 20;
        let (Some(names), Some(called), Some(addresses)) = (u32_at(entry), u32_at(entry + 12), u32_at(entry + 16)) else { break };
        if called == 0 || addresses == 0 {
            break;
        }
        let from = text_at(called).unwrap_or_default().to_ascii_lowercase();
        // (Without the names beside them the addresses do not say whose they are.)
        if names == 0 || !(from.starts_with(b"kernel32") || from.starts_with(b"kernelbase") || from.starts_with(b"api-ms-win-core-libraryloader")) {
            continue;
        }
        for i in 0..8192 {
            let Some(name) = u64_at(names + i * 8).filter(|&name| name != 0) else { break };
            if name >> 63 == 0
                && let Some(name) = text_at(name as usize & 0x7fff_ffff).and_then(|_| text_at((name as usize & 0x7fff_ffff) + 2))
                && let Some(ours) = want(name)
                && image.len() >= addresses + i * 8 + 8
            {
                found.push((addresses + i * 8, ours));
            }
        }
    }
    found
}

/// Fills in ours in a library at `base`, of so many bytes.
unsafe fn fill(base: usize, size: usize, notes: bool) -> usize {
    // SAFETY: a library Windows has just mapped, with its headers and tables readable; none of its code has run.
    let places = places(unsafe { std::slice::from_raw_parts(base as *const u8, size) }, |name| instead(name, notes));
    let mut filled = 0;
    for &(at, ours) in &places {
        let place = (base + at) as *mut usize;
        let mut was = 0;
        // SAFETY: eight bytes inside the library, which are given back the protection they had.
        unsafe {
            if VirtualProtect(place.cast(), 8, PAGE_READWRITE, &mut was) != 0 {
                place.write_unaligned(ours);
                VirtualProtect(place.cast(), 8, was, &mut was);
                filled += 1;
            }
        }
    }
    filled
}

/// Where the headers of the game's program (`head`: its first page) say how large it is, and what they say in the console version: the place where the
/// first section begins that only this version has. None if there is no such section, or if it is not after all the console's.
fn console_size(head: &[u8]) -> Option<(usize, u32)> {
    let u32_at = |at: usize| Some(u32::from_le_bytes(head.get(at..at.checked_add(4)?)?.try_into().ok()?));
    let u16_at = |at: usize| Some(usize::from(u16::from_le_bytes(head.get(at..at.checked_add(2)?)?.try_into().ok()?)));
    let pe = u32_at(0x3c)? as usize;
    (head.get(pe..pe.checked_add(4)?)? == b"PE\0\0" && u16_at(pe + 24)? == 0x20b).then_some(())?;
    let (count, sections) = (u16_at(pe + 6)?, pe + 24 + u16_at(pe + 20)?);
    let all = (0..count).map(|n| Some((head.get(sections + n * 40..sections + n * 40 + 8)?, u32_at(sections + n * 40 + 12)?))).collect::<Option<Vec<_>>>()?;
    let ours = all.iter().position(|(name, _)| *name == crate::system::program::DATA)?;
    let size = all[ours].1;
    (all[..ours].iter().all(|&(_, at)| at < size) && all[ours..].iter().all(|&(_, at)| at >= size) && u32_at(pe + 0x50)? > size).then_some((pe + 0x50, size))
}

/// Lets the headers of the game's program at `game` say the size of the console version.
pub(crate) fn say_the_consoles_size(game: usize) {
    // SAFETY: the program's first page, which Windows maps readable and nothing changes.
    let Some((at, size)) = console_size(unsafe { std::slice::from_raw_parts(game as *const u8, 4096) }) else {
        tracing::warn!("mods: the game's program has no sections of ours; mods that look at its size may stay off");
        return;
    };
    let place = (game + at) as *mut u32;
    let mut was = 0;
    // SAFETY: four bytes in that page, which is given back the protection it had.
    unsafe {
        if VirtualProtect(place.cast(), 4, PAGE_READWRITE, &mut was) == 0 {
            tracing::warn!("mods: the game's headers cannot be changed; mods that look at its size may stay off");
            return;
        }
        place.write_unaligned(size);
        VirtualProtect(place.cast(), 4, was, &mut was);
    }
    tracing::info!("mods: the game's headers say the console version's size ({size:#x})");
}

#[repr(C)]
struct Text {
    bytes: u16,
    room: u16,
    at: *const u16,
}

/// What Windows tells of a library it has loaded.
#[repr(C)]
struct Loaded {
    flags: u32,
    full: *const Text,
    base_name: *const Text,
    base: usize,
    size: u32,
}

fn is_a_mod(path: &str, folders: &[String]) -> bool {
    let path = path.to_ascii_lowercase().replace('/', "\\");
    let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
    folders.iter().any(|folder| path.starts_with(folder.as_str()))
}

unsafe extern "system" fn told(why: u32, of: *const Loaded, _: *mut std::ffi::c_void) {
    const LOADED: u32 = 1;
    if why != LOADED || of.is_null() {
        return;
    }
    // (A panic must not go through Windows' own code.)
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: what Windows says is there while this runs: `LDR_DLL_LOADED_NOTIFICATION_DATA`.
        let of = unsafe { &*of };
        // SAFETY: a counted text of Windows'.
        let Some(full) = (unsafe { of.full.as_ref() }).filter(|text| !text.at.is_null()) else { return };
        // SAFETY: so many bytes of it are there.
        let path = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(full.at, usize::from(full.bytes) / 2) });
        if FOLDERS.get().is_some_and(|folders| is_a_mod(&path, folders)) {
            // SAFETY: the library this is told of, before its first own instruction.
            unsafe { fill(of.base, of.size as usize, NOTES.load(Ordering::Relaxed)) };
        }
    });
}

/// From now on every library out of `folders` finds the game's program (at `game`) by its other names too. `notes`: say also who asks where it lies.
pub(super) fn begin(folders: &[PathBuf], game: usize, notes: bool) {
    if std::env::var("LARP_MODS_NAMES").is_ok_and(|v| v.trim() == "0") || GAME.swap(game, Ordering::Relaxed) != 0 {
        return;
    }
    say_the_consoles_size(game);
    NOTES.store(notes, Ordering::Relaxed);
    let _ = FOLDERS.set(folders.iter().map(|folder| said(folder)).collect());
    type Register = unsafe extern "system" fn(u32, unsafe extern "system" fn(u32, *const Loaded, *mut std::ffi::c_void), *mut std::ffi::c_void, *mut *mut std::ffi::c_void) -> i32;
    // SAFETY: a documented function of `ntdll.dll`, which every process has, with its documented arguments; `told` stays for the process.
    let failed = unsafe {
        let ntdll = GetModuleHandleW(windows_sys::core::w!("ntdll.dll"));
        match GetProcAddress(ntdll, windows_sys::core::s!("LdrRegisterDllNotification")) {
            Some(register) => {
                let mut cookie = std::ptr::null_mut();
                std::mem::transmute::<unsafe extern "system" fn() -> isize, Register>(register)(0, told, std::ptr::null_mut(), &mut cookie) < 0
            }
            None => true,
        }
    };
    if failed {
        tracing::warn!("mods: Windows does not say when it loads a library; mods that look for the game by its console name stay off");
    }
}

fn said(folder: &Path) -> String {
    let full = std::path::absolute(folder).unwrap_or_else(|_| folder.to_owned());
    format!("{}\\", full.to_string_lossy().to_ascii_lowercase().replace('/', "\\").trim_end_matches('\\'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_builds_names_are_the_games() {
        let build = "b99f876b74d4a77f";
        for name in ["larp-image-b99f876b74d4a77f.dll", r"C:\x\LARP-IMAGE-B99F876B74D4A77F.DLL", "darner-image-b99f876b74d4a77f", "game_scarlett_master.exe"] {
            assert!(names_the_game(name, build), "{name}");
        }
        for name in ["larp-image-0123456789abcdef.dll", "larp-image-.dll", "larp-image-b99f876b74d4a77f0.dll", "kernel32.dll", "ViceHook.dll", "", "game_scarlett_master.dll"] {
            assert!(!names_the_game(name, build), "{name}");
        }
        assert_eq!(build, &crate::title::BUILD[..16]);
    }

    #[test]
    fn a_mod_is_what_lies_in_a_mods_folder() {
        let folders = [said(Path::new(r"D:\gta 6\paket\bin\mods")), said(Path::new(r"D:\x\mods\"))];
        assert!(is_a_mod(r"d:\GTA 6\paket\bin\Mods\ViceHook.dll", &folders) && is_a_mod(r"\\?\D:\x\mods\sub\a.asi", &folders));
        assert!(!is_a_mod(r"D:\x\mods2\a.dll", &folders) && !is_a_mod(r"C:\Windows\System32\kernel32.dll", &folders));
    }

    /// This test's own program is one Windows has mapped: what it imports is found in it, and a broken one is not read past its end.
    #[test]
    fn the_places_of_what_a_library_imports_are_found() {
        // SAFETY: this program, as Windows has mapped it.
        let image = unsafe {
            let base = GetModuleHandleW(std::ptr::null()) as usize;
            let pe = base + *((base + 0x3c) as *const u32) as usize;
            std::slice::from_raw_parts(base as *const u8, *((pe + 24 + 56) as *const u32) as usize)
        };
        let found = places(image, |name| (name == b"GetModuleHandleW").then_some(7));
        assert_eq!(found.len(), 1);
        // SAFETY: the address that stands there is the function's.
        let there = unsafe { *(image.as_ptr().add(found[0].0) as *const usize) };
        assert_eq!(there, GetModuleHandleW as *const () as usize);
        for cut in [0, 0x40, 0x200, 0x1000, found[0].0] {
            assert!(places(&image[..cut], |name| (name == b"GetModuleHandleW").then_some(7)).is_empty());
        }
    }

    #[test]
    fn the_consoles_size_ends_where_our_sections_begin() {
        let head = |sections: &[(&[u8; 8], u32)], size: u32| {
            let mut head = vec![0u8; 4096];
            let mut put = |at: usize, bytes: &[u8]| head[at..at + bytes.len()].copy_from_slice(bytes);
            put(0x3c, &0x80u32.to_le_bytes());
            put(0x80, b"PE\0\0");
            put(0x86, &(sections.len() as u16).to_le_bytes());
            put(0x94, &0xf0u16.to_le_bytes());
            put(0x98, &0x20bu16.to_le_bytes());
            put(0xd0, &size.to_le_bytes());
            for (n, (name, at)) in sections.iter().enumerate() {
                put(0x188 + n * 40, *name);
                put(0x188 + n * 40 + 12, &at.to_le_bytes());
            }
            head
        };
        let (text, ours, more) = (b".text\0\0\0", crate::system::program::DATA, b".pctext\0");
        let made = head(&[(text, 0x1000), (ours, 0xb06d000), (more, 0xb072000)], 0xb073000);
        assert_eq!(console_size(&made), Some((0xd0, 0xb06d000)));
        // The console's own, one that says so already, one whose sections stand otherwise, and broken ones.
        assert_eq!(console_size(&head(&[(text, 0x1000)], 0xb06d000)), None);
        assert_eq!(console_size(&head(&[(text, 0x1000), (ours, 0xb06d000)], 0xb06d000)), None);
        assert_eq!(console_size(&head(&[(ours, 0x1000), (text, 0x2000), (more, 0x800)], 0x3000)), None);
        assert!(console_size(&made[..0x190]).is_none() && console_size(&[]).is_none());
    }

    #[test]
    fn the_program_is_given_only_for_a_name_windows_does_not_know() {
        let before = GAME.swap(0x1234_0000, Ordering::Relaxed);
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
        // SAFETY: texts with an end, and room for an answer.
        unsafe {
            assert_eq!(handle_w(wide("kernel32.dll").as_ptr()), GetModuleHandleW(windows_sys::core::w!("kernel32.dll")));
            assert_eq!(handle_w(std::ptr::null()), GetModuleHandleW(std::ptr::null()));
            assert_eq!(handle_w(wide("larp-image-b99f876b74d4a77f.dll").as_ptr()) as usize, 0x1234_0000);
            assert_eq!(handle_a(c"larp-image-b99f876b74d4a77f.dll".as_ptr().cast()) as usize, 0x1234_0000);
            assert!(handle_w(wide("no-such-thing.dll").as_ptr()).is_null());
            let mut to: HMODULE = std::ptr::null_mut();
            assert_eq!(handle_ex_w(0, wide("larp-image-b99f876b74d4a77f.dll").as_ptr(), &mut to), 1);
            assert_eq!(to as usize, 0x1234_0000);
            // (An address is no name.)
            assert_eq!(handle_ex_w(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, 16 as *const u16, &mut to), 0);
        }
        GAME.store(before, Ordering::Relaxed);
    }
}
