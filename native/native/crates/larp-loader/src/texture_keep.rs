// SPDX-License-Identifier: GPL-3.0-or-later

//! Textures that stay fine for a while after they were last in view, that get finer on a fast drive too, and that are as fine as the screen shows them.
//!
//! The title keeps a record of each texture an object in view needs, and how fine. A record nobody asked for during half a
//! second (`0x1F4` milliseconds) goes, whatever room there is, and with the last one of a texture its fine levels go: turn
//! around, pass a lamp post, and what was there a moment ago is read again. The console's drive hides that. On a PC the read
//! waits its turn behind hundreds of others that are there for the same reason: in one drive on a 6-core PC the title read
//! two to four gigabytes of textures every fifteen seconds to hold three.
//!
//! So a record may live longer here, by what [`share`] says there is room for: in the title's pool, on the card, in the PC's
//! memory, in the two pools of fixed size whose end is the game's end, and in the time the title takes to look through its
//! records, which it does in every frame. As soon as one of them narrows, the records go as early as the title wants.
//! Nothing hangs on a record but a count at its texture, which the title keeps: a texture with a record is never gone.
//!
//! The second rule is for cars. From 28 m/s on (100 km/h) the title makes no texture of anything smaller than seven metres
//! any finer, and those of larger things no finer than its second step: again for the console's drive. What is passed on the
//! motorway stays coarse, and all of it is asked for at once when the car slows down. Worse, what was fine already is given up: the first to ask in
//! a frame says how fine, and at speed that is the coarsest. Here textures get as fine at that speed as at any other, and at least to the second step
//! while the reads are behind ([`Drive`]).
//!
//! What gives way first when room gets less: what was in view a moment ago, then what is not in view yet ([`around`]), and what is in view last of
//! all, only when there is next to nothing left. The three went by nearly the same number once. In a drive on a card of 12 GB with 1.2 GB unused the
//! textures of what the player looked at went to the coarsest step in a fifth of the frames and to the third the next moment, for the sake of others
//! that he had passed (2026-12-30). And what lies behind a fast car does not come back: how long it stays goes by how far that is ([`passed`]).
//!
//! The third is for upscalers. How fine a texture the title loads goes by how large the thing is in the picture it draws. DLSS and the others make a
//! larger one of it, and have textures read finer for that: finer than what was loaded. The title has a number for just that, but takes 1 for it with
//! every quality of its streaming. With room it becomes the screen's width over the drawn picture's, one level at the most ([`finer`]).
//!
//! The fourth is for what stands around the camera and is not in view: [`around`].
//!
//! The number of the third rule and the place it is read at were found by Darner (`engine/finer.rs`, as in Tequila 0.7.2, GPL-3.0-or-later), who came
//! upon the rule for fast drives, too.
//!
//! `LARP_TEXTURE_KEEP=<seconds>`, 60 at the most: how long a record may live with room for it; unset or 0: the title's half
//! second. `LARP_FAST_DRIVE_TEXTURES=1`: the second rule; `LARP_FINER_TEXTURES=1`: the
//! third. Unset or 0: the title's own.
//!
//! What textures wait for before they are read is in [`jobs`], and [`late`] writes down which ones were late and why.

use std::sync::atomic::{
    AtomicBool, AtomicI64, AtomicU8, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

mod around;
mod jobs;
mod late;

/// The image these places were read in.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const KEEP: &str = "LARP_TEXTURE_KEEP";
const FAST: &str = "LARP_FAST_DRIVE_TEXTURES";
const FINE: &str = "LARP_FINER_TEXTURES";

/// The look through one of the two tables of records, in every frame, on the thread that owns them.
const LOOK: usize = 0x4E4_63F0;
const LOOK_BYTES: [u8; 6] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55];
/// `(age, life) -> over`, both in milliseconds: `cmp cx, dx; setae al; ret`, and what fills it up to the next function.
const OVER: usize = 0x4E4_67D0;
const OVER_BYTES: [u8; 7] = [0x66, 0x39, 0xD1, 0x0F, 0x93, 0xC0, 0xC3];
/// `(wanted step, step it has, object) -> step`: what a fast drive leaves of a finer step.
const STEP: usize = 0x4FC_AB50;
const STEP_BYTES: [u8; 14] = [0x38, 0xD1, 0x77, 0x03, 0x89, 0xC8, 0xC3, 0x80, 0x3D, 0xBF, 0xCC, 0x90, 0x04, 0x01];
/// `vmovss xmm0, [1.0]`: how much larger the screen is than the picture, once a frame, where the title does not ask.
const ONE: usize = 0xB1_8F8C;
const ONE_BYTES: [u8; 8] = [0xC5, 0xFA, 0x10, 0x05, 0x44, 0xDF, 0x4A, 0x05];

