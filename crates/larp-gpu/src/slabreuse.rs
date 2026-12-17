//! WERFESR, opt-in `LARP_COPY_SLAB_REUSE=1`: copy slab ranges used again. Adapted from VODKA
//! 0.7.7 (`ownedslab.rs`, f6426ea and 41441a0, GPL-3.0-or-later).
//!
//! `crate::ownedslab` places small copies of GPU-owned title memory and of uploaded buffer
//! objects one after another in 16 MiB heaps and never uses a range twice: a heap is zeroed when
//! it is made, so every copy starts zeroed as a committed buffer did. A heap then lives as long as
//! its last copy, so a few long-lived copies keep whole heaps (VODKA measured the copies' peak at
//! 1,194 MB on an 8 GB card; 746 MB with reuse).
//!
//! Here each producer (GPU-owned copies, uploaded copies) has heaps of 4 MiB (8 MiB on larger
//! cards), and a range given back is used again. The range is given back by a COM tag on the
//! buffer, once its last reference is gone and every submission running then has finished
//! (`crate::host::retire`). A range used before is cleared on the copy queue before any upload or
//! list of the submission that first sees the buffer ([`take_pending_zeros`], drained by the host
//! ahead of its pieces' and owned uploads; every host submission waits for the copy queue). A heap
//! with no copy left is let go when another empty one exists, and the last one after it stays
//! empty for a while ([`sweep`]).

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::{AcqRel, Acquire, Relaxed, Release}};
use std::sync::{Mutex, OnceLock};

use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_DESC, D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT,
    ID3D12Heap, ID3D12Resource,
};

/// The largest copy placed (as `crate::ownedslab`).
const LARGEST: u64 = 1 << 20;
/// A buffer's placement alignment.
const ALIGN: u64 = 1 << 16;
/// What the heaps kept may hold past twice the copies alive.
const SLACK: u64 = 64 << 20;

/// Whether ranges are used again (`LARP_COPY_SLAB_REUSE=1`).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_COPY_SLAB_REUSE").is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true"));
        if on {
            crate::featlog!("copy_slab_reuse", "on: freed copy slab ranges are used again after a GPU clear");
            tracing::info!("copy slabs: freed ranges are used again after a GPU clear (LARP_COPY_SLAB_REUSE)");
        }
        on
    })
}

fn heap_capacity(tight: bool) -> u64 {
    if tight { 4 << 20 } else { 8 << 20 }
}

/// Bytes of copies alive and of heaps kept (reserved while one is being made).
struct Counts {
    live: AtomicU64,
    reserved: AtomicU64,
}

static COUNTS: Counts = Counts { live: AtomicU64::new(0), reserved: AtomicU64::new(0) };

fn may_grow(live: u64, reserved: u64, size: u64, capacity: u64) -> bool {
    reserved.saturating_add(capacity) <= live.saturating_add(size).saturating_mul(2).saturating_add(SLACK)
}

/// A heap's share of [`Counts::reserved`], given back with the heap.
struct Book {
    counts: &'static Counts,
    capacity: u64,
}

