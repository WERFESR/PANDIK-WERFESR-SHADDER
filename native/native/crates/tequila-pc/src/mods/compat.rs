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
//! And many keep their pictures, sounds, lists and what the player reached in folders they find from the program's: `mods\Name` one above it, if the
//! program lies in a folder `bin` as the port's does, or else beside it. This program lies elsewhere, so they found nothing there, wrote themselves empty
//! folders and ran on what is left without any of it. So a mod that asks where the program lies is told where the port's lies ([`programs_name`]): the
//! folder over the mods folder that `LARP_MODS_DIR` names. What a mod wrote beside this program before that is taken along ([`bring_over`]).
//!
//! A plugin host may load a copy of a plugin from a folder of its own (ViceHook does, so that a plugin's file can be replaced while the game runs), so
//! every `.asi` is a mod, wherever it lies.
//!
//! One mod looks whether the game's lock is the game's own before it does anything with the phone ([`ONLY_CALLED`]).
//!
//! `LARP_MODS_NAMES=0` leaves it all as it is.
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, HANDLE, HMODULE, SetLastError};
use windows_sys::Win32::Globalization::{CP_ACP, WideCharToMultiByte};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GetModuleFileNameA, GetModuleFileNameW, GetModuleHandleA, GetModuleHandleExA, GetModuleHandleExW, GetModuleHandleW, GetProcAddress,
};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// Functions of the game's that a mod (its file's name) calls and never changes, and by whose first bytes it decides whether it knows the game. Another mod
/// may have put a jump there by then, which goes on to the function: which of the two comes first is a matter of milliseconds, and with it whether the first
/// one works. (Homestead's app on the phone, and TAMED, which watches who holds the lock: seen in the player's logs of 2026-12-28 and 29.) So that mod reads
/// them as they were before any mod.
const ONLY_CALLED: &[(&str, &[usize])] = &[("homestead.dll", &[0x4B40, 0x4D9_DAB0])];
/// So many bytes of each are kept.
const KEPT: usize = 64;

/// [`ONLY_CALLED`] as they were: where each lies in memory, and its first bytes.
static AS_THEY_WERE: OnceLock<Vec<(usize, [u8; KEPT])>> = OnceLock::new();
/// The program's name as mods are told it, with the zero at its end. None: they are told the truth.
static PROGRAM: OnceLock<Option<Vec<u16>>> = OnceLock::new();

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

/// The program's name for mods, without the zero, if the question is for the program (and not for the mod's own file, or another library's).
fn programs(module: HMODULE) -> Option<&'static [u16]> {
    if !module.is_null() {
        return None;
    }
    let name = PROGRAM.get()?.as_deref()?;
    if NOTES.load(Ordering::Relaxed) {
        note(format!("one asked where the program lies: it was told {}", String::from_utf16_lossy(&name[..name.len() - 1])));
    }
    Some(&name[..name.len() - 1])
}

/// Hands out `name` as Windows does: with a zero, or cut off where the room ends, and with its word that the room was too small.
unsafe fn hand<T: Copy + Default>(name: &[T], to: *mut T, room: u32) -> u32 {
    if to.is_null() || room == 0 {
        // SAFETY: a thread's own number.
        unsafe { SetLastError(ERROR_INSUFFICIENT_BUFFER) };
        return 0;
    }
    let fits = name.len().min(room as usize - 1);
    // SAFETY: the caller has room for so many; one is kept for the zero.
    unsafe {
        to.copy_from_nonoverlapping(name.as_ptr(), fits);
        to.add(fits).write(T::default());
        if fits < name.len() {
            SetLastError(ERROR_INSUFFICIENT_BUFFER);
            return room;
        }
    }
    fits as u32
}

unsafe extern "system" fn file_name_w(module: HMODULE, to: *mut u16, room: u32) -> u32 {
    match programs(module) {
        // SAFETY: the caller's own room.
        Some(name) => unsafe { hand(name, to, room) },
        // SAFETY: the caller's own arguments.
        None => unsafe { GetModuleFileNameW(module, to, room) },
    }
}

