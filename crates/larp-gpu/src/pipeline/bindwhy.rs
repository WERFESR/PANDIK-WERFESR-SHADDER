//! WERFESR: what a list thread waits for inside a slow `SetPipelineState` (`LARP_PSO_BIND_TRACE_US`).
//!
//! In the city nearly every hitch has a slow bind next to it, 44 ms in the middle and up to 0.5 s, and
//! neither its length nor how busy the disk is in that second says why (2026-12-24). So while a bind is
//! older than [`OLD_US`], a thread of its own asks Windows every few milliseconds what the binding
//! thread stands at: a page coming from a disk, a page of RAM to come free, a lock another thread holds, or
//! its own work.
//!
//! `LARP_PSO_BIND_FAULTS=1` (for a measuring run only; Windows then notes every page fault of the process
//! until it ends) also counts whose pages the binding thread met: those of a mapped file (the driver's shader
//! cache) or the process's own memory (the page file), and for a bind of [`LIST_US`] or more says which pages:
//! the block, whether it was pinned at the start, and the code that asked.
//!
//! A bind costs two stores to a slot of its thread; Windows is asked only while a slow one is on.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex, Once, PoisonError};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Memory::{MEM_PRIVATE, MEMORY_BASIC_INFORMATION, VirtualQuery};
use windows_sys::Win32::System::ProcessStatus::PSAPI_WS_WATCH_INFORMATION_EX;

const SLOTS: usize = 64;
/// A bind younger than this is not looked at.
pub(super) const OLD_US: u64 = 2_000;
const EVERY: Duration = Duration::from_millis(3);
/// A bind this long has its pages listed.
const LIST_US: u64 = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stands {
    /// Running, or ready to run.
    Cpu,
    /// A page is read from a disk.
    Disk,
    Lock,
    Other,
    /// No RAM is free for a page.
    Room,
}

#[derive(Default)]
struct Slot {
    thread: AtomicU32,
    /// When the bind began, microseconds since [`EPOCH`]; 0: none.
    since: AtomicU64,
    seen: [AtomicU32; 5],
    /// The last wait reason (`KWAIT_REASON`) seen, but for a lock's.
    reason: AtomicU32,
    /// Pages met in mapped files and in the process's own memory.
    met: [AtomicU32; 2],
    /// The process's hard faults at the first and the last look.
    faults: [AtomicU32; 2],
    /// Address and code of each page met, while faults are noted.
    pages: Mutex<Vec<(usize, usize)>>,
}

/// Where Windows' notes are taken to; empty while faults are not noted.
static NOTES: Mutex<Notes> = Mutex::new(Notes(Vec::new()));

struct Notes(Vec<PSAPI_WS_WATCH_INFORMATION_EX>);
// SAFETY: the pointers in it are addresses only, never followed.
unsafe impl Send for Notes {}

static TABLE: LazyLock<[Slot; SLOTS]> = LazyLock::new(|| std::array::from_fn(|_| Slot::default()));
static EPOCH: LazyLock<Instant> = LazyLock::new(Instant::now);

/// How often the thread was seen at what during one bind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Why {
    pub(crate) cpu: u32,
    pub(crate) disk: u32,
    pub(crate) lock: u32,
    pub(crate) other: u32,
    pub(crate) room: u32,
    pub(crate) reason: u32,
    pub(crate) met_file: u32,
    pub(crate) met_own: u32,
    /// Pages the whole process read from disks meanwhile.
    pub(crate) faults: u32,
}

fn mine() -> Option<&'static Slot> {
    thread_local!(static MINE: Cell<usize> = const { Cell::new(usize::MAX) });
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let i = MINE.with(|m| {
        if m.get() == usize::MAX {
            let i = NEXT.fetch_add(1, Relaxed) as usize;
            if let Some(slot) = TABLE.get(i) {
                // SAFETY: no arguments, always succeeds.
                slot.thread.store(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }, Relaxed);
            }
            m.set(i.min(SLOTS));
        }
        m.get()
    });
    TABLE.get(i)
}

/// A bind of this thread begins at `start`.
pub(super) fn begin(start: Instant) {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        LazyLock::force(&EPOCH);
        if let Err(error) = std::thread::Builder::new().name("werfesr-bind-why".into()).spawn(watch) {
            tracing::warn!(%error, "PSO bind: no thread to look at slow binds");
        }
    });
    if let Some(slot) = mine() {
        slot.since.store((start.saturating_duration_since(*EPOCH).as_micros() as u64).max(1), Relaxed);
    }
}