impl Drop for Book {
    fn drop(&mut self) {
        self.counts.reserved.fetch_sub(self.capacity, Relaxed);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Producer {
    Owned = 0,
    Uploaded = 1,
}

struct ReuseHeap<H> {
    id: u64,
    heap: H,
    size: u64,
    /// Below it every byte was handed out once; above it the heap's own zeroes.
    zeroed_hwm: u64,
    /// Ranges given back, under [`Self::zeroed_hwm`]: offset to length, none touching another.
    free: BTreeMap<u64, u64>,
    live_bytes: u64,
    free_bytes: u64,
    empty_since: Option<u64>,
    _book: Book,
}

impl<H> ReuseHeap<H> {
    /// Where `bytes` go: never-used memory first, a range given back only if it can be cleared.
    fn candidate(&self, bytes: u64, can_zero: bool) -> Option<u64> {
        if self.size - self.zeroed_hwm >= bytes {
            return Some(self.zeroed_hwm);
        }
        if !can_zero {
            return None;
        }
        self.free.iter().find_map(|(&at, &len)| (len >= bytes).then_some(at))
    }

    /// Takes `bytes` at `offset`; whether they were used before (need a clear).
    fn take(&mut self, offset: u64, bytes: u64) -> bool {
        let needs_zero = offset < self.zeroed_hwm;
        if needs_zero {
            let len = self.free.remove(&offset).expect("a free range");
            if len > bytes {
                self.free.insert(offset + bytes, len - bytes);
            }
        } else {
            self.zeroed_hwm += bytes;
        }
        self.empty_since = None;
        self.live_bytes += bytes;
        self.free_bytes -= bytes;
        needs_zero
    }

    fn give(&mut self, mut offset: u64, bytes: u64, now: u64) {
        let mut len = bytes;
        if let Some((&at, &prev)) = self.free.range(..offset).next_back()
            && at + prev == offset
        {
            self.free.remove(&at);
            offset = at;
            len += prev;
        }
        if let Some(next) = self.free.remove(&(offset + len)) {
            len += next;
        }
        self.free.insert(offset, len);
        self.live_bytes -= bytes;
        self.free_bytes += bytes;
        if self.live_bytes == 0 {
            self.empty_since = Some(now);
        }
    }
}

struct ReuseSlabs<H> {
    pools: Mutex<[Vec<ReuseHeap<H>>; 2]>,
    counts: &'static Counts,
}

impl<H> ReuseSlabs<H> {
    const fn new(counts: &'static Counts) -> Self {
        Self { pools: Mutex::new([Vec::new(), Vec::new()]), counts }
    }

    fn sweep(&self, idle: impl Fn(u64) -> bool) {
        let mut gone = Vec::new();
        let Ok(mut pools) = self.pools.try_lock() else { return };
        for pool in pools.iter_mut() {
            gone.extend(pool.extract_if(.., |h| h.empty_since.is_some_and(&idle)));
        }
        drop(pools);
        drop(gone);
    }
}

impl<H: Clone> ReuseSlabs<H> {
    #[allow(clippy::too_many_arguments)]
    fn allocate(
        &'static self,
        producer: Producer,
        size: u64,
        capacity: u64,
        can_zero: bool,
        id: impl FnOnce() -> u64,
        make: impl FnOnce(u64) -> Option<H>,
    ) -> Option<Slot<H>> {
        if size == 0 || size > LARGEST {
            return None;
        }
        let bytes = size.next_multiple_of(ALIGN);
        let counts = self.counts;
        let place = |heaps: &mut Vec<ReuseHeap<H>>| {
            // The fullest heap that fits, so the others empty.
            let (h, offset) = heaps
                .iter_mut()
                .filter(|h| h.free_bytes >= bytes)
                .filter_map(|h| h.candidate(bytes, can_zero).map(|at| (h, at)))
                .min_by_key(|(h, _)| h.free_bytes)?;
            let needs_zero = h.take(offset, bytes);
            counts.live.fetch_add(bytes, Relaxed);
            Some(Slot { slabs: self, producer, heap: h.heap.clone(), heap_id: h.id, offset, bytes, needs_zero })
        };
        let mut pools = self.pools.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = place(&mut pools[producer as usize]) {
            return Some(hit);
        }
        if !may_grow(counts.live.load(Relaxed), counts.reserved.load(Relaxed), bytes, capacity) {
            return None;
        }
        counts.reserved.fetch_add(capacity, Relaxed);
        let book = Book { counts, capacity };
        // Never make a heap under the pools' lock.
        drop(pools);
        let heap = make(capacity)?;
        let mut pools = self.pools.lock().unwrap_or_else(|e| e.into_inner());
        let heaps = &mut pools[producer as usize];
        if let Some(hit) = place(heaps) {
            drop(pools);
            drop((heap, book));
            return Some(hit);
        }
        heaps.push(ReuseHeap {
            id: id(),
            heap,
            size: capacity,
            zeroed_hwm: 0,
            free: BTreeMap::new(),
            live_bytes: 0,
            free_bytes: capacity,
            empty_since: None,
            _book: book,
        });
        place(heaps)
    }
}

/// A range taken; moved into the buffer's COM tag, given back when that goes.
struct Slot<H: 'static> {
    slabs: &'static ReuseSlabs<H>,
    producer: Producer,
    heap: H,
    heap_id: u64,
    offset: u64,
    bytes: u64,
    needs_zero: bool,
}

impl<H> Drop for Slot<H> {
    fn drop(&mut self) {
        let now = now_stamp();
        let mut pools = self.slabs.pools.lock().unwrap_or_else(|e| e.into_inner());
        let heaps = &mut pools[self.producer as usize];
        let Some(index) = heaps.iter().position(|h| h.id == self.heap_id) else { return };
        heaps[index].give(self.offset, self.bytes, now);
        self.slabs.counts.live.fetch_sub(self.bytes, Relaxed);
        if heaps[index].live_bytes != 0 {
            return;
        }
        // One empty heap per producer is kept; a second goes at once.
        let other = heaps.iter().position(|h| h.id != self.heap_id && h.live_bytes == 0);
        let gone = other.is_some().then(|| heaps.swap_remove(index));
        drop(pools);
        drop(gone);
    }
}

#[cfg(not(test))]
fn now_stamp() -> u64 {
    crate::host::moment()
}

#[cfg(test)]
fn now_stamp() -> u64 {
    0
}

const SLOT_TAG_GUID: GUID = GUID::from_u128(0x7e2c_41d0_5b8a_4c19_9f63_2d0e_a1b7_44c3);

/// A COM object the buffer holds as private data: its final release hands the range back once
/// every submission running then has finished.
#[repr(C)]
struct SlotTag<H: 'static> {
    methods: &'static IUnknown_Vtbl,
    refs: AtomicU32,
    slot: Slot<H>,
}

