//! WERFESR (opt-in, `LARP_PSO_PIN=1`): the pages binding a pipeline needs, found at the start and kept in RAM.
//!
//! Why: on a PC short of RAM Windows has paged out what the driver keeps for a pipeline by the time it is
//! drawn. `SetPipelineState` then waits for the disk with the driver's lock held, and the other list threads
//! wait for that lock: 167 s of waits in 8 minutes of driving, 0.9 s the longest, 90 % of the lock holder's
//! time at a page read (2026-12-24, 16 GB PC).
//!
//! What: the driver keeps some 2 GB for 7,000 pipelines and touches a small part of it to use one, not the same
//! part for every use: a draw recorded after others, and a list of its own handed to the card (16 MB no recorded
//! draw had met). So once the start's pipelines are made, before the world:
//!
//! 1. each is used on a private list, nothing of which is submitted: what the driver does once is done;
//! 2. the process's working set is given up and all are used again, recorded together, and each alone in a list
//!    that is submitted with draws of no size. What is in the working set after two such rounds is what using
//!    them needs;
//! 3. those pages are locked in RAM ([`VirtualLock`]), the working set's floor raised by their size;
//! 4. what the rounds and the new floor took out of RAM is taken back at once ([`restore`]), before Windows writes
//!    it to a disk.
//!
//! More than [`MOST`] of them, or a refusal, and nothing is locked. No byte of the driver's memory is changed.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12_DESCRIPTOR_HEAP_DESC, D3D12_FENCE_FLAG_NONE, D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
    D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, D3D12_DESCRIPTOR_HEAP_TYPE_SAMPLER, D3D12_VIEWPORT, ID3D12CommandAllocator, ID3D12CommandQueue, ID3D12DescriptorHeap,
    ID3D12Device, ID3D12Fence, ID3D12GraphicsCommandList, ID3D12GraphicsCommandList6,
};
use windows::Win32::Foundation::{HANDLE, RECT};
use windows::core::Interface;
use windows_sys::Win32::System::Memory::{
    GetProcessWorkingSetSizeEx, MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, SetProcessWorkingSetSizeEx, VirtualLock, VirtualQuery,
};
use windows_sys::Win32::System::ProcessStatus::{
    K32EmptyWorkingSet, K32GetProcessMemoryInfo, K32QueryWorkingSet, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::super::host::HostPipeline;
use super::{Pending, SHARED};

const PAGE: usize = 4096;
/// The most pages worth locking: 512 MB.
const MOST: usize = (512 << 20) / PAGE;
/// An allocation with fewer pages than this met by binding alone is not the driver's.
const DRIVERS: usize = 32;
/// Pipelines bound in one go before the driver's lock is left to the others for a moment.
const PART: usize = 128;

/// The process's private and resident memory in MB.
fn memory() -> (usize, usize) {
    // SAFETY: plain integers; a struct of the size given.
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        c.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(), c.cb);
        (c.PrivateUsage >> 20, c.WorkingSetSize >> 20)
    }
}

/// The numbers of the process's pages in RAM, sorted; none if Windows does not say.
fn resident() -> Vec<usize> {
    for room in [256usize << 10, 4 << 20] {
        let mut all = vec![0usize; room];
        // SAFETY: our own process and an array of the length given.
        if unsafe { K32QueryWorkingSet(GetCurrentProcess(), all.as_mut_ptr().cast(), (room * 8) as u32) } != 0 {
            let mut pages: Vec<usize> = all[1..=all[0].min(room - 1)].iter().map(|v| v >> 12).collect();
            pages.sort_unstable();
            return pages;
        }
    }
    Vec::new()
}

/// `a` where `b` has it (`with`) or has it not.
fn both(a: &[usize], b: &[usize], with: bool) -> Vec<usize> {
    a.iter().copied().filter(|p| b.binary_search(p).is_ok() == with).collect()
}

/// The start of the private allocation each page is in, in order; pages of other memory are left out.
fn allocations(pages: &[usize]) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(pages.len());
    let (mut end, mut base) = (0, None);
    for &page in pages {
        let at = page * PAGE;
        if at >= end {
            // SAFETY: plain integers, and a query of our own address space.
            let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            if unsafe { VirtualQuery(at as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
                continue;
            }
            end = m.BaseAddress as usize + m.RegionSize;
            base = (m.State == MEM_COMMIT && m.Type == MEM_PRIVATE).then_some(m.AllocationBase as usize);
        }
        if let Some(base) = base {
            out.push((page, base));
        }
    }
    out
}

