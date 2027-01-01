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
//! In a car none of that is far enough: at 100 km/h those 120 metres are over in four seconds, and half of them lie behind. So from 15 m/s on the search
//! looks where the camera is going: 70 metres around it, and a cone of 220 to 260 metres along its way ([`Motion`], [`Reach`]), which holds fewer objects
//! than the 120 metres around. Each is asked for as fine as it will be needed once the camera has come nearer, two seconds from now at the most: the
//! title's functions get the view with its camera there, in a copy of ours ([`Ahead`]). It draws back like the rest, and sooner: from 2 GB of the PC's
//! memory left. (As an engine counts it that has the textures there: `Room::memory`.)
//!
//! The way ahead is worth most when the reads are slow, so that is no reason to stop looking: one read that had waited 300 ms made all of this go within
//! five frames, and it came back in a hundred. In a drive of 80 seconds that left the way ahead unseen for half a minute (2026-12-30). What is not in view
//! yet gets less fine first ([`super::Drive`]), and the distance shrinks only when the reads are behind for seconds on end ([`super::Behind`]).
//!
//! All textures are read in the order they were asked for, and the title shows none before those asked for earlier are there. So what is in view would wait
//! for all that is not and was asked for a moment before. While a read has waited for long ([`is_held_up`]) nothing new is asked for here therefore: it
//! stays in our own list, the nearest first, and what comes into view finds a short queue. What was asked for before is only told that it is still needed,
//! as fine as it was, or it would end and be read once more.
//!
//! Whose model is not there at all has nothing to ask textures for: with a switch of its own the models are asked for too ([`models`]).
//!
//! `LARP_TEXTURES_AROUND=<metres>`, 20 to 250: how far; unset or 0: off. `LARP_TREES_AROUND=0`: without the trees' part. `LARP_TEXTURES_AHEAD=0`: the same
//! distance all around at any speed.

use std::collections::HashMap;
use std::sync::atomic::{
    AtomicU32, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use super::{BASE, IS_AHEAD, MIB, Now, WAITS, fade, of_the_title};

pub(super) mod models;

use models::Models;

pub(super) const AROUND: &str = "LARP_TEXTURES_AROUND";
pub(super) const TREES: &str = "LARP_TREES_AROUND";
pub(super) const AHEAD: &str = "LARP_TEXTURES_AHEAD";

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
pub(super) const ASK: usize = 0x62_BCD0;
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

/// The view of the player's camera, and where it is, in the view. [`NEEDS`] and [`ASK`] read nothing of a view past so many bytes, and keep its address
/// nowhere.
pub(super) const VIEW: usize = 0x99F_ECD8;
pub(super) const CAMERA: usize = 0xBE0;
pub(super) const OF_A_VIEW: usize = 0xC40;
/// Whether the streaming of textures runs, and whether it is to leave everything alone.
const RUNS: usize = 0x684_2F7C;
const STILL: usize = 0x712_87FB;
/// The filter that lets everything through.
const NO_FILTER: usize = 0xAAD_4060;
/// The pools of objects, by kind: each has its objects, their size, their marks and the bits of a mark that say one is there.
pub(super) const OBJECTS: usize = 0xABB_E7C0;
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
/// On a drive the way ahead is looked at anew after so long, even while some of the last search still wait.
const SEARCH_AGAIN: u32 = 2 * SEARCH_EVERY;
/// Without a search for so long there is no world around the camera, or nobody streams it.
const SEARCHED_LATELY: u32 = 5000;
/// The longest this may take of a frame, in microseconds. (One object takes a few.) On a drive it is that of 33 ms, twice as much at the most.
const BUDGET: u32 = 600;
/// The nearest a search that finds too much gets.
const NEAREST: f32 = 30.0;
/// Nothing new is asked for while a read has waited so many milliseconds. (Two frames of a slow PC. What is asked for in one is a fortieth of a second's
/// work for a SATA disk, and it takes three until it is in the queue.)
const HELD_UP: u32 = 120;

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
        // (Before what is in view gets coarser: that begins at 512.)
        now.room.seen.map_or(1.0, |bytes| fade(mib(bytes as f64), 384.0, 896.0)),
        now.room.memory.map_or(1.0, |bytes| fade(mib(bytes as f64), 384.0, 1024.0)),
        // (What stands around is read in the same queue as what is in view, and makes a full disk's queue longer.)
        fade(now.behind[0], 900.0, 300.0),
        // (The world first: a house that is not there needs no fine textures.)
        fade(now.behind[1], 900.0, 250.0),
    ]
    .into_iter()
    .fold(1.0, f32::min)
}