/// The tables: how many groups, how many records, where.
const TABLES: [usize; 2] = [0x712_9070, 0x712_9080];
/// The pool of what is streamed: bytes in use, bytes there are, and whether something was refused; whether the title saves.
const USED: usize = 0x98D_26D8;
const BUDGET: usize = 0x9C3_E060;
const STARVED: usize = 0x98D_26D0;
const SAVES: usize = 0x98C_C2A6;
/// Two pools of fixed size: a texture's counts, and the pieces of its tree of levels. Each: elements there are, and in use.
const POOLS: [usize; 2] = [0x98C_C208, 0x98C_C210];
const POOL_ALL: usize = 0xC;
const POOL_USED: usize = 0x10;
/// How fast the camera's vehicle is, from where on that is fast (metres a second), whether it is a car, and whether the title
/// wants even less.
const SPEED: usize = 0x98D_7810;
const FROM: usize = 0x98D_7830;
const CAR: usize = 0x98D_781D;
const LESS: usize = 0x98D_7820;
/// How large an object is, in the object, and what the title takes for small, in metres.
const SIZE: usize = 0xC8;
const SMALL: f32 = 7.0;

const MIB: u64 = 1 << 20;
/// The title's own life of a record, in milliseconds.
const HALF_SECOND: u32 = 500;
/// A record's age ends at 65,535.
const MOST: u32 = 60_000;

// ---- How much room there is ------------------------------------------------------------------------------------------------------------------

/// What the engine around the title knows of the PC. Nothing: it cannot say.
#[derive(Clone, Copy, Debug, Default)]
pub struct Room {
    /// Bytes of the card's memory that may still be taken; below nought: too many are.
    pub card: Option<i64>,
    /// The same for what is in view, with less left to everybody else.
    pub seen: Option<i64>,
    /// Bytes of the PC's memory that are left for textures. (An engine whose textures lie in the card's memory alone says more than there are.)
    pub memory: Option<u64>,
    /// The same for what lies in the PC's memory whatever the engine: models.
    pub things: Option<u64>,
    /// How long the read that waits longest has waited, in milliseconds.
    pub waits: u32,
    /// The same of the reads the world is made of, where those go first; else nought.
    pub world: u32,
    /// How much of the screen's width is drawn; nought: all of it, as far as anyone knows.
    pub drawn: f32,
}

/// Everything [`share`] looks at.
#[derive(Clone, Copy, Debug)]
struct Now {
    /// Free bytes of the title's pool, and whether it saves already.
    pool: u64,
    saves: bool,
    records: u32,
    /// How full the two pools of fixed size are, 0 to 1.
    full: [f32; 2],
    /// Microseconds a frame for the look through the records.
    look: f32,
    /// How far behind the reads are, in milliseconds: of the textures, and of the world ([`Behind`]).
    behind: [f32; 2],
    /// Seconds since the frame before.
    took: f32,
    room: Room,
}

/// What holds the records back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Pool,
    Saves,
    Records,
    Counts,
    Look,
    Card,
    Memory,
}

const WHYS: [&str; 7] = ["the title's pool", "a pool that was full", "their number", "the pools of counts", "the look through them", "the card's memory", "the PC's memory"];

/// 0 at `none`, 1 at `all`, and even between them.
fn fade(x: f32, none: f32, all: f32) -> f32 {
    ((x - none) / (all - none)).clamp(0.0, 1.0)
}

/// How much more time than in the console's frame there is for work that is done once in each, where they take `took` seconds: at 20 frames a second a
/// look of 700 microseconds costs less than one of 500 does at 30. (By the number alone the look held the records back in nearly every frame of a drive,
/// 2026-12-31.)
fn unhurried(took: f32) -> f32 {
    (took * 30.0).clamp(1.0, 2.0)
}

