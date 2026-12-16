//! The player's cash on hand and bank balance (experimental). From CptnTrainer (CptnMathh,
//! `victory-menu/src/game/money.rs`, GPL-3.0-or-later), where it is marked work in progress.
//!
//! The two amounts sit as `u32`s side by side in a structure the title's HUD binds to
//! (`UiHudCashDataProvider`): cash first, bank four bytes later. The structure is on the heap; what does not
//! change is its shape: it sits inside an object that carries two pointers into the title's image at +0x80
//! and +0x98, and its first field points back to the HUD provider, which carries an image pointer at +0x20.
//! Those three offsets are of the 1.0.2.1 build (CptnTrainer's). [`scan`] finds the structure by them in
//! this process's writable memory, on demand, a few times at most; every access checks it again. Reads and
//! writes go through ReadProcessMemory / WriteProcessMemory on this process: a stale address fails, it does
//! not fault.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// Image offsets (1.0.2.1) of the pointers that identify the money object (CptnTrainer).
const TYPE_A: usize = 0x0ABC_4750; // at object +0x80
const TYPE_B: usize = 0x0ABC_4288; // at object +0x98
const PROVIDER_TYPE: usize = 0x0ABC_3CB0; // at provider +0x20
const MAX_TRIES: u32 = 3;

#[derive(Clone, Copy)]
struct Money {
    base: usize,
    provider: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Scanning,
    Found,
    Failed,
}

static MONEY: Mutex<Option<Money>> = Mutex::new(None);
static PHASE: Mutex<Phase> = Mutex::new(Phase::Idle);
static TRIES: AtomicU32 = AtomicU32::new(0);

fn read_u64(at: usize) -> Option<u64> {
    read::<8>(at).map(u64::from_le_bytes)
}

fn read_u32(at: usize) -> Option<u32> {
    read::<4>(at).map(u32::from_le_bytes)
}

fn read<const N: usize>(at: usize) -> Option<[u8; N]> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if at < 0x1_0000 || at >> 47 != 0 {
        return None;
    }
    let mut b = [0u8; N];
    let mut done = 0usize;
    // SAFETY: reads into `b`; an unreadable address fails the call.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, b.as_mut_ptr().cast(), N, &mut done) };
    (ok != 0 && done == N).then_some(b)
}

fn write_u32(at: usize, value: u32) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let bytes = value.to_le_bytes();
    let mut done = 0usize;
    // SAFETY: writes four bytes of the title's heap object found and checked above; a bad address fails.
    unsafe { WriteProcessMemory(GetCurrentProcess(), at as *const _, bytes.as_ptr().cast(), 4, &mut done) != 0 && done == 4 }
}

fn image_ptr(rva: usize) -> Option<u64> {
    Some(super::actions::base()? as u64 + rva as u64)
}

fn verify(base: usize) -> Option<Money> {
    let provider = read_u64(base)? as usize;
    if !(0x1_0000..0x8000_0000_0000).contains(&provider) {
        return None;
    }
    if read_u64(provider + 0x20)? != image_ptr(PROVIDER_TYPE)? {
        return None;
    }
    if read_u64(base + 0x80)? != image_ptr(TYPE_A)? || read_u64(base + 0x98)? != image_ptr(TYPE_B)? {
        return None;
    }
    let (cash, bank) = (read_u32(base + 8)?, read_u32(base + 12)?);
    (cash < 1_000_000_000 && bank < 1_000_000_000).then_some(Money { base, provider })
}

/// The committed, readable and writable regions of this process.
fn regions() -> Vec<(usize, usize)> {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_MAPPED, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY,
        PAGE_GUARD, PAGE_NOACCESS, PAGE_READWRITE, PAGE_WRITECOPY, VirtualQuery,
    };
    let mut out = Vec::new();
    let mut addr = 0usize;
    loop {
        // SAFETY: a query of this process's own address space into a value of ours.
        let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: as above.
        if unsafe { VirtualQuery(addr as *const _, &mut mbi, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
            break;
        }
        let (base, size) = (mbi.BaseAddress as usize, mbi.RegionSize);
        if size == 0 {
            break;
        }
        let writable = PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;
        if mbi.State == MEM_COMMIT
            && (mbi.Type == MEM_PRIVATE || mbi.Type == MEM_MAPPED)
            && mbi.Protect & writable != 0
            && mbi.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0
        {
            out.push((base, size));
        }
        addr = base.wrapping_add(size);
        if addr <= base {
            break;
        }
    }
    out
}

