//! The console's DirectStorage (`XCRDAPI.dll`): a factory that opens files
//! and creates request queues and status arrays the title polls. Its
//! interfaces have grown since 2020 (new interface ids, new slots); the
//! slots here are the ones the title calls, read from its call
//! sites. Slots nobody has needed yet log their offset.
//!
//! Submitted requests of every queue run on one pool of workers, as the
//! console's hardware runs them: in parallel, started in queue order,
//! queues served by weighted round robin over their priorities (about 10x
//! per level, counted in bytes), with at most the staging buffer's worth of
//! compressed source in flight. Each request reads its source (a file or
//! memory), inflates zlib data and/or unpacks BCPack data, and writes the
//! destination, an address (a request whose destination is physical pages
//! fails, [`execute`]). Completion is what stays
//! in order: a status entry is written once every request enqueued before
//! it on its queue has finished, with the first failure (in queue order)
//! since the previous status entry, or success.
//!
//! A BCPack request from a file is served from the decoded-result store
//! when it holds the same request's bytes, and its decoded bytes are kept
//! there when not ([`store`]). Plain zlib reads may reuse decoded bytes in RAM.
//! Diagnostics builds count the requests and their time ([`stats`]).
#![allow(non_snake_case)]
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::ffi::{CStr, c_char, c_void};
use std::os::windows::fs::FileExt;
use std::os::windows::io::FromRawHandle;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};

use larp_formats::bcpack::{self, Tables};
use larp_gpu::mips::Destination;

mod direct;
mod gate;
mod inflate_cache;
mod pulse;
mod runs;
mod stats;
mod store;

use stats::{Phase, Served, Stamp};

use super::xasync::{E_INVALIDARG, E_NOTIMPL, E_PENDING};
use super::xgameruntime::{Guid, HRESULT, Methods, Object, S_OK, add_ref, missing, put};
use crate::{HleModule, hle_export};

/// The factory interface the title asks for.
const FACTORY: Guid = Guid::new(
    0x6295_9d11,
    0xd45f,
    0x4884,
    [0xa0, 0xa3, 0xf7, 0x86, 0x2e, 0xa2, 0x43, 0xae],
);
const E_NOINTERFACE: HRESULT = 0x8000_4002_u32 as i32;
const E_OUTOFMEMORY: HRESULT = 0x8007_000E_u32 as i32;
/// `HRESULT_FROM_WIN32(ERROR_HANDLE_EOF)`: the source ends early.
const END_OF_FILE: HRESULT = 0x8007_0026_u32 as i32;
/// `HRESULT_FROM_WIN32(ERROR_INVALID_DATA)`: a bad compressed stream.
const INVALID_DATA: HRESULT = 0x8007_000D_u32 as i32;

type Out = *mut *mut c_void;

static FACTORY_OBJECT: Object = Object::new("dstorage factory", &FACTORY_VTABLE);

pub extern "system" fn DStorageGetFactory(iid: *const Guid, out: Out) -> HRESULT {
    // SAFETY: the title passes a GUID (null tolerated).
    match unsafe { iid.as_ref() } {
        Some(&iid) if iid == FACTORY => {
            put(out, std::ptr::from_ref(&FACTORY_OBJECT).cast_mut().cast())
        }
        iid => {
            tracing::warn!(iid = ?iid.map(Guid::to_string), "DStorageGetFactory: unknown interface");
            E_NOINTERFACE
        }
    }
}

/// One of our objects with state: the runtime's object header (method
/// table first), a reference count, then `T`.
#[repr(C)]
struct Instance<T> {
    base: Object,
    refs: AtomicU32,
    state: T,
}

impl<T> Instance<T> {
    fn create(base: Object, state: T) -> *mut c_void {
        Box::into_raw(Box::new(Instance {
            base,
            refs: AtomicU32::new(1),
            state,
        }))
        .cast()
    }
}

extern "system" fn add_ref_instance<T>(this: *const Instance<T>) -> u32 {
    // SAFETY: an instance we created and the title still holds.
    unsafe { &*this }.refs.fetch_add(1, Ordering::Relaxed) + 1
}

extern "system" fn release<T>(this: *mut Instance<T>) -> u32 {
    // SAFETY: as above.
    let left = unsafe { &*this }.refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if left == 0 {
        // SAFETY: the last reference; created by `Instance::create`.
        drop(unsafe { Box::from_raw(this) });
    }
    left
}

fn iid_text(iid: *const Guid) -> String {
    // SAFETY: the title passes a GUID (null tolerated).
    unsafe { iid.as_ref() }.map_or_else(|| "null".into(), Guid::to_string)
}

/// `HRESULT_FROM_WIN32` of a host error.
fn from_win32(error: &std::io::Error) -> HRESULT {
    error
        .raw_os_error()
        .map_or(E_INVALIDARG, |e| (0x8007_0000 | (e as u32 & 0xffff)) as i32)
}

// The factory.

type Factory = *const Object;

/// Opens `path` for reading; the file object owns the handle.
extern "system" fn open_file(_: Factory, path: *const u16, iid: *const Guid, out: Out) -> HRESULT {
    const GENERIC_READ: u32 = 0x8000_0000;
    const FILE_SHARE_READ: u32 = 1;
    const OPEN_EXISTING: u32 = 3;
    if path.is_null() {
        return E_INVALIDARG;
    }
    // Goes through `files`, so paths on our virtual drives work too.
    let handle = super::files::CreateFileW(
        path,
        GENERIC_READ,
        FILE_SHARE_READ,
        std::ptr::null(),
        OPEN_EXISTING,
        0,
        std::ptr::null_mut(),
    );
    // SAFETY: the title passes a NUL-terminated path.
    let name = unsafe {
        let len = (0..).take_while(|&i| *path.add(i) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(path, len))
    };
    if handle as isize == -1 {
        let error = std::io::Error::last_os_error();
        tracing::warn!(archive = basename(&name), %error, "dstorage: opening a file failed");
        return from_win32(&error);
    }
    tracing::debug!(archive = basename(&name), iid = iid_text(iid), "dstorage: file opened");
    // SAFETY: a handle we just opened and nobody else owns.
    let file = unsafe { std::fs::File::from_raw_handle(handle) };
    let id = store::FileId::of(&name, &file);
    let file = Instance::create(Object::new("dstorage file", &FILE_VTABLE), File::new(file, id));
    put(out, file)
}

/// `(capacity, name, iid, out)`.
extern "system" fn create_status_array(
    _: Factory,
    capacity: u32,
    name: *const c_char,
    iid: *const Guid,
    out: Out,
) -> HRESULT {
    tracing::debug!(
        capacity,
        name = text(name),
        iid = iid_text(iid),
        "dstorage: status array"
    );
    let entries: Box<[AtomicI32]> = (0..capacity).map(|_| AtomicI32::new(S_OK)).collect();
    let array = Instance::create(
        Object::new("dstorage status array", &STATUS_VTABLE),
        StatusArray { polled: entries.iter().map(|_| AtomicU64::new(0)).collect(), entries },
    );
    put(out, array)
}

/// The queue's description: as in 2020 (source type, capacity, priority,
/// name), plus a field the title sets to 1.
#[repr(C)]
struct QueueDesc {
    source_type: u64,
    capacity: u16,
    priority: i8,
    name: *const c_char,
    unknown: u64,
}

extern "system" fn create_queue(
    _: Factory,
    desc: *const QueueDesc,
    iid: *const Guid,
    out: Out,
) -> HRESULT {
    // SAFETY: the title passes its description (null tolerated).
    let Some(desc) = (unsafe { desc.as_ref() }) else {
        return E_INVALIDARG;
    };
    let name = text(desc.name);
    tracing::debug!(
        source = desc.source_type,
        capacity = desc.capacity,
        priority = desc.priority,
        name,
        unknown = desc.unknown,
        iid = iid_text(iid),
        "dstorage: queue"
    );
    let Some(scheduler) = scheduler() else {
        return E_OUTOFMEMORY;
    };
    let mut lanes = scheduler.lock();
    let id = lanes.next_id;
    lanes.next_id += 1;
    let lane = Lane::new(desc.priority, desc.capacity);
    lanes.lanes.insert(id, lane);
    drop(lanes);
    put(
        out,
        Instance::create(Object::new("dstorage queue", &QUEUE_VTABLE), Queue { id }),
    )
}

/// The title asks for 32 MiB and stops if this fails.
extern "system" fn set_staging_buffer_size(_: Factory, size: u32) -> HRESULT {
    tracing::debug!(size, "dstorage: staging buffer size");
    if let Some(scheduler) = scheduler() {
        scheduler.lock().staging = u64::from(size);
    }
    S_OK
}

fn text(name: *const c_char) -> String {
    if name.is_null() {
        return String::new();
    }
    // SAFETY: a NUL-terminated name from the title.
    unsafe { CStr::from_ptr(name) }
        .to_string_lossy()
        .into_owned()
}

static FACTORY_VTABLE: Methods<16> = Methods([
    missing::<0> as *const (),
    add_ref as *const (),
    add_ref as *const (),
    missing::<3> as *const (),            // 0x18 (2020: queue creation)
    open_file as *const (),               // 0x20
    create_status_array as *const (),     // 0x28
    missing::<6> as *const (),            // 0x30 (2020: CPU affinity)
    missing::<7> as *const (),            // 0x38 (2020: debug flags)
    set_staging_buffer_size as *const (), // 0x40
    missing::<9> as *const (),
    create_queue as *const (), // 0x50
    missing::<11> as *const (),
    missing::<12> as *const (),
    missing::<13> as *const (),
    missing::<14> as *const (),
    missing::<15> as *const (),
]);

// Files.

struct File {
    generation: u64,
    file: std::fs::File,
    // FILE_SHARE_READ excludes writers for this open. Keep the length off
    // the workers' hot path along with the store's file identity.
    length: Option<u64>,
    /// Per-worker reopened handles so concurrent `seek_read` calls don't
    /// serialize on Windows' kernel `FILE_OBJECT` lock (#3951, ~4x faster).
    readers: Mutex<Vec<Reader>>,
    no_readers: AtomicBool,
    /// No reader of this file past the cache any more ([`direct`]).
    no_direct: AtomicBool,
    /// What the decoded-result store knows it by (`None`: its size and
    /// time could not be read; nothing of it is stored).
    id: Option<store::FileId>,
}

/// A worker's own handle on a file, and whether it reads past Windows' file cache.
struct Reader {
    file: std::fs::File,
    direct: bool,
}

impl File {
    fn new(file: std::fs::File, id: Option<store::FileId>) -> Self {
        static NEXT_OPEN: AtomicU64 = AtomicU64::new(1);
        Self {
            generation: NEXT_OPEN.fetch_add(1, Ordering::Relaxed),
            length: file.metadata().ok().map(|m| m.len()),
            no_direct: AtomicBool::new(!(direct::on() && direct::fits(&file))),
            file,
            readers: Mutex::new(Vec::new()),
            no_readers: AtomicBool::new(false),
            id,
        }
    }

    fn reader(&self) -> Option<Reader> {
        if let Some(reader) = self.readers.lock().unwrap_or_else(|e| e.into_inner()).pop() {
            return Some(reader);
        }
        if self.no_readers.load(Ordering::Relaxed) {
            return None;
        }
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_NO_BUFFERING, FILE_SHARE_READ, ReOpenFile};
        const GENERIC_READ: u32 = 0x8000_0000;
        // SAFETY: `self.file` is an open handle; the reopened handle is owned by us.
        let open = |flags| unsafe { ReOpenFile(self.file.as_raw_handle(), GENERIC_READ, FILE_SHARE_READ, flags) };
        let failed = |handle: *mut c_void| handle.is_null() || handle == INVALID_HANDLE_VALUE;
        if !self.no_direct.load(Ordering::Relaxed) {
            let handle = open(FILE_FLAG_NO_BUFFERING);
            if !failed(handle) {
                // SAFETY: freshly opened handle owned exclusively by this `File`.
                return Some(Reader { file: unsafe { std::fs::File::from_raw_handle(handle) }, direct: true });
            }
            self.no_direct.store(true, Ordering::Relaxed);
        }
        let handle = open(0);
        if failed(handle) {
            if !self.no_readers.swap(true, Ordering::Relaxed) {
                tracing::debug!(error = %std::io::Error::last_os_error(), "dstorage: ReOpenFile failed; using shared handle");
            }
            return None;
        }
        // SAFETY: freshly opened handle owned exclusively by this `File`.
        Some(Reader { file: unsafe { std::fs::File::from_raw_handle(handle) }, direct: false })
    }
}

static FILE_VTABLE: Methods<8> = Methods([
    missing::<0> as *const (),
    add_ref_instance::<File> as *const (),
    release::<File> as *const (),
    missing::<3> as *const (),
    missing::<4> as *const (),
    missing::<5> as *const (),
    missing::<6> as *const (),
    missing::<7> as *const (),
]);

