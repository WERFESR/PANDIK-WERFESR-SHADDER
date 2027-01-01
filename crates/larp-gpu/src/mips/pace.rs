//! What waits for the next submission, and how much of it leaves in one frame ([`take`]).
//!
//! With `LARP_FAST_TEXTURES=1` the title may ask for more finer levels in a frame than its console's 5 (`larp_hle::settings`,
//! `tex_upgrades`), and it counts textures, not bytes: 25 of 16 MiB in one submission would be a stretch of copies long enough to feel. So
//! past [`BUDGET`] upload bytes a frame, whole groups nothing can read yet wait for the next, the oldest first. A group is every op that names
//! a texture or a handle in common: it is sent whole or held whole, so nothing is read before its bytes are there and a handle's exchanges
//! stay in their order. A handle whose exchange is held shows the texture it showed before, whole (`crate::texevents::handle_shows`). What is
//! seen for the first time never waits, nor does what something may read already.
//!
//! Without the switch all of it goes with every submission, as before.
//!
//! From Tequila (`crates/larp-gpu/src/mips.rs`, a58164b5), after larp-more-better; GPL-3.0-or-later.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::D3D12_PLACED_SUBRESOURCE_FOOTPRINT;

use super::Op;
use crate::host::FastMap;
use crate::texevents::Hosted;

/// Upload bytes that leave in a frame of the console's length.
const BUDGET: u64 = 48 << 20;
/// The same with `LARP_WORLD_READS=1` on a card of 10 GB, and on one of 12 or more (which say 9.8 and 11.7 GiB): with so much memory many more textures get
/// finer at once. (Not without: it was hardly ever needed, and what is needed comes in one frame then, which takes longer.)
const BUDGET_ON_LARGER: [(u64, u64); 2] = [(11 << 30, 128 << 20), (19 << 29, 96 << 20)];
/// And never more, however long a frame takes: the bytes wait in the PC's memory.
const BUDGET_MOST: u64 = 192 << 20;
/// That frame, in seconds; one that takes longer sends more, up to so many times as much.
const CONSOLE: f32 = 1.0 / 30.0;
const MOST: f32 = 3.0;
/// Frames after which a group may go past the budget, one a frame.
const LATE: u32 = 3;
/// The longest a frame counts as one: a load may begin none.
const FRAME_MOST: Duration = Duration::from_millis(250);

pub(super) struct Waiting {
    ops: Vec<Op>,
    /// Those of `ops` that go at once.
    required: Vec<usize>,
    /// Held back, in the queue's order, with the frames each has waited.
    held: Vec<(Op, u32)>,
    frame: u64,
    since: Option<Instant>,
    /// What this frame has sent, and how long frames take, in seconds.
    spent: u64,
    took: f32,
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting::new());

pub(super) fn lock() -> MutexGuard<'static, Waiting> {
    WAITING.lock().unwrap_or_else(|e| e.into_inner())
}

/// How often a texture got other levels, or came at all ([`textures_came`]).
static CAME: AtomicU64 = AtomicU64::new(0);

/// How often so far a texture the title streams was there with levels it did not have before. (What was drawn from it earlier is not what would
/// be drawn now: `larp_hle::ground`.)
pub fn textures_came() -> u64 {
    CAME.load(Ordering::Relaxed)
}

/// What waits for the submission about to start, in order.
pub(crate) fn take() -> Vec<Op> {
    let budget = if crate::fast_textures() { usual() } else { 0 };
    let go = lock().drain(budget, crate::frame::current(), Instant::now());
    let came = go.iter().filter(|op| matches!(op, Op::Shows { .. })).count();
    if came != 0 {
        CAME.fetch_add(came as u64, Ordering::Relaxed);
    }
    go
}

