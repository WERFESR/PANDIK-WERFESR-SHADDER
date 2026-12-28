// SPDX-License-Identifier: GPL-3.0-or-later

//! The fourth rule: textures of what stands around the camera, fine before the camera turns to it.
//!
//! The title asks for the fine textures of an object only while the object is in the lists of a view: in the picture, or as good as. A house beside
//! the road, a tree behind the camera and all that a wall hides have their coarse levels and nothing else, and get the fine ones when they
//! come into view: the player sees them change. How fine they have to be does not hang on that at all, only on how far the camera is and how large
//! they are.
//!
//! So here the title's own search through its world finds what is within some distance of the camera, whichever way that looks ([`search`], once
//! or twice a second), and the title's own function asks for the textures of each ([`ask`]), at the place where it asks for those of a few things
//! apart (`title+0x2203C50`), on the same thread. Everything else stays with the title: how fine, the reading and the end of a request.
//!
//! The requests are ours alone: a key for each object ([`key`]) and a life of their own ([`LIFE`]). The title's key is one for all it has in view, so that
//! objects of the same model share a request, and the first to ask in a frame says how fine: ours, a few in each frame, would take away what another
//! asked for a moment before. Of several requests for a texture the finest counts, so nothing of the title's changes with them.
//!
//! What it asks for costs memory and reads. The distance shrinks as soon as one of them narrows ([`room`]), down to nothing, so that nothing in
//! view waits for something that is not. Only the detailed models count (a town's far stand-ins are as wide as streets), and neither people
//! nor vehicles: they move, and the title has them fine from farther away.
//!
//! The trees have textures of their own, one set for each kind of tree and distance. Around the camera the title holds a set ready one step coarser than it
//! would be in view, a number of its own that is nought at its highest quality of far trees. With room it is nought here ([`trees`]).
//!
//! `LARP_TEXTURES_AROUND=<metres>`, 20 to 250: how far; unset or 0: off. `LARP_TREES_AROUND=0`: without the trees' part.

use std::collections::HashMap;
use std::sync::atomic::{
    AtomicU32, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use super::{BASE, MIB, Now, fade, of_the_title};

pub(super) const AROUND: &str = "LARP_TEXTURES_AROUND";
pub(super) const TREES: &str = "LARP_TREES_AROUND";

/// The title's textures around a point that a script names, in every frame of its texture streaming: the place for the search.
const FRAME: usize = 0x220_04B0;
const FRAME_BYTES: [u8; 9] = [0x56, 0x57, 0x48, 0x81, 0xEC, 0xC8, 0x02, 0x00, 0x00];
/// Where it asks for the textures of a few objects apart, in every frame: the place to ask.
const APART: usize = 0x220_3C50;
const APART_BYTES: [u8; 7] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20];

/// `(volume, called with each object, its argument, kinds, filter, inside or outside, level, options, who asks)`: the search, done when it returns.
const SEARCH: usize = 0x63_7630;
const SEARCH_BYTES: [u8; 8] = [0xE9, 0x0B, 0x00, 0x00, 0x00, 0xCC, 0xCC, 0xCC];
/// `(item, object, life, key)`: begins an [`Item`].
const BEGIN: usize = 0x62_B510;
const BEGIN_BYTES: [u8; 13] = [0x56, 0x48, 0x8D, 0x41, 0x10, 0x4C, 0x8D, 0x51, 0x28, 0x48, 0x89, 0x41, 0x08];
/// `(item, view) -> any`: which textures the object needs in that view, and how fine. Nothing for one whose model is not there.
const NEEDS: usize = 0x220_32A0;
const NEEDS_BYTES: [u8; 9] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x80, 0x3D];
/// `(item, view)`: asks for them.
const ASK: usize = 0x62_BCD0;
const ASK_BYTES: [u8; 19] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x88, 0x00, 0x00, 0x00];
/// `(where a texture's number stands)`, `(memory)`, `(memory of an item's second list)`: what gives those of an item back.
const RELEASE: usize = 0x4E3_AF50;
const RELEASE_BYTES: [u8; 10] = [0x56, 0x48, 0x83, 0xEC, 0x20, 0x8B, 0x11, 0x4C, 0x8B, 0x05];
const FREE: usize = 0x4D9_C130;
const FREE_BYTES: [u8; 6] = [0xE9, 0x1B, 0x00, 0x00, 0x00, 0xCC];
const FREE_LIST: usize = 0x1D_A390;
const FREE_LIST_BYTES: [u8; 10] = [0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x85, 0xC9, 0x74, 0x40];