// Status arrays.

struct StatusArray {
    entries: Box<[AtomicI32]>,
    /// By entry: when the title first asked for it and it was pending, in microseconds ([`asked_at`]; 0: not since it was submitted).
    polled: Box<[AtomicU64]>,
}

/// Now, for [`StatusArray::polled`]: never 0.
fn asked_at() -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_micros() as u64 + 1
}

type Array = *mut Instance<StatusArray>;

/// The result of the requests before entry `index`: pending, the first
/// failure, or success.
extern "system" fn status_result(this: Array, index: u32) -> HRESULT {
    // SAFETY: an array we created and the title still holds.
    let entries = &unsafe { &*this }.state.entries;
    entries
        .get(index as usize)
        .map_or(E_INVALIDARG, |e| e.load(Ordering::Acquire))
}

/// The title polls this (entry 0, a `Sleep(1)` loop) and never
/// reads the result itself.
extern "system" fn is_complete(this: Array, index: u32) -> bool {
    let complete = status_result(this, index) != E_PENDING;
    if !complete
        // SAFETY: an array we created and the title still holds.
        && let Some(first) = unsafe { &*this }.state.polled.get(index as usize)
        && first.load(Ordering::Relaxed) == 0
    {
        let _ = first.compare_exchange(0, asked_at(), Ordering::Relaxed, Ordering::Relaxed);
    }
    complete
}

static STATUS_VTABLE: Methods<5> = Methods([
    missing::<0> as *const (),
    add_ref_instance::<StatusArray> as *const (),
    release::<StatusArray> as *const (),
    is_complete as *const (),   // 0x18
    status_result as *const (), // 0x20
]);

// Queues.

/// A queue object: its lane in the scheduler.
struct Queue {
    id: u64,
}

impl Drop for Queue {
    fn drop(&mut self) {
        close_lane(self.id);
    }
}

type QueueRef = *const Instance<Queue>;

/// Every queue's requests, run by a pool of workers.
struct Scheduler {
    lanes: Mutex<Lanes>,
    /// Requests to start, or staging space freed.
    work: Condvar,
    /// The same for the helpers ([`helpers`]), and only where so much waits that they are wanted ([`Lanes::wants_help`]).
    more: Condvar,
    /// A request finished (for full queues and `close`).
    finished: Condvar,
}

/// Priority weights per class (low, normal, high and real-time), as the
/// console's: about 10x per level, counted against request sizes.
const COST: [u64; 4] = [1000, 100, 10, 1];
/// The same with the world first ([`world_first`]): with both waiting it gets two thirds, and finer texture levels the rest.
const WORLD_FIRST: [u64; 4] = [10, 1, 2, 2];
/// The class of everything the title streams that is not a finer texture level.
const WORLD: usize = 1;
/// The console's default staging buffer.
const STAGING: u64 = 32 << 20;
/// Maximum smaller requests that may bypass a blocked minimum-virtual-time
/// winner before `Lanes::start` pauses bypasses so in-flight staging drains.
const MAX_HOL_BYPASS: usize = 4;
/// The class of the real-time queues.
const REALTIME: usize = 3;
/// So many reads the title waits for go ahead of the oldest real-time one before that has a turn ([`Lanes::waited_for`]).
const MAX_AHEAD: u8 = 3;

#[derive(Clone, Copy)]
struct BlockedWinner {
    lane: u64,
    seq: u64,
    bypasses: usize,
}

struct Lanes {
    lanes: HashMap<u64, Lane>,
    next_id: u64,
    /// Submission order over all queues.
    next_seq: u64,
    /// Bytes of staging held by running requests, and the limit.
    staged: u64,
    staging: u64,
    /// A start waited for staging space since the last finish.
    starved: bool,
    /// Blocked minimum-virtual-time winner and its bypass count for HoL fairness.
    blocked: Option<BlockedWinner>,
    /// Weighted round robin: each class's virtual time (bytes × cost), and
    /// the time of the last start; within a class, the lane clock of the
    /// last start.
    clock: [u64; 4],
    now: u64,
    lane_now: [u64; 4],
    /// `LARP_FAST_TEXTURES` (`larp_gpu::fast_textures`): real-time reads start in the order they were submitted in. The title streams its
    /// textures through a ring of 16 real-time queues and takes the slots back strictly in the order it filled them, so with turns shared by
    /// bytes one late slot held up all behind it. A real-time read the title already waits for (a packfile's, in the middle of its own work)
    /// goes first. From VODKA v0.9.1 (e06be485) by Tequila (9375e006), GPL-3.0-or-later.
    in_order: bool,
    /// Reads that went ahead since the oldest had a turn.
    ahead: u8,
    /// So many waiting reads call the helpers ([`helpers`]); `None`: there are none.
    help_from: Option<usize>,
    /// What a byte of each class costs.
    cost: [u64; 4],
}

/// A queue's requests in the scheduler.
struct Lane {
    class: usize,
    capacity: usize,
    /// Bytes started, for round robin among the lanes of a class.
    clock: u64,
    /// Enqueued, not yet submitted.
    unsubmitted: Vec<Command>,
    /// Submitted, by sequence number: reads not started (with when they
    /// were submitted, and their destination: [`Command::Read`]), status
    /// entries not written, reads running, and failures not yet reported.
    reads: VecDeque<(u64, QueuedRequest, Stamp, Option<Destination>)>,
    statuses: VecDeque<(u64, Status)>,
    /// Reads running, each with its destination range if it names an
    /// address ([`Request::address_destination`]).
    running: BTreeMap<u64, Option<(usize, usize)>>,
    failures: BTreeMap<u64, HRESULT>,
    closed: bool,
}

// SAFETY: requests point into title memory and our own objects, which stay
// valid until the title has seen them complete; status arrays count their
// references atomically.
unsafe impl Send for Lane {}

/// A read a worker runs.
struct Job {
    lane: u64,
    class: usize,
    seq: u64,
    request: QueuedRequest,
    /// Its destination ([`Command::Read`]), taken when it has run.
    into: Option<Destination>,
    staging: u64,
    queued: Stamp,
}

// SAFETY: as for `Lane`.
unsafe impl Send for Job {}

#[cfg(windows)]
fn total_ram_gib() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut mem = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `dwLength` is initialized to the struct size and Windows fills the buffer.
    (unsafe { GlobalMemoryStatusEx(&mut mem) } != 0).then_some(mem.ullTotalPhys >> 30)
}

#[cfg(not(windows))]
fn total_ram_gib() -> Option<u64> {
    None
}

/// Physical-RAM worker tiers matching `larp_gpu::pipeline::make::memory_cap`.
///
/// RAM shared with pipeline compilation, staging and per-worker decode
/// buffers limits the default worker pool. Explicit worker overrides
/// still take precedence. Workers run at normal priority for streaming.
fn memory_cap(ram_gib: Option<u64>) -> usize {
    match ram_gib {
        Some(gb) if gb <= 16 => 4,
        Some(gb) if gb <= 24 => 6,
        Some(gb) if gb <= 32 => 12,
        Some(gb) if gb <= 64 => 16,
        Some(_) => 24,
        None => 8,
    }
}

fn dstorage_workers_for(ram_gib: Option<u64>, parallelism: usize) -> usize {
    parallelism.max(1).min(memory_cap(ram_gib))
}

// On smaller CPUs a burst of ordinary reads can occupy every logical
// processor alongside title recording and list translation. Keep normal
// priority for audio and streaming progress, and leave dedicated E-core
// placement and explicit worker overrides alone. Two workers on a 6C/12T
// host kept the camera transition smooth even on the initial cache miss.
fn streaming_workers(base: usize, parallelism: usize, ecores: usize) -> usize {
    if ecores >= 4 {
        base.min(ecores)
    } else if parallelism <= 12 {
        base.min(2)
    } else {
        base
    }
}

/// Two workers more where [`streaming_workers`] holds the pool at two (`LARP_FAST_TEXTURES`): below normal priority while they read, and
/// asleep unless reads pile up, as they do on a drive into a new part of town. From Tequila (`burst_workers_for`), GPL-3.0-or-later.
fn helpers(base: usize, workers: usize, ecores: usize) -> usize {
    if ecores >= 4 { 0 } else { base.saturating_sub(workers).min(2) }
}

/// `LARP_READ_HELPERS=<n>`, 16 at the most: so many helpers whatever [`helpers`] says, called sooner, and level with the title's threads while
/// they read; three workers beside them where [`streaming_workers`] has two for nine to twelve threads; and the first two workers a step above
/// the title's threads for a read that is late ([`late`]). Unset or 0: as before. The balance is SHADDER v12.0's (`streaming_workers`,
/// `burst_workers_for`, `ReadBoost`), GPL-3.0-or-later.
///
/// `auto`: so many that twelve reads are asked of the disk at once, two where it has moving parts (`moves`). They wait for the disk, not for the
/// processor: no more of them unpack at once than did before ([`gate`]).
fn asked_helpers(value: Option<&str>, workers: usize, moves: impl FnOnce() -> bool) -> usize {
    const AT_ONCE: usize = 12;
    match value.map(str::trim) {
        Some(auto) if auto.eq_ignore_ascii_case("auto") => if moves() { 2 } else { AT_ONCE.saturating_sub(workers).max(1) },
        value => value.and_then(|n| n.parse::<usize>().ok()).map_or(0, |n| n.min(16)),
    }
}

/// So many threads may unpack at once beside the workers: as many as there were helpers before there were more.
const UNPACK_TOO: usize = 2;
/// Nothing: as many unpack as read.
static GATE: OnceLock<gate::Gate> = OnceLock::new();

/// Whether the game is on a disk with moving parts, as far as that says so.
fn game_seeks() -> bool {
    let exe = crate::runtime::main_image().and_then(crate::runtime::image_path);
    exe.and_then(|exe| std::fs::File::open(exe).ok()).is_some_and(|file| larp_gpu::file_seeks(&file) == Some(true))
}

/// `LARP_WORLD_READS=1`: the world goes first. The title reads its finer texture levels through real-time queues and everything else it streams, the
/// models of the road, of buildings and of cars with all their parts, and what one stands on, through normal ones, which cost a hundred times as much
/// here ([`COST`]). The console's drive is never full, so there it does not matter; a PC's is, on a drive through the city, and the world waits while
/// textures get finer.
pub(crate) fn world_first() -> bool {
    static FIRST: OnceLock<bool> = OnceLock::new();
    *FIRST.get_or_init(|| std::env::var("LARP_WORLD_READS").is_ok_and(|v| ["1", "on", "true", "yes"].iter().any(|w| v.trim().eq_ignore_ascii_case(w))))
}

/// Whether [`asked_helpers`] asked for any.
static QUICK: AtomicBool = AtomicBool::new(false);

fn workers_beside_helpers(base: usize, parallelism: usize, ecores: usize) -> usize {
    if ecores < 4 && (9..=12).contains(&parallelism) { base.min(3) } else { streaming_workers(base, parallelism, ecores) }
}

/// Whether a read has waited too long: one of the two urgent classes sooner.
fn late(class: usize, waited: std::time::Duration) -> bool {
    waited.as_millis() >= if class + 1 >= REALTIME { 5 } else { 12 }
}

/// How long the oldest read of the two urgent classes has waited for a worker.
pub fn waits() -> std::time::Duration {
    waiting(|class| class + 1 >= REALTIME)
}

/// The same of what the world is made of. (Only where that goes first: else it is known to wait, and nothing is to be made of it.)
pub fn world_waits() -> std::time::Duration {
    if world_first() { waiting(|class| class == WORLD) } else { std::time::Duration::ZERO }
}

fn waiting(of: impl Fn(usize) -> bool) -> std::time::Duration {
    let Some(scheduler) = scheduler() else { return std::time::Duration::ZERO };
    let lanes = scheduler.lock();
    let those = lanes.lanes.values().filter(|lane| of(lane.class));
    those.filter_map(|lane| lane.reads.front()).map(|(_, request, ..)| request.since.elapsed()).max().unwrap_or_default()
}

/// The longest a read of the world has waited for a worker since the last line, and one of a finer texture level, in milliseconds.
static WAITED: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// How it went since the last line, for the log.
pub fn line() -> Option<String> {
    let [world, textures] = WAITED.each_ref().map(|ms| ms.swap(0, Ordering::Relaxed));
    let store = store::left_alone();
    let [runs, together] = runs::counts();
    (world + textures + runs != 0 || !store.is_empty()).then(|| {
        format!(
            "dstorage: a read of the world waited {world} ms at the most, one of a finer texture {textures} ms; {together} of the reads were {runs} for the \
             disk; textures as they were kept{store}"
        )
    })
}