impl<H: Send + Sync> SlotTag<H> {
    const METHODS: IUnknown_Vtbl = IUnknown_Vtbl { QueryInterface: Self::query, AddRef: Self::add_ref, Release: Self::release };

    fn unknown(slot: Slot<H>) -> IUnknown {
        let tag = Box::new(Self { methods: &Self::METHODS, refs: AtomicU32::new(1), slot });
        // SAFETY: repr(C) with the IUnknown vtable first, one owned reference.
        unsafe { IUnknown::from_raw(Box::into_raw(tag).cast()) }
    }

    unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
        use windows::Win32::Foundation::{E_NOINTERFACE, E_POINTER, S_OK};
        if out.is_null() {
            return E_POINTER;
        }
        // SAFETY: the caller gives a live tag and pointers.
        unsafe {
            if !iid.is_null() && *iid == IUnknown::IID {
                Self::add_ref(this);
                *out = this;
                return S_OK;
            }
            *out = std::ptr::null_mut();
        }
        E_NOINTERFACE
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: a live tag of this vtable's type.
        unsafe { &*this.cast::<Self>() }.refs.fetch_add(1, Relaxed) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: this call consumes one owned reference.
        let left = unsafe { &*this.cast::<Self>() }.refs.fetch_sub(1, AcqRel) - 1;
        if left == 0 {
            // SAFETY: the last reference to the Box made by `unknown`.
            let tag = unsafe { Box::from_raw(this.cast::<Self>()) };
            // A clear for a new copy in these bytes must come after every submission that may still use them.
            crate::host::retire(tag.slot);
        }
        left
    }
}

static REUSE: ReuseSlabs<ID3D12Heap> = ReuseSlabs::new(&COUNTS);

static ZERO_SOURCE: OnceLock<Option<ID3D12Resource>> = OnceLock::new();
static PENDING_ZEROS: Mutex<Vec<(ID3D12Resource, u64)>> = Mutex::new(Vec::new());
static ZEROS_WAITING: AtomicBool = AtomicBool::new(false);

/// A committed (zeroed) buffer of [`LARGEST`] bytes the clears copy from; never written.
pub(crate) fn zero_source() -> Option<&'static ID3D12Resource> {
    ZERO_SOURCE
        .get_or_init(|| {
            let buffer = crate::host::host()?.uav_buffer(crate::hostmem::Pool::Copies, LARGEST)?;
            crate::host::name(&buffer, || "copy slab clear source (zeroes)".to_owned());
            Some(buffer)
        })
        .as_ref()
}

pub(crate) fn zeros_waiting() -> bool {
    ZEROS_WAITING.load(Acquire)
}

/// The buffers whose ranges were used before, with their sizes: each must be cleared on the copy
/// queue before anything of this submission uses it.
pub(crate) fn take_pending_zeros() -> Vec<(ID3D12Resource, u64)> {
    let mut queue = PENDING_ZEROS.lock().unwrap_or_else(|e| e.into_inner());
    ZEROS_WAITING.store(false, Release);
    std::mem::take(&mut *queue)
}