/// It ended after `elapsed_us`.
pub(super) fn end(elapsed_us: u64) -> Why {
    let Some(slot) = mine() else { return Why::default() };
    if elapsed_us >= LIST_US && NOTING.load(Relaxed) {
        take_faults();
        list(slot, elapsed_us);
    }
    slot.since.store(0, Relaxed);
    if NOTING.load(Relaxed) {
        slot.pages.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }
    if elapsed_us < OLD_US {
        slot.met.iter().for_each(|m| m.store(0, Relaxed));
        return Why::default();
    }
    let [cpu, disk, lock, other, room] = std::array::from_fn(|i| slot.seen[i].swap(0, Relaxed));
    let [met_file, met_own] = std::array::from_fn(|i| slot.met[i].swap(0, Relaxed));
    let [first, last] = std::array::from_fn(|i| slot.faults[i].swap(0, Relaxed));
    Why { cpu, disk, lock, other, room, met_file, met_own, reason: slot.reason.swap(0, Relaxed), faults: last.wrapping_sub(first) }
}

static NOTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The library an address is in and how far, without its folder.
fn code(at: usize) -> String {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW};
    let (mut module, mut name) = (std::ptr::null_mut(), [0u16; 512]);
    // SAFETY: an address only looked up, the library not held (flags 4 | 2); a buffer of the length given.
    let len = unsafe {
        if GetModuleHandleExW(4 | 2, at as *const u16, &mut module) == 0 {
            return format!("{at:#x}");
        }
        GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32)
    };
    let name = String::from_utf16_lossy(&name[..len as usize]);
    format!("{}+{:#x}", name.rsplit('\\').next().unwrap_or(""), at - module as usize)
}

/// Says which pages a slow bind met: kind, block and its size, place in it, pinned or not, code.
fn list(slot: &Slot, elapsed_us: u64) {
    let pages = std::mem::take(&mut *slot.pages.lock().unwrap_or_else(PoisonError::into_inner));
    let said: Vec<String> = pages
        .iter()
        .take(24)
        .map(|&(at, pc)| {
            // SAFETY: plain integers; a query of our own address space into a struct of the size given.
            let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            unsafe { VirtualQuery(at as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) };
            let kind = match m.Type {
                0x2_0000 => "own",
                0x4_0000 => "mapped",
                0x100_0000 => "image",
                _ => "?",
            };
            let pinned = if super::make::pinned(at) { " pinned" } else { "" };
            let block = m.AllocationBase as usize;
            format!("{kind} {block:#x}+{:#x} {}K{pinned} {}", at - block.min(at), m.RegionSize >> 10, code(pc))
        })
        .collect();
    tracing::info!(elapsed_us, pages = pages.len(), "PSO bind pages: {}", said.join("; "));
}

/// `KTHREAD_STATE` and `KWAIT_REASON` to what it means here.
fn stands(state: u32, reason: u32) -> Stands {
    match (state, reason) {
        // Waiting (5), for: PageIn, WrPageIn.
        (5, 2 | 9) => Stands::Disk,
        // FreePage, WrFreePage, WrVirtualMemory, WrPageOut.
        (5, 1 | 8 | 18 | 19) => Stands::Room,
        // UserRequest, WrUserRequest, WrKeyedEvent, WrResource, WrPushLock, WrMutex, WrFastMutex,
        // WrGuardedMutex, WrAlertByThreadId.
        (5, 6 | 13 | 21 | 27 | 28 | 29 | 34 | 35 | 37) => Stands::Lock,
        // Quantum end, dispatch, preempted, yield: it had the processor and wants it again.
        (5, 30..=33 | 38) => Stands::Cpu,
        (5, _) => Stands::Other,
        _ => Stands::Cpu,
    }
}

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn NtQuerySystemInformation(class: u32, info: *mut core::ffi::c_void, len: u32, needed: *mut u32) -> i32;
}