/// How much of the longer life there is room for, 0 to 1, and what there is least of.
fn share(now: &Now) -> (f32, Why) {
    let mib = |bytes: f64| (bytes / MIB as f64) as f32;
    let fullest = now.full[0].max(now.full[1]);
    [
        (fade(mib(now.pool as f64), 512.0, 1536.0), Why::Pool),
        (if now.saves { 0.0 } else { 1.0 }, Why::Saves),
        (fade(now.records as f32, 56_000.0, 28_000.0), Why::Records),
        (fade(fullest, 0.90, 0.75), Why::Counts),
        (fade(now.look, 1500.0 * unhurried(now.took), 500.0 * unhurried(now.took)), Why::Look),
        (now.room.card.map_or(1.0, |bytes| fade(mib(bytes as f64), 256.0, 1024.0)), Why::Card),
        (now.room.memory.map_or(1.0, |bytes| fade(mib(bytes as f64), 512.0, 1536.0)), Why::Memory),
    ]
    .into_iter()
    .min_by(|a, b| a.0.total_cmp(&b.0))
    .expect("there are seven")
}

/// How far behind the reads are. The read that waits longest says so for its moment only: when a disk holds its breath for half a second, everything
/// waits half a second and is there a moment later. That is no reason to do anything. One that is asked for more than it gives makes them wait for
/// seconds on end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Behind([f32; 2]);

impl Behind {
    /// So many seconds until most of a change counts.
    const SECONDS: f32 = 1.0;

    fn follow(&mut self, waits: [u32; 2], took: f32) -> [f32; 2] {
        let part = 1.0 - (-took / Self::SECONDS).exp();
        for (behind, waits) in self.0.iter_mut().zip(waits) {
            *behind += (waits.min(10_000) as f32 - *behind) * part;
        }
        self.0
    }
}

/// The most milliseconds beyond the title's life that are worth it behind a car at so many metres a second: until it is [`BEHIND`] away.
fn passed(speed: f32) -> u32 {
    /// Metres.
    const BEHIND: f32 = 120.0;
    if speed > 1.0 { ((BEHIND / speed * 1000.0) as u32).clamp(HALF_SECOND, MOST) - HALF_SECOND } else { MOST }
}

/// The longer life after one more frame, on its way from `now` to `wanted`: not at once, for all that is over goes in the
/// frame it is over in. `urgent`: there is no room at all.
fn towards(now: u32, wanted: u32, urgent: bool) -> u32 {
    if wanted >= now { wanted.min(now + 100) } else { wanted.max(now.saturating_sub(if urgent { 2500 } else { 250 })) }
}

/// When a record of this life is over, `more` milliseconds later than the title says.
fn end(life: u32, more: u32) -> u32 {
    if more == 0 { life } else { (life + more).min(MOST + HALF_SECOND).max(life) }
}

// ---- As fine as the screen shows them --------------------------------------------------------------------------------------------------------

/// All of the third rule, in steps.
const WHOLE: u32 = 1000;

/// How much larger the screen is than a picture that is so much of its width. (More than one level finer would ask four times the memory of the cards
/// that draw least.)
fn larger(drawn: f32) -> f32 {
    if drawn > 0.0 { (1.0 / drawn).clamp(1.0, 2.0) } else { 1.0 }
}

/// How much of the third rule is in force after one more frame: more while there is ample room, less while there is little, and the same between them, or
/// textures would come and go with it. It takes half a minute to come and a few seconds to go.
fn finer(was: u32, now: &Now) -> u32 {
    let free = |bytes: Option<i64>| bytes.map_or(i64::MAX, |bytes| bytes >> 20);
    let (pool, card, memory) = ((now.pool >> 20) as i64, free(now.room.card), free(now.room.memory.map(|bytes| bytes as i64)));
    let fullest = now.full[0].max(now.full[1]);
    if now.saves || pool < 768 || card < 256 || memory < 512 || fullest > 0.85 {
        was.saturating_sub(10)
    } else if pool >= 1280 && card >= 768 && memory >= 1024 && fullest < 0.75 && now.room.waits < 500 && now.room.world < 500 {
        (was + 2).min(WHOLE)
    } else {
        was
    }
}

// ---- The fast drive --------------------------------------------------------------------------------------------------------------------------

/// What a fast drive leaves of a finer step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
enum Drive {
    /// The title's own rule, for whatever gets finer. (Not for what is fine: that goes when it is out of view, and a moment later there may be room.
    /// Tequila 1.0.0 came to the same.)
    Title,
    /// The second step for everything.
    Second,
    /// All of it.
    All,
}

/// What there has to be at the least for a [`Drive`]: MiB of the card's memory, of the title's pool and of the PC's memory, and at the most: how full the
/// pools of fixed size are, and how far behind the reads.
type Least = (i64, i64, i64, f32, f32);