/// Whether there is memory of the PC for more models than there are, and for those.
fn room_for_things(bytes: Option<u64>) -> (bool, bool) {
    bytes.map_or((true, true), |bytes| (bytes >= 512 << 20, bytes >= 256 << 20))
}

/// How much of the way ahead there is memory of the PC for.
fn room_ahead(memory: Option<u64>) -> f32 {
    memory.map_or(1.0, |bytes| fade((bytes >> 20) as f32, 512.0, 2048.0))
}

/// The share in force after a frame of so many seconds: all of it comes in two and goes in one, and in a quarter where there is no room at all.
fn follow(was: f32, wanted: f32, took: f32) -> f32 {
    if wanted <= 0.0 {
        (was - 4.0 * took).max(0.0)
    } else if wanted > was {
        (was + 0.5 * took).min(wanted)
    } else {
        (was - took).max(wanted)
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
pub(super) const TEXTURES: usize = 4;
pub(super) const SETS: usize = 0x1C;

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
pub(super) unsafe fn read<T>(at: usize) -> T {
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
pub(super) unsafe fn object(pools: usize, number: u32) -> Option<usize> {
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
pub(super) unsafe fn place_of(object: usize) -> [f32; 3] {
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

// ---- Where the camera is going ---------------------------------------------------------------------------------------------------------------

type Place = [f32; 3];

fn along(from: Place, way: Place, metres: f32) -> Place {
    std::array::from_fn(|i| from[i] + way[i] * metres)
}

/// How the camera moves, from where it was in each frame.
#[derive(Clone, Copy, Debug, Default)]
struct Motion {
    last: Option<(u32, Place)>,
    /// Metres a second, over the last half second or so: the camera swings around the car as well.
    velocity: Place,
    drives: bool,
    /// How long the frame took, in milliseconds.
    frame: u32,
}

impl Motion {
    const EVEN: f32 = 500.0;
    /// Faster than anything drives: the camera is somewhere else now.
    const JUMP: f32 = 120.0;
    /// It is a drive from so many metres a second on, and until it is slower than that.
    const DRIVE: [f32; 2] = [15.0, 12.0];

    fn moves(&mut self, now: u32, camera: Place) {
        let Some((at, was)) = self.last.replace((now, camera)) else { return };
        let took = now.wrapping_sub(at);
        if took == 0 {
            // (Less than the clock shows: counted with the next one.)
            self.last = Some((at, was));
            return;
        }
        self.frame = took;
        let speed: Place = std::array::from_fn(|i| (camera[i] - was[i]) * 1000.0 / took as f32);
        if took > 500 || apart(speed, [0.0; 3]) > Self::JUMP {
            (self.velocity, self.drives) = ([0.0; 3], false);
            return;
        }
        let part = 1.0 - (-(took as f32) / Self::EVEN).exp();
        self.velocity = std::array::from_fn(|i| self.velocity[i] + part * (speed[i] - self.velocity[i]));
        self.drives = self.speed() >= Self::DRIVE[usize::from(self.drives)];
    }

    fn speed(&self) -> f32 {
        apart(self.velocity, [0.0; 3])
    }

    fn budget(&self) -> u32 {
        if self.drives { (BUDGET * self.frame / 33).clamp(BUDGET, 2 * BUDGET) } else { BUDGET }
    }
}

/// Where a search looks: around the camera, and on a drive along its way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reach {
    around: f32,
    ahead: Option<Ahead>,
}

/// The way of a camera that drives.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ahead {
    way: Place,
    /// How far the search looks, and how far the camera comes until the textures are to be there.
    metres: f32,
    comes: f32,
}

impl Ahead {
    /// Beside the way the camera sees as far as this whatever happens.
    const AROUND: f32 = 70.0;
    /// Nearer than this it is not worth it.
    const LEAST: f32 = 100.0;
    /// So many metres at 15 m/s, and at 40.
    const METRES: [f32; 2] = [220.0, 260.0];
    const SECONDS: f32 = 2.0;

    /// From where the camera will see `place` nearest, as far as it comes until then.
    fn sees(&self, camera: Place, place: Place) -> Place {
        let before: f32 = (0..3).map(|i| (place[i] - camera[i]) * self.way[i]).sum();
        along(camera, self.way, before.clamp(0.0, self.comes))
    }

    /// The cone, as two balls that touch the one around the camera and each other: `(centre, radius)`.
    fn balls(&self, camera: Place) -> [(Place, f32); 2] {
        let half = (self.metres - Self::AROUND + 10.0) / 4.0;
        [1.0, 3.0].map(|n| (along(camera, self.way, self.metres - 4.0 * half + n * half), half * if n == 1.0 { 1.1 } else { 1.25 }))
    }
}

impl Reach {
    /// `around` metres there are for a camera that stands, of `most`; on a drive with `share` of the room for what is ahead.
    fn of(motion: &Motion, around: f32, share: f32) -> Reach {
        let speed = motion.speed();
        let (from, to) = (Motion::DRIVE[0], 40.0);
        let metres = (Ahead::METRES[0] + (Ahead::METRES[1] - Ahead::METRES[0]) * fade(speed, from, to)) * share;
        // (And not for a camera whose surroundings alone reach as far.)
        if !motion.drives || metres < around.max(Ahead::LEAST) {
            return Reach { around, ahead: None };
        }
        let way = motion.velocity.map(|v| v / speed);
        Reach { around: around.min(Ahead::AROUND), ahead: Some(Ahead { way, metres, comes: speed * Ahead::SECONDS * share }) }
    }

    fn sees(&self, camera: Place, place: Place) -> Place {
        self.ahead.map_or(camera, |ahead| ahead.sees(camera, place))
    }

    /// Who goes first, the least: the nearest to the camera, or to where it is in a second.
    fn turn(&self, camera: Place, place: Place) -> f32 {
        apart(place, self.ahead.map_or(camera, |ahead| along(camera, ahead.way, ahead.comes / 2.0)))
    }
}

/// A view of ours for the title's functions: the title's as it is in this frame, with the camera anywhere.
#[repr(C, align(64))]
struct View([u8; OF_A_VIEW]);

impl View {
    /// # Safety
    /// `view` is one of the title's, on the thread that reads it here itself.
    unsafe fn copy(view: usize) -> View {
        // SAFETY: by contract; bytes may be anything.
        View(unsafe { (view as *const [u8; OF_A_VIEW]).read() })
    }

    /// The view from there. (Three numbers of four: the last one stays.)
    fn from(&mut self, place: Place) -> usize {
        for (bytes, at) in self.0[CAMERA..].chunks_exact_mut(4).zip(place) {
            bytes.copy_from_slice(&at.to_le_bytes());
        }
        self.0.as_ptr() as usize
    }
}

// ---- What is asked for, and when ---------------------------------------------------------------------------------------------------------------

/// When an object's textures were asked for, and from where.
#[derive(Clone, Copy, Debug)]
struct Asked {
    at: u32,
    from: [f32; 3],
}

pub(super) fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// An object that a search has found.
#[derive(Clone, Copy, Debug)]
struct Seen {
    /// Who goes first ([`Reach::turn`]).
    turn: f32,
    number: u32,
    /// From where it is asked for, and how far away that is.
    from: [f32; 3],
    away: f32,
}

/// Whether it is time to ask again: the request would end, or the camera has moved so far that it may need another step.
fn is_due(asked: Option<&Asked>, now: u32, camera: [f32; 3], away: f32) -> bool {
    asked.is_none_or(|asked| now.wrapping_sub(asked.at) >= LASTS || apart(asked.from, camera) > 3.0 + 0.15 * away)
}

/// Whether the reads of what is in view would have to wait for ours, or its textures in the line before the reads ([`super::jobs`]).
fn is_held_up() -> bool {
    WAITS.load(Relaxed) >= HELD_UP || super::jobs::is_long()
}

/// Who waits for his textures.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Waits {
    /// Who goes first ([`Reach::turn`]).
    turn: f32,
    number: u32,
    /// From where they were asked for before.
    before: Option<Place>,
}

/// The next one who gets his textures. While reads are held up only those who were asked for before do; the others go to `later`, the nearest first.
fn next_of(waiting: &mut Vec<Waits>, later: &mut Vec<Waits>, held_up: bool) -> Option<Waits> {
    while let Some(next) = waiting.pop() {
        if !held_up || next.before.is_some() {
            return Some(next);
        }
        later.push(next);
    }
    None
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
    motion: Motion,
    /// Where the last search looked.
    reach: Reach,
    /// How much of the way ahead there is memory for ([`room_ahead`]).
    ahead: f32,
    /// Who waits for his textures, the nearest at the end.
    waiting: Vec<Waits>,
    /// The title's thread asks for some of them.
    busy: bool,
    asked: HashMap<u32, Asked>,
    /// The trees' number before we changed it.
    trees: Option<f32>,
    models: Option<Models>,
    /// Whether there is memory for them ([`room_for_things`]).
    things: (bool, bool),
    told: Told,
}

/// What happened since the last line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Told {
    frames: u32,
    /// Metres, over the frames.
    metres: f64,
    searches: u32,
    /// Those along the way of a drive, and the farthest one and the fastest drive of them.
    ahead: u32,
    farthest: f32,
    fastest: f32,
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
    /// Frames in which nothing new was asked for ([`is_held_up`]).
    held_up: u32,
}

static METRES: AtomicU32 = AtomicU32::new(0);
static TREES_TOO: AtomicU32 = AtomicU32::new(0);
static AHEAD_TOO: AtomicU32 = AtomicU32::new(0);
static TITLES_FRAME: AtomicUsize = AtomicUsize::new(0);
static TITLES_APART: AtomicUsize = AtomicUsize::new(0);
static STATE: Mutex<Option<State>> = Mutex::new(None);

impl State {
    fn new(metres: f32) -> State {
        State {
            begun: None,
            share: 0.0,
            most: metres,
            fits: metres,
            searched: None,
            motion: Motion::default(),
            reach: Reach { around: 0.0, ahead: None },
            ahead: 1.0,
            waiting: Vec::new(),
            busy: false,
            asked: HashMap::new(),
            trees: None,
            models: None,
            things: (true, true),
            told: Told::default(),
        }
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

    /// Whether there is room for more models than there are, and for any.
    fn room_for_models(&mut self) -> (bool, bool) {
        let now = self.clock();
        let searched = self.searched.is_some_and(|at| now.wrapping_sub(at) < SEARCHED_LATELY);
        (self.share >= 0.5 && self.things.0, self.share > 0.0 && self.things.1 && searched)
    }

    /// The objects a search has found: those that are due wait from now on, and the others of the search before are forgotten.
    fn take(&mut self, found: impl Iterator<Item = Seen>, now: u32) {
        let before = std::mem::take(&mut self.asked);
        self.waiting.clear();
        for Seen { turn, number, from, away } in found {
            let asked = before.get(&number);
            if let Some(&asked) = asked {
                self.asked.insert(number, asked);
            }
            if is_due(asked, now, from, away) {
                self.waiting.push(Waits { turn, number, before: asked.map(|asked| asked.from) });
            }
        }
        self.waiting.sort_unstable_by(|a, b| b.turn.total_cmp(&a.turn));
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
    state.share = follow(state.share, room(now), now.took);
    state.things = room_for_things(now.room.things);
    state.ahead = follow(state.ahead, if AHEAD_TOO.load(Relaxed) != 0 { room_ahead(now.room.memory) } else { 0.0 }, now.took);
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
    let (metres, reach) = {
        let mut state = state();
        let Some(state) = state.as_mut() else { return };
        let now = state.clock();
        state.motion.moves(now, camera);
        let metres = (METRES.load(Relaxed) as f32 * state.share).min(state.fits);
        state.told.frames += 1;
        state.told.metres += f64::from(metres);
        if metres < 5.0 {
            state.waiting.clear();
            return;
        }
        let reach = Reach::of(&state.motion, metres, state.share * state.ahead);
        let since = state.searched.map_or(u32::MAX, |at| now.wrapping_sub(at));
        let over = state.waiting.is_empty() || (reach.ahead.is_some() || is_held_up()) && since >= SEARCH_AGAIN;
        if state.busy || !over || since < SEARCH_EVERY {
            return;
        }
        (state.searched, state.reach) = (Some(now), reach);
        (metres, reach)
    };

    // (Without the lock: the title calls [`found`] from in there.)
    let began = Instant::now();
    let ahead = reach.ahead.map(|ahead| ahead.balls(camera));
    let mut numbers: Vec<u32> = Vec::with_capacity(if ahead.is_some() { 3 * MOST_FOUND } else { MOST_FOUND });
    for (centre, radius) in std::iter::once((camera, reach.around)).chain(ahead.into_iter().flatten()) {
        let volume = Volume::ball(centre, radius);
        // SAFETY: the title's function, with arguments as its own callers have them; the list outlives the call.
        unsafe {
            let search: Search = std::mem::transmute::<usize, Search>(base + SEARCH);
            search(&volume, found, (&raw mut numbers) as usize, KINDS, base + NO_FILTER, INSIDE_AND_OUTSIDE, DETAILED, OPTIONS, OWNER);
        }
    }
    if ahead.is_some() {
        // (What touches two of them is found twice.)
        numbers.sort_unstable();
        numbers.dedup();
    }
    let plants = numbers.iter().filter(|&&number| number >> 17 & 0x1F == u32::from(PLANTS)).count();
    // SAFETY: the title's objects, on the thread that found them a moment ago.
    let there: Vec<(u32, usize, Place)> = numbers.iter().filter_map(|&number| unsafe { object(base + OBJECTS, number).map(|object| (number, object, place_of(object))) }).collect();
    let took = began.elapsed().as_nanos() as f32 / 1e3;

    let mut state = state();
    let Some(state) = state.as_mut() else { return };
    let now = state.clock();
    if ahead.is_none() {
        state.fit(numbers.len(), metres);
    }
    let speed = state.motion.speed();
    let told = &mut state.told;
    told.searches += 1;
    if let Some(ahead) = reach.ahead {
        told.ahead += 1;
        told.farthest = told.farthest.max(ahead.metres);
        told.fastest = told.fastest.max(speed);
    }
    told.found = told.found.max(numbers.len() as u32);
    told.plants = told.plants.max(plants as u32);
    told.searching += took;
    told.longest = told.longest.max(took);
    if let Some(models) = &mut state.models {
        // SAFETY: as above, and still the same call of the title's.
        models.take(there.iter().filter_map(|&(_, object, place)| unsafe { models::model_of(object) }.map(|(model, there)| (reach.turn(camera, place), model, there))), reach.ahead.is_some());
    }
    let seen = |(number, _, place)| {
        let from = reach.sees(camera, place);
        Seen { turn: reach.turn(camera, place), number, from, away: apart(place, from) }
    };
    state.take(there.into_iter().map(seen), now);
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
    let (mut waiting, now, reach, budget) = {
        let mut state = state();
        let Some(state) = state.as_mut() else { return };
        if state.waiting.is_empty() {
            return;
        }
        state.busy = true;
        (std::mem::take(&mut state.waiting), state.clock(), state.reach, state.motion.budget())
    };

    // (Without the lock: the title's functions may wait for somebody who wants it.)
    let began = Instant::now();
    let (mut done, mut needed) = (Vec::with_capacity(256), 0);
    let (held_up, mut later) = (is_held_up(), Vec::new());
    IS_AHEAD.store(true, Relaxed);
    // SAFETY: the functions [`place`] has compared; the number says whether the object is there.
    let new = unsafe {
        let title = Title::at(base);
        let before: u32 = of_the_title(REQUESTS);
        // (The title's own view as it is, unless the camera is to be elsewhere in it.)
        let mut ours = (held_up || reach.ahead.is_some()).then(|| View::copy(view));
        while let Some(next) = next_of(&mut waiting, &mut later, held_up) {
            let number = next.number;
            if let Some(object) = object(base + OBJECTS, number) {
                let from = next.before.filter(|_| held_up).unwrap_or_else(|| reach.sees(camera, place_of(object)));
                let view = ours.as_mut().map_or(view, |ours| ours.from(from));
                needed += u32::from(ask(&title, object, number, view));
                done.push((number, from));
            }
            if began.elapsed().as_micros() >= u128::from(budget) {
                break;
            }
        }
        of_the_title::<u32>(REQUESTS).saturating_sub(before)
    };
    IS_AHEAD.store(false, Relaxed);
    waiting.extend(later.into_iter().rev());
    let took = began.elapsed().as_nanos() as f32 / 1e3;

    let mut state = state();
    let Some(state) = state.as_mut() else { return };
    let told = &mut state.told;
    told.asked += done.len() as u32;
    told.needed += needed;
    told.new += new;
    told.left = told.left.max(waiting.len() as u32);
    told.asking += took;
    told.held_up += u32::from(held_up);
    state.asked.extend(done.into_iter().map(|(number, from)| (number, Asked { at: now, from })));
    (state.waiting, state.busy) = (waiting, false);
}

/// Asks for the models of what stands around without one, and gives back those that nobody needs any more.
///
/// # Safety
/// As [`ask_for_some`].
unsafe fn ask_for_models() {
    let Some((mut models, (room, any))) = state().as_mut().and_then(|state| state.models.take().map(|models| (models, state.room_for_models()))) else { return };
    // (Without the lock, as above.)
    // SAFETY: by contract, and [`place`] has compared what this calls.
    unsafe { models.frame(BASE.load(Relaxed), room, any) };
    if let Some(state) = state().as_mut() {
        state.models = Some(models);
    }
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
        ask_for_models();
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

/// Whether the title's code is what a part of this was written for.
///
/// # Safety
/// `base` is a mapped image that has these places.
unsafe fn compare(base: usize, known: &[(usize, &[u8])]) -> Result<(), String> {
    for (rva, bytes) in known {
        // SAFETY: inside the image, by contract.
        if unsafe { std::slice::from_raw_parts((base + rva) as *const u8, bytes.len()) } != *bytes {
            return Err(format!("title+{rva:#x} is not the code this was written for"));
        }
    }
    Ok(())
}

/// From now on the models of what stands around are asked for too.
///
/// # Safety
/// As [`place`], which has put the rest there.
pub(super) unsafe fn place_models(base: usize) -> Result<(), String> {
    // SAFETY: by contract.
    unsafe { compare(base, &models::KNOWN) }?;
    if let Some(state) = state().as_mut() {
        state.models = Some(Models::new());
    }
    Ok(())
}

/// Compares all of the title's code this is about, and puts ours there.
///
/// # Safety
/// `base` is a mapped image that has these places, nothing of it runs yet, and [`BASE`] is set.
pub(super) unsafe fn place(base: usize, metres: u32, trees: bool, ahead: bool) -> Result<(), String> {
    // SAFETY: by contract.
    unsafe { compare(base, &KNOWN) }?;
    let failed = |rva: usize| move |e: crate::DetourError| format!("title+{rva:#x}: {e}");
    *state() = Some(State::new(metres as f32));
    // SAFETY: whole instructions at the beginning of two functions without arguments, just compared; nothing jumps back into them.
    unsafe {
        crate::detour(base + APART, &APART_BYTES, &[], asks_apart as *const () as usize, &TITLES_APART).map_err(failed(APART))?;
        crate::detour(base + FRAME, &FRAME_BYTES, &[], frame as *const () as usize, &TITLES_FRAME).map_err(failed(FRAME))?;
    }
    TREES_TOO.store(trees.into(), Relaxed);
    AHEAD_TOO.store(ahead.into(), Relaxed);
    METRES.store(metres, Release);
    Ok(())
}

/// How it went since the last line, for the log.
pub(super) fn line() -> Option<String> {
    let mut state = state();
    let state = state.as_mut()?;
    let told = std::mem::take(&mut state.told);
    (wanted() && told.frames > 0).then(|| said(&told, METRES.load(Relaxed)) + &state.models.as_mut().map(Models::said).unwrap_or_default())
}

fn said(told: &Told, metres: u32) -> String {
    let frames = f64::from(told.frames);
    let ahead = match told.ahead {
        0 => String::new(),
        n => format!("; {n} of the searches along the way of a drive, up to {:.0} m ahead and {:.0} km/h", told.farthest, told.fastest * 3.6),
    };
    format!(
        "textures around: {:.0} m of {metres}, over {} frames; {} searches, {} objects at the most ({} of plants), {} times too many; looked at {}, asked for something of {}, {} new requests; \
         {} waited at the most; {:.0} us a search, {:.0} the longest, {:.0} us of asking a frame; the trees out of view as fine as in view in {} frames; nothing new in {} frames, for reads waited{ahead}",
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
        told.held_up,
    )
}

#[cfg(test)]
#[path = "around_tests.rs"]
mod tests;