const KNOWN: [(usize, &[u8]); 9] = [
    (FRAME, &FRAME_BYTES),
    (APART, &APART_BYTES),
    (SEARCH, &SEARCH_BYTES),
    (BEGIN, &BEGIN_BYTES),
    (NEEDS, &NEEDS_BYTES),
    (ASK, &ASK_BYTES),
    (RELEASE, &RELEASE_BYTES),
    (FREE, &FREE_BYTES),
    (FREE_LIST, &FREE_LIST_BYTES),
];

/// The view of the player's camera, and where it is, in the view.
const VIEW: usize = 0x99F_ECD8;
const CAMERA: usize = 0xBE0;
/// Whether the streaming of textures runs, and whether it is to leave everything alone.
const RUNS: usize = 0x684_2F7C;
const STILL: usize = 0x712_87FB;
/// The filter that lets everything through.
const NO_FILTER: usize = 0xAAD_4060;
/// The pools of objects, by kind: each has its objects, their size, their marks and the bits of a mark that say one is there.
const OBJECTS: usize = 0xABB_E7C0;
/// The table that the requests go into: how many there are.
const REQUESTS: usize = 0x712_9084;
/// How much coarser the trees' own sets are out of view.
const UNSEEN: usize = 0x68B_D134;

/// Buildings, fixed objects, plants, and what else stands still.
const KINDS: u32 = 1 << 1 | 1 << 4 | 1 << 9 | 1 << 10 | 1 << 12 | 1 << 13;
const PLANTS: u8 = 9;
/// Two parts of the fourth kind that are vehicles and clothes.
const PARTS_OF_OTHERS: [u8; 2] = [0x15, 0x19];
const INSIDE_AND_OUTSIDE: u32 = 3;
const DETAILED: u32 = 1;
/// (As the title searches for the textures around a script's point.)
const OPTIONS: u32 = 8;
const OWNER: u32 = 2;
/// The search ends with so many.
const MOST_FOUND: usize = 0x1400;

/// How long a request of ours lives, in milliseconds. (Five times as long as one of the title's: nobody asks for these in every frame. A number that no
/// other has: it says which are ours.)
pub(super) const LIFE: u16 = 2503;
/// How long nobody has to ask again: well before it ends.
const LASTS: u32 = 1500;
/// Between two searches, in milliseconds.
const SEARCH_EVERY: u32 = 350;
/// The longest this may take of a frame, in microseconds. (One object takes a few.)
const BUDGET: u32 = 600;
/// The nearest a search that finds too much gets.
const NEAREST: f32 = 30.0;

// ---- How much room there is ------------------------------------------------------------------------------------------------------------------

/// How much of the distance there is room for, 0 to 1. The first rule gives way before this one: what stands around is worth more than what was in view.
fn room(now: &Now) -> f32 {
    let mib = |bytes: f64| (bytes / MIB as f64) as f32;
    let fullest = now.full[0].max(now.full[1]);
    [
        if now.saves { 0.0 } else { 1.0 },
        fade(mib(now.pool as f64), 512.0, 1280.0),
        fade(now.records as f32, 56_000.0, 36_000.0),
        fade(fullest, 0.88, 0.78),
        fade(now.look, 2500.0, 1200.0),
        now.room.card.map_or(1.0, |bytes| fade(mib(bytes as f64), 64.0, 512.0)),
        now.room.memory.map_or(1.0, |bytes| fade(mib(bytes as f64), 384.0, 1024.0)),
        fade(now.room.waits as f32, 1500.0, 400.0),
    ]
    .into_iter()
    .fold(1.0, f32::min)
}

/// The share in force after one more frame: a hundredth more, or a twentieth less, and nothing at once where there is no room at all.
fn follow(was: f32, wanted: f32) -> f32 {
    if wanted <= 0.0 {
        (was - 0.2).max(0.0)
    } else if wanted > was {
        (was + 0.01).min(wanted)
    } else {
        (was - 0.05).max(wanted)
    }
}