impl Drive {
    /// To keep it, and to get it back: apart, for whatever comes and goes with it is read twice.
    const ALL: [Least; 2] = [(512, 384, 512, 0.85, 600.0), (768, 512, 768, 0.80, 300.0)];
    const SECOND: [Least; 2] = [(0, 128, 256, 0.89, f32::INFINITY), (192, 256, 384, 0.86, f32::INFINITY)];
    /// All of it for what is not in view yet, too.
    const AHEAD: [Least; 2] = [(768, 512, 768, 0.82, 300.0), (1024, 768, 1024, 0.78, 150.0)];

    fn there_is(now: &Now, (card, pool, memory, full, behind): Least) -> bool {
        let free = |bytes: Option<i64>| bytes.map_or(i64::MAX, |bytes| bytes >> 20);
        free(now.room.seen) >= card
            && (now.pool >> 20) as i64 >= pool
            && free(now.room.memory.map(|bytes| bytes as i64)) >= memory
            && now.full[0].max(now.full[1]) <= full
            // (The world's reads are among them: small things are to be there first.)
            && now.behind[0].max(now.behind[1]) <= behind
    }

    /// The one after this, for what is in view.
    fn next(self, now: &Now) -> Drive {
        let there_is = |drive: Drive, least: [Least; 2]| !now.saves && Self::there_is(now, least[usize::from(self < drive)]);
        if there_is(Drive::All, Self::ALL) {
            Drive::All
        } else if there_is(Drive::Second, Self::SECOND) {
            Drive::Second
        } else {
            Drive::Title
        }
    }

    /// The one after this for what is not in view yet, where what is in view has `seen`.
    fn next_ahead(self, seen: Drive, now: &Now) -> Drive {
        if !now.saves && Self::there_is(now, Self::AHEAD[usize::from(self < Drive::All)]) { seen } else { seen.min(Drive::Second) }
    }

    fn from(number: u8) -> Drive {
        [Drive::Title, Drive::Second, Drive::All][usize::from(number).min(2)]
    }
}

/// The title's rule. `small`: there is no object, or a small one.
fn titles_step(wanted: u8, small: bool, less: bool) -> u8 {
    match (small, less) {
        (true, _) => 0,
        (_, true) => 1,
        _ => wanted.min(2),
    }
}

/// The step in place of a finer one that is `wanted` at speed, where there is `has`.
fn step(drive: Drive, wanted: u8, has: u8, titles: impl FnOnce() -> u8) -> u8 {
    match drive {
        Drive::All => wanted,
        Drive::Second => wanted.min(has.max(2)),
        Drive::Title => titles().max(has),
    }
}

// ---- In the title ----------------------------------------------------------------------------------------------------------------------------

static BASE: AtomicUsize = AtomicUsize::new(0);
static TITLES_LOOK: AtomicUsize = AtomicUsize::new(0);
/// How long a record may live, in milliseconds beyond the title's (0: as the title wants), and how much longer it does now.
static WANTED: AtomicU32 = AtomicU32::new(0);
static MORE: AtomicU32 = AtomicU32::new(0);
/// Whether the second rule is asked for, and what it says now ([`Drive`]): of what is in view, and of what is not yet.
static ASKED: AtomicU8 = AtomicU8::new(0);
static DRIVES: AtomicU8 = AtomicU8::new(Drive::Title as u8);
static DRIVES_AHEAD: AtomicU8 = AtomicU8::new(Drive::Title as u8);
/// [`around`] asks at this moment, on the thread that asks for everything else as well.
static IS_AHEAD: AtomicBool = AtomicBool::new(false);
/// Where the title reads how much larger the screen is, a number of ours (0: the third rule is not asked for), and how much of it is in force.
static LARGER: AtomicUsize = AtomicUsize::new(0);
static FINER: AtomicU32 = AtomicU32::new(0);
static DRAWN: AtomicU32 = AtomicU32::new(0);
/// What [`frame`] was told last.
static CARD: AtomicI64 = AtomicI64::new(i64::MAX);
static SEEN: AtomicI64 = AtomicI64::new(i64::MAX);
static MEMORY: AtomicU64 = AtomicU64::new(u64::MAX);
static THINGS: AtomicU64 = AtomicU64::new(u64::MAX);
static WAITS: AtomicU32 = AtomicU32::new(0);
static WORLD: AtomicU32 = AtomicU32::new(0);

/// When the last frame began to look through its records, and how far behind the reads were in it.
static LAST: Mutex<(Option<Instant>, Behind)> = Mutex::new((None, Behind([0.0; 2])));

static TOLD: Mutex<Told> = Mutex::new(Told::NEW);