/// What binding needs: pages in RAM after both rounds, in allocations where binding alone met pages that the
/// running title (`idle`) did not. Its own pages in there are the driver's for the pipelines it draws now.
fn needed(rounds: &[Vec<usize>; 2], idle: &[usize]) -> Vec<usize> {
    let pages = allocations(&both(&rounds[0], &rounds[1], true));
    let mut met: HashMap<usize, usize> = HashMap::new();
    for (page, base) in &pages {
        *met.entry(*base).or_default() += usize::from(idle.binary_search(page).is_err());
    }
    pages.into_iter().filter(|(_, base)| met[base] >= DRIVERS).map(|(page, _)| page).collect()
}

/// Runs of neighbours: first page and number of pages.
fn runs(pages: &[usize]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for &page in pages {
        match out.last_mut() {
            Some((first, n)) if *first + *n == page => *n += 1,
            _ => out.push((page, 1)),
        }
    }
    out
}

/// Locks the pages in RAM; how many were.
fn lock(pages: &[usize]) -> usize {
    // SAFETY: our own process; the limits are read, then raised, never lowered. Committed pages are locked: one
    // released in the meantime is refused, no fault.
    unsafe {
        let me = GetCurrentProcess();
        let (mut least, mut most, mut flags) = (0usize, 0usize, 0u32);
        if GetProcessWorkingSetSizeEx(me, &mut least, &mut most, &mut flags) == 0 {
            return 0;
        }
        // Locked pages count against the floor; Windows also wants a few for itself.
        let least = least + pages.len() * PAGE + (16 << 20);
        if SetProcessWorkingSetSizeEx(me, least, most.max(least + (64 << 20)), flags) == 0 {
            return 0;
        }
        let locked = |&(first, n): &(usize, usize)| VirtualLock((first * PAGE) as *mut _, n * PAGE) != 0;
        runs(pages).iter().filter(|r| locked(r)).map(|r| r.1).sum()
    }
}

/// The pages locked, sorted.
static PINNED: std::sync::OnceLock<Vec<usize>> = std::sync::OnceLock::new();

/// Whether the page at this address was locked.
pub(super) fn pinned(at: usize) -> bool {
    PINNED.get().is_some_and(|p| p.binary_search(&(at / PAGE)).is_ok())
}

fn trim() {
    // SAFETY: our own process. Its pages stay in RAM until something else needs the room.
    unsafe { K32EmptyWorkingSet(GetCurrentProcess()) };
}

/// Takes pages back into the working set, seconds after they left it: they are still in RAM, and left there
/// Windows writes them to the page file (2 GB in a menu, read back from a hard disk in the world, 2026-12-24).
/// The system does the reading: a page released in the meantime makes a call fail, no fault. How many came.
fn restore(pages: &[usize]) -> usize {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    let part = |pages: &[usize]| {
        let (mut byte, mut read) = (0u8, 0usize);
        // SAFETY: our own process; one byte is written to a local of ours.
        let one = |&page: &usize| unsafe {
            ReadProcessMemory(GetCurrentProcess(), (page * PAGE) as *const _, (&raw mut byte).cast(), 1, &mut read) != 0
        };
        pages.iter().map(one).filter(|&ok| ok).count()
    };
    std::thread::scope(|s| {
        let parts: Vec<_> = pages.chunks(pages.len().div_ceil(4).max(1)).map(|p| s.spawn(move || part(p))).collect();
        parts.into_iter().map(|p| p.join().unwrap_or(0)).sum()
    })
}

struct Binder {
    list: ID3D12GraphicsCommandList6,
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    heaps: [Option<ID3D12DescriptorHeap>; 2],
    allocator: ID3D12CommandAllocator,
}