unsafe extern "system" fn file_name_a(module: HMODULE, to: *mut u8, room: u32) -> u32 {
    let Some(name) = programs(module) else {
        // SAFETY: the caller's own arguments.
        return unsafe { GetModuleFileNameA(module, to, room) };
    };
    let mut bytes = vec![0u8; name.len() * 4 + 1];
    // SAFETY: a text and room for it, of the lengths given; and the caller's own room.
    unsafe {
        let len = WideCharToMultiByte(CP_ACP, 0, name.as_ptr(), name.len() as i32, bytes.as_mut_ptr(), bytes.len() as i32, std::ptr::null(), std::ptr::null_mut());
        hand(&bytes[..usize::try_from(len).unwrap_or(0)], to, room)
    }
}

/// `read`: what a mod just read of memory from `from` on. Where that is of a function that was changed since, it is given what stood there before.
fn as_it_was(kept: &[(usize, [u8; KEPT])], from: usize, read: &mut [u8]) {
    for (at, was) in kept {
        let (begin, end) = (from.max(*at), (from + read.len()).min(at + KEPT));
        if begin < end {
            read[begin - from..end - from].copy_from_slice(&was[begin - at..end - at]);
        }
    }
}

unsafe extern "system" fn read_memory(process: HANDLE, from: *const std::ffi::c_void, to: *mut std::ffi::c_void, bytes: usize, done: *mut usize) -> i32 {
    // SAFETY: the caller's own arguments.
    let read = unsafe { ReadProcessMemory(process, from, to, bytes, done) };
    // SAFETY: a number that stands for this process.
    if read != 0 && process == unsafe { GetCurrentProcess() } && let Some(kept) = AS_THEY_WERE.get() {
        // SAFETY: Windows has just written so many bytes there.
        as_it_was(kept, from as usize, unsafe { std::slice::from_raw_parts_mut(to.cast(), bytes) });
    }
    read
}

/// Whether the mod in the file `path` is one of [`ONLY_CALLED`].
fn only_calls(path: &str) -> bool {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    ONLY_CALLED.iter().any(|(of, _)| name.eq_ignore_ascii_case(of))
}

/// Ours in the place of `name`. `reads`: the reads of memory too.
fn instead(name: &[u8], reads: bool) -> Option<usize> {
    Some(match name {
        b"GetModuleHandleW" => handle_w as *const () as usize,
        b"GetModuleHandleA" => handle_a as *const () as usize,
        b"GetModuleHandleExW" => handle_ex_w as *const () as usize,
        b"GetModuleHandleExA" => handle_ex_a as *const () as usize,
        b"GetModuleFileNameW" => file_name_w as *const () as usize,
        b"GetModuleFileNameA" => file_name_a as *const () as usize,
        b"ReadProcessMemory" if reads => read_memory as *const () as usize,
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

/// Fills in ours in a library at `base`, of so many bytes. `reads`: see [`instead`].
unsafe fn fill(base: usize, size: usize, reads: bool) -> usize {
    // SAFETY: a library Windows has just mapped, with its headers and tables readable; none of its code has run.
    let places = places(unsafe { std::slice::from_raw_parts(base as *const u8, size) }, |name| instead(name, reads));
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
    path.ends_with(".asi") || folders.iter().any(|folder| path.starts_with(folder.as_str()))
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
            unsafe { fill(of.base, of.size as usize, only_calls(&path)) };
        }
    });
}

/// The program's name that mods are told, by the mods folder `named` (`LARP_MODS_DIR`, which the launcher sets to the port's): the port's program in the folder
/// over it, or if that is not there this one's file name there. None if nothing is named, or if this program (`own`) lies there anyway.
fn programs_name(named: Option<&Path>, own: Option<&Path>, there: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let (over, own) = (named?.parent()?, own?);
    if !over.is_absolute() || Some(over) == own.parent() {
        return None;
    }
    let ports = over.join("GTA6.exe");
    Some(if there(&ports) { ports } else { over.join(own.file_name()?) })
}