/// What happened since the last line.
struct Told {
    frames: u32,
    more: u64,
    held: [u32; 7],
    records: u32,
    full: [f32; 2],
    /// The look through the records: of this frame so far, and as it is lately (microseconds), and the longest.
    looking: f32,
    look: f32,
    longest: f32,
    /// Frames of a fast drive, by [`Drive`], and those with every step for what is not in view yet.
    fast: [u32; 3],
    fast_ahead: u32,
    /// How far behind the textures' reads were, over the frames and at the most, in milliseconds.
    behind: [f32; 2],
    /// How much wider than drawn the picture was that textures were for, at last and as asked for.
    wide: [f32; 2],
}

impl Told {
    const NEW: Told = Told { frames: 0, more: 0, held: [0; 7], records: 0, full: [0.0; 2], looking: 0.0, look: 0.0, longest: 0.0, fast: [0; 3], fast_ahead: 0, behind: [0.0; 2], wide: [1.0; 2] };
}

fn told() -> std::sync::MutexGuard<'static, Told> {
    TOLD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// # Safety
/// `rva` is a variable of this type in the title mapped at [`BASE`].
unsafe fn of_the_title<T>(rva: usize) -> T {
    // SAFETY: by contract; the title writes such variables whole.
    unsafe { ((BASE.load(Relaxed) + rva) as *const T).read_volatile() }
}

/// How full the pool is whose address stands at `rva` (1: there is none).
///
/// # Safety
/// The title is mapped at [`BASE`], and this is the thread that gives its records back.
unsafe fn full(rva: usize) -> f32 {
    // SAFETY: by contract: that thread takes from the pool, so it is there; two whole numbers of it.
    unsafe {
        let pool: usize = of_the_title(rva);
        if pool == 0 {
            return 1.0;
        }
        let [all, used] = [POOL_ALL, POOL_USED].map(|at| ((pool + at) as *const u32).read_volatile());
        if all == 0 { 1.0 } else { used as f32 / all as f32 }
    }
}

/// Whether the camera's car is fast.
///
/// # Safety
/// The title is mapped at [`BASE`].
unsafe fn is_fast() -> bool {
    // SAFETY: by contract.
    unsafe { of_the_title::<u8>(CAR) == 1 && of_the_title::<f32>(SPEED) >= of_the_title::<f32>(FROM) }
}

/// A frame begins to look through its records: how long they may live in this one.
///
/// # Safety
/// As [`full`].
unsafe fn turn() {
    let card = CARD.load(Relaxed);
    let [memory, things] = [&MEMORY, &THINGS].map(|bytes| Some(bytes.load(Relaxed)).filter(|&bytes| bytes != u64::MAX));
    let seen = SEEN.load(Relaxed);
    let room = Room { card: (card != i64::MAX).then_some(card), seen: (seen != i64::MAX).then_some(seen), memory, things, waits: WAITS.load(Relaxed), world: WORLD.load(Relaxed), drawn: f32::from_bits(DRAWN.load(Relaxed)) };
    let (took, behind) = {
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        // (Not more than a quarter of a second: a frame that stood still says nothing about the reads.)
        let took = last.0.replace(Instant::now()).map_or(0.0, |at| at.elapsed().as_secs_f32().min(0.25));
        (took, last.1.follow([room.waits, room.world], took))
    };
    // SAFETY: by contract.
    let (now, fast, speed) = unsafe {
        let mut told = told();
        let now = Now {
            pool: of_the_title::<u64>(BUDGET).saturating_sub(of_the_title(USED)),
            saves: of_the_title::<u8>(STARVED) != 0 || of_the_title::<u8>(SAVES) != 0,
            records: TABLES.map(|table| of_the_title::<u32>(table + 4)).iter().sum(),
            full: POOLS.map(|pool| full(pool)),
            look: told.look,
            behind,
            took,
            room,
        };
        told.records = told.records.max(now.records);
        told.full = [told.full[0].max(now.full[0]), told.full[1].max(now.full[1])];
        (now, is_fast(), if of_the_title::<u8>(CAR) == 1 { of_the_title::<f32>(SPEED) } else { 0.0 })
    };
    // SAFETY: by contract.
    unsafe { around::turn(&now) };
    let (share, why) = share(&now);
    let wanted = (WANTED.load(Relaxed).min(passed(speed)) as f32 * share) as u32;
    let more = towards(MORE.load(Relaxed), wanted, share == 0.0);
    MORE.store(more, Relaxed);
    let [drive, ahead] = if ASKED.load(Relaxed) == 0 {
        [Drive::Title; 2]
    } else {
        let drive = Drive::from(DRIVES.load(Relaxed)).next(&now);
        [drive, Drive::from(DRIVES_AHEAD.load(Relaxed)).next_ahead(drive, &now)]
    };
    DRIVES.store(drive as u8, Relaxed);
    DRIVES_AHEAD.store(ahead as u8, Relaxed);
    jobs::turn(behind[0].max(behind[1]), took);
    // SAFETY: by contract, and the records are looked through after this.
    unsafe { late::turn(BASE.load(Relaxed), &now, share, more, speed) };
    let ours = LARGER.load(Acquire);
    let wide = (ours != 0).then(|| {
        let (fine, asked) = (finer(FINER.load(Relaxed), &now), larger(now.room.drawn));
        FINER.store(fine, Relaxed);
        let wide = 1.0 + (asked - 1.0) * fine as f32 / WHOLE as f32;
        // SAFETY: four bytes of ours at an address of four's multiple ([`place`]), there for good.
        unsafe { &*(ours as *const AtomicU32) }.store(wide.to_bits(), Relaxed);
        [wide, asked]
    });

    let mut told = told();
    told.frames += 1;
    told.more += u64::from(more);
    told.wide = wide.unwrap_or([1.0; 2]);
    if share < 1.0 {
        told.held[why as usize] += 1;
    }
    if fast {
        told.fast[drive as usize] += 1;
        told.fast_ahead += u32::from(ahead == Drive::All);
    }
    told.behind = [told.behind[0] + behind[0], told.behind[1].max(behind[0])];
    // (The look of the frame before is over: both tables of it.)
    let looking = std::mem::take(&mut told.looking);
    told.longest = told.longest.max(looking);
    told.look += (looking - told.look) * 0.1;
}