impl Binder {
    fn new(all: &[Arc<Pending>]) -> Option<Self> {
        let p = all.iter().find_map(|p| p.made.get()?.as_ref())?;
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: a live pipeline's own device; the list is recorded here only and never submitted.
        unsafe {
            p.pso.GetDevice(&mut device).ok()?;
            let device = device?;
            let direct = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(direct).ok()?;
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, direct, &allocator, None).ok()?;
            list.Close().ok()?;
            let heap = |kind, count| {
                let desc = D3D12_DESCRIPTOR_HEAP_DESC { Type: kind, NumDescriptors: count, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, NodeMask: 0 };
                device.CreateDescriptorHeap(&desc).ok()
            };
            let heaps = [heap(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, 4096), heap(D3D12_DESCRIPTOR_HEAP_TYPE_SAMPLER, 256)];
            heaps.iter().all(Option::is_some).then_some(())?;
            let queue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: direct, ..Default::default() }).ok()?;
            let fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).ok()?;
            Some(Self { list: list.cast().ok()?, queue, fence, heaps, allocator })
        }
    }

    /// Records what a use of `p` is: the driver leaves most of its work for a pipeline to the draw after it and
    /// to the next change of pipeline.
    ///
    /// # Safety
    /// The list is open. Nothing of what a draw needs is bound: with `size` 1 it is never submitted.
    unsafe fn record(&self, p: &HostPipeline, size: u32) {
        // SAFETY: as above; live objects of the list's device.
        unsafe {
            if p.compute {
                self.list.SetComputeRootSignature(&p.root);
                self.list.SetPipelineState(&p.pso);
                self.list.Dispatch(size, size, size);
            } else {
                self.list.SetGraphicsRootSignature(&p.root);
                self.list.SetPipelineState(&p.pso);
                if p.mesh {
                    self.list.DispatchMesh(size, size, size);
                } else {
                    self.list.DrawInstanced(3 * size, size, 0, 0);
                }
            }
        }
    }

    /// The state every use shares.
    ///
    /// # Safety
    /// The list is open.
    unsafe fn begin(&self) {
        let view = D3D12_VIEWPORT { Width: 64.0, Height: 64.0, MaxDepth: 1.0, ..Default::default() };
        // SAFETY: as above.
        unsafe {
            self.list.SetDescriptorHeaps(&self.heaps);
            self.list.RSSetViewports(&[view]);
            self.list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: 64, bottom: 64 }]);
            self.list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        }
    }

    /// Uses these in one list; false if it could not be recorded.
    fn use_all(&self, part: &[Arc<Pending>], size: u32) -> bool {
        // SAFETY: the last recording is closed and has run or was never submitted; live pipelines of its device.
        unsafe {
            self.allocator.Reset().and_then(|()| self.list.Reset(&self.allocator, None)).is_ok() && {
                self.begin();
                part.iter().filter_map(|p| p.made.get()?.as_ref()).for_each(|p| self.record(p, size));
                self.list.Close().is_ok()
            }
        }
    }

    /// Records a use of every one, many to a list.
    fn together(&self, all: &[Arc<Pending>], rest: bool) -> bool {
        all.chunks(PART).all(|part| {
            let ok = self.use_all(part, 1);
            if rest {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            ok
        })
    }

    /// Hands the card a list for each, with draws of no size, and waits for it.
    fn alone(&self, all: &[Arc<Pending>]) -> bool {
        all.iter().all(|p| {
            self.use_all(std::slice::from_ref(p), 0) && {
                // SAFETY: a closed list of the queue's device whose draws have no size: no shader runs, so nothing
                // unbound is read. The wait (no event given) ends when the card is done with it, or lost.
                unsafe {
                    let value = self.fence.GetCompletedValue().wrapping_add(1);
                    let Ok(list) = self.list.cast() else { return false };
                    self.queue.ExecuteCommandLists(&[Some(list)]);
                    self.queue.Signal(&self.fence, value).is_ok()
                        && self.fence.SetEventOnCompletion(value, HANDLE::default()).is_ok()
                        && self.fence.GetCompletedValue() == value
                }
            }
        })
    }
}