/// The scheduler, with its workers started on first use; `None` if not
/// even one worker could start.
fn scheduler() -> Option<&'static Scheduler> {
    static SCHEDULER: OnceLock<Option<Scheduler>> = OnceLock::new();
    static STARTED: std::sync::Once = std::sync::Once::new();
    let scheduler = SCHEDULER
        .get_or_init(|| {
            Some(Scheduler {
                lanes: Mutex::new(Lanes {
                    lanes: HashMap::new(),
                    next_id: 0,
                    next_seq: 0,
                    staged: 0,
                    staging: STAGING,
                    starved: false,
                    blocked: None,
                    clock: [0; 4],
                    now: 0,
                    lane_now: [0; 4],
                    in_order: larp_gpu::fast_textures(),
                    ahead: 0,
                    help_from: None,
                    cost: if world_first() { WORLD_FIRST } else { COST },
                }),
                work: Condvar::new(),
                more: Condvar::new(),
                finished: Condvar::new(),
            })
        })
        .as_ref()?;
    STARTED.call_once(|| {
        let parallelism = std::thread::available_parallelism().map_or(4, |n| n.get());
        let ecores = crate::modules::placement::background_ecores_count();
        let base = dstorage_workers_for(total_ram_gib(), parallelism);
        let asked = std::env::var("LARP_DSTORAGE_WORKERS")
            .or_else(|_| std::env::var("DARNER_DSTORAGE_WORKERS"))
            .ok()
            .and_then(|n| n.trim().parse::<usize>().ok());
        let helped = asked.map_or_else(|| workers_beside_helpers(base, parallelism, ecores), |n| n.clamp(1, 64));
        let wanted = asked_helpers(std::env::var("LARP_READ_HELPERS").ok().as_deref(), helped, game_seeks);
        let own = if wanted == 0 { streaming_workers } else { workers_beside_helpers };
        if wanted > UNPACK_TOO {
            _ = GATE.set(gate::Gate::new(helped + UNPACK_TOO));
        }
        let workers = asked.map_or_else(|| own(base, parallelism, ecores), |n| n.clamp(1, 64));
        QUICK.store(wanted != 0, Ordering::Relaxed);
        let start = |name: String, reader: usize, helper: bool| std::thread::Builder::new().name(name).spawn(move || work(scheduler, reader, helper)).is_ok();
        let started = (0..workers).filter(|&i| start(format!("dstorage {i}"), i, false)).count();
        // (None beside a pool that did not start: a helper alone would leave a short queue waiting.)
        let more = match wanted {
            _ if started == 0 => 0,
            0 if larp_gpu::fast_textures() && asked.is_none() => helpers(base, workers, ecores),
            _ => wanted,
        };
        let more = (0..more).filter(|&i| start(format!("dstorage help {i}"), workers + i, true)).count();
        if more != 0 {
            scheduler.lock().help_from = Some(if wanted == 0 { (started * 2).max(4) } else { started + 1 });
        }
        tracing::info!(workers = started, helpers = more, in_order = larp_gpu::fast_textures(), world_first = world_first(), "dstorage: workers");
        #[cfg(feature = "diagnostics")]
        larp_gpu::on_report(stats::report);
    });
    Some(scheduler)
}

impl Scheduler {
    fn lock(&self) -> MutexGuard<'_, Lanes> {
        self.lanes.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Wakes who can start a read; `help`: [`Lanes::help`].
    fn wake(&self, help: usize) {
        self.work.notify_all();
        (0..help).for_each(|_| self.more.notify_one());
    }
}

/// Keeps BCPack requests' decoded bytes in `dir` (a folder of the cache)
/// across runs ([`store`]).
pub fn use_cache(dir: std::path::PathBuf) {
    store::open(dir);
}

/// Requests waiting for a worker and running, over every queue.
#[cfg(feature = "diagnostics")]
fn depth_now() -> (usize, usize) {
    let Some(scheduler) = scheduler() else {
        return (0, 0);
    };
    let lanes = scheduler.lock();
    lanes
        .lanes
        .values()
        .fold((0, 0), |(w, r), l| (w + l.reads.len(), r + l.running.len()))
}

thread_local! {
    /// Whether this thread is a helper that reads and unpacks below the title's priority now.
    static BELOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Sets the calling thread's priority.
fn set_priority(priority: i32) {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority};
    // SAFETY: the pseudo-handle is valid for the current thread.
    unsafe { SetThreadPriority(GetCurrentThread(), priority) };
}

/// Runs `f`, which takes locks the frame waits for (the write watch's, the texture registry's), at the title's priority: a
/// helper below it that a busy processor put off its core there held them until nothing else wanted the core. Down again
/// once `f` is over, however it ends. Nothing for another thread. After Suspect 2.4.0 (`dstorage/level.rs`),
/// GPL-3.0-or-later. `LARP_HELPER_LEVEL=0` leaves the helper where it is.
fn with_the_title<R>(f: impl FnOnce() -> R) -> R {
    use windows_sys::Win32::System::Threading::{THREAD_PRIORITY_BELOW_NORMAL, THREAD_PRIORITY_NORMAL};
    struct Raised(bool);
    impl Drop for Raised {
        fn drop(&mut self) {
            if self.0 {
                set_priority(THREAD_PRIORITY_BELOW_NORMAL);
            }
        }
    }
    static ON: OnceLock<bool> = OnceLock::new();
    let up = BELOW.get() && *ON.get_or_init(|| std::env::var("LARP_HELPER_LEVEL").map_or(true, |v| v.trim() != "0"));
    if up {
        set_priority(THREAD_PRIORITY_NORMAL);
    }
    let _raised = Raised(up);
    f()
}

/// A worker: runs the next read of the most deserving queue.
fn work(scheduler: &'static Scheduler, reader: usize, helper: bool) {
    use windows_sys::Win32::System::Threading::{THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_BELOW_NORMAL, THREAD_PRIORITY_NORMAL};
    let quick = QUICK.load(Ordering::Relaxed);
    let small = world_first() && std::thread::available_parallelism().is_ok_and(|n| n.get() <= 12);
    // (A helper is out of the frame's way while it reads and unpacks, and at the others' priority where it holds a lock they need.)
    let priority = |p| {
        if helper && !quick {
            set_priority(p);
            BELOW.set(p < THREAD_PRIORITY_NORMAL);
        }
    };
    crate::modules::placement::bind_background_ecores(true);
    #[cfg(windows)]
    // SAFETY: pseudo-handle is valid for the current thread; keep decompression at NORMAL
    // so Windows never starves world/map streaming behind game threads on 6C/12T CPUs (#185),
    // while audio workers stay protected at HIGHEST / TIME_CRITICAL.
    unsafe {
        windows_sys::Win32::System::Threading::SetThreadPriority(
            windows_sys::Win32::System::Threading::GetCurrentThread(),
            windows_sys::Win32::System::Threading::THREAD_PRIORITY_NORMAL,
        );
    }
    let mut lanes = scheduler.lock();
    loop {
        let jobs = if !helper || lanes.wants_help() { lanes.start_run(runs::most()) } else { Vec::new() };
        if jobs.is_empty() {
            let ready = if helper { &scheduler.more } else { &scheduler.work };
            lanes = ready.wait(lanes).unwrap_or_else(|e| e.into_inner());
            continue;
        }
        drop(lanes);
        let mut together = (jobs.len() > 1).then(|| jobs.iter().map(|job| runs::Piece::of(&job.request)).collect::<Vec<_>>());
        for mut job in jobs {
            stats::started(job.queued);
            if job.class == WORLD || job.class == REALTIME {
                WAITED[usize::from(job.class == REALTIME)].fetch_max(job.request.since.elapsed().as_millis() as u64, Ordering::Relaxed);
            }
            priority(THREAD_PRIORITY_BELOW_NORMAL);
            // (On six cores or fewer, with the world first, all three workers.)
            let lifted = quick && !helper && reader < if small { 3 } else { 2 } && late(job.class, job.request.since.elapsed());
            if lifted {
                set_priority(THREAD_PRIORITY_ABOVE_NORMAL);
            }
            if let Some(pieces) = together.take() {
                stats::timed(Phase::Read, || runs::read(&pieces));
            }
            let result = execute(&job.request, job.into.as_ref());
            if lifted {
                set_priority(THREAD_PRIORITY_NORMAL);
            }
            priority(THREAD_PRIORITY_NORMAL);
            // Release source staging budget before synchronous mip landing so another
            // queued read can enter staging without waiting on GPU upload scheduling.
            if matches!(job.into, Some(Destination::Buffer(_))) && job.staging > 0 {
                let mut lanes = scheduler.lock();
                lanes.release_staging(&mut job);
                if std::mem::take(&mut lanes.starved) {
                    scheduler.wake(lanes.help());
                }
            }
            // A read into a mip handle's transient buffer: its bytes are in
            // (or failed), and the buffer it completes is detiled and its copy
            // queued here, before the status entry after it is written
            // (`Lanes::finish`): a view the title writes after the status never
            // names a level whose copy is not queued. Its hold on the buffer's
            // memory goes with it.
            if let Some(into) = job.into.take() {
                larp_gpu::mips::landed(into, result.is_ok());
            }
            stats::finished(&job.request, *result.as_ref().unwrap_or(&Served::Failed));
            // Release the file handle before taking the scheduler lock and before
            // `Lanes::finish` publishes status completion (larp #5461).
            job.request.release_file();
            let mut lanes = scheduler.lock();
            lanes.finish(&job, result.map(drop));
            if std::mem::take(&mut lanes.starved) {
                scheduler.wake(lanes.help());
            }
            scheduler.finished.notify_all();
        }
        runs::forget();
        lanes = scheduler.lock();
    }
}

impl Lanes {
    /// Whether so many reads wait that the helpers are to start some as well.
    fn wants_help(&self) -> bool {
        self.help() != 0
    }

    /// How many helpers there is something to do for. (There are never more than 16.)
    fn help(&self) -> usize {
        let waiting = || self.lanes.values().map(|l| l.reads.len()).sum::<usize>();
        self.help_from.map_or(0, |from| (waiting() + 1).saturating_sub(from).min(16))
    }

    /// The real-time queue but `oldest` whose next read the title waits for since longest: only the front of a queue can go, and only a status
    /// behind it is waited for. (The slots of the ring behind the oldest are never asked for, so what is, is a read of another kind.)
    fn waited_for(&self, oldest: u64, fits: impl Fn(u64) -> bool) -> Option<u64> {
        let waits = |(&id, lane): (&u64, &Lane)| {
            let ((seq, request, ..), (barrier, status)) = (lane.reads.front()?, lane.statuses.front()?);
            let can = lane.class == REALTIME && id != oldest && seq < barrier && fits(staging_bytes(request));
            Some((status.first_asked().filter(|_| can)?, *seq, id))
        };
        self.lanes.iter().filter_map(waits).min().map(|(.., id)| id)
    }

    /// Starts the next read of the class with the least virtual time, from
    /// its lane that has started the fewest bytes, if the staging buffer
    /// has room for it (or nothing else holds any). If the winning lane's
    /// front request exceeds remaining staging, allows up to `MAX_HOL_BYPASS`
    /// smaller front requests from other lanes to bypass, then pauses bypasses
    /// until in-flight staging drains enough for the blocked winner (or
    /// `staged == 0` for oversized requests).
    fn start(&mut self) -> Option<Job> {
        if let Some(blocked) = self.blocked {
            let still_front = self
                .lanes
                .get(&blocked.lane)
                .and_then(|l| l.reads.front())
                .is_some_and(|(seq, ..)| *seq == blocked.seq);
            if !still_front {
                self.blocked = None;
            }
        }

        let clock = self.clock;
        let staged = self.staged;
        let staging = self.staging;
        let in_order = self.in_order;
        let key = |l: &Lane, seq: u64| (clock[l.class], l.class, if in_order && l.class == REALTIME { 0 } else { l.clock }, seq);
        let fits = |bytes: u64| staged == 0 || staged.saturating_add(bytes) <= staging;

        let (_, winner_id, winner_seq, winner_staging) = self
            .lanes
            .iter()
            .filter_map(|(&id, l)| {
                let (seq, req, _, _) = l.reads.front()?;
                Some((key(l, *seq), id, *seq, staging_bytes(req)))
            })
            .min_by_key(|&(k, _, _, _)| k)?;

        let id = if fits(winner_staging) {
            if self.blocked.is_some_and(|b| b.seq == winner_seq) {
                self.blocked = None;
            }
            let oldest = in_order && self.lanes[&winner_id].class == REALTIME;
            let may = oldest && self.blocked.is_none() && self.ahead < MAX_AHEAD;
            match may.then(|| self.waited_for(winner_id, fits)).flatten() {
                Some(waited) => {
                    self.ahead += 1;
                    waited
                }
                None => {
                    self.ahead = if oldest { 0 } else { self.ahead };
                    winner_id
                }
            }
        } else {
            // Preserve accumulated bypasses if another blocked leader takes
            // over while `staged > 0` so alternating leaders cannot starve.
            let bypasses = self.blocked.map_or(0, |b| b.bypasses);
            if self.blocked.is_none_or(|b| b.seq != winner_seq) {
                self.blocked = Some(BlockedWinner {
                    lane: winner_id,
                    seq: winner_seq,
                    bypasses,
                });
            }
            if bypasses >= MAX_HOL_BYPASS {
                self.starved = true;
                stats::refused();
                return None;
            }
            let Some(bypass_id) = self
                .lanes
                .iter()
                .filter_map(|(&id, l)| {
                    let (seq, req, _, _) = l.reads.front()?;
                    fits(staging_bytes(req)).then_some((key(l, *seq), id))
                })
                .min_by_key(|&(k, _)| k)
                .map(|(_, id)| id)
            else {
                self.starved = true;
                stats::refused();
                return None;
            };
            if let Some(blocked) = &mut self.blocked {
                blocked.bypasses += 1;
            }
            bypass_id
        };
        self.take(id)
    }

