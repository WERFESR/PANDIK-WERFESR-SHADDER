//! WERFESR (opt-in, `LARP_DRIVER_CACHE_HOME`): where the NVIDIA driver keeps its shader cache for this
//! program.
//!
//! The driver maps its cache file (gigabytes for this title) from `%LOCALAPPDATA%\NVIDIA\DXCache`. Where that
//! folder is on a hard disk, making the device alone took 239 to 253 s (2026-12-23 and 24), and the pages the
//! pipelines' code lies in come back from it one by one during play, 10 ms each, with the driver's lock held.
//! The driver asks Windows for the folder (`SHGetKnownFolderPath`); for a program from the Store it asks for
//! `LocalLow` instead. This module answers that one question of that library, and of its part that maps the
//! files, with another folder. That
//! part also puts the path together itself (`userprofile` and `\appdata\local\NVIDIA\DXCache`), so the file
//! calls of both are given the other folder where they name that one. Nothing is moved, copied or deleted, and
//! no other program sees a difference.
//!
//! - `auto`: only where the driver's own folder is on a disk with moving parts: `LocalLow` or the folder
//!   beside the game's cache, whichever is on an SSD, one that holds a cache of this title's size first.
//! - a folder: that one, on whatever disk.
//!
//! A folder without room ([`ROOM`], [`ROOM_FILLED`]) is not taken.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDiskFreeSpaceExW, OPEN_EXISTING};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
use windows_sys::core::GUID;

/// Free bytes a disk must have for a cache made anew, and for one that is there already.
const ROOM: u64 = 5 << 30;
const ROOM_FILLED: u64 = 3 << 29;
/// A cache that holds a title of this size.
const FILLED: u64 = 1 << 30;

const LOCAL: GUID = GUID::from_u128(0xf1b32785_6fba_4fcf_9d55_7b8e7f157091);
const LOCAL_LOW: GUID = GUID::from_u128(0xa520a1a4_1780_4ff6_bd18_167343c5af16);

/// The folder the driver is told, and the function it had.
static HOME: OnceLock<Vec<u16>> = OnceLock::new();
static REAL: OnceLock<FolderPath> = OnceLock::new();

type FolderPath = unsafe extern "system" fn(*const GUID, u32, *mut c_void, *mut *mut u16) -> i32;

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemAlloc(bytes: usize) -> *mut c_void;
    fn CoTaskMemFree(at: *const c_void);
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetKnownFolderPath(id: *const GUID, flags: u32, token: *mut c_void, path: *mut *mut u16) -> i32;
}

pub(crate) fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    text.encode_wide().chain([0]).collect()
}

fn known(id: &GUID) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut at: *mut u16 = std::ptr::null_mut();
    // SAFETY: the call gives a terminated string of its own, which is freed once.
    unsafe {
        let ok = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut at) == 0;
        let path = (ok && !at.is_null()).then(|| {
            let len = (0..).take_while(|&i| *at.add(i) != 0).count();
            PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(at, len)))
        });
        CoTaskMemFree(at.cast());
        path
    }
}

/// `path` or the nearest folder above it that is there, behind links.
fn real(path: &Path) -> Option<PathBuf> {
    path.ancestors().find_map(|p| std::fs::canonicalize(p).ok())
}