/// What the trees' number has to be, where it is `now` and was `titles` before we changed it. `on`: with room. Nothing: it stays.
fn trees_number(now: f32, titles: &mut Option<f32>, on: bool) -> Option<f32> {
    if on {
        if now == 0.0 {
            return None;
        }
        // (The title writes it again with every change of its settings.)
        *titles = Some(now);
        Some(0.0)
    } else {
        titles.take().filter(|_| now == 0.0)
    }
}

// ---- The title's things ----------------------------------------------------------------------------------------------------------------------

/// Where a search looks. (The title has a few shapes: this is a ball, and what touches it.)
#[repr(C, align(16))]
struct Volume {
    least: [f32; 4],
    most: [f32; 4],
    /// And how large it is.
    centre: [f32; 4],
    unused: [u8; 32],
    parts: u64,
    count: u32,
    shape: u32,
}

const BALL: u32 = 1;

impl Volume {
    fn ball(centre: [f32; 3], radius: f32) -> Volume {
        let corner = |sign: f32| [centre[0] + sign * radius, centre[1] + sign * radius, centre[2] + sign * radius, 0.0];
        Volume { least: corner(-1.0), most: corner(1.0), centre: [centre[0], centre[1], centre[2], radius], unused: [0; 32], parts: 0, count: 0, shape: BALL }
    }
}

/// What the title asks for an object's textures with: two lists with room for one or two in it, and for more elsewhere.
#[repr(C, align(16))]
struct Item([u8; 0x80]);

/// How many there are in its lists.
const TEXTURES: usize = 4;
const SETS: usize = 0x1C;

type Found = unsafe extern "system" fn(usize, usize) -> bool;
type Search = unsafe extern "system" fn(*const Volume, Found, usize, u32, usize, u32, u32, u32, u32);

/// The title's functions, by address.
#[derive(Clone, Copy)]
struct Title {
    begin: unsafe extern "system" fn(*mut Item, usize, u16, u64),
    needs: unsafe extern "system" fn(*mut Item, usize) -> bool,
    ask: unsafe extern "system" fn(*mut Item, usize),
    release: unsafe extern "system" fn(usize),
    free: unsafe extern "system" fn(usize),
    free_list: unsafe extern "system" fn(usize),
}

impl Title {
    /// # Safety
    /// The title is mapped at `base`, and these are its functions ([`place`]).
    unsafe fn at(base: usize) -> Title {
        // SAFETY: by contract; the signatures are from their code.
        unsafe {
            Title {
                begin: std::mem::transmute::<usize, unsafe extern "system" fn(*mut Item, usize, u16, u64)>(base + BEGIN),
                needs: std::mem::transmute::<usize, unsafe extern "system" fn(*mut Item, usize) -> bool>(base + NEEDS),
                ask: std::mem::transmute::<usize, unsafe extern "system" fn(*mut Item, usize)>(base + ASK),
                release: std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(base + RELEASE),
                free: std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(base + FREE),
                free_list: std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(base + FREE_LIST),
            }
        }
    }
}

/// # Safety
/// `at` is readable, and a `T` stands there.
unsafe fn read<T>(at: usize) -> T {
    // SAFETY: by contract.
    unsafe { (at as *const T).read_volatile() }
}

/// # Safety
/// `at` is writable, for a `T`, and nobody else's.
unsafe fn write<T>(at: usize, value: T) {
    // SAFETY: by contract.
    unsafe { (at as *mut T).write_volatile(value) }
}

/// One of the title's pools of objects.
struct Pool {
    first: usize,
    size: u32,
    all: u32,
    marks: usize,
    there: u32,
}

/// The pool of a kind.
///
/// # Safety
/// `pools` is the title's table of them.
unsafe fn pool(pools: usize, kind: u32) -> Option<Pool> {
    // SAFETY: by contract; the title makes a pool once and leaves it where it is.
    unsafe {
        let at: usize = read(pools + 8 * kind as usize);
        if at == 0 {
            return None;
        }
        let pool = Pool { first: read(at), all: read(at + 0xC), size: read(at + 8), marks: read(at + 0x28), there: read(at + 0x30) };
        (pool.first != 0 && pool.size != 0 && pool.marks != 0).then_some(pool)
    }
}