    /// The next read, and those behind it in its queue that lie behind it in the file too, up to `most` bytes from the first one's beginning to the
    /// last one's end ([`runs`]). Each counts as it would alone.
    fn start_run(&mut self, most: u64) -> Vec<Job> {
        let mut jobs = Vec::from_iter(self.start());
        while most != 0
            && let (Some(first), Some(last)) = (jobs.first(), jobs.last())
            && let Some((_, next, ..)) = self.lanes.get(&last.lane).and_then(|lane| lane.reads.front())
            && self.blocked.is_none()
            && self.staged.saturating_add(staging_bytes(next)) <= self.staging
            && runs::follows(&last.request, next)
            && runs::span(&first.request, next) <= most
            && let Some(job) = self.take(last.lane)
        {
            jobs.push(job);
        }
        jobs
    }

    /// Starts the first read of a queue.
    fn take(&mut self, id: u64) -> Option<Job> {
        let lane = self.lanes.get_mut(&id)?;
        let class = lane.class;
        let (seq, request, queued, into) = lane.reads.pop_front()?;
        let staging = staging_bytes(&request);
        lane.running.insert(seq, request.address_destination());
        self.staged += staging;
        let size = u64::from(request.destination_size.max(request.source_size)).max(1);
        self.now = self.clock[class];
        self.clock[class] += size * self.cost[class];
        self.lane_now[class] = lane.clock;
        lane.clock += size;
        Some(Job {
            lane: id,
            class,
            seq,
            request,
            into,
            staging,
            queued,
        })
    }

    fn release_staging(&mut self, job: &mut Job) {
        self.staged -= std::mem::take(&mut job.staging);
    }

    fn finish(&mut self, job: &Job, result: Result<(), HRESULT>) {
        self.staged -= job.staging;
        if let Some(lane) = self.lanes.get_mut(&job.lane) {
            lane.running.remove(&job.seq);
            if let Err(hr) = result {
                lane.failures.insert(job.seq, hr);
            }
            lane.flush();
        }
    }

    /// Moves a queue's enqueued commands to the workers (on the title's
    /// Submit, or because the queue fills).
    fn submit(&mut self, id: u64) {
        let Some(class) = self.lanes.get(&id).map(|l| l.class) else {
            return;
        };
        // A class that had nothing waiting starts from now, not from the
        // credit it left behind.
        if !self
            .lanes
            .values()
            .any(|l| l.class == class && !l.reads.is_empty())
        {
            self.clock[class] = self.clock[class].max(self.now);
        }
        let Some(lane) = self.lanes.get_mut(&id) else {
            return;
        };
        if lane.reads.is_empty() {
            lane.clock = lane.clock.max(self.lane_now[class]);
        }
        let (now, asked) = (Stamp::now(), std::time::Instant::now());
        // Start long >=4 MiB ZLIB inflates alongside small reads within this Submit
        // between status markers, and drain(..) to retain Vec capacity (zero alloc churn).
        let mut early = lane.reads.len();
        for command in lane.unsubmitted.drain(..) {
            let seq = self.next_seq;
            self.next_seq += 1;
            match command {
                Command::Read(mut request, into) => {
                    request.since = asked;
                    let long = request.options == ZLIB && request.destination_size >= 4 << 20;
                    let tail = lane.reads.len();
                    lane.reads.push_back((seq, request, now, into));
                    if long {
                        lane.reads.swap(early, tail);
                        early += 1;
                    }
                }
                Command::Status(mut status) => {
                    early = lane.reads.len();
                    status.submitted = now;
                    lane.statuses.push_back((seq, status));
                }
            }
        }
        lane.flush();
        stats::depth(self.lanes.values().map(|l| l.reads.len()).sum());
    }
}

impl Lane {
    fn new(priority: i8, capacity: u16) -> Lane {
        Lane {
            // 4 priority classes: -1=Low(0), 0=Normal(1), 1=High(2), 2=Realtime(3) (larpcity #4014).
            class: priority.clamp(-1, 2).wrapping_add(1) as usize,
            capacity: usize::from(capacity),
            clock: 0,
            unsubmitted: Vec::new(),
            reads: VecDeque::new(),
            statuses: VecDeque::new(),
            running: BTreeMap::new(),
            failures: BTreeMap::new(),
            closed: false,
        }
    }

    /// Requests and status entries held, submitted or not.
    fn entries(&self) -> usize {
        self.unsubmitted.len() + self.reads.len() + self.statuses.len() + self.running.len()
    }

    /// Writes the status entries whose earlier reads have all finished.
    fn flush(&mut self) {
        while let Some(&(seq, _)) = self.statuses.front() {
            let waiting = self.reads.front().map(|r| r.0);
            if waiting.into_iter().chain(self.running.first_key_value().map(|r| *r.0)).any(|s| s < seq) {
                return;
            }
            let Some((_, status)) = self.statuses.pop_front() else {
                return;
            };
            let later = self.failures.split_off(&seq);
            let first = std::mem::replace(&mut self.failures, later)
                .into_values()
                .next();
            status
                .entry()
                .store(first.unwrap_or(S_OK), Ordering::Release);
            stats::status_written(status.submitted);
        }
    }
}

/// Staging bytes a request holds while it runs: what it buffers between
/// the file and the destination. Raw reads go straight to their
/// destination, memory sources need none (as on the console).
fn staging_bytes(request: &Request) -> u64 {
    let buffered = request.options & (ZLIB | BCPACK) != 0;
    if buffered && request.options & MEMORY_SOURCE == 0 {
        u64::from(request.source_size)
    } else {
        0
    }
}

/// Notifies `larp_gpu::mips` that an unrun read's transient mip buffer failed
/// so its buffer and open mip-change counter are released. Must be called
/// without holding the scheduler lock.
fn drop_unrun(command: Command) {
    if let Command::Read(_, Some(into)) = command {
        larp_gpu::mips::landed(into, false);
    }
}

/// Ends a queue: what was not started is dropped, and this waits for the
/// reads already running (they write title memory).
fn close_lane(id: u64) {
    let Some(scheduler) = scheduler() else {
        return;
    };
    let mut dropped = Vec::new();
    let mut dropped_requests = Vec::new();
    let mut lanes = scheduler.lock();
    let Some(lane) = lanes.lanes.get_mut(&id) else {
        return;
    };
    lane.closed = true;
    for command in lane.unsubmitted.drain(..) {
        if let Command::Read(r, into) = command {
            dropped_requests.push(r);
            if let Some(into) = into {
                dropped.push(into);
            }
        }
    }
    for (_, r, _, into) in lane.reads.drain(..) {
        dropped_requests.push(r);
        if let Some(into) = into {
            dropped.push(into);
        }
    }
    lane.statuses.clear(); // releases their arrays
    while lanes.lanes.get(&id).is_some_and(|l| !l.running.is_empty()) {
        lanes = scheduler
            .finished
            .wait(lanes)
            .unwrap_or_else(|e| e.into_inner());
    }
    lanes.lanes.remove(&id);
    scheduler.finished.notify_all();
    drop(lanes);
    drop(dropped_requests);
    for into in dropped {
        larp_gpu::mips::landed(into, false);
    }
}

/// A read request as the title builds it, 0x48 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
struct Request {
    options: u64,
    /// An address, or with `PAGE_DESTINATION` an array of 64 KiB page
    /// numbers (such a request fails, [`execute`]).
    destination: *mut c_void,
    /// With `PAGE_DESTINATION`, the low 16 bits are where in the first page
    /// the destination starts.
    _page_offset: u64,
    destination_size: u32,
    /// Our file object, or with `MEMORY_SOURCE` an address.
    source: *const c_void,
    offset: u64,
    source_size: u32,
    /// Compressed size between two decompression stages; unused here.
    intermediate_size: u32,
    /// Matched by cancellation; the title leaves it 0.
    tag: u64,
    name: *const c_char,
}

impl Request {
    /// The range of title memory the read writes, if it names it by address
    /// (not with `PAGE_DESTINATION`).
    fn address_destination(&self) -> Option<(usize, usize)> {
        (self.options & PAGE_DESTINATION == 0).then_some((self.destination as usize, self.destination_size as usize))
    }

    /// Our file object for a file-backed request (`None` for memory sources,
    /// unsupported options that never dereference `source`, or null; larp #5461).
    fn file_source(&self) -> Option<*mut Instance<File>> {
        (self.options & !(ZLIB | BCPACK) == 0 && !self.source.is_null())
            .then(|| self.source.cast_mut().cast())
    }
}

/// A queued read request, holding a reference on its file source (if any) so
/// releasing an `IDStorageFile` after enqueueing cannot free it while the
/// request is still queued or running (larp #5461).
struct QueuedRequest {
    request: Request,
    /// When it was submitted.
    since: std::time::Instant,
}

impl QueuedRequest {
    fn new(request: Request) -> Self {
        if let Some(file) = request.file_source() {
            add_ref_instance(file);
        }
        Self { request, since: std::time::Instant::now() }
    }

    /// Releases the held file reference early (outside the scheduler lock and
    /// before status completion is published).
    fn release_file(&mut self) {
        if let Some(file) = self.request.file_source() {
            self.request.source = std::ptr::null();
            release(file);
        }
    }
}

impl Drop for QueuedRequest {
    fn drop(&mut self) {
        self.release_file();
    }
}

impl std::ops::Deref for QueuedRequest {
    type Target = Request;

    fn deref(&self) -> &Request {
        &self.request
    }
}

/// Whether a read the layer serves, enqueued and not finished or dropped,
/// writes title memory in `[at, at + len)` by address: the streaming
/// allocator's question before it hands a released block out again
/// (`larp_gpu::pager` `install`).
pub fn destination_in_flight(at: usize, len: usize) -> bool {
    let Some(scheduler) = scheduler() else {
        return false;
    };
    let end = at.saturating_add(len.max(1));
    let meets = |d: Option<(usize, usize)>| d.is_some_and(|(a, n)| a < end && at < a.saturating_add(n.max(1)));
    let lanes = scheduler.lock();
    lanes.lanes.values().any(|l| {
        l.unsubmitted.iter().any(|c| matches!(c, Command::Read(r, _) if meets(r.address_destination())))
            || l.reads.iter().any(|r| meets(r.1.address_destination()))
            || l.running.values().any(|&d| meets(d))
    })
}

// Request options.
/// Inflate zlib (RFC 1950) data.
const ZLIB: u64 = 1;
/// Bits 1-4: decode BCPack data of this BC format number (0: none).
const BCPACK: u64 = 0xf << 1;
/// The destination is physical pages: the title's streaming pager's pool
/// named its pages so, and it does not run (`larp_gpu::pager`), so every
/// read names its destination by address. A request with it fails, said
/// once ([`execute`]).
const PAGE_DESTINATION: u64 = 1 << 21;
const MEMORY_SOURCE: u64 = 1 << 22;
// Bits 5-20 select a further transform, bit 23 a source in physical pages;
// The title's packages need neither, so requests with them fail.

enum Command {
    /// A read, with where its address destination lies, asked at its
    /// enqueue (`larp_gpu::mips::destination`; none for page
    /// destinations): from then on the request names that memory, and one
    /// in a mip handle's transient buffer holds the buffer's memory until
    /// the request has run (`larp_gpu::mips::landed`) or is dropped
    /// unrun (a queue closed).
    Read(QueuedRequest, Option<Destination>),
    Status(Status),
}


/// A status entry to write, holding a reference on its array.
struct Status {
    array: Array,
    index: u32,
    /// When the title submitted it.
    submitted: Stamp,
}

impl Drop for Status {
    fn drop(&mut self) {
        release(self.array);
    }
}