/// Copies the folders in `from` that `to` has not, with all in them. How many it were. (A player's own things: nothing is moved, nothing written over.)
fn bring_over(from: &Path, to: &Path) -> std::io::Result<usize> {
    fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let (kind, to) = (entry.file_type()?, to.join(entry.file_name()));
            if kind.is_dir() {
                copy(&entry.path(), &to)?;
            } else if kind.is_file() {
                std::fs::copy(entry.path(), to)?;
            }
        }
        Ok(())
    }
    let mut brought = 0;
    let Ok(entries) = std::fs::read_dir(from) else { return Ok(0) };
    for entry in entries {
        let entry = entry?;
        let there = to.join(entry.file_name());
        // (`disabled` is the mod manager's: what lies in it are no mod's things.)
        if entry.file_type()?.is_dir() && !entry.file_name().eq_ignore_ascii_case(larp_modman::DISABLED_DIR) && !there.exists() {
            copy(&entry.path(), &there)?;
            brought += 1;
        }
    }
    Ok(brought)
}

/// Where a mod looks for its folder when the program lies at `program`, as the mods do it: beside the program, or one above a folder `bin`.
fn mods_things(program: &Path) -> Option<PathBuf> {
    let beside = program.parent()?;
    let over = beside.file_name().filter(|name| name.eq_ignore_ascii_case("bin")).and_then(|_| beside.parent());
    Some(over.unwrap_or(beside).join("mods"))
}

/// Finds out what mods are told of where the program lies, and takes along what they wrote where it lay before.
fn tell_the_ports_place() {
    let named = std::env::var_os("LARP_MODS_DIR").filter(|dir| !dir.is_empty()).map(PathBuf::from).filter(|dir| dir.is_dir());
    let own = std::env::current_exe().ok();
    let told = programs_name(named.as_deref(), own.as_deref(), Path::is_file);
    if let Some(told) = &told {
        tracing::info!("mods: they are told that the program lies at {}, where the port's does", told.display());
        if let (Some(from), Some(to)) = (own.as_deref().and_then(mods_things), mods_things(told)) && from != to {
            match bring_over(&from, &to) {
                Ok(0) => {}
                Ok(brought) => tracing::info!("mods: {brought} folders of theirs copied from {} to {}", from.display(), to.display()),
                Err(why) => tracing::warn!("mods: their folders could not all be copied from {} to {}: {why}", from.display(), to.display()),
            }
        }
    }
    let _ = PROGRAM.set(told.map(|told| told.as_os_str().encode_wide().chain([0]).collect()));
}