extern "system" fn look(table: usize) {
    // SAFETY: the function this stands before ([`place`]), with its caller's argument, on its caller's thread.
    unsafe {
        let titles: extern "system" fn(usize) = std::mem::transmute(TITLES_LOOK.load(Acquire));
        if table == BASE.load(Relaxed) + TABLES[0] {
            turn();
        }
        let began = Instant::now();
        titles(table);
        told().looking += began.elapsed().as_nanos() as f32 / 1e3;
    }
}

extern "system" fn over(age: u16, life: u16) -> bool {
    // (Those of the fourth rule are asked for again as long as they are wanted.)
    let more = if life == around::LIFE { 0 } else { MORE.load(Relaxed) };
    u32::from(age) >= end(life.into(), more)
}

extern "system" fn step_at_speed(wanted: u8, has: u8, object: usize) -> u32 {
    // SAFETY: the title's variables, and the object it asks about, which has its size.
    let step = unsafe {
        if wanted <= has || !is_fast() {
            wanted
        } else {
            let drive = if IS_AHEAD.load(Relaxed) { &DRIVES_AHEAD } else { &DRIVES };
            step(Drive::from(drive.load(Relaxed)), wanted, has, || {
                let small = object == 0 || ((object + SIZE) as *const f32).read_volatile() < SMALL;
                titles_step(wanted, small, of_the_title::<u8>(LESS) != 0)
            })
        }
    };
    step.into()
}

// ---- Around it -------------------------------------------------------------------------------------------------------------------------------

/// The longer life that is asked for, in milliseconds. Nothing: the value makes no sense.
fn asked(value: Option<&str>) -> Option<u32> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else { return Some(0) };
    if ["off", "false", "no"].iter().any(|off| value.eq_ignore_ascii_case(off)) {
        return Some(0);
    }
    let seconds: f32 = value.parse().ok().filter(|s| (0.0..=60.0).contains(s))?;
    Some(((seconds * 1000.0) as u32).saturating_sub(HALF_SECOND))
}

fn on(value: Option<&str>) -> bool {
    matches!(value.map(str::trim).map(str::to_ascii_lowercase).as_deref(), Some("1" | "on" | "true" | "yes"))
}

