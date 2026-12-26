//! What the card copies, by where it lies and who recorded it (only with
//! `LARP_CARD_TIMES`; nothing otherwise): bytes a frame of the copies on
//! every host list, by the list's queue, the memory they come from and go
//! to, and the place in this program that recorded them. Copies from the
//! PC's memory cross the bus: the card reads it at a tenth of its own
//! memory's rate.
//!
//! The copy methods of the host list's method table are replaced where the
//! table is (every list shares it), as `crate::passes` does in the
//! diagnostics build.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Mutex, RwLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

type CopyBuffer = unsafe extern "system" fn(*mut c_void, *mut c_void, u64, *mut c_void, u64, u64);
type CopyTexture = unsafe extern "system" fn(
    *mut c_void,
    *const D3D12_TEXTURE_COPY_LOCATION,
    u32,
    u32,
    u32,
    *const D3D12_TEXTURE_COPY_LOCATION,
    *const D3D12_BOX,
);
type CopyResource = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void);

/// The method tables whose copies are counted (the runtime gives every list
/// one of its own, and another when it is opened), each with the methods it
/// had: buffer, texture, resource.
static TABLES: RwLock<Option<HashMap<usize, [usize; 3]>>> = RwLock::new(None);

/// The host's method `which` for `list`.
fn own(list: *mut c_void, which: usize) -> usize {
    // SAFETY: an interface pointer points at its method table's address.
    let table = unsafe { *(list as *const usize) };
    let tables = TABLES.read().unwrap_or_else(|e| e.into_inner());
    let tables = tables.as_ref().expect("a counted list");
    // A table that took over a counted one's methods: any other's.
    tables.get(&table).or_else(|| tables.values().next()).expect("a counted list")[which]
}

/// Queue, from, to, and the return addresses of the recording code.
type Key = (i32, &'static str, &'static str, [usize; 3]);
static SUMS: Mutex<Option<HashMap<Key, (u64, u64)>>> = Mutex::new(None);

/// Where a resource's memory is.
fn place(resource: &ID3D12Resource) -> &'static str {
    let mut heap = D3D12_HEAP_PROPERTIES::default();
    // SAFETY: a live resource and an out pointer of ours.
    if unsafe { resource.GetHeapProperties(Some(&mut heap), None) }.is_err() {
        return "tiles";
    }
    match heap.Type {
        D3D12_HEAP_TYPE_DEFAULT => "card",
        D3D12_HEAP_TYPE_GPU_UPLOAD => "card (mapped)",
        D3D12_HEAP_TYPE_UPLOAD => "PC (upload)",
        D3D12_HEAP_TYPE_READBACK => "PC (read-back)",
        _ if heap.MemoryPoolPreference == D3D12_MEMORY_POOL_L0 => "PC (shared)",
        _ => "card (custom)",
    }
}

fn add(list: *mut c_void, from: *mut c_void, to: *mut c_void, bytes: u64) {
    // SAFETY: the call's own list and resources, live for the call.
    let (kind, from, to) = unsafe {
        let Some(list) = ID3D12GraphicsCommandList::from_raw_borrowed(&list) else { return };
        let (Some(from), Some(to)) = (ID3D12Resource::from_raw_borrowed(&from), ID3D12Resource::from_raw_borrowed(&to))
        else {
            return;
        };
        (list.GetType().0, place(from), place(to))
    };
    let mut stack = [std::ptr::null_mut::<c_void>(); 3];
    // SAFETY: room for three addresses.
    unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace(2, 3, stack.as_mut_ptr(), std::ptr::null_mut())
    };
    let key = (kind, from, to, stack.map(|p| p as usize));
    let mut sums = SUMS.lock().unwrap_or_else(|e| e.into_inner());
    let sum = sums.get_or_insert_with(Default::default).entry(key).or_default();
    sum.0 += bytes;
    sum.1 += 1;
}

unsafe extern "system" fn copy_buffer(this: *mut c_void, to: *mut c_void, to_at: u64, from: *mut c_void, from_at: u64, bytes: u64) {
    add(this, from, to, bytes);
    // SAFETY: the host's own method, set before the entry was replaced.
    unsafe { std::mem::transmute::<usize, CopyBuffer>(own(this, 0))(this, to, to_at, from, from_at, bytes) }
}

unsafe extern "system" fn copy_texture(
    this: *mut c_void,
    to: *const D3D12_TEXTURE_COPY_LOCATION,
    x: u32,
    y: u32,
    z: u32,
    from: *const D3D12_TEXTURE_COPY_LOCATION,
    part: *const D3D12_BOX,
) {
    // SAFETY: the call's own locations and box.
    unsafe {
        if let (Some(t), Some(f)) = (to.as_ref(), from.as_ref()) {
            // The bytes by the buffer's rows where one side is a buffer.
            let rows = |l: &D3D12_TEXTURE_COPY_LOCATION| {
                (l.Type == D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT).then(|| {
                    let foot = l.Anonymous.PlacedFootprint.Footprint;
                    let high = part.as_ref().map_or(foot.Height, |p| p.bottom - p.top);
                    u64::from(foot.RowPitch) * u64::from(high) * u64::from(foot.Depth.max(1))
                })
            };
            let bytes = rows(f).or_else(|| rows(t)).unwrap_or(0);
            add(this, std::mem::transmute_copy(&f.pResource), std::mem::transmute_copy(&t.pResource), bytes);
        }
        std::mem::transmute::<usize, CopyTexture>(own(this, 1))(this, to, x, y, z, from, part)
    }
}