fn run() {
    let all: Vec<Arc<Pending>> = {
        let shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        shared.iter().flat_map(|m| m.values()).filter(|p| p.made.get().is_some_and(|m| m.is_some())).cloned().collect()
    };
    let start = Instant::now();
    let before = memory();
    let Some(binder) = Binder::new(&all) else { return };
    if !binder.together(&all, true) {
        tracing::warn!("pipelines: the private list could not be recorded; nothing is kept in RAM");
        return;
    }
    let first_ms = start.elapsed().as_millis() as u64;
    // What the rounds take out of RAM, for [`restore`].
    let title = resident();
    let round = |alone| {
        trim();
        let ok = if alone { binder.alone(&all) } else { binder.together(&all, false) };
        if ok { resident() } else { Vec::new() }
    };
    let rounds = [[round(false), round(false)], [round(true), round(true)]];
    trim();
    std::thread::sleep(std::time::Duration::from_millis(100));
    let idle = resident();
    let together = needed(&rounds[0], &idle);
    let alone = needed(&rounds[1], &idle);
    let alone_only = both(&alone, &together, false);
    let new_mb = (alone_only.len() * PAGE) >> 20;
    let mut pages = [together, alone_only].concat();
    pages.sort_unstable();
    let locked = if pages.len() <= MOST { lock(&pages) } else { 0 };
    let needed_pages = pages.len();
    // Last: the new floor above also takes the process out of RAM (6.7 GB left, 0.4 GB after it, 2026-12-24).
    let back = restore(&both(&title, &resident(), false));
    if locked != 0 {
        let _ = PINNED.set(pages);
    }
    let mb = |pages: usize| (pages * PAGE) >> 20;
    tracing::info!(
        pipelines = all.len(),
        needed_mb = mb(needed_pages),
        met_alone_mb = new_mb,
        locked_mb = mb(locked),
        refused = needed_pages - locked,
        put_back_mb = mb(back),
        first_ms,
        ms = start.elapsed().as_millis() as u64,
        private_mb = format_args!("{} -> {}", before.0, memory().0),
        resident_mb = format_args!("{} -> {}", before.1, memory().1),
        "pipelines: what binding them needs is kept in RAM (LARP_PSO_PIN)"
    );
}

/// Once the start's pipelines are made.
pub(super) fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if !std::env::var("LARP_PSO_PIN").is_ok_and(|v| v.trim() == "1") {
        return;
    }
    ONCE.call_once(|| {
        if let Err(error) = std::thread::Builder::new().name("werfesr-bind-set".into()).spawn(run) {
            tracing::warn!(%error, "pipelines: the thread could not be started; nothing is kept in RAM");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Memory::{MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree};

    #[test]
    fn neighbours_join() {
        assert_eq!(runs(&[3, 4, 5, 9, 11, 12]), [(3, 3), (9, 1), (11, 2)]);
        assert!(runs(&[]).is_empty());
        assert_eq!((both(&[1, 2, 3], &[2], true), both(&[1, 2, 3], &[2], false)), (vec![2], vec![1, 3]));
    }

    #[test]
    fn only_the_pages_met_twice_in_the_drivers_memory_are_locked_and_stay() {
        const PAGES: usize = 256;
        // SAFETY: two blocks of our own, touched within their size, released once.
        unsafe {
            let make = || VirtualAlloc(std::ptr::null(), PAGES * PAGE, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE).cast::<u8>();
            let (driver, other) = (make(), make());
            assert!(!driver.is_null() && !other.is_null());
            let touch = |block: *mut u8, pages: std::ops::Range<usize>| pages.for_each(|i| block.add(i * PAGE).write_volatile(7));
            let of = |block: *mut u8, pages: std::ops::Range<usize>| pages.map(|i| block as usize / PAGE + i).collect::<Vec<_>>();
            touch(driver, 0..PAGES);
            touch(other, 0..PAGES);
            let sorted = |mut v: Vec<usize>| {
                v.sort_unstable();
                v
            };
            // The title's own pages are met in each round and with nothing bound; one round met 10 more.
            let title = of(other, 0..64);
            let first = sorted([of(driver, 0..100), title.clone()].concat());
            let second = sorted([of(driver, 0..110), title.clone()].concat());
            let idle = sorted([of(driver, 0..5), title].concat());
            let pages = needed(&[first, second], &idle);
            assert_eq!(pages, of(driver, 0..100));
            assert_eq!(lock(&pages), 100);
            trim();
            let left = resident();
            assert!(pages.iter().all(|p| left.binary_search(p).is_ok()), "locked pages stay");
            assert!(!of(driver, 110..PAGES).iter().all(|p| left.binary_search(p).is_ok()), "the others go");
            assert!((0..PAGES).all(|i| driver.add(i * PAGE).read_volatile() == 7));
            assert_ne!(VirtualFree(driver.cast(), 0, MEM_RELEASE), 0, "locked memory can be released");
            assert_ne!(VirtualFree(other.cast(), 0, MEM_RELEASE), 0);
        }
    }
}