/// Compares all of the title's code this is about, and puts ours there.
///
/// # Safety
/// `base` is a mapped image that has these places, and nothing of it runs yet.
unsafe fn place(base: usize, fast: bool, fine: bool) -> Result<(), String> {
    let known: [(usize, &[u8]); 4] = [(LOOK, &LOOK_BYTES), (OVER, &OVER_BYTES), (STEP, &STEP_BYTES), (ONE, &ONE_BYTES)];
    for (rva, bytes) in known {
        // SAFETY: inside the image, by contract.
        if unsafe { std::slice::from_raw_parts((base + rva) as *const u8, bytes.len()) } != bytes {
            return Err(format!("title+{rva:#x} is not the code this was written for"));
        }
    }
    BASE.store(base, Release);
    let failed = |rva: usize| move |e: crate::DetourError| format!("title+{rva:#x}: {e}");
    // SAFETY: whole instructions at the beginning of three functions, just compared; ours take what theirs take. The two that
    // are replaced have seven bytes and fourteen that nothing else begins at.
    unsafe {
        crate::detour(base + LOOK, &LOOK_BYTES, &[], look as *const () as usize, &TITLES_LOOK).map_err(failed(LOOK))?;
        crate::replace(base + OVER, &OVER_BYTES, over as *const () as usize).map_err(failed(OVER))?;
        if fast {
            crate::replace(base + STEP, &STEP_BYTES, step_at_speed as *const () as usize).map_err(failed(STEP))?;
        }
        if fine {
            let at = base + ONE;
            let ours = crate::near_data(at, 4).map_err(failed(ONE))?;
            (ours as *mut f32).write(1.0);
            // (The same instruction, whose last four bytes say how far away its number is.)
            let mut code = ONE_BYTES;
            let far = ours.wrapping_sub(at + ONE_BYTES.len()) as i32;
            code[4..].copy_from_slice(&far.to_le_bytes());
            crate::patch(at, &ONE_BYTES, &code).map_err(failed(ONE))?;
            LARGER.store(ours, Release);
        }
    }
    Ok(())
}

/// Puts the rules in the image at `base`, if they are asked for and it is the build they were written for. Call before the
/// title runs.
pub fn install(blake3_hex: &str, base: usize) {
    let [keep, fast, fine] = [KEEP, FAST, FINE].map(|switch| std::env::var(switch).ok());
    let [fast, fine] = [fast, fine].map(|asked| on(asked.as_deref()));
    let more = asked(keep.as_deref()).unwrap_or_else(|| {
        tracing::warn!("textures kept: {KEEP}={} is no number of seconds from 0 to 60: the title's half second", keep.unwrap_or_default());
        0
    });
    let far = std::env::var(around::AROUND).ok();
    let metres = around::metres(far.as_deref()).unwrap_or_else(|| {
        tracing::warn!("textures around: {}={} is no number of metres from 20 to 250: only what is in view", around::AROUND, far.unwrap_or_default());
        0
    });
    let (line, record) = (on(std::env::var(jobs::LINE).ok().as_deref()), late::file());
    if more == 0 && !fast && !fine && metres == 0 && !line && record.is_none() {
        return;
    }
    if !blake3_hex.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("textures kept: not known for this build: as the title has it ({KEEP}, {FAST}, {FINE}, {}, {}, {})", around::AROUND, jobs::LINE, late::RECORD);
        return;
    }
    // SAFETY: the mapped image of the build, before any title thread runs.
    match unsafe { place(base, fast, fine) } {
        Ok(()) => {
            WANTED.store(more, Relaxed);
            ASKED.store(fast.into(), Relaxed);
            tracing::info!(
                "textures kept: up to {:.1} s after they were last in view where there is room for them, not the title's 0.5 ({KEEP}); on a drive \
                 of 100 km/h and more they get {} ({FAST}); they are as fine as the picture that is {} ({FINE})",
                (more + HALF_SECOND) as f32 / 1e3,
                if fast { "as fine as at any other speed while the reads keep up" } else { "only as fine as the title lets them" },
                if fine { "shown needs them, where there is room" } else { "drawn" }
            );
        }
        Err(why) => {
            tracing::warn!("textures kept: as the title has it: {why}");
            return;
        }
    }
    if metres != 0 {
        look_around(base, metres);
    }
    if !line && record.is_none() {
        return;
    }
    // (After the above: that compares a function whose beginning the record changes.)
    // SAFETY: as above, and [`BASE`] is set.
    match unsafe { jobs::place(base, line) } {
        Ok(()) if line => tracing::info!(
            "textures' line: up to four times as many a second leave it for the reads as on the console, as long as those keep up, and not 128 a frame ({})",
            jobs::LINE
        ),
        Ok(()) => {}
        Err(why) => return tracing::warn!("textures' line: as the title has it: {why}"),
    }
    if let Some(file) = record {
        let name = file.display().to_string();
        // SAFETY: as above.
        match unsafe { late::install(base, file) } {
            Ok(()) => tracing::info!("textures late: each that is late is written down, and what it waited for, in {name} ({})", late::RECORD),
            Err(why) => tracing::warn!("textures late: nothing is written down: {why}"),
        }
    }
}

