//! Trims cold NVIDIA DXCache mappings from the Windows working set, at the start ([`run`]) and, when the PC is short of memory, in play ([`Play`]).

use std::sync::Once;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Memory::WIN32_MEMORY_REGION_INFORMATION;

/// Looks for views, then the thread ends.
const LOOKS: u32 = 5;
const PIECE: usize = 64 << 20;
const PAGE: usize = 4096;

/// Seconds between looks and whether views are taken out; `None` off.
fn switch() -> Option<(u64, bool)> {
    let v = std::env::var("LARP_DRIVER_CACHE_TRIM").unwrap_or_else(|_| "1".to_owned());
    match v.trim() {
        "report" => Some((60, false)),
        "1" => Some((60, true)),
        s => s.parse::<u64>().ok().filter(|&n| n >= 2).map(|n| (n, true)),
    }
}

/// Whether a mapped file is the driver's shader cache, by its path as the
/// system gives it (`\Device\HarddiskVolumeN\...\NVIDIA\DXCache\x.nvph`). By the driver's own file type
/// too: a folder moved to another drive behind a link comes under the name it has there.
fn is_driver_cache(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    path.contains("\\nvidia\\dxcache\\") || path.ends_with(".nvph")
}

/// Called from periodic host maintenance. Scans and trims on its own worker.
pub(crate) fn start() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        warm_soon();
        let Some((every, trim)) = switch() else {
            return;
        };
        if let Err(error) = std::thread::Builder::new()
            .name("larp-driver-cache".into())
            .spawn(move || run(every, trim))
        {
            tracing::warn!(%error, "could not start the driver cache trimmer");
        }
    });
}

// ---- WERFESR: startup warm-map, from VODKA a40d8cf (GPL-3.0-or-later), opt-in (LARP_DXCACHE_WARM=1) ----
// NVIDIA maps its DXCache file only when the first uncached pipeline is compiled. In VODKA's runs that
// first compile in the world froze the game 4 to 12 s while the driver mapped gigabytes. Compiling one
// throwaway pipeline right at the start makes the driver map it then, before the world is drawn.

/// No view of a gigabyte or more yet: the driver has not mapped its cache.
fn needs_probe(views: &[CacheView]) -> bool {
    !views.iter().any(|v| v.len >= 1 << 30)
}

/// An internal, never dispatched PSO. Its literal changes on every launch so the driver cannot
/// answer it from its own cache, and it survives optimisation because the shader writes it out.
fn compile_probe() -> windows::core::Result<()> {
    use crate::host;
    use std::mem::ManuallyDrop;
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_COMPUTE_PIPELINE_STATE_DESC, D3D12_ROOT_PARAMETER_TYPE_UAV, D3D12_SHADER_BYTECODE, ID3D12PipelineState,
    };
    use windows::core::s;
    let device = &host::host().ok_or_else(windows::core::Error::empty)?.device;
    let literal = std::time::UNIX_EPOCH.elapsed().unwrap_or_default().as_millis() as u32;
    let source = format!("RWByteAddressBuffer u : register(u0); [numthreads(1,1,1)] void main() {{ u.Store(0, {literal}u); }}");
    let code = host::compile(&source, s!("main"), s!("cs_5_1"))?;
    let params = [host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 0)];
    let root = host::root_signature_from_params(device, &params)?;
    let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        pRootSignature: ManuallyDrop::new(Some(root)),
        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
        ..Default::default()
    };
    // SAFETY: the signature and shader bytes live through creation.
    let result = unsafe { device.CreateComputePipelineState::<ID3D12PipelineState>(&desc) };
    drop(ManuallyDrop::into_inner(desc.pRootSignature));
    result.map(drop)
}