/// The drive letter of a path as `canonicalize` gives it.
fn letter(path: &Path) -> Option<char> {
    use std::path::{Component, Prefix};
    match path.components().next()? {
        Component::Prefix(p) => match p.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => Some(d as char),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the disk a folder is on has moving parts; `None` if it does not say.
pub(crate) fn seeks(path: &Path) -> Option<bool> {
    const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002d_1400;
    const SEEK_PENALTY: u32 = 7;
    let name = wide(format!(r"\\.\{}:", letter(&real(path)?)?).as_ref());
    // SAFETY: a volume opened for its properties only (no access asked), closed again; buffers of the sizes given.
    unsafe {
        let volume = CreateFileW(name.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
        if volume == INVALID_HANDLE_VALUE {
            return None;
        }
        // STORAGE_PROPERTY_QUERY and DEVICE_SEEK_PENALTY_DESCRIPTOR.
        let ask = [SEEK_PENALTY, 0, 0];
        let (mut answer, mut got) = ([0u32; 3], 0u32);
        let ok = DeviceIoControl(volume, IOCTL_STORAGE_QUERY_PROPERTY, ask.as_ptr().cast(), 12, answer.as_mut_ptr().cast(), 12, &mut got, std::ptr::null_mut());
        CloseHandle(volume);
        (ok != 0 && got >= 9).then_some(answer[2] & 0xff != 0)
    }
}

/// [`seeks`] of the disk an open file really is on, asked of each drive once.
pub fn file_seeks(file: &std::fs::File) -> Option<bool> {
    use std::os::windows::{ffi::OsStringExt, io::AsRawHandle};
    static SAID: std::sync::Mutex<std::collections::BTreeMap<char, Option<bool>>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    let mut name = [0u16; 2048];
    // SAFETY: an open file and a buffer of the length given.
    let len = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW(file.as_raw_handle(), name.as_mut_ptr(), name.len() as u32, 0)
    } as usize;
    let path = PathBuf::from(std::ffi::OsString::from_wide(name.get(..len).filter(|n| !n.is_empty())?));
    let mut said = SAID.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    *said.entry(letter(&path)?).or_insert_with(|| seeks(&path))
}

pub(crate) fn free(path: &Path) -> u64 {
    let Some(at) = real(path) else { return 0 };
    let mut bytes = 0u64;
    // SAFETY: a terminated path and an integer to write.
    unsafe { GetDiskFreeSpaceExW(wide(at.as_os_str()).as_ptr(), &mut bytes, std::ptr::null_mut(), std::ptr::null_mut()) };
    bytes
}

fn cache_of(home: &Path) -> PathBuf {
    home.join("NVIDIA").join("DXCache")
}

/// The size of the largest cache file under `home`.
fn largest(home: &Path) -> u64 {
    let files = std::fs::read_dir(cache_of(home)).into_iter().flatten().flatten();
    files.filter(|f| f.path().extension().is_some_and(|e| e == "nvph")).filter_map(|f| Some(f.metadata().ok()?.len())).max().unwrap_or(0)
}

#[derive(Clone, Copy, Debug)]
struct Place {
    ssd: bool,
    free: u64,
    largest: u64,
}

impl Place {
    fn of(home: &Path) -> Self {
        Self { ssd: seeks(&cache_of(home)) == Some(false), free: free(&cache_of(home)), largest: largest(home) }
    }

    fn filled(&self) -> bool {
        self.largest >= FILLED
    }

    fn fits(&self) -> bool {
        self.free >= if self.filled() { ROOM_FILLED } else { ROOM }
    }
}

/// Which of `places` the driver gets when its own folder is slow: an SSD with room, one filled already first.
fn pick(places: &[Place]) -> Option<usize> {
    let good = |filled: bool| places.iter().position(|p| p.ssd && p.fits() && p.filled() == filled);
    good(true).or_else(|| good(false))
}

fn choose(asked: &str) -> Option<PathBuf> {
    if !matches!(asked, "auto" | "1") {
        let home = PathBuf::from(asked);
        let place = Place::of(&home);
        if !home.is_absolute() || !place.fits() {
            tracing::warn!(?place, "driver shader cache: the folder asked for is not absolute or its disk is too full; the driver's own is used");
            return None;
        }
        return Some(home);
    }
    let own = known(&LOCAL)?;
    if seeks(&cache_of(&own)) != Some(true) {
        tracing::info!("driver shader cache: its folder is not on a hard disk, left as it is (LARP_DRIVER_CACHE_HOME)");
        return None;
    }
    let beside = crate::pipeline::cache_folder().map(|p| p.join("driver"));
    let homes: Vec<PathBuf> = [known(&LOCAL_LOW), beside].into_iter().flatten().collect();
    let places: Vec<Place> = homes.iter().map(|h| Place::of(h)).collect();
    let picked = pick(&places);
    tracing::info!(?places, ?picked, "driver shader cache: its folder is on a hard disk (LARP_DRIVER_CACHE_HOME)");
    picked.map(|i| homes[i].clone())
}

/// The driver's `SHGetKnownFolderPath`.
unsafe extern "system" fn folder_path(id: *const GUID, flags: u32, token: *mut c_void, path: *mut *mut u16) -> i32 {
    // SAFETY: the caller's arguments as the system's function takes them; the string is made as that function
    // makes it, for the caller to free.
    unsafe {
        if let Some(home) = HOME.get()
            && !id.is_null()
            && !path.is_null()
            && ((*id).data1, (*id).data2, (*id).data3, (*id).data4) == (LOCAL.data1, LOCAL.data2, LOCAL.data3, LOCAL.data4)
        {
            let copy = CoTaskMemAlloc(home.len() * 2).cast::<u16>();
            if !copy.is_null() {
                std::ptr::copy_nonoverlapping(home.as_ptr(), copy, home.len());
                *path = copy;
                return 0;
            }
        }
        match REAL.get() {
            Some(real) => real(id, flags, token, path),
            None => SHGetKnownFolderPath(id, flags, token, path),
        }
    }
}

/// The import slots of the function `wanted` in the mapped 64-bit library at `base`.
///
/// # Safety
/// `base` is the start of a library the loader has mapped and that stays loaded during the call.
unsafe fn import_slots(base: usize, wanted: &[u8]) -> Vec<*mut usize> {
    let mut out = Vec::new();
    // SAFETY: the loader has checked the headers and mapped the whole image; the tables end with zero entries.
    unsafe {
        let u32_at = |at: usize| (at as *const u32).read_unaligned();
        let optional = base + u32_at(base + 0x3c) as usize + 24;
        if (optional as *const u16).read_unaligned() != 0x20b {
            return out;
        }
        let imports = u32_at(optional + 112 + 8) as usize;
        if imports == 0 {
            return out;
        }
        let mut one = base + imports;
        while u32_at(one + 12) != 0 {
            let names = match u32_at(one) as usize {
                0 => u32_at(one + 16) as usize,
                n => n,
            };
            let slots = u32_at(one + 16) as usize;
            for i in 0.. {
                let name = ((base + names) as *const u64).add(i).read();
                if name == 0 {
                    break;
                }
                // Not one by number.
                if name >> 63 == 0 {
                    let text = std::ffi::CStr::from_ptr((base + name as usize + 2) as *const _);
                    if text.to_bytes() == wanted {
                        out.push(((base + slots) as *mut usize).add(i));
                    }
                }
            }
            one += 20;
        }
    }
    out
}

/// The folder the driver puts together itself, below the user's own.
const OWN: &str = r"\appdata\local\nvidia\dxcache";

/// Where in `path` the driver's own folder ends, if the path is that folder or in it.
fn below(path: &[u16]) -> Option<usize> {
    let own: Vec<u16> = OWN.encode_utf16().collect();
    let same = |a: u16, b: u16| a == b || (a < 128 && (a as u8).to_ascii_lowercase() == b as u8);
    let at = path.windows(own.len()).position(|w| w.iter().zip(&own).all(|(&a, &b)| same(a, b)))? + own.len();
    path.get(at).is_none_or(|&c| c == u16::from(b'\\')).then_some(at)
}

/// The same place in our folder, terminated, for a path in the driver's own.
fn moved(path: &[u16]) -> Option<Vec<u16>> {
    let home = HOME.get()?;
    let at = below(path)?;
    let cache = r"\NVIDIA\DXCache".encode_utf16();
    Some(home[..home.len() - 1].iter().copied().chain(cache).chain(path[at..].iter().copied()).chain([0]).collect())
}

/// A path of a call, ours where it is in the driver's own folder.
struct Named<T>(*const T, Option<Vec<T>>);

impl<T> Named<T> {
    fn get(&self) -> *const T {
        self.1.as_ref().map_or(self.0, |p| p.as_ptr())
    }
}

/// # Safety
/// `path` is null or a terminated string.
unsafe fn named(path: *const u16) -> Named<u16> {
    // SAFETY: as above.
    let ours = (!path.is_null()).then(|| unsafe {
        let len = (0..).take_while(|&i| path.add(i).read_unaligned() != 0).count();
        moved(&(0..len).map(|i| path.add(i).read_unaligned()).collect::<Vec<_>>())
    });
    Named(path, ours.flatten())
}

/// The same for a call with narrow strings; a path that is not plain ASCII is left alone.
///
/// # Safety
/// `path` is null or a terminated string.
unsafe fn named_narrow(path: *const u8) -> Named<u8> {
    // SAFETY: as above.
    let ours = (!path.is_null()).then(|| unsafe {
        let text = std::ffi::CStr::from_ptr(path.cast()).to_bytes();
        let ours = moved(&text.iter().map(|&b| u16::from(b)).collect::<Vec<_>>())?;
        ours.iter().map(|&c| u8::try_from(c).ok().filter(u8::is_ascii)).collect::<Option<Vec<u8>>>()
    });
    Named(path, ours.flatten())
}

/// Windows' file functions as the driver calls them, with the path [`named`]. The last error is the call's own:
/// nothing but the release of our copy comes after it, which leaves it alone.
mod files {
    use super::{c_void, named, named_narrow};
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::Storage::FileSystem as fs;

    macro_rules! calls {
        ($($name:ident($named:ident, $path:ty $(, $arg:ident: $of:ty)*) -> $back:ty;)*) => {$(
            #[allow(non_snake_case)]
            pub(super) unsafe extern "system" fn $name(path: $path $(, $arg: $of)*) -> $back {
                // SAFETY: the caller's arguments as the function takes them; the path lives during the call.
                unsafe {
                    let path = $named(path);
                    fs::$name(path.get() $(, $arg as _)*)
                }
            }
        )*
        pub(super) fn all() -> Vec<(&'static str, usize)> {
            vec![$((stringify!($name), $name as *const () as usize)),*]
        }};
    }
    calls! {
        CreateFileW(named, *const u16, access: u32, share: u32, security: *const c_void, how: u32, flags: u32, like: HANDLE) -> HANDLE;
        FindFirstFileW(named, *const u16, found: *mut c_void) -> HANDLE;
        FindFirstFileExW(named, *const u16, level: i32, found: *mut c_void, search: i32, filter: *const c_void, flags: u32) -> HANDLE;
        GetFileAttributesW(named, *const u16) -> u32;
        GetFileAttributesExW(named, *const u16, level: i32, found: *mut c_void) -> i32;
        DeleteFileW(named, *const u16) -> i32;
        CreateDirectoryW(named, *const u16, security: *const c_void) -> i32;
        FindFirstFileA(named_narrow, *const u8, found: *mut c_void) -> HANDLE;
        GetFileAttributesA(named_narrow, *const u8) -> u32;
        GetFileAttributesExA(named_narrow, *const u8, level: i32, found: *mut c_void) -> i32;
        DeleteFileA(named_narrow, *const u8) -> i32;
    }

    pub(super) unsafe extern "system" fn move_file(from: *const u16, to: *const u16) -> i32 {
        // SAFETY: as above.
        unsafe {
            let (from, to) = (named(from), named(to));
            fs::MoveFileW(from.get(), to.get())
        }
    }

    pub(super) unsafe extern "system" fn move_file_ex(from: *const u16, to: *const u16, flags: u32) -> i32 {
        // SAFETY: as above; the second may be null.
        unsafe {
            let (from, to) = (named(from), named(to));
            fs::MoveFileExW(from.get(), to.get(), flags)
        }
    }
}

/// Every function answered here, with ours.
fn ours() -> Vec<(&'static str, usize)> {
    let mut all = files::all();
    all.push(("SHGetKnownFolderPath", folder_path as *const () as usize));
    all.push(("MoveFileW", files::move_file as *const () as usize));
    all.push(("MoveFileExW", files::move_file_ex as *const () as usize));
    all
}

/// Puts [`ours`] in the slots; how many.
///
/// # Safety
/// As [`import_slots`].
unsafe fn hook(base: usize) -> usize {
    let mut done = 0;
    for (name, ours) in ours() {
        // SAFETY: slots of a mapped library, made writable for one aligned store.
        unsafe {
            for slot in import_slots(base, name.as_bytes()) {
                let mut old = 0;
                if VirtualProtect(slot.cast(), 8, PAGE_READWRITE, &mut old) == 0 {
                    continue;
                }
                let had = slot.read_volatile();
                if name == "SHGetKnownFolderPath" && had != 0 && had != ours {
                    let _ = REAL.set(std::mem::transmute::<usize, FolderPath>(had));
                }
                slot.write_volatile(ours);
                VirtualProtect(slot.cast(), 8, old, &mut old);
                done += 1;
            }
        }
    }
    done
}

#[repr(C)]
struct UnicodeString {
    bytes: u16,
    room: u16,
    text: *const u16,
}

#[repr(C)]
struct Loaded {
    flags: u32,
    full_name: *const UnicodeString,
    base_name: *const UnicodeString,
    base: *mut c_void,
    size: u32,
}

/// The driver, and its part that maps the cache files and asks for the folder by itself.
const DRIVER: [&str; 2] = ["nvwgf2umx.dll", "nvmemmapstoragex.dll"];

/// Called by the loader once a library's imports are bound and before any of its code runs.
unsafe extern "system" fn library_loaded(reason: u32, data: *const Loaded, _: *mut c_void) {
    const LOADED: u32 = 1;
    if reason != LOADED || data.is_null() {
        return;
    }
    // SAFETY: the loader's own data, live during the call.
    unsafe {
        let name = &*(*data).base_name;
        let name = std::slice::from_raw_parts(name.text, usize::from(name.bytes / 2));
        let is = |wanted: &str| {
            name.len() == wanted.len() && name.iter().zip(wanted.bytes()).all(|(&a, b)| a < 128 && (a as u8).eq_ignore_ascii_case(&b))
        };
        if DRIVER.into_iter().any(is) {
            HOOKED.fetch_add(hook((*data).base as usize) as u32, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// The slots changed so far.
static HOOKED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Before the device is made: chooses the folder, and answers the driver with it from its first question on.
pub(crate) fn prepare() {
    let asked = std::env::var("LARP_DRIVER_CACHE_HOME").unwrap_or_default();
    let asked = asked.trim();
    if matches!(asked, "" | "0" | "off") || crate::host::on_wine() {
        return;
    }
    let Some(home) = choose(asked) else { return };
    if let Err(error) = std::fs::create_dir_all(cache_of(&home)) {
        tracing::warn!(%error, "driver shader cache: the folder could not be made; the driver's own is used");
        return;
    }
    let _ = HOME.set(wide(home.as_os_str()));
    // SAFETY: loader functions with the signatures they are documented with; the callback lives as long as the process.
    unsafe {
        for name in [c"nvwgf2umx.dll", c"NvMemMapStoragex.dll"] {
            let loaded = GetModuleHandleA(name.as_ptr().cast());
            if !loaded.is_null() {
                HOOKED.fetch_add(hook(loaded as usize) as u32, std::sync::atomic::Ordering::Relaxed);
            }
        }
        type Register = unsafe extern "system" fn(u32, unsafe extern "system" fn(u32, *const Loaded, *mut c_void), *mut c_void, *mut *mut c_void) -> i32;
        let ntdll = GetModuleHandleA(c"ntdll.dll".as_ptr().cast());
        let Some(register) = GetProcAddress(ntdll, c"LdrRegisterDllNotification".as_ptr().cast()) else { return };
        let register = std::mem::transmute::<unsafe extern "system" fn() -> isize, Register>(register);
        let mut cookie = std::ptr::null_mut();
        let status = register(0, library_loaded, std::ptr::null_mut(), &mut cookie);
        if status != 0 {
            tracing::warn!(status, "driver shader cache: Windows does not say when the driver is loaded; its own folder is used");
        }
    }
}

/// After the device is made: says whether the driver took the folder.
pub(crate) fn report() {
    let Some(home) = HOME.get() else { return };
    let slots = HOOKED.load(std::sync::atomic::Ordering::Relaxed);
    let home = PathBuf::from(String::from_utf16_lossy(&home[..home.len() - 1]));
    // The drive only: the folder's name may hold the user's.
    tracing::info!(
        slots,
        drive = %real(&home).and_then(|p| letter(&p)).unwrap_or('?'),
        largest_mb = largest(&home) >> 20,
        "driver shader cache: kept on another disk for this program (LARP_DRIVER_CACHE_HOME)"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    #[test]
    fn a_filled_ssd_folder_goes_first_and_a_full_or_slow_disk_is_passed_over() {
        let place = |ssd, free, largest| Place { ssd, free: free * GB, largest: largest * GB };
        assert_eq!(pick(&[place(true, 50, 0), place(true, 3, 2)]), Some(1));
        assert_eq!(pick(&[place(true, 1, 2), place(true, 50, 0)]), Some(1));
        assert_eq!(pick(&[place(false, 500, 8), place(true, 4, 0)]), None);
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn folders_and_disks_are_read() {
        let own = known(&LOCAL).unwrap();
        assert!(own.is_absolute() && known(&LOCAL_LOW).unwrap() != own);
        assert!(letter(&real(&own.join("not").join("there")).unwrap()).is_some());
        assert!(free(&own) > 0);
        assert!(seeks(&own).is_some());
        let exe = std::env::current_exe().unwrap();
        let file = std::fs::File::open(&exe).unwrap();
        assert_eq!(file_seeks(&file), seeks(&exe));
        assert_eq!(file_seeks(&file), seeks(&exe));
    }

    #[test]
    fn only_the_local_folder_is_answered_with_ours() {
        let ask = |id: &GUID| {
            let mut at = std::ptr::null_mut();
            // SAFETY: as the driver calls it; the string is freed once.
            unsafe {
                assert_eq!(folder_path(id, 0, std::ptr::null_mut(), &mut at), 0);
                let len = (0..).take_while(|&i| *at.add(i) != 0).count();
                let text = String::from_utf16_lossy(std::slice::from_raw_parts(at, len));
                CoTaskMemFree(at.cast());
                text
            }
        };
        let _ = HOME.set(wide(r"X:\somewhere".as_ref()));
        assert_eq!(ask(&LOCAL), r"X:\somewhere");
        assert_eq!(PathBuf::from(ask(&LOCAL_LOW)), known(&LOCAL_LOW).unwrap());
    }

    #[test]
    fn a_path_in_the_drivers_own_folder_is_moved_and_no_other() {
        let _ = HOME.set(wide(r"X:\somewhere".as_ref()));
        let to = |p: &str| moved(&p.encode_utf16().collect::<Vec<_>>()).map(|m| String::from_utf16(&m[..m.len() - 1]).unwrap());
        assert_eq!(to(r"C:\Users\a\AppData\Local\NVIDIA\DXCache\12.nvph").unwrap(), r"X:\somewhere\NVIDIA\DXCache\12.nvph");
        assert_eq!(to(r"\\?\c:\users\a\appdata\local\nvidia\dxcache").unwrap(), r"X:\somewhere\NVIDIA\DXCache");
        for other in [r"C:\Users\a\AppData\LocalLow\NVIDIA\DXCache\12.nvph", r"C:\a\appdata\local\nvidia\dxcache2\1", r"X:\somewhere\NVIDIA\DXCache\1", ""] {
            assert_eq!(to(other), None);
        }
        // SAFETY: terminated strings; null is passed on.
        unsafe {
            let narrow = named_narrow(c"C:\\U\\AppData\\Local\\NVIDIA\\DXCache\\*.nvph".as_ptr().cast());
            assert_eq!(std::ffi::CStr::from_ptr(narrow.get().cast()).to_str().unwrap(), r"X:\somewhere\NVIDIA\DXCache\*.nvph");
            assert!(named(std::ptr::null()).get().is_null());
            // The call itself: no such drive, so not found, and the error is the call's.
            let path = wide(r"C:\U\AppData\Local\NVIDIA\DXCache\1.nvph".as_ref());
            assert_eq!(files::GetFileAttributesW(path.as_ptr()), u32::MAX);
            assert_eq!(windows_sys::Win32::Foundation::GetLastError(), 3);
        }
    }

    #[test]
    fn an_import_is_found_in_a_loaded_library() {
        // SAFETY: a system library that stays loaded in the process; its table is only read.
        unsafe {
            let user32 = GetModuleHandleA(c"shell32.dll".as_ptr().cast());
            assert!(!user32.is_null());
            let one = import_slots(user32 as usize, b"GetLastError");
            assert_eq!(one.len(), 1);
            assert_ne!(one[0].read(), 0);
            assert!(import_slots(user32 as usize, b"NoSuchFunction").is_empty());
        }
    }
}