/// Puts the fourth rule in the image, too.
fn look_around(base: usize, metres: u32) {
    let [trees, ahead] = [around::TREES, around::AHEAD].map(|name| !std::env::var(name).is_ok_and(|v| matches!(v.trim(), "0" | "off")));
    // SAFETY: the mapped image of the build, before any title thread runs, and [`BASE`] is set.
    match unsafe { around::place(base, metres, trees, ahead) } {
        Ok(()) => tracing::info!(
            "textures around: what stands within {metres} m of the camera has them fine before it is in view, where there is room for them ({}); the trees there {} ({}); on a drive {} ({})",
            around::AROUND,
            if trees { "too" } else { "as the title has them" },
            around::TREES,
            if ahead { "what lies up to 260 m ahead" } else { "the same" },
            around::AHEAD
        ),
        Err(why) => {
            tracing::warn!("textures around: only what is in view: {why}");
            return;
        }
    }
    if on(std::env::var(around::models::SWITCH).ok().as_deref()) {
        // SAFETY: as above.
        match unsafe { around::place_models(base) } {
            Ok(()) => tracing::info!("models around: what stands there without its model has it asked for before it is near ({})", around::models::SWITCH),
            Err(why) => tracing::warn!("models around: as the title has it: {why}"),
        }
    }
}

/// Whether [`frame`] is worth its question.
pub fn wants_room() -> bool {
    WANTED.load(Relaxed) != 0 || ASKED.load(Relaxed) != 0 || LARGER.load(Relaxed) != 0 || around::wanted() || jobs::wanted()
}

/// A frame is over, and this is the room there is now.
pub fn frame(room: Room) {
    CARD.store(room.card.unwrap_or(i64::MAX), Relaxed);
    SEEN.store(room.seen.unwrap_or(i64::MAX), Relaxed);
    MEMORY.store(room.memory.unwrap_or(u64::MAX), Relaxed);
    THINGS.store(room.things.unwrap_or(u64::MAX), Relaxed);
    reads(room.waits, room.world);
    DRAWN.store(room.drawn.to_bits(), Relaxed);
}

/// The two numbers of [`Room`] that say how the reads are doing, for the frames in between: they change within a frame or two.
pub fn reads(waits: u32, world: u32) {
    WAITS.store(waits, Relaxed);
    WORLD.store(world, Relaxed);
}

/// How it went since the last line, for the log.
pub fn line() -> Option<String> {
    if !wants_room() {
        return None;
    }
    let told = {
        let mut told = told();
        let look = told.look;
        std::mem::replace(&mut *told, Told { look, ..Told::NEW })
    };
    (told.frames > 0).then(|| said(&told))
}

/// How it went with the textures around the camera, for the log.
pub fn around_line() -> Option<String> {
    around::line()
}

/// How many left the line in which textures wait, and how late what came of it was, for the log.
pub fn late_lines() -> impl Iterator<Item = String> {
    [jobs::line(), late::line()].into_iter().flatten()
}

pub use late::see;

fn said(told: &Told) -> String {
    let held: Vec<_> = told.held.iter().zip(WHYS).filter(|(n, _)| **n > 0).map(|(n, why)| format!("{why} {n}")).collect();
    let held = if held.is_empty() { "nothing held them back".into() } else { format!("held back in so many frames by {}", held.join(", ")) };
    let [title, second, all] = told.fast;
    format!(
        "textures kept: {:.1} s after they were last in view, over {} frames; {held}; {} records at the most, looked through in {:.0} us a frame, {:.0} at the most; \
         the pools of counts {:.0} and {:.0} % full at the most; frames of a fast drive: {all} with every step, {second} with two, {title} as the title has it, and {} with every step for what was not in view yet; the reads {:.0} ms behind, {:.0} at the most; \
         made for a picture {:.2} times as wide as drawn, of {:.2}",
        (told.more as f64 / f64::from(told.frames) + f64::from(HALF_SECOND)) / 1e3,
        told.frames,
        told.records,
        told.look,
        told.longest,
        told.full[0] * 100.0,
        told.full[1] * 100.0,
        told.fast_ahead,
        told.behind[0] / told.frames as f32,
        told.behind[1],
        told.wide[0],
        told.wide[1],
    )
}

#[cfg(test)]
#[path = "texture_keep_tests.rs"]
mod tests;