/// From now on every library out of `folders` finds the game's program (at `game`) by its other names too. `notes`: say also who asks where it lies.
pub(super) fn begin(folders: &[PathBuf], game: usize, notes: bool) {
    if std::env::var("LARP_MODS_NAMES").is_ok_and(|v| v.trim() == "0") || GAME.swap(game, Ordering::Relaxed) != 0 {
        return;
    }
    say_the_consoles_size(game);
    tell_the_ports_place();
    // SAFETY: the game's own instructions, which stay readable; no mod is loaded yet.
    let first = |rva: &usize| (game + rva, unsafe { *((game + rva) as *const [u8; KEPT]) });
    let _ = AS_THEY_WERE.set(ONLY_CALLED.iter().flat_map(|(_, functions)| functions.iter().map(first)).collect());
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
        // The copy a plugin host makes.
        assert!(is_a_mod(r"C:\Users\x\AppData\Local\Temp\ViceHook\4076-1\TAMED.asi", &folders));
        assert!(only_calls(r"D:\gta 6\paket\bin\mods\Homestead.dll") && !only_calls(r"D:\gta 6\paket\bin\mods\TAMED.asi") && !only_calls(""));
    }

    #[test]
    fn mods_are_told_where_the_ports_program_lies() {
        let own = Path::new(r"D:\p\bin-native\native\tequila.exe");
        let named = Some(Path::new(r"D:\p\bin\mods"));
        assert_eq!(programs_name(named, Some(own), |_| true), Some(PathBuf::from(r"D:\p\bin\GTA6.exe")));
        assert_eq!(programs_name(named, Some(own), |_| false), Some(PathBuf::from(r"D:\p\bin\tequila.exe")));
        // Nothing named, a folder that is no whole path, and the program's own: the truth.
        assert_eq!(programs_name(None, Some(own), |_| true), None);
        assert_eq!(programs_name(Some(Path::new("mods")), Some(own), |_| true), None);
        assert_eq!(programs_name(Some(Path::new(r"D:\p\bin-native\native\mods")), Some(own), |_| true), None);
        // Where the mods look then, by their own rule.
        assert_eq!(mods_things(Path::new(r"D:\p\bin\GTA6.exe")), Some(PathBuf::from(r"D:\p\mods")));
        assert_eq!(mods_things(own), Some(PathBuf::from(r"D:\p\bin-native\native\mods")));
    }

    #[test]
    fn a_name_is_handed_out_as_windows_does() {
        let name: Vec<u16> = "D:\\p\\bin\\GTA6.exe".encode_utf16().collect();
        let len = name.len();
        let ask = |room: u32| {
            let mut to = vec![7u16; 64];
            // SAFETY: room for more than is asked for.
            let (said, why) = unsafe {
                SetLastError(0);
                (hand(&name, to.as_mut_ptr(), room), windows_sys::Win32::Foundation::GetLastError())
            };
            (said, why, to)
        };
        let (said, why, to) = ask(64);
        assert_eq!((said as usize, why, &to[..len], to[len], to[len + 1]), (len, 0, &name[..], 0, 7));
        // Just enough, one too few, and none at all.
        assert_eq!((ask(len as u32 + 1).0 as usize, ask(len as u32 + 1).1), (len, 0));
        let (said, why, to) = ask(len as u32);
        assert_eq!((said as usize, why, &to[..len - 1], to[len - 1]), (len, ERROR_INSUFFICIENT_BUFFER, &name[..len - 1], 0));
        assert_eq!((ask(0).0, ask(0).1), (0, ERROR_INSUFFICIENT_BUFFER));
    }

    #[test]
    fn what_a_mod_wrote_elsewhere_is_copied_and_nothing_is_written_over() {
        let root = std::env::temp_dir().join(format!("tequila-mods-{}", std::process::id()));
        let (from, to) = (root.join("from"), root.join("to"));
        for dir in ["TAMED/ui", "FightClub", "disabled"] {
            std::fs::create_dir_all(from.join(dir)).unwrap();
        }
        std::fs::create_dir_all(to.join("FightClub")).unwrap();
        std::fs::write(from.join("TAMED/ui/a.txt"), "a").unwrap();
        std::fs::write(from.join("FightClub/record.ini"), "new").unwrap();
        std::fs::write(to.join("FightClub/record.ini"), "old").unwrap();
        std::fs::write(from.join("a.dll"), "x").unwrap();
        assert_eq!(bring_over(&from, &to).unwrap(), 1);
        assert_eq!(std::fs::read_to_string(to.join("TAMED/ui/a.txt")).unwrap(), "a");
        assert_eq!(std::fs::read_to_string(to.join("FightClub/record.ini")).unwrap(), "old");
        assert!(!to.join("disabled").exists() && !to.join("a.dll").exists() && from.join("TAMED/ui/a.txt").is_file());
        // The second time there is nothing to do, nor where there is no such folder.
        assert_eq!((bring_over(&from, &to).unwrap(), bring_over(&root.join("none"), &to).unwrap()), (0, 0));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_function_that_was_changed_is_read_as_it_was() {
        let kept = [(1000, [1u8; KEPT]), (5000, [2u8; KEPT])];
        let read = |from: usize, bytes: usize| {
            let mut read = vec![9u8; bytes];
            as_it_was(&kept, from, &mut read);
            read
        };
        assert_eq!(read(1000, 52), [1; 52]);
        assert_eq!(read(990, 20), [[9u8; 10], [1; 10]].concat());
        assert_eq!(read(1060, 8), [1, 1, 1, 1, 9, 9, 9, 9]);
        assert_eq!(read(5010, 4), [2; 4]);
        assert_eq!((read(2000, 4), read(1064, 2), read(998, 2)), (vec![9; 4], vec![9; 2], vec![9; 2]));
    }

    /// The whole way: a changed function of this process, asked for as that mod asks.
    #[test]
    fn a_mods_read_of_this_process_goes_through_windows() {
        let there = [5u8; 32];
        let mut to = [0u8; 32];
        let mut done = 0;
        // SAFETY: two places of our own.
        let read = unsafe { read_memory(GetCurrentProcess(), there.as_ptr().cast(), to.as_mut_ptr().cast(), 32, &mut done) };
        assert_eq!((read != 0, done, to), (true, 32, there));
        // SAFETY: Windows refuses what is not there.
        assert_eq!(unsafe { read_memory(GetCurrentProcess(), 8 as *const _, to.as_mut_ptr().cast(), 32, &mut done) }, 0);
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