/// This process's hard fault count and its threads: id, state, wait reason.
fn threads(buffer: &mut Vec<u64>, out: &mut Vec<(u32, u32, u32)>) -> Option<u32> {
    const PROCESSES: u32 = 5;
    const TOO_SMALL: i32 = 0xC000_0004_u32 as i32;
    // `SYSTEM_PROCESS_INFORMATION` and `SYSTEM_THREAD_INFORMATION` of 64-bit Windows, in bytes.
    const HARD_FAULTS: usize = 0x10;
    const PROCESS_ID: usize = 0x50;
    const THREADS: usize = 0x100;
    const THREAD: usize = 0x50;
    out.clear();
    let mut needed = 0;
    for _ in 0..4 {
        // SAFETY: a buffer of the length given.
        let status = unsafe { NtQuerySystemInformation(PROCESSES, buffer.as_mut_ptr().cast(), (buffer.len() * 8) as u32, &mut needed) };
        if status == TOO_SMALL {
            buffer.resize(needed as usize / 8 + 32 * 1024, 0);
            continue;
        }
        if status != 0 {
            return None;
        }
        let len = buffer.len() * 8;
        let word = |at: usize| -> Option<u32> {
            let both = *buffer.get(at / 8)?;
            Some(if at % 8 == 0 { both as u32 } else { (both >> 32) as u32 })
        };
        let me = std::process::id();
        let mut at = 0;
        while at < len {
            if word(at + PROCESS_ID)? == me {
                for i in 0..word(at + 4)? as usize {
                    let t = at + THREADS + i * THREAD;
                    out.push((word(t + 0x30)?, word(t + 0x44)?, word(t + 0x48)?));
                }
                return word(at + HARD_FAULTS);
            }
            match word(at)? {
                0 => return None,
                next => at += next as usize,
            }
        }
        return None;
    }
    None
}

/// Whether Windows notes this process's page faults from now on, if it was asked for.
fn faults_noted() -> bool {
    use windows_sys::Win32::System::{ProcessStatus::K32InitializeProcessForWsWatch, Threading::GetCurrentProcess};
    // SAFETY: our own process.
    let on = std::env::var("LARP_PSO_BIND_FAULTS").is_ok_and(|v| v.trim() == "1")
        && unsafe { K32InitializeProcessForWsWatch(GetCurrentProcess()) } != 0;
    if on {
        tracing::info!("PSO bind: every page fault is noted (LARP_PSO_BIND_FAULTS), for measuring only");
    }
    on
}

/// Takes the faults noted since the last call and gives them to the binds they fell in.
fn take_faults() {
    use windows_sys::Win32::System::{ProcessStatus::K32GetWsChangesEx, Threading::GetCurrentProcess};
    let mut notes = NOTES.lock().unwrap_or_else(PoisonError::into_inner);
    let mut bytes = size_of_val(&notes.0[..]) as u32;
    // SAFETY: our own process and an array of the length given.
    if unsafe { K32GetWsChangesEx(GetCurrentProcess(), notes.0.as_mut_ptr(), &mut bytes) } == 0 {
        return;
    }
    let mut waits = WAITS.lock().unwrap_or_else(PoisonError::into_inner);
    for note in notes.0.iter().take_while(|n| !n.BasicInfo.FaultingPc.is_null()) {
        waits.note(note.FaultingThreadId as u32, note.BasicInfo.FaultingVa as usize, note.BasicInfo.FaultingPc as usize);
        let Some(slot) = TABLE.iter().find(|s| s.thread.load(Relaxed) as usize == note.FaultingThreadId) else { continue };
        if slot.since.load(Relaxed) == 0 {
            continue;
        }
        // SAFETY: plain integers; all zero is a valid value.
        let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a query of our own address space into a struct of the size given.
        if unsafe { VirtualQuery(note.BasicInfo.FaultingVa, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) } != 0 {
            slot.met[usize::from(m.Type == MEM_PRIVATE)].fetch_add(1, Relaxed);
        }
        let mut pages = slot.pages.lock().unwrap_or_else(PoisonError::into_inner);
        if pages.len() < 256 {
            pages.push((note.BasicInfo.FaultingVa as usize, note.BasicInfo.FaultingPc as usize));
        }
    }
}

/// Where the process's threads wait for pages from a disk, by thread, code and block of memory (measuring only).
#[derive(Default)]
struct Waits {
    /// Milliseconds each thread has stood at a page since its last noted fault.
    now: std::collections::HashMap<u32, u32>,
    all: std::collections::HashMap<(String, String), (u32, u32)>,
    worst: Vec<(u32, String)>,
}

static WAITS: LazyLock<Mutex<Waits>> = LazyLock::new(Default::default);