impl Status {
    fn entry(&self) -> &AtomicI32 {
        // SAFETY: we hold a reference; the index was checked when enqueued.
        &unsafe { &*self.array }.state.entries[self.index as usize]
    }

    /// When the title first found it pending ([`StatusArray::polled`]).
    fn first_asked(&self) -> Option<u64> {
        // SAFETY: as above; as many as there are entries.
        let at = unsafe { &*self.array }.state.polled[self.index as usize].load(Ordering::Relaxed);
        (at != 0).then_some(at)
    }
}

extern "system" fn enqueue_request(this: QueueRef, request: *const Request) {
    // SAFETY: the title passes its request (null tolerated).
    let Some(&request) = (unsafe { request.as_ref() }) else {
        return;
    };
    let into = request
        .address_destination()
        .map(|(at, len)| larp_gpu::mips::destination(at, len));
    queue(this, Command::Read(QueuedRequest::new(request), into));
}

extern "system" fn enqueue_status(this: QueueRef, array: Array, index: u32) {
    // SAFETY: the title passes an array we created (null tolerated).
    let Some(entries) = (unsafe { array.as_ref() }).map(|a| &a.state.entries) else {
        return;
    };
    let Some(entry) = entries.get(index as usize) else {
        tracing::warn!(index, "dstorage: status entry out of range");
        return;
    };
    // SAFETY: as above; as many as there are entries.
    unsafe { &*array }.state.polled[index as usize].store(0, Ordering::Relaxed);
    entry.store(E_PENDING, Ordering::Release);
    add_ref_instance(array);
    queue(
        this,
        Command::Status(Status {
            array,
            index,
            submitted: Stamp::now(),
        }),
    );
}

/// Adds a command to the queue; blocks while the queue is full. A queue's
/// requests start at the title's Submit and not before.
///
/// The title fills a batch of up to 4,095 requests into a queue of 4,159
/// (`g_xmem_stream_batch_request_limit` 4095, set by sub_1428CB7D0; the
/// queue line in the log says its capacity) and only at its own Submit
/// (`xmem_pager_submit_vfn` 0x1400E88F0) makes their destinations: first
/// `xmem_pager_flush` 0x140F2C470 maps the batch's pages in its CPU window
/// (`XMemMapPhysicalPagesScatter`) and its GPU window (the page-mapping
/// copies) and writes each mapped page's physical frame into
/// `g_xmem_pager_page_frames` (`xmem_pager_set_page_frame` 0x1455AA6A0,
/// called only there), the array a page-destination request names; then
/// it enqueues the status entry and submits. A request started before
/// that reads the page array of the last mapping of those pages (no code
/// clears an entry when a page is unmapped: `xmem_pager_take_page_frame`
/// 0x14221BA60 leaves it) or zeros (`filled`), and an address destination
/// in the CPU window is written before its pages are mapped there: the
/// bytes go to the pages of the range's previous owner, and the pages the
/// title's resource gets keep what they held. The title sees the request
/// complete all the same and places the resource.
///
/// A queue submits on its own only when it is full and the title could
/// otherwise wait for room forever (never with the title's batches, which
/// fit).
fn queue(this: QueueRef, command: Command) {
    // SAFETY: a queue we created and the title still holds.
    let id = unsafe { &*this }.state.id;
    let Some(scheduler) = scheduler() else {
        drop_unrun(command);
        return;
    };
    let mut lanes = scheduler.lock();
    loop {
        let Some(lane) = lanes.lanes.get(&id).filter(|l| !l.closed) else {
            drop(lanes);
            drop_unrun(command);
            return; // closed: dropped (a status releases its array; mip reads land failed)
        };
        // One slot stays free, as the console's count of empty slots says.
        if lane.entries() + 1 < lane.capacity.max(2) {
            break;
        }
        // Full with commands the title has not submitted: nothing would
        // ever make room. They go now.
        if !lane.unsubmitted.is_empty() {
            lanes.submit(id);
            scheduler.wake(lanes.help());
            continue;
        }
        lanes = scheduler
            .finished
            .wait(lanes)
            .unwrap_or_else(|e| e.into_inner());
    }
    let Some(lane) = lanes.lanes.get_mut(&id) else {
        drop(lanes);
        drop_unrun(command);
        return;
    };
    lane.unsubmitted.push(command);
}

extern "system" fn submit(this: QueueRef) {
    let _zone = larp_tracy::zone!("dstorage: the title submits");
    // SAFETY: as above.
    let id = unsafe { &*this }.state.id;
    let Some(scheduler) = scheduler() else {
        return;
    };
    let mut lanes = scheduler.lock();
    let pending = lanes.lanes.get(&id).map_or(0, |l| l.unsubmitted.len());
    tracing::trace!(commands = pending, "dstorage: submit");
    lanes.submit(id);
    let help = lanes.help();
    // Workers recheck the lane predicate under this lock. Release it first
    // so a woken worker can start a read without contending with Submit.
    drop(lanes);
    scheduler.wake(help);
}

/// Ends the queue whatever its reference count: what was not started never
/// completes, and this returns once the reads already running have
/// finished. The title calls this, not `Release`.
extern "system" fn close(this: QueueRef) {
    // SAFETY: as above.
    close_lane(unsafe { &*this }.state.id);
}

fn basename(path: &str) -> &str {
    path.rsplit(['/', '\\', ':']).next().unwrap_or_default()
}

/// Says why a request failed; its result.
#[cold]
fn fail(request: &Request, hr: HRESULT, why: &str) -> HRESULT {
    fail_with_read(request, hr, why, None)
}

#[cold]
fn fail_with_read(request: &Request, hr: HRESULT, why: &str, read: Option<usize>) -> HRESULT {
    tracing::warn!(
        options = format_args!("{:#x}", request.options),
        archive = request
            .file_source()
            .and_then(|_| file_id(request))
            .and_then(store::FileId::basename),
        offset = request.offset,
        source_size = request.source_size,
        read,
        destination_size = request.destination_size,
        intermediate_size = request.intermediate_size,
        tag = request.tag,
        name = basename(&text(request.name)),
        hr = format_args!("{:#010x}", hr as u32),
        "dstorage: request failed: {why}"
    );
    hr
}

/// Reads, inflates and/or unpacks, and writes one request; how it was
/// served.
fn execute(request: &Request, into: Option<&Destination>) -> Result<Served, HRESULT> {
    let _zone = larp_tracy::zone!("dstorage: request", "{} B", request.destination_size);
    let options = request.options;
    let fail = |hr: HRESULT, why: &str| fail(request, hr, why);
    if options & PAGE_DESTINATION != 0 {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::error!(
                options = format_args!("{options:#x}"),
                destination_size = request.destination_size,
                name = basename(&text(request.name)),
                "dstorage: requests that name their destination by physical pages are not supported: they fail \
                 with their destinations unwritten"
            );
        });
        return Err(E_NOTIMPL);
    }
    if options & !(ZLIB | BCPACK | MEMORY_SOURCE) != 0 {
        return Err(fail(E_NOTIMPL, "unsupported options"));
    }
    if request.source.is_null() || request.destination.is_null() {
        return Err(fail(E_INVALIDARG, "no source or destination"));
    }
    let bc = ((options & BCPACK) >> 1) as u8;
    let size = request.destination_size as usize;
    if options & (ZLIB | BCPACK) == 0 {
        if request.source_size > request.destination_size {
            return Err(fail(E_INVALIDARG, "source larger than destination"));
        }
        let size = request.source_size as usize;
        if matches!(into, None | Some(Destination::Refused)) {
            return Err(fail(E_INVALIDARG, "copying"));
        }
        // A file read into a title address is the kernel's write, and the
        // kernel does not fault into the GPU side's guard: a block guarded
        // again between `kernel_write_begins` and the read (the guard over all
        // the views of a page protects other views from other threads) made
        // the read fail with ERROR_INVALID_USER_BUFFER, and the title stops
        // at the failed request (runs amd-C and amd-C2, seconds after the
        // world's first frame). It is read beside and copied in: our copy
        // faults into the guard like the title's own writes.
        let bytes = if options & MEMORY_SOURCE == 0 {
            Some(read_file_bytes(request)?)
        } else {
            None
        };
        return stats::timed(Phase::Write, || {
            into_destination(request, into, size, |out| {
                if let Some(data) = &bytes {
                    out.copy_from_slice(data);
                    return Ok(size);
                }
                read_into(request, out).map(|()| size)
            })
        })
        .map(|()| Served::Plain)
        .map_err(|hr| fail(hr, "copying"));
    }
    if let Some(result) = inflate_cache::serve(request) {
        let entry = result?;
        stats::timed(Phase::Write, || {
            into_destination(request, into, size, |out| entry.fill(request, out))
        })?;
        return Ok(Served::Decoded);
    }
    let tables = if bc != 0 { Some(bcpack_tables()?) } else { None };
    // The store: a BCPack request from a file it holds is written from
    // there, through the same destination path as a decode.
    let wanted = store::wanted(request, file_id(request));
    let stored = wanted.as_ref().and_then(|w| stats::timed(Phase::Store, || w.get()));
    if let (Some(wanted), Some(stored)) = (&wanted, stored) {
        let bytes = stored.bytes();
        if store::check() {
            let mut decoded = vec![0; size];
            let n = unpacked_source(request, bc)
                .and_then(|source| unpack(request, bc, tables, &source, &mut decoded))
                .ok();
            wanted.checked(request, bytes, n.map(|n| &decoded[..n]));
        }
        let n = bytes.len().min(size);
        stats::timed(Phase::Write, || {
            into_destination(request, into, size, |out| {
                out[..n].copy_from_slice(&bytes[..n]);
                Ok(n)
            })
        })?;
        return Ok(Served::Stored);
    }
    let source = unpacked_source(request, bc)?;
    // (Before any lock that the last stage takes: [`gate`].)
    let _through = GATE.get().map(gate::Gate::enter);
    let mut kept = None;
    stats::timed(Phase::Write, || {
        into_destination(request, into, size, |out| {
            let n = unpack(request, bc, tables, &source, out)?;
            if let Some(wanted) = &wanted {
                kept = stats::timed(Phase::Store, || wanted.keep(&out[..n]));
            }
            Ok(n)
        })
    })?;
    if let (Some(wanted), Some(kept)) = (wanted, kept) {
        wanted.put(kept);
    }
    tracing::trace!(
        options = format_args!("{options:#x}"),
        offset = request.offset,
        size,
        "dstorage: request done"
    );
    Ok(Served::Decoded)
}

/// The store's name for a request's file (none for a memory source).
fn file_id(request: &Request) -> Option<&store::FileId> {
    if request.options & MEMORY_SOURCE != 0 {
        return None;
    }
    // SAFETY: a file object we created; the title keeps it open until the
    // request completes.
    unsafe { &*request.source.cast::<Instance<File>>() }
        .state
        .id
        .as_ref()
}

/// A compressed request's source as the last stage takes it: read, and
/// with zlib before BCPack (the console's order) inflated.
fn unpacked_source(request: &Request, bc: u8) -> Result<Cow<'static, [u8]>, HRESULT> {
    let source = read_source(request)?;
    if bc != 0 && request.options & ZLIB != 0 {
        let mut packed = vec![0; request.intermediate_size as usize];
        let n = inflate(&source, &mut packed)
            .map_err(|hr| fail_with_read(request, hr, "zlib before BCPack", Some(source.len())))?;
        packed.truncate(n);
        return Ok(Cow::Owned(packed));
    }
    Ok(source)
}

/// The last stage into `out` (the destination's size): BCPack with
/// `tables`, else zlib. Returns the bytes it produced.
fn unpack(request: &Request, bc: u8, tables: Option<&Tables>, source: &[u8], out: &mut [u8]) -> Result<usize, HRESULT> {
    match tables {
        Some(tables) => stats::timed(Phase::Unpack, || bcpack::decode(bc, source, out, tables))
            .map(|()| out.len())
            .map_err(|e| fail(request, INVALID_DATA, &e.to_string())),
        None => inflate(source, out).or_else(|hr| {
            // A failed recovery must not replace the original decoder HRESULT.
            inflate_cache::recover(request, source, out)
                .map_err(|why| fail_with_read(request, hr, &format!("zlib ({why})"), Some(source.len())))
        }),
    }
}

/// Inflates a zlib stream into `out`, returning the bytes written. A stream
/// that ends short of `out` passes: the title's chunks fill it exactly, and
/// nothing says that is required.
fn inflate(source: &[u8], out: &mut [u8]) -> Result<usize, HRESULT> {
    let _zone = larp_tracy::zone!("dstorage: inflate");
    stats::timed(Phase::Inflate, || inflate_into(source, out))
}