/// The budget on this card, now: with little left of its memory, or of the PC's, that of the smallest.
fn usual() -> u64 {
    static LARGER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*LARGER.get_or_init(|| std::env::var("LARP_WORLD_READS").is_ok_and(|v| ["1", "on", "true", "yes"].iter().any(|w| v.trim().eq_ignore_ascii_case(w)))) {
        return BUDGET;
    }
    static MEMORY: AtomicU64 = AtomicU64::new(0);
    if MEMORY.load(Ordering::Relaxed) == 0 {
        MEMORY.store(crate::host::host().map_or(0, |host| host.adapter_memory()), Ordering::Relaxed);
    }
    let short = crate::cardmem::pressure_level() != 0 || crate::memory_left().is_some_and(|left| left < 768 << 20);
    budget_of(MEMORY.load(Ordering::Relaxed), short)
}

fn budget_of(memory: u64, short: bool) -> u64 {
    let larger = BUDGET_ON_LARGER.iter().find(|(from, _)| !short && memory >= *from);
    larger.map_or(BUDGET, |&(_, bytes)| bytes)
}

/// What a frame that takes so many seconds may send.
fn stretched(budget: u64, took: f32) -> u64 {
    ((budget as f32 * (took / CONSOLE).clamp(1.0, MOST)) as u64).min(BUDGET_MOST)
}

impl Waiting {
    const fn new() -> Waiting {
        Waiting { ops: Vec::new(), required: Vec::new(), held: Vec::new(), frame: 0, since: None, spent: 0, took: 0.0 }
    }

    /// `required`: they go with the next submission, whatever has gone before.
    pub(super) fn extend(&mut self, ops: impl IntoIterator<Item = Op>, required: bool) {
        let from = self.ops.len();
        self.ops.extend(ops);
        if required && crate::fast_textures() {
            self.required.extend(from..self.ops.len());
        }
    }

    /// Whether this is a frame's first drain, whose bytes are counted anew.
    fn turn(&mut self, frame: u64, now: Instant) -> bool {
        let passed = self.since.map(|at| now.duration_since(at));
        if self.frame == frame && passed.is_some_and(|p| p < FRAME_MOST) {
            return false;
        }
        if let Some(passed) = passed {
            let took = passed.min(FRAME_MOST).as_secs_f32();
            self.took = if self.took == 0.0 { took } else { self.took + (took - self.took) / 8.0 };
        }
        (self.frame, self.since, self.spent) = (frame, Some(now), 0);
        true
    }

    fn drain(&mut self, budget: u64, frame: u64, now: Instant) -> Vec<Op> {
        let fresh = std::mem::take(&mut self.ops);
        if budget == 0 && self.held.is_empty() {
            return fresh;
        }
        let turned = self.turn(frame, now);
        // (As many bytes a second however long frames take, and never less than a quarter of what waits: it cannot pile up.)
        let waits: u64 = self.held.iter().map(|(op, _)| bytes_of(op)).sum();
        let budget = stretched(budget, self.took).max(waits / 4);
        let bytes: u64 = fresh.iter().map(bytes_of).sum();
        if self.held.is_empty() && self.spent + bytes <= budget {
            self.required.clear();
            self.spent += bytes;
            return fresh;
        }
        let prior = self.held.len();
        let held = self.held.drain(..).map(|(op, waited)| (op, waited + u32::from(turned)));
        let ops: Vec<(Op, u32)> = held.chain(fresh.into_iter().map(|op| (op, 0))).collect();
        // (Late at a frame's first drain alone: one late group a frame.)
        let mut all: Vec<Paced> = ops.iter().map(|(op, waited)| Paced::of(op, if turned { *waited } else { 0 })).collect();
        for i in self.required.drain(..) {
            all[prior + i].must = true;
        }
        let mut go = Vec::with_capacity(ops.len());
        for ((op, waited), (goes, p)) in ops.into_iter().zip(pace(&all, budget, self.spent).into_iter().zip(&all)) {
            if goes {
                self.spent += p.bytes;
                go.push(op);
            } else {
                self.held.push((op, waited));
            }
        }
        go
    }
}

/// A footprint's bytes in its buffer (rows of blocks for a block-compressed format).
fn footprint_bytes(f: &D3D12_PLACED_SUBRESOURCE_FOOTPRINT) -> u64 {
    let f = &f.Footprint;
    let rows = if matches!(f.Format.0, 70..=84 | 94..=99) { f.Height.div_ceil(4) } else { f.Height };
    u64::from(f.RowPitch) * u64::from(rows) * u64::from(f.Depth.max(1))
}