fn thread_name(id: u32) -> String {
    use windows_sys::Win32::System::Threading::{GetThreadDescription, OpenThread};
    // SAFETY: a handle opened for its name and closed; a terminated string of the call's own, left to the process
    // (a few bytes, measuring only).
    unsafe {
        let thread = OpenThread(0x800, 0, id);
        let mut text = std::ptr::null_mut();
        let ok = !thread.is_null() && GetThreadDescription(thread, &mut text) >= 0 && !text.is_null();
        let name = if ok { String::from_utf16_lossy(std::slice::from_raw_parts(text, (0..64).take_while(|&i| *text.add(i) != 0).count())) } else { String::new() };
        windows_sys::Win32::Foundation::CloseHandle(thread);
        if name.is_empty() { id.to_string() } else { name }
    }
}

/// Whose memory an address is.
fn owner(at: usize) -> String {
    // SAFETY: plain integers; queries of our own address space into a struct of the size given.
    unsafe {
        let mut m: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
        VirtualQuery(at as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>());
        match m.Type {
            0x4_0000 => {
                let mut name = [0u16; 512];
                let n = windows_sys::Win32::System::ProcessStatus::K32GetMappedFileNameW(
                    windows_sys::Win32::System::Threading::GetCurrentProcess(), at as *const _, name.as_mut_ptr(), 512);
                let name = String::from_utf16_lossy(&name[..n as usize]);
                format!("mapped {}", name.rsplit('\\').next().unwrap_or(""))
            }
            0x100_0000 => format!("image {}", code(at).split('+').next().unwrap_or("")),
            0x2_0000 => format!("own {:#x}", m.AllocationBase as usize),
            _ => "gone".into(),
        }
    }
}

impl Waits {
    fn look(&mut self, all: &[(u32, u32, u32)], ms: u32) {
        for t in all.iter().filter(|t| stands(t.1, t.2) == Stands::Disk) {
            *self.now.entry(t.0).or_default() += ms;
        }
    }

    fn note(&mut self, thread: u32, at: usize, pc: usize) {
        let Some(ms) = self.now.remove(&thread) else { return };
        let (name, whose) = (thread_name(thread), format!("{} by {}", owner(at), code(pc).split('+').next().unwrap_or("")));
        if ms >= 60 {
            self.worst.push((ms, format!("{name}: {whose}")));
        }
        let one = self.all.entry((name, whose)).or_default();
        *one = (one.0 + 1, one.1 + ms);
    }

    fn say(&mut self) {
        let mut all: Vec<_> = std::mem::take(&mut self.all).into_iter().collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.1.1));
        self.worst.sort_by_key(|w| std::cmp::Reverse(w.0));
        let total: u32 = all.iter().map(|a| a.1.1).sum();
        let top: Vec<String> = all.iter().take(24).map(|((t, w), (n, ms))| format!("{t}: {w}: {n}x {ms}ms")).collect();
        let worst: Vec<String> = self.worst.drain(..).take(8).map(|(ms, w)| format!("{ms}ms {w}")).collect();
        tracing::info!(total_ms = total, "page waits: {} || longest: {}", top.join("; "), worst.join("; "));
    }
}

fn watch() {
    let (mut buffer, mut all) = (vec![0u64; 128 * 1024], Vec::new());
    let noted = faults_noted();
    let (mut looked, mut said) = (Instant::now(), Instant::now());
    if noted {
        // SAFETY: plain integers and pointers; all zero is a valid value.
        NOTES.lock().unwrap_or_else(PoisonError::into_inner).0 = vec![unsafe { std::mem::zeroed() }; 16 * 1024];
        NOTING.store(true, Relaxed);
    }
    loop {
        std::thread::sleep(EVERY);
        if noted {
            take_faults();
            if threads(&mut buffer, &mut all).is_some() {
                let ms = looked.elapsed().as_millis() as u32;
                looked = Instant::now();
                WAITS.lock().unwrap_or_else(PoisonError::into_inner).look(&all, ms);
            }
            if said.elapsed() >= Duration::from_secs(10) {
                said = Instant::now();
                WAITS.lock().unwrap_or_else(PoisonError::into_inner).say();
            }
        }
        look(&mut buffer, &mut all);
    }
}

