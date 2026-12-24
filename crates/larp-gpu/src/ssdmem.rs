//! WERFESR (opt-in, `LARP_SSD_HEAP`): the title's great blocks of memory backed by a file on an SSD.
//!
//! Why: what does not fit in RAM goes to a page file, and Windows picks which. With one on an SSD and one on a
//! hard disk it wrote nearly everything to the hard disk (14 runs, 2026-12-24), and a page then comes back in
//! 10 to 20 ms: the title's threads stood 33 s of an 80 s run at pages of one block of 1.2 GB.
//!
//! What: a block the title reserves and commits in one piece, of [`LEAST`] or more, is a view of a file of our
//! own instead of private memory. Windows then writes that block's pages to the file and reads them from it. The
//! file's room is taken at once, so a disk filling up later cannot hurt; the file goes when the program ends,
//! however it ends. Such a block also no longer counts against the page files.
//!
//! - `auto`: only where a page file is on a disk with moving parts and the cache folder is on one without.
//! - a folder: that one.
//!
//! Without the room ([`SPARE`] stays free), or if anything is refused, the block is private memory as before.
//! A view cannot be write-watched: where the card reads from it, the guards of `crate::watch` note its writes,
//! as they do for the title's physical pages ([`card_reads`] says so in the log).

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};

use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CREATE_ALWAYS, CreateFileW, FILE_ATTRIBUTE_TEMPORARY, FILE_BEGIN, FILE_FLAG_DELETE_ON_CLOSE, SetEndOfFile, SetFilePointerEx,
};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, MEM_ADDRESS_REQUIREMENTS, MEM_EXTENDED_PARAMETER, MapViewOfFile3, MemExtendedParameterAddressRequirements,
    PAGE_READWRITE,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// Blocks smaller than this stay private memory.
const LEAST: usize = 256 << 20;
/// Bytes left free on the disk.
const SPARE: u64 = 3 << 29;

/// The blocks made: address and size.
static BLOCKS: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

/// Whether a page file is on a disk that seeks.
fn page_file_seeks() -> bool {
    use windows_sys::Win32::System::ProcessStatus::{ENUM_PAGE_FILE_INFORMATION, K32EnumPageFilesW};
    unsafe extern "system" fn one(found: *mut c_void, _: *mut ENUM_PAGE_FILE_INFORMATION, name: *const u16) -> i32 {
        // SAFETY: a terminated name, `\Device\...` or a path, and the vector given below.
        unsafe {
            let len = (0..512).take_while(|&i| *name.add(i) != 0).count();
            (*found.cast::<Vec<String>>()).push(String::from_utf16_lossy(std::slice::from_raw_parts(name, len)));
        }
        1
    }
    let mut names: Vec<String> = Vec::new();
    // SAFETY: the callback only runs during the call.
    unsafe { K32EnumPageFilesW(Some(one), (&raw mut names).cast()) };
    names.iter().filter_map(|n| drive(n)).any(|d| crate::driverhome::seeks(Path::new(&d)) == Some(true))
}

/// The drive's folder of a page file's name.
fn drive(name: &str) -> Option<String> {
    let at = name.find(":\\")?;
    let letter = name[..at].chars().next_back().filter(char::is_ascii_alphabetic)?;
    Some(format!("{letter}:\\"))
}

fn folder() -> Option<&'static Path> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let asked = std::env::var("LARP_SSD_HEAP").ok()?;
            match asked.trim() {
                "" | "0" => None,
                "auto" => {
                    let cache = crate::pipeline::cache_folder()?;
                    if crate::driverhome::seeks(cache) != Some(false) {
                        tracing::info!("title memory on an SSD: the cache folder is not on one; off (LARP_SSD_HEAP)");
                        return None;
                    }
                    if !page_file_seeks() {
                        tracing::info!("title memory on an SSD: no page file is on a hard disk; not needed (LARP_SSD_HEAP)");
                        return None;
                    }
                    Some(cache.clone())
                }
                folder => Some(PathBuf::from(folder)),
            }
        })
        .as_deref()
}