/// With `LARP_DXCACHE_WARM=1`: on its own idle thread, compiles the probe when the driver's cache is
/// not mapped yet, then takes the freshly mapped views out of the working set as the trimmer does.
fn warm_soon() {
    if !std::env::var("LARP_DXCACHE_WARM").is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true")) {
        return;
    }
    let spawned = std::thread::Builder::new().name("larp-cache-warm".into()).spawn(|| {
        let started = Instant::now();
        let views = find();
        if !needs_probe(&views) {
            tracing::info!(views = views.len(), "driver shader cache: startup warm-map not needed (already mapped)");
            crate::featlog!("dxcache_warm", "not needed: the driver's cache is already mapped ({} views)", views.len());
            return;
        }
        crate::featlog!("dxcache_warm", "the driver's cache is not mapped yet ({} views): compiling a throwaway pipeline", views.len());
        let status = match compile_probe() {
            Ok(()) => "compiled",
            Err(_) => "compile failed",
        };
        let views = find();
        let mapped_mb: u64 = views.iter().map(|v| v.len as u64).sum::<u64>() >> 20;
        let trim = switch().is_some_and(|(_, trim)| trim);
        let skipped: u64 = if trim { views.iter().map(take_out).sum() } else { 0 };
        tracing::info!(
            status, views = views.len(), mapped_mb, warm_mapped = !needs_probe(&views), trimmed = trim, skipped,
            elapsed_ms = started.elapsed().as_millis(),
            "driver shader cache: startup warm-map (LARP_DXCACHE_WARM)"
        );
        crate::featlog!(
            "dxcache_warm",
            "probe {status}; {} views of {mapped_mb} MB mapped now; warm-mapped {}; taken out of the working set {} (pieces skipped {skipped}); {} ms",
            views.len(), !needs_probe(&views), trim, started.elapsed().as_millis()
        );
    });
    if let Err(error) = spawned {
        tracing::warn!(%error, "could not start the driver cache warm-map");
    }
}

// ---- WERFESR: the driver's cache while the device is made ----------------------------------------
// 2026-12-21: `D3D12CreateDevice` took 4 minutes twice. The driver read gigabytes of a mapped file page by
// page meanwhile, all of it stayed in the game's working set, and the engine then started with 3 GB of free
// RAM instead of 10. The trimmer above starts only once the title draws, so it never saw that.

/// How long the device may take before the watch does anything.
const DEVICE_SLOW: Duration = Duration::from_secs(5);

/// Watches the making of the device until dropped; a device made in time costs one sleeping thread.
pub(crate) struct DeviceWatch(Option<std::sync::mpsc::Sender<()>>);

impl Drop for DeviceWatch {
    fn drop(&mut self) {
        // Closing the channel ends the watch, which then says what it saw.
        self.0.take();
    }
}

/// Past [`DEVICE_SLOW`], takes what the driver has read of its cache out of the working set every 2 s (not
/// with `LARP_DRIVER_CACHE_TRIM` off or `report`), and says at the end how long the device took and which
/// mapped file was the largest: its name only, never its folder (a log may be shared).
pub(crate) fn watch_device() -> DeviceWatch {
    let (send, done) = std::sync::mpsc::channel::<()>();
    let spawned = std::thread::Builder::new().name("larp-device-watch".into()).spawn(move || {
        use std::sync::mpsc::RecvTimeoutError::Timeout;
        let started = Instant::now();
        let trim = switch().is_some_and(|(_, trim)| trim);
        let mut wait = DEVICE_SLOW;
        let mut largest: Option<(String, usize)> = None;
        while done.recv_timeout(wait) == Err(Timeout) {
            wait = Duration::from_secs(2);
            for view in file_views(|_| true) {
                if trim && is_driver_cache(&view.path) {
                    take_out(&view);
                }
                if largest.as_ref().is_none_or(|(_, len)| view.len > *len) {
                    largest = Some((file_name(&view.path).to_owned(), view.len));
                }
            }
        }
        let took = started.elapsed();
        if took < DEVICE_SLOW {
            return;
        }
        let (file, len) = largest.unwrap_or_default();
        tracing::warn!(
            seconds = took.as_secs(),
            largest_mapped_file = %file,
            mapped_mb = len >> 20,
            trimmed = trim,
            "driver shader cache: the graphics driver took long to make the device"
        );
    });
    DeviceWatch(spawned.is_ok().then_some(send))
}

fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

#[derive(Clone, PartialEq, Eq)]
struct CacheView {
    base: usize,
    len: usize,
    path: String,
}