/// Whether `libdeflate` is used for whole-buffer zlib decompression (default ON;
/// set `LARP_INFLATE=zlib` to fall back to `zlib-rs`).
fn use_libdeflate() -> bool {
    static USE: OnceLock<bool> = OnceLock::new();
    *USE.get_or_init(|| {
        let on = !matches!(
            std::env::var("LARP_INFLATE").as_deref().map(str::trim),
            Ok("zlib") | Ok("zlib-rs") | Ok("0")
        );
        if on {
            tracing::info!("dstorage: zlib streams inflated with libdeflate 1.27 (set LARP_INFLATE=zlib for zlib-rs)");
        }
        on
    })
}

fn inflate_into(source: &[u8], out: &mut [u8]) -> Result<usize, HRESULT> {
    if use_libdeflate() {
        return inflate_libdeflate(source, out);
    }
    inflate_zlib(source, out).map_err(|_| INVALID_DATA)
}

fn inflate_libdeflate(source: &[u8], out: &mut [u8]) -> Result<usize, HRESULT> {
    thread_local! {
        static DECOMP: std::cell::RefCell<Option<larp_deflate::Decompressor>> =
            std::cell::RefCell::new(larp_deflate::Decompressor::new());
    }
    DECOMP.with_borrow_mut(|slot| {
        let Some(d) = slot.as_mut() else {
            return inflate_zlib(source, out).map_err(|_| INVALID_DATA);
        };
        let out_len = out.len();
        let mut scratch = [0u8; 1];
        let dest = if out_len == 0 { &mut scratch[..] } else { out };
        match d.zlib(source, dest) {
            Ok(written) if written <= out_len => Ok(written),
            other => {
                tracing::debug!(?other, "dstorage: libdeflate zlib stream");
                Err(INVALID_DATA)
            }
        }
    })
}

fn inflate_zlib(source: &[u8], out: &mut [u8]) -> Result<usize, &'static str> {
    thread_local! {
        static INFLATE: std::cell::RefCell<zlib_rs::Inflate> =
            std::cell::RefCell::new(zlib_rs::Inflate::new(true, 15));
    }
    INFLATE.with_borrow_mut(|state| {
        state.reset(true);
        // `Inflate::decompress` cannot distinguish a valid empty stream from
        // an insufficient buffer when `avail_out == 0`, so use a 1-byte scratch
        // destination and verify `written <= out_len` afterward.
        let out_len = out.len();
        let mut scratch = [0u8; 1];
        let dest = if out_len == 0 { &mut scratch[..] } else { out };
        let (mut in_pos, mut out_pos) = (0usize, 0usize);
        let status = loop {
            match state.decompress(
                &source[in_pos..],
                &mut dest[out_pos..],
                zlib_rs::InflateFlush::NoFlush,
            ) {
                Ok(zlib_rs::Status::StreamEnd) => break Ok(zlib_rs::Status::StreamEnd),
                Ok(zlib_rs::Status::Ok) => {
                    let next_in = state.total_in() as usize;
                    let next_out = state.total_out() as usize;
                    if next_in == in_pos && next_out == out_pos {
                        break Ok(zlib_rs::Status::BufError);
                    }
                    in_pos = next_in;
                    out_pos = next_out;
                }
                other => break other,
            }
        };
        let written = state.total_out() as usize;
        match status {
            Ok(zlib_rs::Status::StreamEnd) if written <= out_len => Ok(written),
            other => {
                tracing::debug!(?other, "dstorage: zlib stream");
                Err(state.error_message().unwrap_or(match other {
                    Ok(zlib_rs::Status::BufError) => "incomplete stream or insufficient output space",
                    Ok(zlib_rs::Status::StreamEnd) => "output exceeds destination",
                    Err(error) => error.as_str(),
                    _ => "zlib stream did not end",
                }))
            }
        }
    })
}

/// The BCPack format's constant tables, parsed once for the process. If
/// they do not parse every BCPack request fails: one warning, then debug.
fn bcpack_tables() -> Result<&'static Tables, HRESULT> {
    static TABLES: OnceLock<Result<Tables, String>> = OnceLock::new();
    static WARNED: AtomicBool = AtomicBool::new(false);
    match TABLES.get_or_init(load_bcpack_tables) {
        Ok(tables) => Ok(tables),
        Err(why) if !WARNED.swap(true, Ordering::Relaxed) => {
            tracing::warn!("dstorage: BCPack requests fail: {why}");
            Err(E_NOTIMPL)
        }
        Err(_) => {
            tracing::trace!("dstorage: BCPack request failed: no tables");
            Err(E_NOTIMPL)
        }
    }
}

/// The tables larp ships with.
fn load_bcpack_tables() -> Result<Tables, String> {
    Tables::builtin().map_err(|e| format!("the built-in BCPack tables: {e}"))
}

/// Reads `request.source`'s file for `source_size` bytes at `offset`.
///
/// The range is checked against the file's length first: a request past the
/// end fails with [`END_OF_FILE`] instead of allocating the size it asked for
/// (a title ask can be `u32::MAX`, 4 GiB) on the way to failing.
fn read_file_bytes(request: &Request) -> Result<Vec<u8>, HRESULT> {
    let size = request.source_size as usize;
    if size == 0 {
        return Ok(Vec::new());
    }
    // SAFETY: a file object we created; the title keeps it open.
    let state = &unsafe { &*request.source.cast::<Instance<File>>() }.state;
    let file_len = match state.length {
        Some(len) => len,
        None => state
            .file
            .metadata()
            .map_err(|error| fail_with_read(request, from_win32(&error), "querying file length", Some(0)))?
            .len(),
    };
    if request
        .offset
        .checked_add(u64::from(request.source_size))
        .is_none_or(|end| end > file_len)
    {
        return Err(fail_with_read(request, END_OF_FILE, "source range past EOF", Some(0)));
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(size)
        .map_err(|_| fail_with_read(request, E_OUTOFMEMORY, "allocating source", Some(0)))?;
    // SAFETY: the vector's own room, nothing in it yet.
    unsafe { larp_gpu::fresh::overwritten(bytes.as_mut_ptr(), size) };
    bytes.resize(size, 0);
    read_into(request, &mut bytes)?;
    Ok(bytes)
}

/// A compressed request's source: borrowed from memory, or read from the
/// file.
fn read_source(request: &Request) -> Result<Cow<'static, [u8]>, HRESULT> {
    let _zone = larp_tracy::zone!("dstorage: read the source");
    let size = request.source_size as usize;
    if request.options & MEMORY_SOURCE != 0 {
        // SAFETY: the title's source holds `size` bytes until completion.
        let bytes = unsafe { std::slice::from_raw_parts(request.source.cast(), size) };
        return Ok(Cow::Borrowed(bytes));
    }
    Ok(Cow::Owned(read_file_bytes(request)?))
}

/// Fills `out` (the source size) from the request's file or memory.
fn read_into(request: &Request, out: &mut [u8]) -> Result<(), HRESULT> {
    let _zone = larp_tracy::zone!("dstorage: read");
    stats::timed(Phase::Read, || read_from(request, out))
}

fn read_from(request: &Request, out: &mut [u8]) -> Result<(), HRESULT> {
    if request.options & MEMORY_SOURCE != 0 {
        // SAFETY: the title's source holds `out.len()` bytes until completion.
        out.copy_from_slice(unsafe { std::slice::from_raw_parts(request.source.cast(), out.len()) });
        return Ok(());
    }
    if runs::fill(request, out) {
        return Ok(());
    }
    // SAFETY: a file object we created; the title keeps it open.
    let entry = &unsafe { &*request.source.cast::<Instance<File>>() }.state;
    entry.read(out, request.offset).map_err(|(done, hr)| fail_with_read(request, hr, "reading the source", Some(done)))
}

impl File {
    /// Fills `out` from the file's byte `offset` on. An error comes with how many bytes there are.
    fn read(&self, out: &mut [u8], offset: u64) -> Result<(), (usize, HRESULT)> {
        let mut owned = self.reader();
        if let Some(reader) = owned.take_if(|r| r.direct) {
            if direct::read(&reader.file, out, offset) {
                self.readers.lock().unwrap_or_else(|e| e.into_inner()).push(reader);
                return Ok(());
            }
            // This handle goes, and the file is read through the cache from now on.
            self.no_direct.store(true, Ordering::Relaxed);
        }
        let file = owned.as_ref().map_or(&self.file, |r| &r.file);
        let result = read_exact_at(file, out, offset);
        if let Some(reader) = owned {
            self.readers.lock().unwrap_or_else(|e| e.into_inner()).push(reader);
        }
        result
    }
}

/// The range has already been checked against the file length. Report the
/// actual prefix read on error, never the size of the allocated buffer.
#[inline]
fn read_exact_at(file: &std::fs::File, out: &mut [u8], offset: u64) -> Result<(), (usize, HRESULT)> {
    let mut done = 0;
    while done < out.len() {
        match file.seek_read(&mut out[done..], offset + done as u64) {
            Ok(0) => return Err((done, END_OF_FILE)),
            Ok(n) => done += n,
            Err(error) => return Err((done, from_win32(&error))),
        }
    }
    Ok(())
}

/// Runs `fill` on the destination's first `len` bytes; `fill` returns how
/// many it produced. GPU-visible destinations are host memory like the
/// rest (GPU address = CPU address), so the address is written in place.
/// `into` is where the destination lies, asked at the request's enqueue
/// ([`Command::Read`]). One inside a mip handle's transient buffer
/// (`larp_gpu::mips::read_into`) is the layer's own memory: written
/// there, with nothing announced. One that is a handle, or that runs past
/// such a buffer, is no memory to write: the request fails.
fn into_destination(
    request: &Request,
    into: Option<&Destination>,
    len: usize,
    fill: impl FnOnce(&mut [u8]) -> Result<usize, HRESULT>,
) -> Result<(), HRESULT> {
    let _zone = larp_tracy::zone!("dstorage: into the destination");
    match into {
        Some(Destination::Title) => {}
        Some(Destination::Buffer(_)) => {
            // SAFETY: the buffer holds the request's `destination_size`
            // bytes, at least `len`, and the request's hold keeps them until
            // it has run.
            let whole = request.destination_size as usize;
            let out = unsafe { std::slice::from_raw_parts_mut(request.destination.cast::<u8>(), whole) };
            let written = fill(&mut out[..len])?;
            // Every byte of the destination is written: those the request
            // does not bring are zeros. The buffer's bytes are not zeroed
            // when it is made (`larp_gpu::mips`, a pooled buffer holds an
            // earlier read's), and its detiling reads every byte.
            zero_rest(out, written);
            return Ok(());
        }
        // (None: a page destination, which `execute` fails before.)
        Some(Destination::Refused) | None => return Err(E_INVALIDARG),
    }
    // Opens the guarded blocks. `fill` writes from user mode (a file read is
    // read beside first, see `execute`), so a block guarded again meanwhile
    // faults into the guard instead of failing the write.
    with_the_title(|| larp_gpu::kernel_write_begins(request.destination as usize, len));
    // SAFETY: the request brings all of these bytes; until it completes nothing reads them.
    unsafe { larp_gpu::fresh::overwritten(request.destination.cast(), len) };
    // SAFETY: the title's destination holds `destination_size` bytes, at
    // least `len`, and nothing else writes it until completion.
    let out = unsafe { std::slice::from_raw_parts_mut(request.destination.cast::<u8>(), len) };
    let done = fill(out);
    // The GPU side is told the bytes changed once they are in: `fill` reads
    // the file and decodes, and told before it a submission or a texture
    // drain that began meanwhile took the destination half written, with
    // nothing to tell it again. (After a failure too: part may be written.)
    with_the_title(|| larp_gpu::kernel_wrote(request.destination as usize, len));
    #[cfg(test)]
    inflate_cache::tests::NOTIFIED.set(Some((request.destination as usize, len)));
    done.map(drop)
}

/// Zeroes `out` from `written` on (nothing when the bytes written fill it).
fn zero_rest(out: &mut [u8], written: usize) {
    if let Some(rest) = out.get_mut(written..) {
        rest.fill(0);
    }
}

/// Slots by the 2020 order, which the argument shapes at
/// the title's call sites match (0x18, 0x20, 0x30 and 0x40 are called).
static QUEUE_VTABLE: Methods<12> = Methods([
    missing::<0> as *const (),
    add_ref_instance::<Queue> as *const (),
    release::<Queue> as *const (),
    enqueue_request as *const (), // 0x18
    enqueue_status as *const (),  // 0x20
    missing::<5> as *const (),    // 0x28 (2020: fence signal)
    submit as *const (),          // 0x30
    missing::<7> as *const (),    // 0x38 (2020: cancel by tag)
    close as *const (),           // 0x40
    missing::<9> as *const (),    // 0x48 (2020: error event)
    missing::<10> as *const (),   // 0x50 (2020: error record)
    missing::<11> as *const (),   // 0x58 (2020: queue info)
]);