/// The bytes an op copies from upload memory; one on the card none.
fn bytes_of(op: &Op) -> u64 {
    match op {
        Op::Upload { copies, .. } => copies.iter().map(|(_, f)| footprint_bytes(f)).sum(),
        Op::GpuUpload { prepared, .. } => footprint_bytes(&prepared.footprint),
        Op::Copy { .. } | Op::Shows { .. } => 0,
    }
}

/// What is known of an op here: the textures it names (their addresses; 0: none), the handle it shows (0: none), its bytes, whether it goes at
/// once, and whether it has waited long.
#[derive(Clone, Copy, Debug, Default)]
struct Paced {
    textures: [usize; 2],
    handle: u64,
    bytes: u64,
    must: bool,
    late: bool,
}

impl Paced {
    fn of(op: &Op, waited: u32) -> Paced {
        let key = |h: &Arc<Hosted>| Arc::as_ptr(h) as usize;
        let (textures, handle, must) = match op {
            Op::Upload { into, .. } | Op::GpuUpload { into, .. } => ([key(into), 0], 0, into.exposed()),
            Op::Copy { from, into, .. } => ([key(into), key(from)], 0, into.exposed()),
            Op::Shows { handle, hosted } => ([key(hosted), 0], *handle, hosted.exposed()),
        };
        Paced { textures, handle, bytes: bytes_of(op), must, late: waited >= LATE }
    }
}