fn run(every: u64, trim: bool) {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_IDLE,
    };
    // SAFETY: sets the priority of this background maintenance worker to IDLE
    // so VirtualQuery / VirtualUnlock address-space walks never preempt title
    // or D3D12 threads on 6C/12T CPUs.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_IDLE);
    }
    let mut done: Vec<CacheView> = Vec::new();
    for look in 1..=LOOKS {
        std::thread::sleep(Duration::from_secs(every));
        let t0 = Instant::now();
        let views = find();
        done.retain(|view| views.contains(view));
        let mapped: u64 = views.iter().map(|v| v.len as u64).sum();
        let fresh: Vec<_> = views.iter().filter(|v| !done.contains(v)).collect();
        // `resident()` issues hundreds of `K32QueryWorkingSetEx` syscalls across
        // gigabytes of DXCache mappings, holding the process working-set lock
        // for ~15-19 seconds per look. Only query working-set residency in
        // diagnostic `report` mode where no trimming occurs.
        let back: u64 = if !trim {
            done.iter().map(|v| resident(v.base, v.len)).sum()
        } else {
            0
        };
        let before: u64 = if !trim {
            fresh.iter().map(|v| resident(v.base, v.len)).sum()
        } else {
            0
        };
        let mut skipped = 0;
        if trim && !fresh.is_empty() {
            for &view in &fresh {
                if look == 1 && std::env::var("LARP_RAM_PREFETCH").is_ok_and(|v| v.trim() == "1") {
                    note_used(view);
                }
                let missed = take_out(view);
                skipped += missed;
                if missed == 0 {
                    done.push(view.clone());
                }
            }
        }
        let mb = |b: u64| b >> 20;
        tracing::info!(
            "driver shader cache (LARP_DRIVER_CACHE_TRIM), look {look} of {LOOKS}: {} views of {} MB mapped; new views {} \
             {}; pieces skipped as the range was no longer that view {} (must be 0); {} ms",
            views.len(),
            mb(mapped),
            fresh.len(),
            if trim {
                if fresh.is_empty() {
                    "already trimmed".to_owned()
                } else {
                    "trimmed from working set".to_owned()
                }
            } else {
                format!(
                    "with {} MB in the working set (report: left in); earlier views {} MB resident",
                    mb(before),
                    mb(back),
                )
            },
            skipped,
            t0.elapsed().as_millis(),
        );
    }
    if trim {
        in_play();
    }
}

// ---- PANDIK: the driver's cache while somebody plays ----------------------------------------------
// The looks above end after five minutes, and take out only what they have not taken out before: what the driver reads again in play
// stays in the game's working set. On a PC of 16 GB that was gigabytes with less than 1 GB free, and the textures were held back for
// want of that room (`larp_loader::texture_keep` leaves 1.5 GiB alone). As in the native version (`system/trim.rs`, `Play`).

/// When the driver's files go in play.
#[derive(Default)]
struct Play {
    /// Since when the PC is short of memory without a break.
    short: Option<Instant>,
    /// When a pipeline was wanted last.
    wanted: Option<Instant>,
    /// When they went last.
    went: Option<Instant>,
}

impl Play {
    /// Less than this is free: what the textures want to be left alone, and some more.
    const BELOW: u64 = 2 << 30;
    /// It has been so for this long: not a moment's need.
    const LASTS: Duration = Duration::from_secs(20);
    /// Nobody has waited for a pipeline for this long (the driver holds a lock while it reads its files).
    const CALM: Duration = Duration::from_secs(2);
    /// What the driver wants again comes back, and may stay for so long.
    const EVERY: Duration = Duration::from_secs(120);

    /// One look at `now`: whether they go.
    fn may(&mut self, now: Instant, free: u64, wanted: bool) -> bool {
        let since = |when: Option<Instant>| when.map(|when| now.saturating_duration_since(when));
        if wanted {
            self.wanted = Some(now);
        }
        if free < Self::BELOW {
            self.short.get_or_insert(now);
        } else {
            self.short = None;
        }
        let goes = since(self.short).is_some_and(|short| short >= Self::LASTS)
            && since(self.wanted).is_none_or(|quiet| quiet >= Self::CALM)
            && since(self.went).is_none_or(|went| went >= Self::EVERY);
        if goes {
            self.went = Some(now);
        }
        goes
    }
}

/// Whether the textures want the room: with the rules for them off nothing here happens.
static WANTS_ROOM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// One of the rules for textures is on (`larp_loader::texture_keep::wants_room`): from now on the driver's files go in play as well
/// (not with `LARP_RAM_TRIM_PLAY=0`).
pub fn room_for_textures_wanted() {
    WANTS_ROOM.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn in_play() {
    if std::env::var("LARP_RAM_TRIM_PLAY").is_ok_and(|v| matches!(v.trim(), "0" | "off")) {
        return;
    }
    let mut play = Play::default();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        if !WANTS_ROOM.load(std::sync::atomic::Ordering::Relaxed) {
            continue;
        }
        let free = || crate::host::available_physical_ram();
        let Some(before) = free() else { return };
        if !play.may(Instant::now(), before, crate::pipeline::making() != 0) {
            continue;
        }
        let t0 = Instant::now();
        let views = find();
        let skipped: u64 = views.iter().map(take_out).sum();
        tracing::info!(
            free_before_mb = before >> 20,
            free_mb = free().unwrap_or(0) >> 20,
            views = views.len(),
            skipped,
            ms = t0.elapsed().as_millis() as u64,
            "driver shader cache: taken out of the working set in play, as the PC is short of memory (LARP_RAM_TRIM_PLAY)"
        );
    }
}