/// The number the title gives an object, which says later whether it is still there: its place, its kind, and how often the place was given out.
///
/// # Safety
/// `pools` is the title's table, and `object` one of its objects.
unsafe fn number(pools: usize, object: usize) -> Option<u32> {
    // SAFETY: by contract.
    unsafe {
        let kind = u32::from(read::<u8>(object + 0x30));
        let pool = pool(pools, kind & 0x1F)?;
        let place = u32::try_from(object.checked_sub(pool.first)? / pool.size as usize).ok().filter(|&place| place < pool.all && place < 0x1_FFFF)?;
        let mark: u32 = read(pool.marks + 4 * place as usize);
        Some(place | (kind & 0x1F) << 17 | (mark << 5) & 0xFFC0_0000)
    }
}

/// The object of a number, while it is there.
///
/// # Safety
/// `pools` is the title's table.
unsafe fn object(pools: usize, number: u32) -> Option<usize> {
    // SAFETY: by contract.
    unsafe {
        let pool = pool(pools, number >> 17 & 0x1F)?;
        let place = number & 0x1_FFFF;
        if place >= pool.all {
            return None;
        }
        let mark: u32 = read(pool.marks + 4 * place as usize);
        let same = mark >> 17 & 0x3FF == number >> 22;
        (same && mark & pool.there == pool.there).then(|| pool.first + pool.size as usize * place as usize)
    }
}

/// Where an object is.
///
/// # Safety
/// It is one of the title's.
unsafe fn place_of(object: usize) -> [f32; 3] {
    // SAFETY: by contract: three numbers, and in the last bytes in which square of 32 metres they count.
    unsafe {
        let within: [f32; 3] = read(object + 0x70);
        let square: [i16; 2] = read(object + 0x7C);
        [within[0] + 32.0 * f32::from(square[0]), within[1] + 32.0 * f32::from(square[1]), within[2]]
    }
}

/// The search has found an object.
unsafe extern "system" fn found(object: usize, into: usize) -> bool {
    // SAFETY: the title calls this with its objects while [`search`] waits, whose list this is.
    unsafe {
        let into = &mut *(into as *mut Vec<u32>);
        let kind: u8 = read(object + 0x30);
        if kind == 4 {
            let drawn: usize = read(object + 0x28);
            if drawn != 0 && PARTS_OF_OTHERS.contains(&read::<u8>(drawn + 0x138)) {
                return true;
            }
        }
        if into.len() < into.capacity() {
            into.extend(number(BASE.load(Relaxed) + OBJECTS, object));
        }
        true
    }
}

/// Gives back what an item holds, as the title does after each of its own.
///
/// # Safety
/// The title began the item, and nobody has given it back.
unsafe fn give_back(title: &Title, item: *mut Item) {
    let at = item as usize;
    // SAFETY: by contract: the lists are as the title's functions left them. Each: room, how many, where, and the first ones in the item.
    unsafe {
        let (many, list): (u32, usize) = (read(at + SETS), read(at + 0x20));
        for one in (0..many as usize).map(|n| list + n * 0x40) {
            write(one + 4, 0u32);
            let inner: usize = read(one + 8);
            if inner != 0 && inner != one + 0x10 {
                (title.free)(inner);
            }
            write(one, 4u32);
            write(one + 8, 0usize);
        }
        write(at + SETS, 0u32);
        if list != 0 && list != at + 0x28 {
            (title.free_list)(list);
        }
        write(at + 0x18, 1u32);
        write(at + 0x20, 0usize);

        let (many, list): (u32, usize) = (read(at + TEXTURES), read(at + 8));
        for n in 0..many as usize {
            (title.release)(list + 4 * n);
        }
        write(at + TEXTURES, 0u32);
        if list != 0 && list != at + 0x10 {
            (title.free)(list);
        }
        write(at + 8, 0usize);
    }
}

/// Asks for the textures of one object, as fine as it needs them where the view's camera is. Whether it needs any that are not asked for already.
///
/// # Safety
/// The functions are the title's, `object` is one of its objects with this number, `view` one of its views, and this is the thread and the place it asks at.
unsafe fn ask(title: &Title, object: usize, number: u32, view: usize) -> bool {
    let mut item = Item([0; 0x80]);
    // SAFETY: by contract; the item is the title's from its first function to the last.
    unsafe {
        (title.begin)(&mut item, object, LIFE, key(number));
        // (One asked for before, and as fine, is only told that it is still needed, and is in neither list.)
        let at = (&raw const item) as usize;
        let any = (title.needs)(&mut item, view) && (read::<u32>(at + TEXTURES) != 0 || read::<u32>(at + SETS) != 0);
        if any {
            (title.ask)(&mut item, view);
        }
        give_back(title, &mut item);
        any
    }
}