/// A block of `len` bytes, zeroes, backed by a file of its own in `folder`, between these addresses.
fn make(folder: &Path, name: &str, len: usize, lowest: usize, highest: usize) -> Result<usize, std::io::Error> {
    let error = std::io::Error::last_os_error;
    let path = crate::driverhome::wide(folder.join(name).as_os_str());
    // SAFETY: a file of our own that nobody else can open (no sharing); handles kept while the view is there and
    // closed where it does not come to be; the parameter points at requirements that outlive the call.
    unsafe {
        let kind = FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE;
        let file = CreateFileW(path.as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, std::ptr::null(), CREATE_ALWAYS, kind, std::ptr::null_mut());
        if file == INVALID_HANDLE_VALUE {
            return Err(error());
        }
        let close = |handles: &[*mut c_void]| {
            let error = error();
            handles.iter().for_each(|&h| _ = CloseHandle(h));
            Err(error)
        };
        if SetFilePointerEx(file, len as i64, std::ptr::null_mut(), FILE_BEGIN) == 0 || SetEndOfFile(file) == 0 {
            return close(&[file]);
        }
        let section = CreateFileMappingW(file, std::ptr::null(), PAGE_READWRITE, 0, 0, std::ptr::null());
        if section.is_null() {
            return close(&[file]);
        }
        let mut place = MEM_ADDRESS_REQUIREMENTS {
            LowestStartingAddress: lowest as *mut c_void,
            HighestEndingAddress: highest as *mut c_void,
            Alignment: 0,
        };
        let mut parameter = MEM_EXTENDED_PARAMETER::default();
        parameter.Anonymous1._bitfield = MemExtendedParameterAddressRequirements as u64;
        parameter.Anonymous2.Pointer = (&raw mut place).cast();
        let at = MapViewOfFile3(section, GetCurrentProcess(), std::ptr::null(), 0, len, 0, PAGE_READWRITE, &mut parameter, 1);
        if at.Value.is_null() {
            return close(&[section, file]);
        }
        Ok(at.Value as usize)
    }
}

/// The title reserves and commits `len` readable and writable bytes in one piece, anywhere between these
/// addresses: the block, if it is one for an SSD.
pub fn block(len: usize, lowest: usize, highest: usize) -> Option<*mut c_void> {
    static MADE: AtomicU32 = AtomicU32::new(0);
    if len < LEAST {
        return None;
    }
    let folder = folder()?;
    let free = crate::driverhome::free(folder);
    let mb = len >> 20;
    if free < len as u64 + SPARE {
        tracing::info!(mb, free_mb = free >> 20, "title memory on an SSD: too little room for this block (LARP_SSD_HEAP)");
        return None;
    }
    let name = format!("werfesr-bellek-{}.tmp", MADE.fetch_add(1, Relaxed));
    match make(folder, &name, len, lowest, highest) {
        Ok(at) => {
            BLOCKS.lock().unwrap_or_else(PoisonError::into_inner).push((at, len));
            tracing::info!(mb, at = format_args!("{at:#x}"), free_mb = free >> 20, folder = %folder.display(), "title memory on an SSD: a block is backed by a file there, not the page file (LARP_SSD_HEAP)");
            Some(at as *mut c_void)
        }
        Err(error) => {
            tracing::warn!(mb, %error, "title memory on an SSD: refused, private memory instead (LARP_SSD_HEAP)");
            None
        }
    }
}

/// The card reads this view memory, which is therefore guarded: said for our blocks, each time the sum doubles.
pub(crate) fn card_reads(start: usize, end: usize) {
    static BYTES: AtomicU64 = AtomicU64::new(0);
    let ours = |&(at, len): &(usize, usize)| start < at + len && at < end;
    if folder().is_none() || !BLOCKS.lock().unwrap_or_else(PoisonError::into_inner).iter().any(ours) {
        return;
    }
    let len = (end - start) as u64;
    let before = BYTES.fetch_add(len, Relaxed);
    if (before >> 20).max(1).ilog2() != ((before + len) >> 20).max(1).ilog2() || before == 0 {
        tracing::info!(mb = (before + len) >> 20, at = format_args!("{start:#x}"), "title memory on an SSD: the card reads some of it, guarded (LARP_SSD_HEAP)");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_files_drives() {
        assert_eq!(drive(r"\??\D:\pagefile.sys").as_deref(), Some(r"D:\"));
        assert_eq!(drive(r"C:\pagefile.sys").as_deref(), Some(r"C:\"));
        assert_eq!(drive(r"\Device\HarddiskVolume3\pagefile.sys"), None);
    }

    #[test]
    fn a_block_is_zeroes_keeps_its_bytes_and_lies_where_asked() {
        use windows_sys::Win32::System::Memory::VirtualUnlock;
        let folder = std::env::temp_dir().join(format!("werfesr-ssdmem-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        const LEN: usize = 8 << 20;
        let at = make(&folder, "a.tmp", LEN, 1 << 32, (1 << 40) - 1).unwrap();
        assert!(at >= 1 << 32 && at + LEN <= 1 << 40);
        assert!(folder.join("a.tmp").exists());
        assert!(make(&folder, "a.tmp", LEN, 1 << 32, (1 << 40) - 1).is_err(), "nobody else gets the file");
        // SAFETY: the view just made, which stays.
        unsafe {
            let bytes = std::slice::from_raw_parts_mut(at as *mut u8, LEN);
            assert!(bytes.iter().all(|&b| b == 0));
            bytes[LEN - 5000..].fill(7);
            VirtualUnlock(at as *const _, LEN);
            assert!(bytes[LEN - 5000..].iter().all(|&b| b == 7) && bytes[LEN - 5001] == 0);
        }
    }
}