/// Pages of the driver's cache in RAM right before the first trim, by 2 MiB of address space: what the
/// start's pipelines used of it (a slow device creation's reads were taken out as they came).
static USED: std::sync::Mutex<Vec<(usize, [u64; 8])>> = std::sync::Mutex::new(Vec::new());

/// Those pages, once; none unless asked for (`LARP_RAM_PREFETCH=1`) and already trimmed.
pub fn driver_cache_used() -> Option<Vec<(usize, [u64; 8])>> {
    let mut used = USED.lock().unwrap_or_else(|e| e.into_inner());
    (!used.is_empty()).then(|| std::mem::take(&mut *used))
}

/// The most of the cache worth looking after.
const USED_MOST: usize = 1 << 30;

fn note_used(view: &CacheView) {
    use windows_sys::Win32::System::ProcessStatus::{K32QueryWorkingSetEx, PSAPI_WORKING_SET_EX_INFORMATION};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    const CHUNK: usize = 512 * PAGE;
    let t0 = Instant::now();
    // SAFETY: plain integers; all zero is a valid value.
    let mut info: [PSAPI_WORKING_SET_EX_INFORMATION; 512] = unsafe { std::mem::zeroed() };
    let (mut found, mut pages) = (Vec::new(), 0usize);
    let (mut at, end) = (view.base, view.base + view.len);
    while at < end {
        let stop = end.min((at / CHUNK + 1) * CHUNK);
        let n = (stop - at) / PAGE;
        for (i, one) in info[..n].iter_mut().enumerate() {
            one.VirtualAddress = (at + i * PAGE) as *mut _;
            one.VirtualAttributes.Flags = 0;
        }
        let bytes = (n * size_of::<PSAPI_WORKING_SET_EX_INFORMATION>()) as u32;
        // SAFETY: our own process and an array of the length given; no address in it is dereferenced.
        if unsafe { K32QueryWorkingSetEx(GetCurrentProcess(), info.as_mut_ptr().cast(), bytes) } != 0 {
            let mut bits = [0u64; 8];
            for one in &info[..n] {
                let page = one.VirtualAddress as usize % CHUNK / PAGE;
                // SAFETY: the call filled the flags; bit 0 is `Valid`.
                bits[page / 64] |= ((unsafe { one.VirtualAttributes.Flags } & 1) as u64) << (page % 64);
            }
            let set: usize = bits.iter().map(|w| w.count_ones() as usize).sum();
            if set != 0 {
                pages += set;
                found.push((at / CHUNK, bits));
            }
        }
        at = stop;
    }
    let looked_after = pages * PAGE <= USED_MOST;
    tracing::info!(
        used_mb = pages * PAGE >> 20,
        looked_after,
        ms = t0.elapsed().as_millis() as u64,
        "driver shader cache: used by the start's pipelines, read back in the world while RAM is free (LARP_RAM_PREFETCH)"
    );
    if looked_after {
        USED.lock().unwrap_or_else(|e| e.into_inner()).append(&mut found);
    }
}

fn query(at: usize) -> Option<windows_sys::Win32::System::Memory::MEMORY_BASIC_INFORMATION> {
    use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
    // SAFETY: plain data filled in by the query.
    let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: a valid out pointer of the right size.
    (unsafe { VirtualQuery(at as *const _, &mut m, size_of_val(&m)) } != 0).then_some(m)
}

fn mapped_path(at: usize) -> Option<String> {
    use windows_sys::Win32::System::ProcessStatus::K32GetMappedFileNameW;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut name = [0u16; 1024];
    // SAFETY: queries a mapping in this process and writes at most name.len() words.
    let n = unsafe {
        K32GetMappedFileNameW(
            GetCurrentProcess(),
            at as *const _,
            name.as_mut_ptr(),
            name.len() as u32,
        )
    };
    (n > 0 && (n as usize) < name.len()).then(|| String::from_utf16_lossy(&name[..n as usize]))
}