/// A buffer of `size` bytes in a reused range, for `producer`; `None` to fall back.
fn reuse_buffer(size: u64, producer: Producer) -> Option<ID3D12Resource> {
    let host = crate::host::host()?;
    let can_zero = !matches!(ZERO_SOURCE.get(), Some(None));
    let Some(slot) = REUSE.allocate(
        producer,
        size,
        heap_capacity(crate::cardmem::tight_budget()),
        can_zero,
        crate::host::fresh_id,
        make,
    ) else {
        crate::featlog::SLAB_FALLBACK.fetch_add(1, Relaxed);
        return None;
    };
    let needs_zero = slot.needs_zero;
    if needs_zero {
        let n = crate::featlog::SLAB_REUSED.fetch_add(1, Relaxed) + 1;
        if n == 1 {
            crate::featlog!("copy_slab_reuse", "first range used again ({} KB, {:?} copy): it is cleared on the copy queue first", size >> 10, producer);
        }
    } else {
        crate::featlog::SLAB_FRESH.fetch_add(1, Relaxed);
    }
    if needs_zero && zero_source().is_none() {
        return None;
    }
    let buffer = match producer {
        Producer::Owned => host.owned_title_buffer(size, Some((&slot.heap, slot.offset)))?,
        Producer::Uploaded => host.uav_buffer_from(&slot.heap, slot.offset, size)?,
    };
    let unknown = SlotTag::unknown(slot);
    // SAFETY: the resource keeps the tag until its final release.
    if let Err(error) = unsafe { buffer.SetPrivateDataInterface(&SLOT_TAG_GUID, &unknown) } {
        // Keep the range out of use for good rather than risk it while the driver may hold it.
        std::mem::forget(unknown);
        tracing::warn!(%error, "copy slabs: tag refused, range retired for good");
        return None;
    }
    if needs_zero {
        PENDING_ZEROS.lock().unwrap_or_else(|e| e.into_inner()).push((buffer.clone(), size));
        ZEROS_WAITING.store(true, Release);
    }
    Some(buffer)
}

/// A GPU-owned copy's buffer in a reused range (`crate::shadow`), with `LARP_COPY_SLAB_REUSE`.
pub(crate) fn owned_buffer(size: u64) -> Option<ID3D12Resource> {
    (on() && size != 0 && size <= LARGEST).then(|| reuse_buffer(size, Producer::Owned)).flatten()
}

/// An uploaded copy's card buffer in a reused range (`crate::shadow`), with `LARP_COPY_SLAB_REUSE`.
pub(crate) fn uploaded_buffer(size: u64) -> Option<ID3D12Resource> {
    (on() && size != 0 && size <= LARGEST).then(|| reuse_buffer(size, Producer::Uploaded)).flatten()
}

/// From the host's maintenance, about once a second: empty heaps go after 2 s (60 frames) over
/// the card's target, 10 s (300 frames) on a tight card.
pub(crate) fn sweep() {
    if !on() {
        return;
    }
    let Some(f) = crate::cardmem::figures().filter(|f| f.budget != 0) else { return };
    let over = f.used > f.budget;
    let (ms, frames) = if f.used > f.target() {
        (2_000, 60)
    } else if crate::cardmem::tight_budget() {
        (10_000, 300)
    } else {
        return;
    };
    REUSE.sweep(|stamp| over || crate::host::long_ago(stamp, ms, frames));
}

/// Bytes of reused-range copies alive and of their heaps, for the logs.
pub(crate) fn stats() -> (u64, u64) {
    (COUNTS.live.load(Relaxed), COUNTS.reserved.load(Relaxed))
}