fn look(buffer: &mut Vec<u64>, all: &mut Vec<(u32, u32, u32)>) {
    let now = EPOCH.elapsed().as_micros() as u64;
    let old = |slot: &Slot| Some(slot.since.load(Relaxed)).filter(|&s| s != 0 && now.saturating_sub(s) >= OLD_US);
    let slow: Vec<(&Slot, u64)> = TABLE.iter().filter_map(|slot| old(slot).map(|s| (slot, s))).collect();
    if slow.is_empty() {
        return;
    }
    let Some(faults) = threads(buffer, all) else { return };
    for (slot, since) in slow {
        let thread = slot.thread.load(Relaxed);
        let Some(&(_, state, reason)) = all.iter().find(|t| t.0 == thread) else { continue };
        // Over meanwhile: what was seen is not this bind's.
        if slot.since.load(Relaxed) != since {
            continue;
        }
        let what = stands(state, reason);
        slot.seen[what as usize].fetch_add(1, Relaxed);
        if matches!(what, Stands::Disk | Stands::Other | Stands::Room) {
            slot.reason.store(reason, Relaxed);
        }
        let _ = slot.faults[0].compare_exchange(0, faults, Relaxed, Relaxed);
        slot.faults[1].store(faults, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// What the watcher counts while `work` runs as one bind on a thread of its own.
    fn why(work: impl FnOnce() + Send) -> Why {
        std::thread::scope(|s| {
            s.spawn(|| {
                let start = Instant::now();
                begin(start);
                work();
                end(start.elapsed().as_micros() as u64)
            })
            .join()
            .unwrap()
        })
    }

    #[test]
    fn a_lock_work_and_a_short_bind_are_told_apart() {
        let lock = Mutex::new(());
        let held = lock.lock().unwrap();
        let waited = std::thread::scope(|s| {
            let t = s.spawn(|| why(|| drop(lock.lock().unwrap())));
            std::thread::sleep(Duration::from_millis(300));
            drop(held);
            t.join().unwrap()
        });
        assert!(waited.lock >= 3 && waited.lock > 4 * (waited.cpu + waited.disk + waited.other), "{waited:?}");

        let worked = why(|| {
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(300) {
                std::hint::spin_loop();
            }
        });
        assert!(worked.cpu >= 3 && worked.cpu > 4 * (worked.lock + worked.disk + worked.other), "{worked:?}");

        // DelayExecution is none of the three; its number is kept.
        // SAFETY: a plain wait (the standard library's own sleep waits on a timer object, like a lock).
        let slept = why(|| unsafe { windows_sys::Win32::System::Threading::Sleep(300) });
        assert!(slept.other >= 3 && matches!(slept.reason, 4 | 11), "{slept:?}");

        assert_eq!(why(|| ()), Why::default());
    }

    #[test]
    fn a_fault_is_given_to_its_bind_and_its_kind_of_memory() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree};
        use windows_sys::Win32::System::{ProcessStatus::K32InitializeProcessForWsWatch, Threading::GetCurrentProcess};
        // SAFETY: our own process; memory made, written and released here only.
        unsafe {
            assert_ne!(K32InitializeProcessForWsWatch(GetCurrentProcess()), 0);
            NOTES.lock().unwrap().0 = vec![std::mem::zeroed::<PSAPI_WS_WATCH_INFORMATION_EX>(); 16 * 1024];
            let slot = mine().unwrap();
            take_faults();
            slot.met.iter().for_each(|m| m.store(0, Relaxed));
            slot.since.store(1, Relaxed);
            let at = VirtualAlloc(std::ptr::null(), 64 * 4096, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE).cast::<u8>();
            assert!(!at.is_null());
            (0..64).for_each(|i| at.add(i * 4096).write_volatile(1));
            take_faults();
            slot.since.store(0, Relaxed);
            let pages = slot.pages.lock().unwrap().clone();
            assert!(pages.iter().any(|p| (at as usize..at as usize + 64 * 4096).contains(&p.0) && code(p.1).contains(".exe+")), "{pages:x?}");
            VirtualFree(at.cast(), 0, MEM_RELEASE);
            let own = slot.met[1].swap(0, Relaxed);
            // Fewer than the 64: Windows gives several pages at one fault.
            assert!(own >= 4, "{own}");
        }
    }

    #[test]
    fn page_waits_are_the_disk_and_a_ready_thread_is_work() {
        for reason in [2, 9] {
            assert_eq!(stands(5, reason), Stands::Disk);
        }
        assert_eq!(stands(5, 8), Stands::Room);
        assert_eq!(stands(5, 37), Stands::Lock);
        for state in [1, 2, 3, 7] {
            assert_eq!(stands(state, 9), Stands::Cpu, "the reason is an old one");
        }
    }
}