// ---- What is asked for, and when ---------------------------------------------------------------------------------------------------------------

/// When an object's textures were asked for, and from where.
#[derive(Clone, Copy, Debug)]
struct Asked {
    at: u32,
    from: [f32; 3],
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// Whether it is time to ask again: the request would end, or the camera has moved so far that it may need another step.
fn is_due(asked: Option<&Asked>, now: u32, camera: [f32; 3], away: f32) -> bool {
    asked.is_none_or(|asked| now.wrapping_sub(asked.at) >= LASTS || apart(asked.from, camera) > 3.0 + 0.15 * away)
}

/// The key of our requests for an object. (The title has nought and `0x7789_cbae_6b3b_c376`.)
fn key(number: u32) -> u64 {
    (u64::from(number) + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}


struct State {
    begun: Option<Instant>,
    share: f32,
    /// As far as was asked for, and how far a search may look before it finds too much.
    most: f32,
    fits: f32,
    searched: Option<u32>,
    /// Who waits for his textures, the nearest at the end.
    waiting: Vec<(f32, u32)>,
    /// The title's thread asks for some of them.
    busy: bool,
    asked: HashMap<u32, Asked>,
    /// The trees' number before we changed it.
    trees: Option<f32>,
    told: Told,
}

/// What happened since the last line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Told {
    frames: u32,
    /// Metres, over the frames.
    metres: f64,
    searches: u32,
    /// At the most in one search: all, and plants.
    found: u32,
    plants: u32,
    full: u32,
    asked: u32,
    needed: u32,
    /// Textures nobody had asked for until then.
    new: u32,
    /// Microseconds: of all searches, of the longest, and of all asking.
    searching: f32,
    longest: f32,
    asking: f32,
    left: u32,
    trees: u32,
}

static METRES: AtomicU32 = AtomicU32::new(0);
static TREES_TOO: AtomicU32 = AtomicU32::new(0);
static TITLES_FRAME: AtomicUsize = AtomicUsize::new(0);
static TITLES_APART: AtomicUsize = AtomicUsize::new(0);
static STATE: Mutex<Option<State>> = Mutex::new(None);

impl State {
    fn new(metres: f32) -> State {
        State { begun: None, share: 0.0, most: metres, fits: metres, searched: None, waiting: Vec::new(), busy: false, asked: HashMap::new(), trees: None, told: Told::default() }
    }

    /// Milliseconds since the first frame.
    fn clock(&mut self) -> u32 {
        self.begun.get_or_insert_with(Instant::now).elapsed().as_millis() as u32
    }

    /// A search is over that looked so far and found so many of them.
    fn fit(&mut self, found: usize, metres: f32) {
        if found >= MOST_FOUND {
            self.told.full += 1;
            self.fits = (self.fits.min(metres) * 0.85).max(NEAREST);
        } else if found < MOST_FOUND * 3 / 4 {
            self.fits = (self.fits * 1.03).min(self.most);
        }
    }