/// Query the whole allocation containing `at`, even across protection changes.
/// Cache only the API address. The mapping can change between pieces.
fn allocation_info(at: usize) -> Option<WIN32_MEMORY_REGION_INFORMATION> {
    use std::ffi::c_void;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows_sys::Win32::System::Memory::MemoryRegionInfo;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    type Query = unsafe extern "system" fn(*mut c_void, *const c_void, i32, *mut c_void, usize, *mut usize) -> i32;
    static API: std::sync::OnceLock<Option<Query>> = std::sync::OnceLock::new();
    let query = API.get_or_init(|| {
        if crate::host::on_wine() {
            return None;
        }
        // SAFETY: the memory API set resolves to an already loaded system
        // module. The signature matches QueryVirtualMemoryInformation.
        unsafe {
            let module = GetModuleHandleA(c"api-ms-win-core-memory-l1-1-4.dll".as_ptr().cast());
            if module.is_null() {
                return None;
            }
            let proc = GetProcAddress(module, c"QueryVirtualMemoryInformation".as_ptr().cast())?;
            Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Query>(proc))
        }
    });
    let query = query.as_ref()?;

    let mut info = WIN32_MEMORY_REGION_INFORMATION::default();
    // SAFETY: the query inspects our own address space and fills the
    // supplied structure. The allocation can disappear between queries.
    let ok = unsafe {
        query(
            GetCurrentProcess(),
            at as *const _,
            MemoryRegionInfo,
            std::ptr::from_mut(&mut info).cast(),
            size_of_val(&info),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(info)
}

fn allocation_end(base: usize, from: usize) -> Option<usize> {
    let info = allocation_info(base)?;
    let end = base.checked_add(info.RegionSize)?;
    (info.AllocationBase as usize == base && end >= from && end.is_multiple_of(PAGE)).then_some(end)
}

/// Skip the allocation in one query where possible, falling back to
/// galloping and binary search with `VirtualQuery` from `from`.
/// Avoids walking tens of thousands of 4KB/64KB sub-regions inside fragmented
/// `MEM_PRIVATE` game arenas or 16 GB DXCache `MEM_MAPPED` views (cut `find()`
/// from ~80,000 ms / 35% kernel CPU down to <50 ms).
fn skip_allocation(alloc_base: usize, from: usize) -> usize {
    allocation_end(alloc_base, from).unwrap_or_else(|| walk_allocation(alloc_base, from))
}

fn walk_allocation(alloc_base: usize, from: usize) -> usize {
    let mut lo = from;
    let mut step = 64usize << 10; // start at 64 KiB
    let mut hi: Option<usize> = None;
    while let Some(probe) = lo.checked_add(step) {
        if let Some(m) = query(probe)
            && m.AllocationBase as usize == alloc_base
        {
            lo = (m.BaseAddress as usize).saturating_add(m.RegionSize);
            step = step.saturating_mul(2).min(1usize << 30);
        } else {
            hi = Some(probe);
            break;
        }
    }
    let Some(mut hi) = hi else {
        return lo;
    };
    while lo < hi {
        let mid = lo + ((hi - lo) / 2);
        let aligned = mid & !(PAGE - 1);
        if aligned <= lo {
            if let Some(m) = query(lo)
                && m.AllocationBase as usize == alloc_base
            {
                lo = (m.BaseAddress as usize).saturating_add(m.RegionSize);
            }
            break;
        }
        if let Some(m) = query(aligned)
            && m.AllocationBase as usize == alloc_base
        {
            lo = (m.BaseAddress as usize).saturating_add(m.RegionSize);
        } else {
            hi = aligned;
        }
    }
    lo
}

// memoryapi.h: MappedDataFile is the second bit, independent of other attributes.
const MAPPED_DATA_FILE: u32 = 1 << 1;

/// At an allocation boundary the region query gives us its complete extent
/// without first walking the page table of a potentially multi-GiB region.
/// A hole, an interior address after a concurrent remap, or unavailable
/// metadata goes through the original VirtualQuery walk.
fn allocation_span(at: usize, info: &WIN32_MEMORY_REGION_INFORMATION) -> Option<(usize, bool)> {
    let end = at.checked_add(info.RegionSize)?;
    if at == 0 || info.AllocationBase as usize != at || end <= at || !end.is_multiple_of(PAGE) {
        return None;
    }
    // SAFETY: the query initializes this union. All bit patterns are valid u32s.
    let flags = unsafe { info.Anonymous.Flags };
    Some((end, flags & MAPPED_DATA_FILE != 0))
}

fn scan_region(at: usize) -> Option<(usize, bool)> {
    use windows_sys::Win32::System::Memory::MEM_MAPPED;
    if let Some(span) = allocation_info(at).and_then(|info| allocation_span(at, &info)) {
        return Some(span);
    }
    let m = query(at)?;
    let base = m.BaseAddress as usize;
    let alloc = m.AllocationBase as usize;
    let next = base.checked_add(m.RegionSize)?;
    if alloc == 0 {
        return Some((next, false));
    }
    if m.Type == MEM_MAPPED && alloc == base && base == at {
        let len = view_len(base);
        return if len == 0 { Some((next, false)) } else { Some((base.checked_add(len)?, true)) };
    }
    Some((skip_allocation(alloc, next), false))
}

/// The views of the driver's shader cache in the process.
fn find() -> Vec<CacheView> {
    file_views(is_driver_cache)
}

/// The mapped data files of 4 MiB or more in the process whose path is `wanted`.
fn file_views(wanted: impl Fn(&str) -> bool) -> Vec<CacheView> {
    const MIN_CACHE_REGION: usize = 4 << 20;
    let mut views = Vec::new();
    let mut at = 0usize;
    let mut steps = 0u32;
    while let Some((end, file)) = scan_region(at) {
        if end <= at {
            break;
        }
        let len = end - at;
        if file && len >= MIN_CACHE_REGION
            && let Some(path) = mapped_path(at).filter(|p| wanted(p))
        {
            views.push(CacheView { base: at, len, path });
        }
        at = end;
        steps = steps.wrapping_add(1);
        if steps.is_multiple_of(128) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    views
}

/// The length of the view at `base`: its regions while they share it as
/// their allocation base (O(log N) via [`skip_allocation`]).
fn view_len(base: usize) -> usize {
    let Some(m) = query(base) else {
        return 0;
    };
    if m.AllocationBase as usize != base {
        return 0;
    }
    let end = skip_allocation(base, (m.BaseAddress as usize).saturating_add(m.RegionSize));
    end.saturating_sub(base)
}

/// A single allocation snapshot must cover both endpoints of `[at, last]`.
fn covers_piece(
    view: &CacheView,
    at: usize,
    last: usize,
    info: &WIN32_MEMORY_REGION_INFORMATION,
) -> bool {
    // SAFETY: the query initialized the union; all bit patterns are valid u32s.
    let flags = unsafe { info.Anonymous.Flags };
    flags & MAPPED_DATA_FILE != 0
        && info.AllocationBase as usize == view.base
        && info.RegionSize == view.len
        && view.base <= at
        && at <= last
        && view
            .base
            .checked_add(info.RegionSize)
            .is_some_and(|end| last < end)
}

fn still_view(view: &CacheView, at: usize, last: usize) -> bool {
    // VirtualQuery can scan the whole remaining run of identical pages
    // at each endpoint, repeatedly walking the tail of a multi-GiB view.
    if let Some(info) = allocation_info(at) {
        return covers_piece(view, at, last, &info);
    }
    // Wine, older Windows, or a failed query. Never retry a known mismatch.
    [at, last].into_iter().all(|addr| {
        query(addr).is_some_and(|m| {
            m.Type == windows_sys::Win32::System::Memory::MEM_MAPPED
                && m.AllocationBase as usize == view.base
        })
    })
}

/// Bytes of `[base, base + len)` in the working set, by `QueryWorkingSetEx`
/// a piece at a time with a 1 ms pause between.
fn resident(base: usize, len: usize) -> u64 {
    use windows_sys::Win32::System::ProcessStatus::K32QueryWorkingSetEx;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut q: Vec<[usize; 2]> = Vec::with_capacity(PIECE / PAGE);
    let mut pages = 0u64;
    let mut at = base;
    while at < base + len {
        let n = PIECE.min(base + len - at);
        q.clear();
        q.extend((0..n / PAGE).map(|i| [at + i * PAGE, 0]));
        // SAFETY: our own process; `q` holds that many entries of two words
        // (address, attributes), as the call's structure is laid out.
        if unsafe {
            K32QueryWorkingSetEx(
                GetCurrentProcess(),
                q.as_mut_ptr().cast(),
                size_of_val(&q[..]) as u32,
            )
        } != 0
        {
            pages += q.iter().filter(|e| e[1] & 1 != 0).count() as u64;
        }
        at += n;
        std::thread::sleep(Duration::from_millis(1));
    }
    pages * PAGE as u64
}

/// Takes `[base, base + len)` out of the working set, [`PIECE`] bytes at a
/// time with 2 ms between, each piece only while the range is still that
/// view. Returns the pieces skipped (must be 0).
fn take_out(view: &CacheView) -> u64 {
    use windows_sys::Win32::System::Memory::VirtualUnlock;
    let mut at = view.base;
    let Some(end) = view.base.checked_add(view.len) else {
        return view.len.div_ceil(PIECE) as u64;
    };
    let mut skipped = 0;
    while at < end {
        let n = PIECE.min(end - at);
        if !still_view(view, at, at + n - 1)
            || mapped_path(at).as_deref() != Some(view.path.as_str())
        {
            skipped += (end - at).div_ceil(PIECE) as u64;
            break;
        }
        // SAFETY: a view of the process's own, checked just above; on memory
        // that is not locked the call fails with ERROR_NOT_LOCKED and has
        // taken the pages out of the working set.
        unsafe { VirtualUnlock(at as *const _, n) };
        at += n;
        std::thread::sleep(Duration::from_millis(2));
    }
    skipped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_names_a_mapped_file_without_its_folder() {
        assert_eq!(file_name(r"\Device\HarddiskVolume3\Users\someone\NVIDIA\DXCache\ab.nvph"), "ab.nvph");
        assert_eq!(file_name("ab.nvph"), "ab.nvph");
    }

    #[test]
    fn in_play_they_go_when_it_stays_short_and_not_again_at_once() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let (short, plenty) = (1 << 30, 3 << 30);
        let mut play = Play::default();
        assert!((0..20).all(|s| !play.may(at(s), short, false)));
        // A pipeline is wanted just then: later.
        assert!(!play.may(at(20), short, true) && !play.may(at(21), short, false));
        assert!(play.may(at(22), short, false));
        assert!((23..142).all(|s| !play.may(at(s), short, false)));
        assert!(play.may(at(142), short, false));
        // Enough for a moment: the time begins again.
        assert!(!play.may(at(300), plenty, false) && !play.may(at(301), short, false));
        assert!(!play.may(at(320), short, false) && play.may(at(321), short, false));
    }

    #[test]
    fn a_device_made_in_time_ends_the_watch_at_once() {
        let started = Instant::now();
        drop(watch_device());
        assert!(started.elapsed() < DEVICE_SLOW);
    }

    #[test]
    fn skips_a_partly_committed_reservation_without_crossing_its_end() {
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
        };

        let size = 32 * PAGE;
        // SAFETY: reserve private pages and commit only the first one.
        let ptr = unsafe { VirtualAlloc(std::ptr::null_mut(), size, MEM_RESERVE, PAGE_READWRITE) };
        assert!(!ptr.is_null());
        let base = ptr as usize;
        // SAFETY: the first page lies in our reservation.
        let committed = unsafe { VirtualAlloc(ptr, PAGE, MEM_COMMIT, PAGE_READWRITE) };
        let from = base + PAGE;
        let direct = allocation_end(base, from);
        let walked = walk_allocation(base, from);
        let skipped = skip_allocation(base, from);
        let scanned = scan_region(base);
        let interior = allocation_end(from, from + PAGE);
        let too_short = allocation_end(base, base + size + PAGE);
        let private = CacheView {
            base,
            len: size,
            path: String::new(),
        };
        let mistaken_for_file = still_view(&private, from, base + size - 1);
        // SAFETY: release the whole reservation by its original base.
        unsafe { VirtualFree(ptr, 0, MEM_RELEASE) };
        assert_eq!(committed, ptr);
        assert_eq!(walked, base + size);
        assert_eq!(skipped, walked);
        assert_eq!(scanned, Some((walked, false)));
        assert!(direct.is_none_or(|end| end == walked));
        assert_eq!(interior, None);
        assert_eq!(too_short, None);
        assert!(!mistaken_for_file);
    }

    #[cfg(windows)]
    #[test]
    fn interior_query_recognizes_a_real_read_only_data_view() {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY, UnmapViewOfFile,
        };

        // A separate data view of the first four pages of this test binary.
        // Do not trim it or inspect any caller-owned cache.
        let file = std::fs::File::open(std::env::current_exe().unwrap()).unwrap();
        let len = PAGE * 4;
        // SAFETY: the file stays open through creation, and the mapped view
        // holds a reference to the mapping after the handle is closed.
        let mapped = unsafe {
            let handle = CreateFileMappingW(
                file.as_raw_handle(), std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null(),
            );
            assert!(!handle.is_null());
            let mapped = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, len);
            CloseHandle(handle);
            mapped
        };
        let base = mapped.Value as usize;
        assert_ne!(base, 0);
        let view = CacheView { base, len, path: String::new() };
        let at = base + PAGE;
        let last = base + len - 1;
        let info = allocation_info(at);
        let span = scan_region(base);
        let valid = still_view(&view, at, last);
        // SAFETY: the test owns this view and no longer queries it.
        unsafe { UnmapViewOfFile(mapped) };
        assert!(valid);
        assert_eq!(span, Some((base + len, true)));
        use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
        // SAFETY: look up a symbol in an already loaded system module.
        let supported = unsafe {
            let module = GetModuleHandleA(c"api-ms-win-core-memory-l1-1-4.dll".as_ptr().cast());
            !module.is_null()
                && GetProcAddress(module, c"QueryVirtualMemoryInformation".as_ptr().cast()).is_some()
        };
        if supported && !crate::host::on_wine() {
            assert!(info.is_some(), "native query rejected the test file mapping");
        }
        if let Some(info) = info {
            assert!(covers_piece(&view, at, last, &info));
        }
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn checks_both_endpoints_and_identity_of_large_file_views() {
        // Synthetic metadata only. No large mapping or working-set changes.
        let base = 1usize << 36;
        let len = 16usize << 30;
        let end = base + len;
        let view = CacheView {
            base,
            len,
            path: String::new(),
        };
        let mut info = WIN32_MEMORY_REGION_INFORMATION {
            AllocationBase: base as *mut _,
            RegionSize: len,
            ..Default::default()
        };
        info.Anonymous.Flags = 0b10; // MappedDataFile
        assert!(covers_piece(&view, base, end - 1, &info));
        info.Anonymous.Flags = 0b10000010; // Also carries an unrelated attribute.
        assert_eq!(allocation_span(base, &info), Some((end, true)));
        assert_eq!(allocation_span(base + PAGE, &info), None);
        let mut fake = info;
        fake.RegionSize = 0;
        assert_eq!(allocation_span(base, &fake), None);
        fake.RegionSize = usize::MAX;
        assert_eq!(allocation_span(base, &fake), None);
        fake.RegionSize = len;
        fake.Anonymous.Flags = 1;
        assert_eq!(allocation_span(base, &fake), Some((end, false)));
        assert_eq!(len / PIECE, 256);
        for at in (base..end).step_by(PIECE) {
            assert!(covers_piece(&view, at, at + PIECE - 1, &info));
        }
        assert!(covers_piece(&view, end - PAGE, end - 1, &info));
        assert!(!covers_piece(&view, base - PAGE, base, &info));
        assert!(!covers_piece(&view, end - PAGE, end, &info));
        assert!(!covers_piece(&view, end, end - 1, &info));

        // Even if the current piece still fits, a replacement is not this view.
        let at = base + PIECE;
        let last = at + PIECE - 1;
        info.AllocationBase = (base + PAGE) as *mut _;
        assert!(!covers_piece(&view, at, last, &info));
        info.AllocationBase = base as *mut _;
        for size in [len - PAGE, len + PAGE] {
            info.RegionSize = size;
            assert!(!covers_piece(&view, at, last, &info));
        }
        info.RegionSize = len;
        // Unknown, private, image, pagefile and physical mappings.
        for flags in [0, 1, 4, 8, 16] {
            info.Anonymous.Flags = flags;
            assert!(!covers_piece(&view, at, last, &info));
        }
    }

    #[test]
    fn skips_all_pieces_if_the_view_end_overflows() {
        let view = CacheView {
            base: usize::MAX - PAGE + 1,
            len: PIECE + PAGE,
            path: String::new(),
        };
        assert_eq!(take_out(&view), 2);
    }

    #[test]
    fn names_the_driver_cache() {
        assert!(is_driver_cache(
            r"\Device\HarddiskVolume3\Users\x\AppData\Local\NVIDIA\DXCache\408da91c99a368bd.nvph"
        ));
        assert!(is_driver_cache(
            r"\Device\HarddiskVolume3\Users\x\AppData\Local\NVIDIA\DxCache\0002a91c.nvph"
        ));
        assert!(is_driver_cache(r"\Device\HarddiskVolume1\NVIDIA-DXCache\ab.nvph"), "a moved folder");
        assert!(!is_driver_cache(
            r"\Device\HarddiskVolume3\Users\x\AppData\Local\D3DSCache\31ef\a.dxcache-shm"
        ));
    }
}