unsafe extern "system" fn copy_resource(this: *mut c_void, to: *mut c_void, from: *mut c_void) {
    // SAFETY: the call's own resources; the host's own method.
    unsafe {
        let desc = ID3D12Resource::from_raw_borrowed(&from).map(|r| r.GetDesc());
        let bytes = desc.map_or(0, |d| if d.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER { d.Width } else { 0 });
        add(this, from, to, bytes);
        std::mem::transmute::<usize, CopyResource>(own(this, 2))(this, to, from)
    }
}

/// With the card's times on, counts the copies of `list`, an open one, and
/// of every list that shares its method table.
pub(crate) fn watch(list: &ID3D12GraphicsCommandList) {
    if !crate::cardzones::times() {
        return;
    }
    let ours = [copy_buffer as *const () as usize, copy_texture as *const () as usize, copy_resource as *const () as usize];
    // SAFETY: an interface pointer points at its method table's address; the
    // entries replaced are of the functions' own types, and the ones they
    // call are kept before; the slots are those of the interface.
    unsafe {
        let table = *(list.as_raw() as *const *mut ID3D12GraphicsCommandList_Vtbl);
        let slots = [
            (&raw mut (*table).CopyBufferRegion).cast::<usize>(),
            (&raw mut (*table).CopyTextureRegion).cast::<usize>(),
            (&raw mut (*table).CopyResource).cast::<usize>(),
        ];
        if *slots[0] == ours[0] {
            return;
        }
        let mut tables = TABLES.write().unwrap_or_else(|e| e.into_inner());
        if *slots[0] == ours[0] {
            return;
        }
        let mut old = 0;
        let size = size_of::<ID3D12GraphicsCommandList_Vtbl>();
        if VirtualProtect(table as *const c_void, size, PAGE_READWRITE, &mut old) == 0 {
            return;
        }
        tables.get_or_insert_with(Default::default).insert(table as usize, slots.map(|slot| *slot));
        for (slot, ours) in slots.into_iter().zip(ours) {
            *slot = ours;
        }
        VirtualProtect(table as *const c_void, size, old, &mut old);
    }
}

/// What the CPU wrote for the card (`LARP_CARD_TIMES`), by its place.
pub(crate) enum Wrote {
    /// A list's scratch memory (constants, tables; the card's own memory).
    Scratch,
    /// Upload arenas (the fed heap, buffer objects).
    Staging,
    /// Upload buffers of their own.
    Own,
    /// Geometry pieces.
    Pieces,
    /// Textures.
    Textures,
    /// Ray tracing tables.
    RayTracing,
}

static WROTE: [[std::sync::atomic::AtomicU64; 2]; 6] = [const { [const { std::sync::atomic::AtomicU64::new(0) }; 2] }; 6];

#[inline(always)]
pub(crate) fn wrote(what: Wrote, bytes: u64) {
    if crate::cardzones::times() {
        let [n, b] = &WROTE[what as usize];
        n.fetch_add(1, Relaxed);
        b.fetch_add(bytes, Relaxed);
    }
}

/// Behind the report of the card's time: the copies since the last one.
pub(crate) fn report(frames: f64) {
    let names = ["list scratch", "upload arenas", "upload buffers of their own", "geometry pieces", "textures", "ray tracing"];
    let wrote: Vec<String> = names
        .iter()
        .zip(&WROTE)
        .map(|(name, of)| {
            let [n, bytes] = of.each_ref().map(|c| c.swap(0, Relaxed) as f64 / frames);
            format!("{name} {n:.1} ({:.2} MB)", bytes / 1048576.0)
        })
        .collect();
    tracing::info!("what the CPU wrote for the card (LARP_CARD_TIMES), per frame: {}", wrote.join("; "));
    let rates = crate::list::shading_rates();
    if !rates.is_empty() {
        tracing::info!("the title's shading rates (LARP_CARD_TIMES), over {frames:.0} frames, rate and combiners: {rates:x?}");
    }
    let Some(sums) = SUMS.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    // SAFETY: this program's own image.
    let base = unsafe { windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()) } as usize;
    let mb = |bytes: u64| bytes as f64 / 1048576.0 / frames;
    let mut ways: HashMap<(i32, &str, &str), (u64, u64)> = HashMap::new();
    for (&(kind, from, to, _), &(bytes, n)) in &sums {
        let way = ways.entry((kind, from, to)).or_default();
        way.0 += bytes;
        way.1 += n;
    }
    let mut ways: Vec<_> = ways.into_iter().collect();
    ways.sort_by_key(|w| std::cmp::Reverse(w.1.0));
    let queue = |kind: i32| match kind {
        0 => "graphics",
        2 => "compute",
        3 => "copy",
        _ => "other",
    };
    let ways: Vec<String> = ways
        .iter()
        .map(|((kind, from, to), (bytes, n))| format!("{} queue, {from} to {to} {:.2} MB ({:.1})", queue(*kind), mb(*bytes), *n as f64 / frames))
        .collect();
    let mut places: Vec<_> = sums.into_iter().collect();
    places.sort_by_key(|p| std::cmp::Reverse(p.1.0));
    let places: Vec<String> = places
        .iter()
        .take(16)
        .map(|((kind, from, to, stack), (bytes, n))| {
            let stack: Vec<String> = stack.iter().map(|&p| format!("+0x{:x}", p.wrapping_sub(base))).collect();
            format!("{} {from} to {to} {:.2} MB ({:.1}) at {}", queue(*kind), mb(*bytes), *n as f64 / frames, stack.join(" < "))
        })
        .collect();
    tracing::info!(
        "the card's copies (LARP_CARD_TIMES), per frame over {frames:.0} frames, MB (copies): {}; by the code that \
         recorded them: {}",
        ways.join("; "),
        places.join("; ")
    );
}