    /// The objects a search has found, with their distances: those that are due wait from now on, and the others of the search before are forgotten.
    fn take(&mut self, found: impl Iterator<Item = (f32, u32)>, now: u32, camera: [f32; 3]) {
        let before = std::mem::take(&mut self.asked);
        self.waiting.clear();
        for (away, number) in found {
            let asked = before.get(&number);
            if let Some(&asked) = asked {
                self.asked.insert(number, asked);
            }
            if is_due(asked, now, camera, away) {
                self.waiting.push((away, number));
            }
        }
        self.waiting.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    }
}

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn wanted() -> bool {
    METRES.load(Relaxed) != 0
}

/// A frame of the title's: how much room there is in it.
///
/// # Safety
/// The title is mapped at [`BASE`].
pub(super) unsafe fn turn(now: &Now) {
    if !wanted() {
        return;
    }
    let mut state = state();
    let Some(state) = state.as_mut() else { return };
    state.share = follow(state.share, room(now));
    if TREES_TOO.load(Relaxed) != 0 {
        // (It comes with half the room and goes with none, or the sets would come and go.)
        let on = state.share >= if state.trees.is_some() { 0.1 } else { 0.5 };
        let at = BASE.load(Relaxed) + UNSEEN;
        // SAFETY: a number of the title's, whole, that it reads once a frame.
        unsafe {
            if let Some(number) = trees_number(read(at), &mut state.trees, on) {
                write(at, number);
            }
        }
        state.told.trees += u32::from(on);
    }
}

/// Finds what stands around the camera, if it is time for that.
///
/// # Safety
/// The title is mapped at [`BASE`], and this is the thread and the place where it searches for a script.
unsafe fn search() {
    let base = BASE.load(Relaxed);
    // SAFETY: by contract: the title's variables, and its view, which is there as long as its address stands there.
    let camera = unsafe {
        let view: usize = of_the_title(VIEW);
        if view == 0 || of_the_title::<u8>(RUNS) != 1 || of_the_title::<u8>(STILL) != 0 {
            return;
        }
        read::<[f32; 3]>(view + CAMERA)
    };
    if !camera.iter().all(|at| at.is_finite()) {
        return;
    }
    let metres = {
        let mut state = state();
        let Some(state) = state.as_mut() else { return };
        let now = state.clock();
        let metres = (METRES.load(Relaxed) as f32 * state.share).min(state.fits);
        state.told.frames += 1;
        state.told.metres += f64::from(metres);
        if metres < 5.0 {
            state.waiting.clear();
            return;
        }
        if state.busy || !state.waiting.is_empty() || state.searched.is_some_and(|at| now.wrapping_sub(at) < SEARCH_EVERY) {
            return;
        }
        state.searched = Some(now);
        metres
    };

    // (Without the lock: the title calls [`found`] from in there.)
    let began = Instant::now();
    let mut numbers: Vec<u32> = Vec::with_capacity(MOST_FOUND);
    let volume = Volume::ball(camera, metres);
    // SAFETY: the title's function, with arguments as its own callers have them; the list outlives the call.
    unsafe {
        let search: Search = std::mem::transmute::<usize, Search>(base + SEARCH);
        search(&volume, found, (&raw mut numbers) as usize, KINDS, base + NO_FILTER, INSIDE_AND_OUTSIDE, DETAILED, OPTIONS, OWNER);
    }
    let plants = numbers.iter().filter(|&&number| number >> 17 & 0x1F == u32::from(PLANTS)).count();
    // SAFETY: the title's objects, on the thread that found them a moment ago.
    let places: Vec<(f32, u32)> = numbers
        .iter()
        .filter_map(|&number| unsafe { object(base + OBJECTS, number).map(|object| (apart(place_of(object), camera), number)) })
        .collect();
    let took = began.elapsed().as_nanos() as f32 / 1e3;

    let mut state = state();
    let Some(state) = state.as_mut() else { return };
    let now = state.clock();
    state.fit(numbers.len(), metres);
    let told = &mut state.told;
    told.searches += 1;
    told.found = told.found.max(numbers.len() as u32);
    told.plants = told.plants.max(plants as u32);
    told.searching += took;
    told.longest = told.longest.max(took);
    state.take(places.into_iter(), now, camera);
}

/// Asks for the textures of those who wait, as long as this frame has time for it.
///
/// # Safety
/// The title is mapped at [`BASE`], and this is the thread and the place it asks at.
unsafe fn ask_for_some() {
    let base = BASE.load(Relaxed);
    // SAFETY: by contract, as in [`search`].
    let (view, camera) = unsafe {
        let view: usize = of_the_title(VIEW);
        if view == 0 || of_the_title::<u8>(STILL) != 0 {
            return;
        }
        (view, read::<[f32; 3]>(view + CAMERA))
    };
    let (mut waiting, now) = {
        let mut state = state();
        let Some(state) = state.as_mut() else { return };
        if state.waiting.is_empty() {
            return;
        }
        state.busy = true;
        (std::mem::take(&mut state.waiting), state.clock())
    };

    // (Without the lock: the title's functions may wait for somebody who wants it.)
    let began = Instant::now();
    let (mut done, mut needed) = (Vec::with_capacity(256), 0);
    // SAFETY: the functions [`place`] has compared; the number says whether the object is there.
    let new = unsafe {
        let title = Title::at(base);
        let before: u32 = of_the_title(REQUESTS);
        while let Some((_, number)) = waiting.pop() {
            if let Some(object) = object(base + OBJECTS, number) {
                needed += u32::from(ask(&title, object, number, view));
                done.push(number);
            }
            if began.elapsed().as_micros() >= u128::from(BUDGET) {
                break;
            }
        }
        of_the_title::<u32>(REQUESTS).saturating_sub(before)
    };
    let took = began.elapsed().as_nanos() as f32 / 1e3;

    let mut state = state();
    let Some(state) = state.as_mut() else { return };
    let told = &mut state.told;
    told.asked += done.len() as u32;
    told.needed += needed;
    told.new += new;
    told.left = told.left.max(waiting.len() as u32);
    told.asking += took;
    state.asked.extend(done.into_iter().map(|number| (number, Asked { at: now, from: camera })));
    (state.waiting, state.busy) = (waiting, false);
}

extern "system" fn frame() {
    // SAFETY: the function this stands before ([`place`]), on its caller's thread.
    unsafe {
        let titles: extern "system" fn() = std::mem::transmute(TITLES_FRAME.load(Acquire));
        titles();
        search();
    }
}

extern "system" fn asks_apart() {
    // SAFETY: as [`frame`].
    unsafe {
        let titles: extern "system" fn() = std::mem::transmute(TITLES_APART.load(Acquire));
        titles();
        ask_for_some();
    }
}

// ---- Around it -------------------------------------------------------------------------------------------------------------------------------

/// The metres that are asked for. Nothing: the value makes no sense.
pub(super) fn metres(value: Option<&str>) -> Option<u32> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else { return Some(0) };
    if ["off", "false", "no"].iter().any(|off| value.eq_ignore_ascii_case(off)) {
        return Some(0);
    }
    value.parse().ok().filter(|metres| *metres == 0 || (20..=250).contains(metres))
}