/// Every verified money structure in this process's writable memory (usually one); gentle: it pauses now
/// and then so the game keeps its share of the CPU.
fn scan() -> Vec<Money> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let (Some(a), Some(b)) = (image_ptr(TYPE_A), image_ptr(TYPE_B)) else { return Vec::new() };
    let needle = a.to_le_bytes();
    let mut found: Vec<Money> = Vec::new();
    const CHUNK: usize = 4 << 20;
    const OVERLAP: usize = 16;
    let mut buf = vec![0u8; CHUNK];
    let mut since_pause = 0usize;
    for (base, size) in regions() {
        let mut off = 0usize;
        while off < size {
            let want = (size - off).min(CHUNK);
            let at = base + off;
            let mut got = 0usize;
            // SAFETY: `buf` is CHUNK bytes; a region gone meanwhile reads short.
            let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, buf.as_mut_ptr().cast(), want, &mut got) };
            if ok == 0 || got < 8 {
                off += CHUNK;
                continue;
            }
            since_pause += got;
            if since_pause >= 256 << 20 {
                since_pause = 0;
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            for (i, w) in buf[..got].windows(8).enumerate() {
                if w != needle {
                    continue;
                }
                let hit = at + i;
                if hit >= 0x80
                    && (hit - 0x80) % 16 == 0
                    && read_u64(hit + 0x18) == Some(b)
                    && let Some(m) = verify(hit - 0x80)
                    && !found.iter().any(|f| f.base == m.base)
                {
                    found.push(m);
                }
            }
            if got < CHUNK {
                break;
            }
            off += CHUNK - OVERLAP;
        }
    }
    found
}

fn worker() {
    for wait in [5u64, 20, 60] {
        std::thread::sleep(std::time::Duration::from_secs(wait));
        if super::actions::base().is_none() {
            continue;
        }
        TRIES.fetch_add(1, Ordering::Relaxed);
        let found = scan();
        println!("werfesr menu   para aramasi: {} aday", found.len());
        if let Some(m) = found.into_iter().next() {
            *MONEY.lock().unwrap_or_else(|e| e.into_inner()) = Some(m);
            *PHASE.lock().unwrap_or_else(|e| e.into_inner()) = Phase::Found;
            return;
        }
    }
    *PHASE.lock().unwrap_or_else(|e| e.into_inner()) = Phase::Failed;
}

fn ensure() {
    let mut phase = PHASE.lock().unwrap_or_else(|e| e.into_inner());
    if *phase != Phase::Idle {
        return;
    }
    if TRIES.load(Ordering::Relaxed) >= MAX_TRIES {
        *phase = Phase::Failed;
        return;
    }
    *phase = Phase::Scanning;
    drop(phase);
    if std::thread::Builder::new().name("werfesr-money".into()).spawn(worker).is_err() {
        *PHASE.lock().unwrap_or_else(|e| e.into_inner()) = Phase::Failed;
    }
}

fn money() -> Option<Money> {
    let stored = *MONEY.lock().unwrap_or_else(|e| e.into_inner());
    let Some(m) = stored else {
        ensure();
        return None;
    };
    if read_u64(m.provider + 0x20).is_some_and(|v| image_ptr(PROVIDER_TYPE) == Some(v)) {
        return Some(m);
    }
    // Gone (a save loaded): looked for again.
    *MONEY.lock().unwrap_or_else(|e| e.into_inner()) = None;
    TRIES.store(0, Ordering::Relaxed);
    *PHASE.lock().unwrap_or_else(|e| e.into_inner()) = Phase::Idle;
    ensure();
    None
}

/// Why the amounts cannot be read and written now, if they cannot (asking starts the search).
pub fn not_ready() -> Option<&'static str> {
    if money().is_some() {
        return None;
    }
    Some(match *PHASE.lock().unwrap_or_else(|e| e.into_inner()) {
        Phase::Failed => "Para henuz calismiyor: oyunun para alani bulunamadi",
        _ => "Para araniyor... (birkac saniye)",
    })
}

pub fn cash() -> Option<u32> {
    read_u32(money()?.base + 8)
}

pub fn bank() -> Option<u32> {
    read_u32(money()?.base + 12)
}

pub fn add_cash(by: u32) -> bool {
    money().is_some_and(|m| read_u32(m.base + 8).is_some_and(|v| write_u32(m.base + 8, v.saturating_add(by).min(999_999_999))))
}

pub fn add_bank(by: u32) -> bool {
    money().is_some_and(|m| read_u32(m.base + 12).is_some_and(|v| write_u32(m.base + 12, v.saturating_add(by).min(999_999_999))))
}