pub(crate) fn module() -> HleModule {
    HleModule {
        name: "dstorage",
        dlls: &["xcrdapi.dll"],
        exports: vec![hle_export!(DStorageGetFactory)],
    }
}

#[cfg(test)]
mod queue_tests {
    use super::*;

    /// A mip buffer's destination is written whole: what the request does
    /// not bring is zeros, whatever the buffer held before.
    #[test]
    fn the_rest_of_a_buffer_destination_is_zeroed() {
        let mut out = [0xA5u8; 16];
        zero_rest(&mut out, 10);
        assert_eq!(out[..10], [0xA5; 10]);
        assert_eq!(out[10..], [0; 6]);
        let mut full = [0xA5u8; 4];
        zero_rest(&mut full, 4);
        assert_eq!(full, [0xA5; 4]);
        zero_rest(&mut full, 9);
        assert_eq!(full, [0xA5; 4]);
    }

    #[test]
    fn a_helper_is_level_with_the_title_while_it_holds_its_locks_and_no_longer() {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL, THREAD_PRIORITY_NORMAL};
        // SAFETY: the pseudo-handle is the calling thread's.
        let now = || unsafe { GetThreadPriority(GetCurrentThread()) };
        std::thread::spawn(move || {
            set_priority(THREAD_PRIORITY_BELOW_NORMAL);
            assert_eq!(with_the_title(now), THREAD_PRIORITY_BELOW_NORMAL, "no helper: left as it is");
            BELOW.set(true);
            assert_eq!((with_the_title(now), now()), (THREAD_PRIORITY_NORMAL, THREAD_PRIORITY_BELOW_NORMAL));
            let broke = std::panic::catch_unwind(|| with_the_title(|| panic!("on purpose")));
            assert_eq!((broke.is_err(), now()), (true, THREAD_PRIORITY_BELOW_NORMAL));
        })
        .join()
        .unwrap();
    }

    #[test]
    fn helpers_join_a_small_pool_and_only_while_reads_pile_up() {
        // 16 GB and 12 threads: two workers and two helpers; none beside workers on cores of their own, or where nothing holds the pool down.
        assert_eq!((helpers(4, 2, 0), helpers(12, 2, 0), helpers(12, 12, 0), helpers(12, 6, 6), helpers(1, 1, 0)), (2, 2, 0, 0, 0));
        let mut lanes = Lanes { help_from: Some(4), ..test_lanes(1 << 20) };
        (1..=2).for_each(|id| _ = lanes.lanes.insert(id, Lane::new(2, 128)));
        (0..2).for_each(|_| push_read(&mut lanes, 1, 64));
        push_read(&mut lanes, 2, 64);
        assert!(!lanes.wants_help());
        push_read(&mut lanes, 2, 64);
        assert!(lanes.wants_help());
        assert_eq!((lanes.help(), Lanes { help_from: Some(1), ..test_lanes(1) }.help()), (1, 0));
        lanes.start().unwrap();
        assert!(!lanes.wants_help(), "what runs waits no more");
        assert!(!Lanes { help_from: None, ..lanes }.wants_help());
    }

    #[test]
    fn asked_for_helpers_come_with_a_third_worker_on_six_cores() {
        assert_eq!([None, Some(""), Some("0"), Some(" 2 "), Some("9"), Some("x")].map(|asked| asked_helpers(asked, 3, || false)), [0, 0, 0, 2, 9, 0]);
        assert_eq!([(3, false), (6, false), (12, false), (3, true)].map(|(workers, moves)| asked_helpers(Some("Auto"), workers, || moves)), [9, 6, 1, 2]);
        // (base, threads, slower cores of their own)
        assert_eq!([(4, 12, 0), (12, 12, 0), (2, 12, 0), (4, 8, 0), (12, 16, 0), (12, 12, 6)].map(|(b, p, e)| workers_beside_helpers(b, p, e)), [3, 3, 2, 2, 12, 6]);
        let ms = std::time::Duration::from_millis;
        assert_eq!([(3, 4), (3, 5), (2, 5), (1, 5), (1, 11), (0, 12)].map(|(class, waited)| late(class, ms(waited))), [false, true, true, false, false, true]);
    }

    #[test]
    fn dstorage_workers_are_capped_by_installed_memory() {
        assert_eq!(streaming_workers(12, 12, 0), 2);
        assert_eq!(streaming_workers(4, 8, 0), 2);
        assert_eq!(streaming_workers(1, 1, 0), 1);
        assert_eq!(streaming_workers(2, 2, 0), 2);
        assert_eq!(streaming_workers(12, 12, 6), 6);
        assert_eq!(streaming_workers(12, 16, 0), 12);
        assert_eq!(dstorage_workers_for(Some(15), 16), 4);
        assert_eq!(dstorage_workers_for(Some(16), 16), 4);
        assert_eq!(dstorage_workers_for(Some(17), 16), 6);
        assert_eq!(dstorage_workers_for(Some(23), 16), 6);
        assert_eq!(dstorage_workers_for(Some(24), 16), 6);
        assert_eq!(dstorage_workers_for(Some(25), 16), 12);
        assert_eq!(dstorage_workers_for(Some(31), 24), 12);
        assert_eq!(dstorage_workers_for(Some(32), 16), 12);
        assert_eq!(dstorage_workers_for(Some(33), 32), 16);
        assert_eq!(dstorage_workers_for(Some(63), 32), 16);
        assert_eq!(dstorage_workers_for(Some(64), 32), 16);
        assert_eq!(dstorage_workers_for(Some(65), 32), 24);
        assert_eq!(dstorage_workers_for(Some(128), 32), 24);
        assert_eq!(dstorage_workers_for(None, 12), 8);
        assert_eq!(dstorage_workers_for(Some(32), 4), 4);
        assert_eq!(dstorage_workers_for(Some(16), 0), 1);
    }

    fn test_lanes(staging: u64) -> Lanes {
        Lanes {
            lanes: HashMap::new(),
            next_id: 0,
            next_seq: 0,
            staged: 0,
            staging,
            starved: false,
            blocked: None,
            clock: [0; 4],
            now: 0,
            lane_now: [0; 4],
            in_order: false,
            ahead: 0,
            help_from: None,
            cost: COST,
        }
    }

    /// Requests for neighbouring pieces run together, up to so many bytes and as far as staging goes; each ends as it would alone, and so does its queue.
    #[test]
    fn neighbours_in_a_file_run_together() {
        let path = std::env::temp_dir().join(format!("larp-dstorage-runs-{}.bin", std::process::id()));
        let bytes: Vec<u8> = (0..60_000u32).map(|i| i.wrapping_mul(2_654_435_761).to_be_bytes()[0]).collect();
        std::fs::write(&path, &bytes).unwrap();
        let open = || Instance::create(Object::new("dstorage file", &FILE_VTABLE), File::new(std::fs::File::open(&path).unwrap(), None)).cast::<Instance<File>>();
        let (one, other) = (open(), open());
        let mut out = vec![0xA5u8; 60_000];
        let to = out.as_mut_ptr();
        let request = |file: *mut Instance<File>, at: u32, size: u32, options: u64| Request {
            source: file.cast_const().cast(),
            offset: at.into(),
            // SAFETY: within `out`.
            destination: unsafe { to.add(at as usize) }.cast(),
            ..test_req(size, options)
        };
        let fill = |lanes: &mut Lanes| {
            lanes.lanes.insert(1, Lane::new(2, 128));
            for (file, at, size, options) in [
                (one, 0, 9000, 0), (one, 9008, 9000, 0), (one, 18_016, 9000, 0), (one, 40_000, 1000, 0), (one, 30_000, 1000, 0),
                (other, 31_000, 1000, 0), (other, 32_000, 1000, BCPACK), (other, 33_000, 1000, 0),
            ] {
                let read = Command::Read(QueuedRequest::new(request(file, at, size, options)), Some(Destination::Title));
                lanes.lanes.get_mut(&1).unwrap().unsubmitted.push(read);
            }
            lanes.submit(1);
        };
        let run = |lanes: &mut Lanes, most: u64| {
            let jobs = lanes.start_run(most);
            jobs.iter().for_each(|job| lanes.finish(job, Ok(())));
            jobs.iter().map(|job| job.request.offset).collect::<Vec<_>>()
        };
        let mut lanes = test_lanes(1 << 20);
        fill(&mut lanes);
        let all: Vec<_> = (0..7).map(|_| run(&mut lanes, 1 << 20)).collect();
        assert_eq!(all, [vec![0, 9008, 18_016], vec![40_000], vec![30_000], vec![31_000], vec![32_000], vec![33_000], vec![]]);
        let mut single = test_lanes(1 << 20);
        fill(&mut single);
        assert!((0..8).all(|_| run(&mut single, 0).len() == 1));
        assert_eq!((single.clock, single.lanes[&1].clock), (lanes.clock, lanes.lanes[&1].clock));
        fill(&mut lanes);
        assert_eq!([run(&mut lanes, 18_008), run(&mut lanes, 18_007)], [vec![0, 9008], vec![18_016]]);
        while !run(&mut lanes, 0).is_empty() {}
        // What they read is what each would have read, and nothing is left of it afterwards.
        fill(&mut lanes);
        let jobs = lanes.start_run(1 << 20);
        runs::read(&jobs.iter().map(|job| runs::Piece::of(&job.request)).collect::<Vec<_>>());
        let mut there = vec![0; 9000];
        assert!(runs::fill(&jobs[1].request, &mut there) && there == bytes[9008..18_008]);
        for job in &jobs {
            assert!(matches!(execute(&job.request, job.into.as_ref()), Ok(Served::Plain)));
            lanes.finish(job, Ok(()));
        }
        assert!([(0, 9000), (9008, 9000), (18_016, 9000)].iter().all(|&(at, n)| out[at..at + n] == bytes[at..at + n]));
        assert!(out[9000..9008] == [0xA5; 8] && out[27_016..] == [0xA5; 60_000 - 27_016]);
        assert!(!runs::fill(&request(other, 0, 10, 0), &mut [0; 10]) && !runs::fill(&request(one, 27_010, 10, 0), &mut [0; 10]));
        runs::forget();
        assert!(!runs::fill(&jobs[1].request, &mut there));
        // Over the end of the file nothing is read together: each says so itself.
        let beyond = [request(one, 59_000, 900, 0), request(one, 59_900, 200, 0)];
        runs::read(&beyond.each_ref().map(runs::Piece::of));
        assert!(!runs::fill(&beyond[0], &mut [0; 900]) && read_file_bytes(&beyond[0]).unwrap() == bytes[59_000..59_900]);
        assert_eq!(read_file_bytes(&beyond[1]), Err(END_OF_FILE));
        // No more than there is staging for. (Only what is packed needs any.)
        drop(lanes);
        let mut lanes = test_lanes(20_000);
        lanes.lanes.insert(1, Lane::new(2, 128));
        for at in [0, 9000, 18_000] {
            lanes.lanes.get_mut(&1).unwrap().unsubmitted.push(Command::Read(QueuedRequest::new(request(one, at, 9000, ZLIB)), None));
        }
        lanes.submit(1);
        assert_eq!([lanes.start_run(1 << 20).len(), lanes.start_run(1 << 20).len()], [2, 0]);
        drop((jobs, lanes));
        [one, other].into_iter().for_each(|file| _ = release::<File>(file.cast()));
        std::fs::remove_file(path).unwrap();
    }

    /// The world's reads get two thirds of what the workers do as long as both wait, where the console's weights leave them a hundredth.
    #[test]
    fn the_world_goes_before_finer_textures() {
        let share = |cost: [u64; 4], alone: usize| {
            let mut lanes = Lanes { cost, ..test_lanes(1 << 20) };
            lanes.lanes.insert(1, Lane::new(0, 1000));
            lanes.lanes.insert(2, Lane::new(2, 1000));
            assert_eq!((lanes.lanes[&1].class, lanes.lanes[&2].class), (WORLD, REALTIME));
            let start = |lanes: &mut Lanes| {
                let job = lanes.start().unwrap();
                lanes.finish(&job, Ok(()));
                job.class
            };
            // (What the world read while it was alone is not held against it.)
            for _ in 0..alone {
                push_read(&mut lanes, 1, 64);
                start(&mut lanes);
            }
            (0..400).for_each(|_| push_read(&mut lanes, 1, 64));
            (0..400).for_each(|_| push_read(&mut lanes, 2, 64));
            (0..300).filter(|_| start(&mut lanes) == WORLD).count()
        };
        assert!((198..=202).contains(&share(WORLD_FIRST, 0)) && (198..=202).contains(&share(WORLD_FIRST, 500)));
        assert!(share(COST, 0) <= 4);
    }

    /// A status behind what was submitted to `id`, of an array of its own.
    fn push_status(lanes: &mut Lanes, id: u64) -> Array {
        let entries: Box<[AtomicI32]> = [AtomicI32::new(E_PENDING)].into();
        let state = StatusArray { polled: [AtomicU64::new(0)].into(), entries };
        let array: Array = Instance::create(Object::new("dstorage status array", &STATUS_VTABLE), state).cast();
        lanes.lanes.get_mut(&id).unwrap().unsubmitted.push(Command::Status(Status { array, index: 0, submitted: Stamp::now() }));
        lanes.submit(id);
        array
    }

    #[test]
    fn realtime_reads_keep_their_order_and_one_that_is_waited_for_goes_ahead() {
        let start = |lanes: &mut Lanes| {
            let job = lanes.start().unwrap();
            lanes.finish(&job, Ok(()));
            job.lane
        };
        let ring = |in_order: bool| {
            let mut lanes = Lanes { in_order, ..test_lanes(1 << 20) };
            (1..=3).for_each(|id| _ = lanes.lanes.insert(id, Lane::new(2, 128)));
            (0..8).for_each(|_| push_read(&mut lanes, 1, 64));
            lanes
        };
        // The older slot goes on ahead of a newer one, even after it has started more bytes; shared by bytes it did not.
        for (in_order, second) in [(true, 1), (false, 2)] {
            let mut lanes = ring(in_order);
            assert_eq!(start(&mut lanes), 1);
            push_read(&mut lanes, 2, 16);
            assert_eq!(start(&mut lanes), second);
        }
        // A read the title waits for goes at once, though the oldest slot is asked for as well; every fourth turn is the oldest's.
        let mut lanes = ring(true);
        let oldest = push_status(&mut lanes, 1);
        (0..40).for_each(|_| push_read(&mut lanes, 3, 16));
        let small = push_status(&mut lanes, 3);
        // (What is behind the status does not help it.)
        push_read(&mut lanes, 3, 16);
        assert!(!is_complete(oldest, 0));
        assert_eq!((start(&mut lanes), start(&mut lanes)), (1, 1), "nobody waits for it yet");
        assert!(!is_complete(small, 0));
        assert_eq!([0; 6].map(|_| start(&mut lanes)), [3, 3, 3, 1, 3, 3]);
        while !is_complete(small, 0) {
            start(&mut lanes);
        }
        assert!(is_complete(oldest, 0));
        // Off: asking changes nothing.
        let mut lanes = ring(false);
        push_read(&mut lanes, 3, 128);
        let small = push_status(&mut lanes, 3);
        assert!(!is_complete(small, 0));
        assert_eq!([0; 3].map(|_| start(&mut lanes)), [1, 3, 1]);
    }

    fn test_req(source_size: u32, options: u64) -> Request {
        Request {
            options,
            destination: std::ptr::null_mut(),
            _page_offset: 0,
            destination_size: source_size,
            source: std::ptr::null(),
            offset: 0,
            source_size,
            intermediate_size: 0,
            tag: 0,
            name: std::ptr::null(),
        }
    }

    fn push_read(lanes: &mut Lanes, id: u64, source_size: u32) {
        lanes
            .lanes
            .get_mut(&id)
            .unwrap()
            .unsubmitted
            .push(Command::Read(QueuedRequest::new(test_req(source_size, ZLIB)), None));
        lanes.submit(id);
    }

    #[test]
    fn start_bypasses_head_of_line_blocking_across_lanes_and_allows_first_large_request() {
        let mut lanes = test_lanes(16 << 20);
        lanes.lanes.insert(1, Lane::new(1, 8));
        lanes.lanes.insert(2, Lane::new(0, 8));

        // First large request (> staging) is still allowed when staged == 0.
        push_read(&mut lanes, 1, 20 << 20);
        let mut large = lanes.start().expect("first large request allowed");
        assert_eq!(large.lane, 1);
        assert_eq!(lanes.staged, 20 << 20);
        lanes.release_staging(&mut large);
        assert_eq!(lanes.staged, 0);
        assert_eq!(large.staging, 0);
        lanes.finish(&large, Ok(()));
        assert_eq!(lanes.staged, 0);

        // Hold 10 MiB in flight; high-priority lane 1 wants 12 MiB (doesn't fit),
        // normal-priority lane 2 wants 4 MiB (fits) -> lane 2 starts instead of HoL blocking.
        push_read(&mut lanes, 2, 10 << 20);
        let hold = lanes.start().expect("10 MiB request fits");
        assert_eq!(lanes.staged, 10 << 20);

        push_read(&mut lanes, 1, 12 << 20);
        push_read(&mut lanes, 2, 4 << 20);

        let small = lanes.start().expect("smaller lane 2 request bypasses HoL");
        assert_eq!(small.lane, 2);
        assert_eq!(lanes.staged, 14 << 20);
        assert!(!lanes.starved);

        // Now only lane 1's 12 MiB remains and doesn't fit -> starved.
        assert!(lanes.start().is_none());
        assert!(lanes.starved);

        lanes.finish(&hold, Ok(()));
        lanes.finish(&small, Ok(()));
        assert_eq!(lanes.staged, 0);
        let now_fits = lanes.start().expect("lane 1 fits once staging freed");
        assert_eq!(now_fits.lane, 1);
        lanes.finish(&now_fits, Ok(()));
    }

    #[test]
    fn start_prevents_hol_starvation_under_sustained_small_requests() {
        // 1. Sustained stream of small requests while a holding job keeps staging > 0.
        let mut lanes = test_lanes(16 << 20);
        lanes.lanes.insert(1, Lane::new(1, 32));
        lanes.lanes.insert(2, Lane::new(0, 64));

        push_read(&mut lanes, 2, 10 << 20);
        let hold = lanes.start().expect("10 MiB hold starts");
        assert_eq!(lanes.staged, 10 << 20);

        push_read(&mut lanes, 1, 12 << 20);
        for _ in 0..8 {
            push_read(&mut lanes, 2, 2 << 20);
        }

        let mut bypasses = 0usize;
        for _ in 0..(MAX_HOL_BYPASS + 4) {
            if let Some(job) = lanes.start() {
                assert_eq!(job.lane, 2, "only small fitting requests may bypass hold");
                bypasses += 1;
                lanes.finish(&job, Ok(()));
                push_read(&mut lanes, 2, 2 << 20);
            } else {
                assert!(lanes.starved);
                break;
            }
        }
        assert_eq!(bypasses, MAX_HOL_BYPASS);

        lanes.finish(&hold, Ok(()));
        assert_eq!(lanes.staged, 0);
        let large = lanes
            .start()
            .expect("blocked large winner starts immediately after drain");
        assert_eq!(large.lane, 1);
        assert_eq!(large.staging, 12 << 20);
        lanes.finish(&large, Ok(()));

        // 2. Partial drain where hold finishes while a 6 MiB bypass stays in flight:
        //    subsequent 6 MiB requests cannot keep staged >= 6 MiB forever.
        let mut lanes = test_lanes(16 << 20);
        lanes.lanes.insert(1, Lane::new(1, 32));
        lanes.lanes.insert(2, Lane::new(0, 64));

        push_read(&mut lanes, 2, 8 << 20);
        let hold = lanes.start().expect("8 MiB hold starts");
        push_read(&mut lanes, 1, 12 << 20);
        push_read(&mut lanes, 2, 6 << 20);
        push_read(&mut lanes, 2, 6 << 20);

        let mut in_flight = lanes.start().expect("first 6 MiB bypasses hold");
        assert_eq!(in_flight.lane, 2);
        lanes.finish(&hold, Ok(()));
        assert_eq!(lanes.staged, 6 << 20);

        let mut total_bypasses = 1usize;
        for _ in 0..MAX_HOL_BYPASS {
            push_read(&mut lanes, 2, 6 << 20);
            if let Some(next) = lanes.start() {
                assert_eq!(next.lane, 2);
                total_bypasses += 1;
                lanes.finish(&in_flight, Ok(()));
                in_flight = next;
            } else {
                assert!(lanes.starved);
                break;
            }
        }
        assert_eq!(total_bypasses, MAX_HOL_BYPASS);
        assert!(lanes.start().is_none());
        assert!(lanes.starved);

        lanes.finish(&in_flight, Ok(()));
        assert_eq!(lanes.staged, 0);
        let large = lanes
            .start()
            .expect("12 MiB winner starts once remaining bypass drains");
        assert_eq!(large.lane, 1);
        lanes.finish(&large, Ok(()));

        // 3. Oversized winner (> staging) still starts at staged == 0 even with small stream.
        let mut lanes = test_lanes(16 << 20);
        lanes.lanes.insert(1, Lane::new(1, 32));
        lanes.lanes.insert(2, Lane::new(0, 64));

        push_read(&mut lanes, 2, 10 << 20);
        let hold = lanes.start().expect("10 MiB hold starts");
        push_read(&mut lanes, 1, 20 << 20);
        for _ in 0..8 {
            push_read(&mut lanes, 2, 2 << 20);
        }

        for _ in 0..MAX_HOL_BYPASS {
            let job = lanes.start().expect("bypass within budget");
            assert_eq!(job.lane, 2);
            lanes.finish(&job, Ok(()));
            push_read(&mut lanes, 2, 2 << 20);
        }
        assert!(lanes.start().is_none());
        assert!(lanes.starved);

        lanes.finish(&hold, Ok(()));
        assert_eq!(lanes.staged, 0);
        let oversized = lanes
            .start()
            .expect("oversized request starts when staged == 0");
        assert_eq!(oversized.lane, 1);
        assert_eq!(lanes.staged, 20 << 20);
        lanes.finish(&oversized, Ok(()));

        let resumed = lanes
            .start()
            .expect("small stream resumes once oversized finishes");
        assert_eq!(resumed.lane, 2);
        lanes.finish(&resumed, Ok(()));
    }

    #[test]
    fn short_reread_counts_only_the_prefix_and_preserves_the_decode_error() {
        let path = std::env::temp_dir().join(format!("larp-dstorage-retry-{}.rpf", std::process::id()));
        std::fs::write(&path, b"hello").unwrap();
        let handle = std::fs::File::open(&path).unwrap();
        let mut bytes = [0xa5; 4];
        assert_eq!(read_exact_at(&handle, &mut bytes, 2), Err((3, END_OF_FILE)));
        assert_eq!(&bytes, b"llo\xa5");
        let name = r"X:\private/folder\TEST.RPF";
        assert_eq!(basename(name), "TEST.RPF");
        let id = store::FileId::of(name, &handle).unwrap();
        assert_eq!(id.basename(), Some("test.rpf"));
        let file = Instance::create(Object::new("dstorage file", &FILE_VTABLE), File::new(handle, Some(id)));
        let request = Request {
            source: file.cast_const(),
            offset: 2,
            destination_size: 65536,
            ..test_req(4, ZLIB)
        };
        let mut out = vec![0xa5; 65536];
        assert_eq!(unpack(&request, 0, None, b"bad!", &mut out), Err(INVALID_DATA));
        assert!(out.iter().all(|&b| b == 0xa5));
        release::<File>(file.cast());
        std::fs::remove_file(path).unwrap();
    }

    /// A file read whose range runs past the file's end fails with
    /// `END_OF_FILE` before the request's size is allocated.
    #[test]
    fn a_past_eof_file_read_fails_without_allocating_source_size() {
        let path = std::env::temp_dir().join(format!("larp-dstorage-eof-{}.bin", std::process::id()));
        std::fs::write(&path, b"hello").unwrap();
        let state = File::new(std::fs::File::open(&path).unwrap(), None);
        let file = Instance::create(Object::new("dstorage file", &FILE_VTABLE), state);
        let mut out = [0xa5u8; 4];
        let request = Request {
            destination: out.as_mut_ptr().cast(),
            source: file.cast_const(),
            offset: 2,
            ..test_req(u32::MAX, 0)
        };
        assert_eq!(read_file_bytes(&request), Err(END_OF_FILE));
        assert_eq!(read_source(&request).unwrap_err(), END_OF_FILE);
        let overflow = Request {
            offset: u64::MAX,
            source_size: 4,
            destination_size: 4,
            ..request
        };
        assert!(matches!(execute(&overflow, Some(&Destination::Title)), Err(END_OF_FILE)));
        assert_eq!(out, [0xa5; 4]);
        let empty = Request { source_size: 0, ..overflow };
        assert!(read_file_bytes(&empty).unwrap().is_empty());
        // A range that fits is still read, and its bytes still come back.
        let in_range = Request { offset: 1, ..overflow };
        assert!(matches!(execute(&in_range, Some(&Destination::Title)), Ok(Served::Plain)));
        assert_eq!(&out, b"ello");
        release::<File>(file.cast());
        std::fs::remove_file(&path).unwrap();
    }
}