/// Which of `ops` go now, `spent` of the frame's `budget` being gone already: the groups that must; then the others, the oldest first, while
/// they fit (the oldest even where it does not, in a frame that has sent nothing else or when it is late); and those without bytes.
fn pace(ops: &[Paced], budget: u64, spent: u64) -> Vec<bool> {
    if budget == 0 || spent + ops.iter().map(|p| p.bytes).sum::<u64>() <= budget {
        return vec![true; ops.len()];
    }
    // Each group's root is its first op.
    let mut parent: Vec<usize> = (0..ops.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut first: FastMap<(bool, u64), usize> = Default::default();
    for (i, p) in ops.iter().enumerate() {
        let names = p.textures.iter().filter(|&&t| t != 0).map(|&t| (false, t as u64));
        for name in names.chain((p.handle != 0).then_some((true, p.handle))) {
            let j = *first.entry(name).or_insert(i);
            let (a, b) = (root(&mut parent, i), root(&mut parent, j));
            parent[a.max(b)] = a.min(b);
        }
    }
    let roots: Vec<usize> = (0..ops.len()).map(|i| root(&mut parent, i)).collect();
    // By root: must, late, bytes.
    let mut groups = vec![(false, false, 0u64); ops.len()];
    for (p, &r) in ops.iter().zip(&roots) {
        let g = &mut groups[r];
        *g = (g.0 | p.must, g.1 | p.late, g.2 + p.bytes);
    }
    let mut used = spent + groups.iter().filter(|g| g.0).map(|g| g.2).sum::<u64>();
    let (mut any, mut go) = (false, vec![false; ops.len()]);
    for i in (0..ops.len()).filter(|&i| roots[i] == i) {
        let (must, late, bytes) = groups[i];
        go[i] = must || bytes == 0;
        if !go[i] && (used + bytes <= budget || (!any && (used == 0 || late))) {
            (go[i], any) = (true, true);
            used += bytes;
        }
    }
    roots.iter().map(|&r| go[r]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1 << 20;

    fn upload(texture: usize, bytes: u64) -> Paced {
        Paced { textures: [texture, 0], bytes, ..Paced::default() }
    }

    fn copy(from: usize, into: usize) -> Paced {
        Paced { textures: [into, from], ..Paced::default() }
    }

    fn shows(handle: u64, texture: usize) -> Paced {
        Paced { textures: [texture, 0], handle, ..Paced::default() }
    }

    fn must(p: Paced) -> Paced {
        Paced { must: true, ..p }
    }

    fn hidden() -> Arc<Hosted> {
        Hosted::resting(crate::texevents::shader_read())
    }

    #[test]
    fn without_a_budget_or_under_it_everything_goes_in_order() {
        let ops = [upload(1, 10 * MB), shows(100, 1), upload(2, 10 * MB), shows(200, 2)];
        assert_eq!((pace(&ops, 24 * MB, 0), pace(&ops, 0, 0)), (vec![true; 4], vec![true; 4]));
        let mut w = Waiting::new();
        w.extend([7, 8].map(|handle| Op::Shows { handle, hosted: hidden() }), true);
        let sent = w.drain(0, 1, Instant::now());
        assert!(matches!(sent.as_slice(), [Op::Shows { handle: 7, .. }, Op::Shows { handle: 8, .. }]));
        assert!(w.held.is_empty() && w.since.is_none(), "nothing is counted");
    }

    #[test]
    fn a_larger_card_takes_more_in_a_frame_while_there_is_memory() {
        let usual = |gib: f32, short| budget_of((gib * (1u64 << 30) as f32) as u64, short) / MB;
        assert_eq!([usual(0.0, false), usual(7.8, false), usual(9.8, false), usual(11.7, false), usual(23.5, false)], [48, 48, 96, 128, 128]);
        assert_eq!([usual(9.8, true), usual(23.5, true)], [48, 48]);
        // Longer frames take more, but never without end.
        assert_eq!([(48, 0.0), (48, 0.05), (48, 0.5), (128, 0.02), (128, 0.5)].map(|(mb, took)| stretched(mb * MB, took) / MB), [48, 72, 144, 128, 192]);
    }

    #[test]
    fn twenty_top_levels_leave_within_each_frames_budget() {
        let mut waiting: Vec<usize> = (1..=20).collect();
        let mut frames = Vec::new();
        while !waiting.is_empty() {
            let mut spent = 0;
            for _ in 0..4 {
                let ops: Vec<Paced> = waiting.iter().flat_map(|&t| [upload(t, 16 * MB), shows(t as u64, t)]).collect();
                let go = pace(&ops, BUDGET, spent);
                spent += ops.iter().zip(&go).filter(|(_, go)| **go).map(|(p, _)| p.bytes).sum::<u64>();
                waiting = waiting.iter().zip(go.chunks(2)).filter(|(_, go)| !go[0]).map(|(&t, _)| t).collect();
            }
            frames.push(spent / MB);
        }
        assert_eq!(frames, [48, 48, 48, 48, 48, 48, 32]);
    }

    #[test]
    fn a_spent_frame_sends_only_what_must_go_and_one_late_group() {
        let late = |t: usize| Paced { late: true, ..upload(t, 16 * MB) };
        assert_eq!(pace(&[upload(1, 16 * MB), must(upload(2, 16 * MB))], 48 * MB, 48 * MB), [false, true]);
        assert_eq!(pace(&[upload(1, 16 * MB), late(2), late(3)], 48 * MB, 48 * MB), [false, true, false]);
        // A frame that has sent nothing takes its oldest group, however large.
        assert_eq!(pace(&[upload(1, 64 * MB), upload(2, 16 * MB)], 48 * MB, 0), [true, false]);
        assert_eq!(pace(&[upload(1, 64 * MB), upload(2, 16 * MB)], 48 * MB, 16 * MB), [false, true]);
    }

    #[test]
    fn a_texture_its_source_and_a_handle_keep_their_ops_together() {
        let ops = [upload(1, 12 * MB), upload(2, 12 * MB), upload(1, 12 * MB), shows(100, 1), upload(2, 4 * MB), shows(200, 2)];
        assert_eq!(pace(&ops, 24 * MB, 0), [true, false, true, true, false, false]);
        // 2 is made from 1's levels.
        let ops = [upload(1, 20 * MB), shows(100, 1), upload(3, 20 * MB), copy(1, 2), upload(2, MB), shows(100, 2)];
        assert_eq!(pace(&ops, 24 * MB, 0), [true, true, false, true, true, true]);
        // Two textures of one handle.
        let ops = [upload(1, 20 * MB), shows(7, 1), upload(2, 20 * MB), shows(7, 2), upload(3, 20 * MB), shows(8, 3)];
        assert_eq!(pace(&ops, 24 * MB, 0), [true, true, true, true, false, false]);
        // What must go takes its group with it; what has no bytes is never held.
        let ops = [upload(1, 20 * MB), upload(3, 20 * MB), must(shows(1, 1)), copy(5, 6), shows(3, 6)];
        assert_eq!(pace(&ops, 24 * MB, 0), [true, false, true, true, true]);
    }

    #[test]
    fn groups_are_never_split_and_something_always_goes() {
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut next = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        for _ in 0..500 {
            let ops: Vec<Paced> = (0..1 + next(40))
                .map(|_| {
                    let t = 1 + next(12) as usize;
                    let p = match next(4) {
                        0 => copy(1 + next(12) as usize, t),
                        1 => shows(1 + next(6), t),
                        _ => upload(t, next(16) * MB),
                    };
                    Paced { must: next(10) == 0, ..p }
                })
                .collect();
            let go = pace(&ops, 24 * MB, 0);
            for (i, a) in ops.iter().enumerate() {
                assert!(!a.must || go[i]);
                for (j, b) in ops.iter().enumerate() {
                    let common = a.textures.iter().any(|&t| t != 0 && b.textures.contains(&t)) || (a.handle != 0 && a.handle == b.handle);
                    assert!(!common || go[i] == go[j], "ops {i} and {j}: {ops:?}");
                }
            }
            assert!(go.iter().all(|g| *g) || go.iter().zip(&ops).any(|(g, p)| *g && p.bytes > 0));
        }
    }

    /// The ops' own bytes are nought here, so what is held is put there by hand.
    #[test]
    fn a_frame_begins_a_new_budget_that_follows_how_long_frames_take() {
        let (mut w, at, ms) = (Waiting::new(), Instant::now(), Duration::from_millis);
        assert!(w.turn(7, at));
        w.spent = 5;
        assert!(!w.turn(7, at + ms(100)));
        assert_eq!((w.spent, w.took), (5, 0.0));
        assert!(w.turn(8, at + ms(101)));
        assert_eq!((w.spent, w.took), (0, 0.101));
        // A load begins no frame: what waits still leaves.
        assert!(!w.turn(8, at + ms(350)) && w.turn(8, at + ms(352)));
        w.held.push((Op::Shows { handle: 7, hosted: hidden() }, 1));
        assert!(matches!(w.drain(BUDGET, 9, at + ms(353)).as_slice(), [Op::Shows { handle: 7, .. }]));
        // Switched off (or never on), what was held leaves first.
        w.held.push((Op::Shows { handle: 7, hosted: hidden() }, 1));
        w.extend([Op::Shows { handle: 8, hosted: hidden() }], false);
        assert_eq!(w.drain(0, 10, at + ms(354)).len(), 2);
    }

    #[test]
    fn what_something_may_read_goes_at_once() {
        let texture = hidden();
        let op = Op::Shows { handle: 0x10, hosted: texture.clone() };
        let p = Paced::of(&op, 0);
        assert_eq!((p.must, p.late, p.handle, p.textures), (false, false, 0x10, [Arc::as_ptr(&texture) as usize, 0]));
        assert!(Paced::of(&op, LATE).late);
        let copy = Op::Copy { from: texture.clone(), into: hidden(), subresources: vec![(0, 0)] };
        texture.expose();
        assert!(Paced::of(&op, 0).must && !Paced::of(&copy, 0).must, "reading a texture is no reason for the one made from it");
    }

    #[test]
    fn a_footprint_has_the_bytes_of_its_rows() {
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_BC7_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM};
        let mut f = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
        (f.Footprint.RowPitch, f.Footprint.Height, f.Footprint.Depth, f.Footprint.Format) = (1024, 256, 1, DXGI_FORMAT_R8G8B8A8_UNORM);
        assert_eq!(footprint_bytes(&f), 1024 * 256);
        f.Footprint.Format = DXGI_FORMAT_BC7_UNORM;
        assert_eq!(footprint_bytes(&f), 1024 * 64);
    }
}