/// Compares all of the title's code this is about, and puts ours there.
///
/// # Safety
/// `base` is a mapped image that has these places, nothing of it runs yet, and [`BASE`] is set.
pub(super) unsafe fn place(base: usize, metres: u32, trees: bool) -> Result<(), String> {
    for (rva, bytes) in KNOWN {
        // SAFETY: inside the image, by contract.
        if unsafe { std::slice::from_raw_parts((base + rva) as *const u8, bytes.len()) } != bytes {
            return Err(format!("title+{rva:#x} is not the code this was written for"));
        }
    }
    let failed = |rva: usize| move |e: crate::DetourError| format!("title+{rva:#x}: {e}");
    *state() = Some(State::new(metres as f32));
    // SAFETY: whole instructions at the beginning of two functions without arguments, just compared; nothing jumps back into them.
    unsafe {
        crate::detour(base + APART, &APART_BYTES, &[], asks_apart as *const () as usize, &TITLES_APART).map_err(failed(APART))?;
        crate::detour(base + FRAME, &FRAME_BYTES, &[], frame as *const () as usize, &TITLES_FRAME).map_err(failed(FRAME))?;
    }
    TREES_TOO.store(trees.into(), Relaxed);
    METRES.store(metres, Release);
    Ok(())
}

/// How it went since the last line, for the log.
pub(super) fn line() -> Option<String> {
    let mut state = state();
    let state = state.as_mut()?;
    let told = std::mem::take(&mut state.told);
    (wanted() && told.frames > 0).then(|| said(&told, METRES.load(Relaxed)))
}

fn said(told: &Told, metres: u32) -> String {
    let frames = f64::from(told.frames);
    format!(
        "textures around: {:.0} m of {metres}, over {} frames; {} searches, {} objects at the most ({} of plants), {} times too many; looked at {}, asked for something of {}, {} new requests; \
         {} waited at the most; {:.0} us a search, {:.0} the longest, {:.0} us of asking a frame; the trees out of view as fine as in view in {} frames",
        told.metres / frames,
        told.frames,
        told.searches,
        told.found,
        told.plants,
        told.full,
        told.asked,
        told.needed,
        told.new,
        told.left,
        told.searching / told.searches.max(1) as f32,
        told.longest,
        f64::from(told.asking) / frames,
        told.trees,
    )
}

#[cfg(test)]
#[path = "around_tests.rs"]
mod tests;