fn make(capacity: u64) -> Option<ID3D12Heap> {
    let host = crate::host::host()?;
    let desc = D3D12_HEAP_DESC {
        SizeInBytes: capacity,
        Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    };
    let mut heap: Option<ID3D12Heap> = None;
    // SAFETY: plain creation.
    let made = unsafe { host.device.CreateHeap(&desc, &mut heap) };
    let Some(heap) = made.as_ref().ok().and(heap) else {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| tracing::warn!(error = ?made.err(), "copy slabs: no heap for reused ranges (said once)"));
        crate::featlog!("copy_slab_reuse", "a heap of {} MB could not be made: copies fall back to the old slabs", capacity >> 20);
        return None;
    };
    crate::featlog!("copy_slab_reuse", "heap of {} MB made; copies alive {} MB in heaps of {} MB", capacity >> 20, COUNTS.live.load(Relaxed) >> 20, COUNTS.reserved.load(Relaxed) >> 20);
    crate::hostmem::heap(crate::hostmem::Pool::Copies, &heap);
    crate::host::name(&heap, || "GPU buffer copies (reused ranges)".to_owned());
    Some(heap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slabs() -> &'static ReuseSlabs<u32> {
        let counts: &'static Counts = Box::leak(Box::new(Counts { live: AtomicU64::new(0), reserved: AtomicU64::new(0) }));
        Box::leak(Box::new(ReuseSlabs::new(counts)))
    }

    #[test]
    fn fresh_memory_first_then_given_back_ranges_with_a_clear() {
        let s = slabs();
        let cap = 4 * ALIGN;
        let mut id = 0;
        let mut next = || { id += 1; id };
        let a = s.allocate(Producer::Owned, ALIGN, cap, true, &mut next, |_| Some(7)).unwrap();
        let b = s.allocate(Producer::Owned, 2 * ALIGN, cap, true, || unreachable!(), |_| unreachable!()).unwrap();
        assert_eq!((a.offset, a.needs_zero, b.offset, b.needs_zero), (0, false, ALIGN, false));
        drop(a);
        // Fresh space at the end still comes first.
        let c = s.allocate(Producer::Owned, ALIGN, cap, true, || unreachable!(), |_| unreachable!()).unwrap();
        assert_eq!((c.offset, c.needs_zero), (3 * ALIGN, false));
        // Then the range given back, which needs a clear.
        let d = s.allocate(Producer::Owned, ALIGN, cap, true, || unreachable!(), |_| unreachable!()).unwrap();
        assert_eq!((d.offset, d.needs_zero), (0, true));
        assert_eq!(s.counts.live.load(Relaxed), 4 * ALIGN);
        drop((b, c, d));
        assert_eq!(s.counts.live.load(Relaxed), 0);
    }

    #[test]
    fn without_a_clear_used_ranges_are_never_handed_out() {
        let s = slabs();
        let cap = 2 * ALIGN;
        let mut ids = 0..;
        let a = s.allocate(Producer::Uploaded, ALIGN, cap, false, || ids.next().unwrap(), |_| Some(1)).unwrap();
        let b = s.allocate(Producer::Uploaded, ALIGN, cap, false, || unreachable!(), |_| unreachable!()).unwrap();
        drop(a);
        // The heap is full of used bytes: a second heap is made instead.
        let c = s.allocate(Producer::Uploaded, ALIGN, cap, false, || ids.next().unwrap(), |_| Some(2)).unwrap();
        assert_eq!((c.heap, c.offset, c.needs_zero), (2, 0, false));
        drop((b, c));
    }

    #[test]
    fn producers_never_share_heaps_and_a_second_empty_heap_goes() {
        let s = slabs();
        let cap = ALIGN;
        let mut ids = 0..;
        let owned = s.allocate(Producer::Owned, ALIGN, cap, true, || ids.next().unwrap(), |_| Some(1)).unwrap();
        let up = s.allocate(Producer::Uploaded, ALIGN, cap, true, || ids.next().unwrap(), |_| Some(2)).unwrap();
        assert_ne!(owned.heap, up.heap);
        let second = s.allocate(Producer::Owned, ALIGN, cap, true, || ids.next().unwrap(), |_| Some(3)).unwrap();
        drop(owned);
        drop(second);
        let pools = s.pools.lock().unwrap();
        assert_eq!(pools[Producer::Owned as usize].len(), 1, "one empty spare kept");
        drop(pools);
        drop(up);
    }

    #[test]
    fn growth_stays_within_twice_the_live_bytes_and_the_slack() {
        assert!(may_grow(0, 0, ALIGN, 4 << 20));
        assert!(!may_grow(0, SLACK, ALIGN, 4 << 20));
        assert!(may_grow(SLACK, SLACK, ALIGN, 4 << 20));
    }

    #[test]
    fn neighbouring_ranges_join_when_given_back() {
        let s = slabs();
        let cap = 3 * ALIGN;
        let mut ids = 0..;
        let a = s.allocate(Producer::Owned, ALIGN, cap, true, || ids.next().unwrap(), |_| Some(1)).unwrap();
        let b = s.allocate(Producer::Owned, ALIGN, cap, true, || unreachable!(), |_| unreachable!()).unwrap();
        let c = s.allocate(Producer::Owned, ALIGN, cap, true, || unreachable!(), |_| unreachable!()).unwrap();
        drop(a);
        drop(b);
        // Two given-back ranges side by side hold a copy of both their sizes.
        let d = s.allocate(Producer::Owned, 2 * ALIGN, cap, true, || unreachable!(), |_| unreachable!()).unwrap();
        assert_eq!((d.offset, d.needs_zero), (0, true));
        drop((c, d));
    }
}
