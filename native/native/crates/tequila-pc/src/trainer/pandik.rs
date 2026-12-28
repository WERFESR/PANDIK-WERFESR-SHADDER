//! What the Port's F4 menu can do and this trainer could not: a set of switches, actions and places of its own beside [`super::ACTIONS`] (whose switches
//! are the bits of one number, nearly all taken).
//!
//! From the Port's `werfesr/actions.rs`, `flags.rs` and `places/` (GPL-3.0-or-later; the places are CptnTrainer's lists, the models' keys El1xr's finding).
//! The rules are the trainer's: a script function is called at its place in build 1.0.2.1 only once its hash matched ([`check`]), on the title's script
//! thread, after its update. None of the switches is kept for the next start.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use super::{Ctx, N, Thread, call, direct, ent, f, more, note, start_landing, to_v3, truthy, v3};
use crate::scripthook::{self, Native};

/// What an option is: on or off, done once, or one of so many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Switch,
    Once,
    Pick(usize),
}

/// The options by their names. (A switch is the bit of its place here.)
pub(crate) const ITEMS: &[(&str, Kind)] = &[
    ("super_jump", Kind::Switch),
    ("fast_run", Kind::Switch),
    ("moon", Kind::Switch),
    ("no_crime", Kind::Switch),
    ("panic", Kind::Switch),
    ("endless_magazine", Kind::Switch),
    ("strong_engine", Kind::Switch),
    ("low_gravity", Kind::Switch),
    ("clock_stopped", Kind::Switch),
    ("game_speed", Kind::Pick(SPEEDS.len())),
    ("slot", Kind::Pick(SLOTS)),
    ("armour", Kind::Once),
    ("drunk", Kind::Once),
    ("clean_up", Kind::Once),
    ("explode_look", Kind::Once),
    ("max_ammo", Kind::Once),
    ("top_speed", Kind::Once),
    ("vehicle_jump", Kind::Once),
    ("last_vehicle", Kind::Once),
    ("explode_vehicle", Kind::Once),
    ("no_trains", Kind::Once),
    ("lightning", Kind::Once),
    ("hour_on", Kind::Once),
    ("hour_back", Kind::Once),
    ("blink", Kind::Once),
    ("lift_10", Kind::Once),
    ("lift_50", Kind::Once),
    ("save_slot", Kind::Once),
    ("go_slot", Kind::Once),
    ("nearest_person", Kind::Once),
    ("own_looks", Kind::Once),
];

/// How fast the game goes.
pub(crate) const SPEEDS: [f32; 4] = [1.0, 0.7, 0.5, 0.3];
/// Places of the player's own that can be kept.
pub(crate) const SLOTS: usize = 3;

/// How far a blink goes and an explosion is at the most, how far the nearest person may be, in metres.
const BLINK: f32 = 25.0;
const NEAREST: f32 = 15.0;
/// Up, in metres a second: a super jump, and the vehicle's.
const JUMP_UP: f32 = 14.0;
const VEHICLE_UP: f32 = 10.0;

macro_rules! natives {
    ($($name:ident = $rva:literal, $hash:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(usize)]
        enum P { $($name),* }
        const TABLE: &[Native] = &[$(Native { rva: $rva, hash: $hash }),*];
    };
}

// (Found by their hashes in the program of build 1.0.2.1.)
natives! {
    LastVehicle = 0x4501530, 0xf4f4e615d069188d;
    IsJumping = 0x4bd0ea0, 0xff5f4068312543a6;
    SpeedVector = 0x3c0a880, 0x95be623a0d24f67e;
    MoveRate = 0x4bd6370, 0x5af5c62ef7a407f0;
    PedGravity = 0x4bd8f40, 0x495269f5600bb849;
    SuppressCrime = 0x3e926e0, 0x2a828c7687ae881b;
    AllFlee = 0x3e90040, 0xd0e214f52a3e6759;
    InfiniteClip = 0x4a90c30, 0x494358be0455e1f9;
    SpeedMultipliers = 0x4a8ed60, 0x1b9c1d158b720c17;
    GravityLevel = 0x3e907e0, 0x469b4d7149a5cd26;
    TimeScale = 0x3e91720, 0xaf7ab7a9697d509f;
    Armour = 0x4bd7a70, 0x344739aaf8f29535;
    Drunkness = 0x4bd8c40, 0xa4fb052cbf9330aa;
    ClearBlood = 0x4bc7ca0, 0x5a5ba7e8701dd98a;
    ClearDirt = 0x4bc7e70, 0x597bad5a9a7a26aa;
    RefillAmmo = 0x4a8ca20, 0x543faa0bf5d54848;
    TopSpeed = 0x4a8be20, 0x8b353295ca526c73;
    ExplodeVehicle = 0x4a81600, 0x13a896288a231261;
    DeleteTrains = 0x4a804a0, 0x7a0e80085cedf5ec;
    Lightning = 0x3e84720, 0xaef05f7fc9624a4d;
    EntityModel = 0x3c0a460, 0x6def2c9a2589560c;
    SetPlayerModel = 0x44fcdc0, 0x895ceaf912bfc7ff;
    RequestModel = 0x4461060, 0x9db903cf05d701c5;
    HasModelLoaded = 0x44695e0, 0x622a2e49ed7c4747;
    ModelNoLongerNeeded = 0x4460770, 0xd742b065b5269106;
    IsModelAPed = 0x44604e0, 0x292e82253c0f6216;
    IsModelThere = 0x44699e0, 0x8e930071290c4928;
    EntitySpeed = 0x3c0a900, 0x5acc207e04945aef;
    OnABike = 0x4bd1220, 0x94c74948338d2a83;
    InAVehicle = 0x4bf5e90, 0xe2da35f466854298;
    Loading = 0x3cce040, 0x6f9a64f38e2b40a7;
}

static MATCHED: [AtomicBool; TABLE.len()] = [const { AtomicBool::new(false) }; TABLE.len()];

/// The game's clock (hour, minute, second) and the byte that stops it, and where the title reads them: `vmovups ymm0, [clock]` behind six instructions of
/// the function that sets it, and `cmp byte [stopped], 0` of the one that knows how long a minute is.
const CLOCK: usize = 0xab5_cdd0;
const CLOCK_SETS: (usize, &str) = (0x1ab_9b20, "56 57 53 48 83 EC 50 C5 FC 10 05 91 32 0A 09 45 89 C1 41 89 D0 89 CA 48 8D 74 24 30 48 8D 0D 8D 32 0A 09");
const STOPPED: usize = 0x7f0_28e8;
const STOPPED_READ: (usize, &str) = (0x103_44a0, "80 3D 41 E4 EC 06 00 8B 05");
static CLOCK_KNOWN: AtomicBool = AtomicBool::new(false);
static STOP_KNOWN: AtomicBool = AtomicBool::new(false);

/// All people there are: the pool's storage, the size of one, how many fit, and which are taken.
const PED_POOL: usize = 0xabb_6918;

/// Looks once whether everything is where this build has it.
pub(super) fn check() {
    let mut missing = Vec::new();
    for (i, native) in TABLE.iter().enumerate() {
        let there = scripthook::check(std::slice::from_ref(native));
        MATCHED[i].store(there, Relaxed);
        if !there {
            missing.push(format!("{:#x}", native.rva));
        }
    }
    CLOCK_KNOWN.store(direct::code_at(CLOCK_SETS.0, CLOCK_SETS.1), Relaxed);
    STOP_KNOWN.store(direct::code_at(STOPPED_READ.0, STOPPED_READ.1), Relaxed);
    tracing::info!(functions = TABLE.len(), missing = %missing.join(" "), clock = CLOCK_KNOWN.load(Relaxed), "trainer: the Port's options");
}

/// Whether all of it was where this build has it.
#[cfg(test)]
pub(super) fn all_there() -> bool {
    MATCHED.iter().chain([&CLOCK_KNOWN, &STOP_KNOWN]).all(|there| there.load(Relaxed))
}

fn do_(p: P, args: &[u64]) -> Option<[u64; 4]> {
    // SAFETY: on the title's script thread after its update, and the function's hash matched.
    MATCHED[p as usize].load(Relaxed).then(|| unsafe { scripthook::call(TABLE[p as usize], args) })
}

fn on(p: P, e: [u64; 2], rest: &[u64]) -> Option<[u64; 4]> {
    do_(p, &[&e[..], rest].concat())
}

// ---- What the menu sees -----------------------------------------------------------------------------------------------------------------

static ON: AtomicU32 = AtomicU32::new(0);
static PICKS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// What was asked for and is not done yet.
#[derive(Clone, Debug, PartialEq)]
enum Ask {
    Once(&'static str),
    Go([f32; 3]),
    Become(u64),
    Look(Vec<u64>),
}
static ASKED: Mutex<Vec<Ask>> = Mutex::new(Vec::new());

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn index(id: &str) -> Option<usize> {
    ITEMS.iter().position(|item| item.0 == id)
}

fn bit(id: &str) -> u32 {
    index(id).map_or(0, |i| 1 << i)
}

pub(crate) fn is_on(i: usize) -> bool {
    ON.load(Relaxed) >> i & 1 == 1
}

pub(crate) fn turn(i: usize, on: bool) {
    if ITEMS[i].1 == Kind::Switch && !super::locked() {
        if on { ON.fetch_or(1 << i, Relaxed) } else { ON.fetch_and(!(1 << i), Relaxed) };
    }
}

/// Everything off, and the game as fast as it is.
pub(crate) fn all_off() {
    ON.store(0, Relaxed);
    PICKS[0].store(0, Relaxed);
}

/// Which of a pick's values is chosen. (The first is the game's speed, the second the slot.)
pub(crate) fn picked(i: usize) -> usize {
    PICKS[usize::from(ITEMS[i].0 == "slot")].load(Relaxed)
}

pub(crate) fn pick(i: usize, back: bool) {
    if let Kind::Pick(of) = ITEMS[i].1 {
        let by = if back { of - 1 } else { 1 };
        PICKS[usize::from(ITEMS[i].0 == "slot")].store((picked(i) + by) % of, Relaxed);
    }
}

fn ask(what: Ask) {
    let mut asked = lock(&ASKED);
    if !super::locked() && asked.len() < 8 {
        asked.push(what);
    }
}

pub(crate) fn fire(i: usize) {
    if ITEMS[i].1 == Kind::Once {
        ask(Ask::Once(ITEMS[i].0));
    }
}

pub(crate) fn go(to: [f32; 3]) {
    ask(Ask::Go(to));
}

pub(crate) fn become_one(model: u64) {
    ask(Ask::Become(model));
}

/// Has the game say which of these models are people it has; [`there`] knows it a moment later.
pub(crate) fn look_for(models: Vec<u64>) {
    ask(Ask::Look(models));
}

static THERE: Mutex<Vec<(u64, bool)>> = Mutex::new(Vec::new());
pub(crate) fn there(model: u64) -> Option<bool> {
    lock(&THERE).iter().find(|m| m.0 == model).map(|m| m.1)
}

/// The model of whoever the player became last of those nearby (0: nobody yet), and the player's own.
static LAST_PERSON: AtomicU64 = AtomicU64::new(0);
static OWN: AtomicU64 = AtomicU64::new(0);
pub(crate) fn last_person() -> Option<u64> {
    Some(LAST_PERSON.load(Relaxed)).filter(|&m| m != 0)
}
pub(crate) fn has_own_looks() -> bool {
    OWN.load(Relaxed) == 0
}

/// The player's own places, and whether one changed since the menu asked last.
static KEPT: Mutex<[Option<[f32; 3]>; SLOTS]> = Mutex::new([None; SLOTS]);
static KEPT_ANEW: AtomicBool = AtomicBool::new(false);
pub(crate) fn kept() -> [Option<[f32; 3]>; SLOTS] {
    *lock(&KEPT)
}
pub(crate) fn kept_anew() -> bool {
    KEPT_ANEW.swap(false, Relaxed)
}

/// The places as a file has them, a line for each: `<slot> <x> <y> <z>`.
pub(crate) fn kept_text() -> String {
    kept().iter().enumerate().filter_map(|(i, at)| at.map(|[x, y, z]| format!("{} {x} {y} {z}\r\n", i + 1))).collect()
}
pub(crate) fn keep_from(text: &str) {
    let mut kept = lock(&KEPT);
    for line in text.lines() {
        let parts: Vec<f32> = line.split_whitespace().filter_map(|n| n.parse().ok()).filter(|n: &f32| n.is_finite()).collect();
        if let [slot, x, y, z] = parts[..]
            && let Some(at) = kept.get_mut((slot as usize).wrapping_sub(1))
        {
            *at = Some([x, y, z]);
        }
    }
}

// ---- How the player stands, for the menu and for Discord --------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Status {
    pub at: [f32; 3],
    pub loading: bool,
    pub in_vehicle: bool,
    pub on_bike: bool,
    pub kmh: f32,
    pub model: u64,
    pub stars: u32,
    /// Hour and minute.
    pub clock: Option<[u32; 2]>,
}

static STATUS: Mutex<Option<Status>> = Mutex::new(None);
/// Somebody wants to know: always (Discord), or until so many milliseconds after the start (the menu, which asks again and again).
static ALWAYS: AtomicBool = AtomicBool::new(false);
static UNTIL: AtomicU64 = AtomicU64::new(0);

fn millis() -> u64 {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub(crate) fn always_say() {
    ALWAYS.store(true, Relaxed);
}

/// The last there is, for who always wants it.
pub(crate) fn status_kept() -> Option<Status> {
    *lock(&STATUS)
}

/// The last there is; it is kept fresh for the next two seconds.
pub(crate) fn status() -> Option<Status> {
    UNTIL.store(millis() + 2000, Relaxed);
    *lock(&STATUS)
}

fn watched() -> bool {
    ALWAYS.load(Relaxed) || millis() < UNTIL.load(Relaxed)
}

fn stands(c: &Ctx) -> Status {
    let speed = on(P::EntitySpeed, c.ped, &[]).map_or(0.0, |r| f32::from_bits(r[0] as u32));
    let in_vehicle = truthy(on(P::InAVehicle, c.ped, &[0, 0, 0]));
    Status {
        at: more::coords(c.ped).unwrap_or_default(),
        loading: truthy(do_(P::Loading, &[])),
        in_vehicle,
        on_bike: in_vehicle && truthy(on(P::OnABike, c.ped, &[])),
        kmh: if speed.is_finite() && (0.0..200.0).contains(&speed) { speed * 3.6 } else { 0.0 },
        model: on(P::EntityModel, c.ped, &[]).map_or(0, |r| r[0]),
        stars: ent(N::GetPlayerWantedLevel, c.ped, &[]).map_or(0, |r| r[0] as u32),
        clock: clock().map(|[h, m, _]| [h, m]),
    }
}

fn clock() -> Option<[u32; 3]> {
    let now = CLOCK_KNOWN.load(Relaxed).then(|| direct::read::<[u32; 3]>(direct::base() + CLOCK)).flatten()?;
    (now[0] < 24 && now[1] < 60 && now[2] < 60).then_some(now)
}

// ---- On the title's script thread --------------------------------------------------------------------------------------------------------

/// Somebody goes to a place whose height is known: held there until its ground is.
struct Arrival {
    e: [u64; 2],
    car: bool,
    at: [f32; 3],
    began: Instant,
}
/// So long at the least, and at the most.
const ARRIVES: [Duration; 2] = [Duration::from_millis(900), Duration::from_secs(7)];

#[derive(Default)]
pub(super) struct State {
    done: u32,
    speed: usize,
    in_the_air: bool,
    sticky_at: Option<Instant>,
    looked_at: Option<Instant>,
    arrival: Option<Arrival>,
    /// A model on its way, until when it is waited for.
    model: Option<(u64, Instant)>,
}

impl State {
    /// Whether there is nothing to do.
    pub(super) fn idle(&self) -> bool {
        let on = if super::locked() { 0 } else { ON.load(Relaxed) };
        on == 0 && self.done == 0 && PICKS[0].load(Relaxed) == self.speed && self.arrival.is_none() && self.model.is_none() && !watched() && lock(&ASKED).is_empty()
    }
}

/// The vehicle the player is in, or was in last.
fn vehicle(c: &Ctx) -> Option<[u64; 2]> {
    c.veh.or_else(|| do_(P::LastVehicle, &[]).map(|r| [r[0], r[1]]).filter(|v| *v != [0, 0]))
}

fn velocity(e: [u64; 2]) -> Option<[f32; 3]> {
    on(P::SpeedVector, e, &[0]).map(|r| to_v3(&r)).filter(|v| v.iter().all(|x| x.is_finite() && x.abs() < 1000.0))
}

fn moves(e: [u64; 2], v: [f32; 3]) {
    let v = v3(v);
    ent(N::SetEntityVelocity, e, &[v[0], v[1]]);
}

/// A switch on: `anew` when it was just turned on, and every two seconds.
fn apply(id: &str, c: &Ctx, anew: bool) {
    match id {
        // (These the title forgets with every update.)
        "fast_run" => drop(on(P::MoveRate, c.ped, &[f(1.3)])),
        "no_crime" => drop(on(P::SuppressCrime, c.ped, &[0xFFFF_FFFF, 0, 0, 0])),
        "panic" => drop(on(P::AllFlee, c.ped, &[])),
        _ if !anew => {}
        "moon" => drop(on(P::PedGravity, c.ped, &[0])),
        "endless_magazine" => drop(on(P::InfiniteClip, c.ped, &[1])),
        "low_gravity" => drop(do_(P::GravityLevel, &[1])),
        "clock_stopped" => stop_clock(true),
        "strong_engine" => {
            if let Some(v) = vehicle(c) {
                on(P::SpeedMultipliers, v, &[f(1.5); 3]);
            }
        }
        _ => {}
    }
}

fn restore(id: &str, c: &Ctx) {
    match id {
        "fast_run" => drop(on(P::MoveRate, c.ped, &[f(1.0)])),
        "no_crime" => drop(on(P::SuppressCrime, c.ped, &[0xFFFF_FFFE, 0, 0, 0])),
        "moon" => drop(on(P::PedGravity, c.ped, &[1])),
        "endless_magazine" => drop(on(P::InfiniteClip, c.ped, &[0])),
        "low_gravity" => drop(do_(P::GravityLevel, &[0])),
        "clock_stopped" => stop_clock(false),
        "strong_engine" => {
            if let Some(v) = vehicle(c) {
                on(P::SpeedMultipliers, v, &[f(1.0); 3]);
            }
        }
        _ => {}
    }
}

fn stop_clock(stop: bool) {
    if STOP_KNOWN.load(Relaxed) {
        // SAFETY: the title's own byte, found by the code that reads it; its own setter is this one store.
        unsafe { std::ptr::write_volatile((direct::base() + STOPPED) as *mut u8, u8::from(stop)) };
    }
}

/// The first update of each jump pushes the player up, and on a little faster.
fn super_jump(s: &mut State, c: &Ctx) {
    let was = std::mem::replace(&mut s.in_the_air, truthy(on(P::IsJumping, c.ped, &[])));
    if s.in_the_air
        && !was
        && let Some(v) = velocity(c.ped)
    {
        moves(c.ped, [v[0] * 1.5, v[1] * 1.5, JUMP_UP]);
    }
}

/// Each update, as long as anything is on or asked for.
pub(super) fn frame(t: &mut Thread, c: &Ctx, now: Instant) {
    let mut s = std::mem::take(&mut t.pandik);
    let want = if super::locked() { 0 } else { ON.load(Relaxed) };
    for asked in std::mem::take(&mut *lock(&ASKED)) {
        let said = match asked {
            Ask::Once(id) => run(&mut s, t, c, id),
            Ask::Go(to) => arrive(&mut s, t, c, to, now),
            Ask::Become(model) => wants_model(&mut s, model, now),
            Ask::Look(models) => {
                *lock(&THERE) = models.into_iter().map(|m| (m, is_person(m))).collect();
                ""
            }
        };
        if !said.is_empty() {
            note(said.to_owned());
        }
    }
    let anew = s.sticky_at.is_none_or(|at| now >= at + super::STICKY);
    if anew {
        s.sticky_at = Some(now);
    }
    for (i, (id, _)) in ITEMS.iter().enumerate().filter(|(_, item)| item.1 == Kind::Switch) {
        match (want >> i & 1 == 1, s.done >> i & 1 == 1) {
            (true, before) => apply(id, c, anew || !before),
            (false, true) => restore(id, c),
            _ => {}
        }
    }
    if want & bit("super_jump") != 0 {
        super_jump(&mut s, c);
    }
    s.done = want;
    let speed = if super::locked() { 0 } else { PICKS[0].load(Relaxed) };
    if speed != s.speed {
        s.speed = speed;
        do_(P::TimeScale, &[f(SPEEDS[speed % SPEEDS.len()])]);
    }
    arrives(&mut s, t, c, now);
    model_step(&mut s, c, now);
    if watched() && s.looked_at.is_none_or(|at| now >= at + Duration::from_millis(400)) {
        s.looked_at = Some(now);
        *lock(&STATUS) = Some(stands(c));
    }
    t.pandik = s;
}

/// Does one thing once; what is said of it.
fn run(s: &mut State, t: &mut Thread, c: &Ctx, id: &str) -> &'static str {
    const NOT: &str = "trainer.done.not_done";
    const WENT: &str = "trainer.done.teleported";
    let said = |did: Option<[u64; 4]>, said: &'static str| if did.is_some() { said } else { "trainer.done.not_matched" };
    let e = c.carried();
    match id {
        "armour" => said(on(P::Armour, c.ped, &[100]), "pandik.done.armour"),
        "drunk" => said(on(P::Drunkness, c.ped, &[1, f(1.0)]), "pandik.done.drunk"),
        "clean_up" => {
            on(P::ClearDirt, c.ped, &[]);
            ent(N::ClearPedWetness, c.ped, &[]);
            said(on(P::ClearBlood, c.ped, &[]), "pandik.done.clean")
        }
        "max_ammo" => said(on(P::RefillAmmo, c.ped, &[]), "pandik.done.ammo"),
        "no_trains" => said(do_(P::DeleteTrains, &[]), "pandik.done.trains"),
        "lightning" => said(do_(P::Lightning, &[]), "pandik.done.lightning"),
        "explode_look" => {
            let (Some(rot), Some(here)) = (more::cam_rot(), more::coords(c.ped)) else { return NOT };
            let p = v3(ahead(here, rot[0], rot[2], BLINK, 1.0));
            said(call(N::AddExplosion, &[p[0], p[1], 0, f(1.0), 1, 0, f(1.0)]), "pandik.done.explosion")
        }
        "top_speed" | "vehicle_jump" | "last_vehicle" | "explode_vehicle" => {
            let Some(v) = vehicle(c) else { return "pandik.done.no_last_vehicle" };
            match id {
                "top_speed" => said(on(P::TopSpeed, v, &[f(1.5)]), "trainer.done.vehicle"),
                "explode_vehicle" => said(on(P::ExplodeVehicle, v, &[1, 0, 0, 0]), "pandik.done.explosion"),
                "vehicle_jump" => {
                    let run = velocity(v).unwrap_or_default();
                    moves(v, [run[0], run[1], run[2].max(0.0) + VEHICLE_UP]);
                    "trainer.done.vehicle"
                }
                _ if c.veh.is_some() => "trainer.done.in_vehicle",
                _ => {
                    t.back = more::coords(c.ped);
                    // (The seat -1 is the driver's.)
                    said(call(N::SetPedIntoVehicle, &[c.ped[0], c.ped[1], v[0], v[1], u64::MAX]), "pandik.done.in_last_vehicle")
                }
            }
        }
        "hour_on" | "hour_back" => {
            let Some([h, m, sec]) = clock() else { return "trainer.done.not_matched" };
            let h = (h + if id == "hour_on" { 1 } else { 23 }) % 24;
            said(call(N::SetClockTime, &[h.into(), m.into(), sec.into(), 0]), "pandik.done.clock")
        }
        "blink" | "lift_10" | "lift_50" | "save_slot" if more::coords(e).is_none() => NOT,
        "blink" => {
            let (Some(rot), Some(here)) = (more::cam_rot(), more::coords(e)) else { return NOT };
            let to = ahead(here, 0.0, rot[2], BLINK, 0.5);
            // (On the ground there, up a slope or down one.)
            let ground = ground_below([to[0], to[1], to[2] + 12.0]).filter(|z| (z - here[2]).abs() < 14.0);
            t.back = Some(here);
            super::put(e, [to[0], to[1], ground.map_or(to[2], |z| z + rise(c))]);
            WENT
        }
        "lift_10" | "lift_50" => {
            let Some([x, y, z]) = more::coords(e) else { return NOT };
            t.back = Some([x, y, z]);
            super::put(e, [x, y, z + if id == "lift_10" { 10.0 } else { 50.0 }]);
            WENT
        }
        "save_slot" => {
            lock(&KEPT)[PICKS[1].load(Relaxed) % SLOTS] = more::coords(e);
            KEPT_ANEW.store(true, Relaxed);
            "trainer.done.position_saved"
        }
        "go_slot" => {
            let to = lock(&KEPT)[PICKS[1].load(Relaxed) % SLOTS];
            to.map_or("trainer.done.no_saved_position", |to| arrive(s, t, c, to, Instant::now()))
        }
        "nearest_person" => match nearest_person() {
            Some(model) => {
                LAST_PERSON.store(model, Relaxed);
                wants_model(s, model, Instant::now())
            }
            None => "pandik.done.nobody",
        },
        "own_looks" => match OWN.load(Relaxed) {
            0 => "pandik.done.own_already",
            own => wants_model(s, own, Instant::now()),
        },
        _ => NOT,
    }
}

/// So far from `here` where the camera looks (`pitch` and `yaw` in radians, a yaw of 0 faces +y), `up` metres above that.
fn ahead(here: [f32; 3], pitch: f32, yaw: f32, by: f32, up: f32) -> [f32; 3] {
    [here[0] - yaw.sin() * pitch.cos() * by, here[1] + yaw.cos() * pitch.cos() * by, here[2] + pitch.sin() * by + up]
}

/// How far above the ground the player's own place is, or their vehicle's.
fn rise(c: &Ctx) -> f32 {
    if c.veh.is_some() { 1.5 } else { 1.0 }
}

/// The first ground under a place, once it is loaded.
fn ground_below(at: [f32; 3]) -> Option<f32> {
    let p = v3(at);
    let mut z = 0u64;
    let mut normal = [0u64; 4];
    let hit = truthy(call(N::GetGroundZAndNormal, &[p[0], p[1], &raw mut z as u64, normal.as_mut_ptr() as u64]));
    let z = f32::from_bits(z as u32);
    (hit && z.is_finite()).then_some(z)
}

/// Sets out for a place whose height is known (indoors too, where the first ground from above would be the roof).
fn arrive(s: &mut State, t: &mut Thread, c: &Ctx, at: [f32; 3], now: Instant) -> &'static str {
    if t.landing.is_some() || s.arrival.is_some() {
        return "trainer.done.still_teleporting";
    }
    let e = c.carried();
    let Some(here) = more::coords(e) else { return "trainer.done.not_done" };
    t.back = Some(here);
    ent(N::FreezeEntityPosition, e, &[1]);
    s.arrival = Some(Arrival { e, car: c.veh.is_some(), at, began: now });
    "trainer.done.teleporting"
}

fn arrives(s: &mut State, t: &mut Thread, c: &Ctx, now: Instant) {
    let Some(a) = &s.arrival else { return };
    let [x, y, z] = a.at;
    let p = v3(a.at);
    call(N::RequestCollisionAtCoord, &[p[0], p[1]]);
    super::put(a.e, [x, y, z + 0.5]);
    let gone = now.duration_since(a.began);
    if gone < ARRIVES[0] {
        return;
    }
    let ground = ground_below([x, y, z + 1.5]).filter(|g| z - g < 5.0);
    if ground.is_none() && gone < ARRIVES[1] {
        return;
    }
    let (e, car) = (a.e, a.car);
    s.arrival = None;
    match ground {
        Some(g) => super::put(e, [x, y, g + if car { 1.5 } else { 1.0 }]),
        None => {
            // No ground came at that height: down from above, as to a mark on the map.
            let back = t.back;
            note(start_landing(t, c, x, y).to_owned());
            t.back = back;
            return;
        }
    }
    ent(N::FreezeEntityPosition, e, &[0]);
    moves(e, [0.0; 3]);
    if car {
        ent(N::SetVehicleOnGroundProperly, e, &[0, 0, 0]);
    }
    note("trainer.done.teleported".to_owned());
}

fn is_person(model: u64) -> bool {
    model != 0 && truthy(do_(P::IsModelThere, &[model])) && truthy(do_(P::IsModelAPed, &[model]))
}

fn wants_model(s: &mut State, model: u64, now: Instant) -> &'static str {
    if s.model.is_some() {
        return "pandik.done.model_loading";
    }
    if !is_person(model) {
        return "pandik.done.no_person";
    }
    if do_(P::RequestModel, &[model, 0]).is_none() {
        return "trainer.done.not_matched";
    }
    s.model = Some((model, now + Duration::from_secs(20)));
    "pandik.done.model_loading"
}

/// The player becomes the one asked for, once that model is loaded.
fn model_step(s: &mut State, c: &Ctx, now: Instant) {
    let Some((model, until)) = s.model else { return };
    if !truthy(do_(P::HasModelLoaded, &[model])) {
        if now >= until {
            s.model = None;
            note("pandik.done.model_late".to_owned());
        }
        return;
    }
    s.model = None;
    let own = on(P::EntityModel, c.ped, &[]).map_or(0, |r| r[0]);
    do_(P::SetPlayerModel, &[c.player & 0xFFFF_FFFF, model, 0]);
    do_(P::ModelNoLongerNeeded, &[model]);
    if OWN.load(Relaxed) == 0 {
        OWN.store(own, Relaxed);
    } else if OWN.load(Relaxed) == model {
        OWN.store(0, Relaxed);
    }
    // (The new body knows nothing of what is on: it is told in the next update.)
    s.sticky_at = None;
    note("pandik.done.became".to_owned());
}

/// The model of the person nearest to the player.
fn nearest_person() -> Option<u64> {
    const AT: usize = 0x70;
    const PERSON: u8 = 3;
    let read_at = |at: usize| direct::read::<[f32; 3]>(at + AT);
    let me = direct::player()?;
    let here = read_at(me)?;
    let pool = direct::read::<usize>(direct::base() + PED_POOL).filter(|&p| direct::plausible(p))?;
    let storage = direct::read::<usize>(pool).filter(|&p| direct::plausible(p))?;
    let [size, count] = direct::read::<[u32; 2]>(pool + 8)?.map(|n| n as usize);
    let taken = direct::read::<usize>(pool + 0x28).filter(|&p| p >= 0x1_0000)?;
    let mask = direct::read::<u32>(pool + 0x30)?;
    if !(0x80..=0x4_0000).contains(&size) || mask == 0 {
        return None;
    }
    let mut best: Option<(f32, u64)> = None;
    for i in 0..count.min(4096) {
        let ped = storage + i * size;
        if direct::read::<u32>(taken + i * 4).is_none_or(|flags| flags & mask != mask) || ped == me || direct::read::<u8>(ped + 0x30) != Some(PERSON) {
            continue;
        }
        let Some(p) = read_at(ped) else { continue };
        let far = (0..3).map(|k| (p[k] - here[k]).powi(2)).sum::<f32>().sqrt();
        if !far.is_finite() || far > NEAREST || best.is_some_and(|b| b.0 <= far) {
            continue;
        }
        let model = direct::read::<usize>(ped + 0x20).and_then(|info| direct::read::<u64>(info + 0x60));
        if let Some(model) = model.filter(|&m| m != 0) {
            best = Some((far, model));
        }
    }
    best.map(|b| b.1)
}

// ---- Places and people ------------------------------------------------------------------------------------------------------------------

pub(crate) const CITIES: &[(&str, [f32; 3])] = &[
    ("Vice City", [-701.0, 1130.7, 3.2]),
    ("Vice Beach", [1711.3, 1502.9, 5.1]),
    ("Leonida Keys", [-2888.6, -6388.4, 4.8]),
    ("Grassrivers", [-4901.0, -2512.8, 2.8]),
    ("Ambrosia", [-2878.4, 4182.5, 23.7]),
    ("Port Gellhorn", [-6348.0, 3608.4, 8.1]),
    ("Mount Kalaga", [-4023.0, 7205.6, 65.7]),
];

/// Lists of places: their names here, and the lines of CptnTrainer's files (`{"name":..,"x":..,"y":..,"z":..},`).
const LISTS: [(&str, &str); 5] = [
    ("unique_vehicles", include_str!("places/uniquevehicle.txt")),
    ("shops", include_str!("places/easyvicecityshop.txt")),
    ("easter_eggs", include_str!("places/eastereggs.txt")),
    ("cards", include_str!("places/card.txt")),
    ("waink", include_str!("places/wand.txt")),
];
pub(crate) const PLACE_LISTS: usize = LISTS.len();

pub(crate) fn list_name(l: usize) -> &'static str {
    LISTS[l].0
}

fn parsed(text: &'static str) -> impl Iterator<Item = (&'static str, [f32; 3])> {
    text.lines().filter_map(|line| {
        let field = |key: &str| {
            let rest = &line[line.find(&format!("\"{key}\":"))? + key.len() + 3..];
            Some(rest[..rest.find([',', '}']).unwrap_or(rest.len())].trim().trim_matches('"'))
        };
        let number = |key: &str| field(key)?.parse::<f32>().ok().filter(|v| v.is_finite());
        Some((field("name")?, [number("x")?, number("y")?, number("z")?]))
    })
}

/// The places of a list; those of the same name are numbered.
pub(crate) fn places(l: usize) -> &'static [(String, [f32; 3])] {
    static ALL: OnceLock<Vec<Vec<(String, [f32; 3])>>> = OnceLock::new();
    let numbered = |text| {
        let list: Vec<_> = parsed(text).collect();
        let mut so_far = std::collections::HashMap::<&str, usize>::new();
        let named = list.iter().map(|(name, at)| {
            let n = so_far.entry(name).or_default();
            *n += 1;
            let shown = if *name == "waink_locations" { "WAiNK" } else { name };
            (if list.iter().filter(|p| p.0 == *name).count() > 1 { format!("{shown} {n}") } else { shown.to_owned() }, *at)
        });
        named.collect()
    };
    &ALL.get_or_init(|| LISTS.iter().map(|l| numbered(l.1)).collect())[l]
}

/// Names of people's models that are tried; the game says which it has.
pub(crate) const PEOPLE: &[&str] = &[
    "player_jason", "player_lucia", "jason", "lucia", "ig_jason", "ig_lucia", "cs_jason", "cs_lucia", "chester", "ig_chester", "shanese", "ig_shanese", "vicki", "ig_vicki", "boobie", "ig_boobie", "dre_quan",
    "ig_dre_quan", "bae_luxe", "ig_bae_luxe", "raul", "ig_raul", "cal", "ig_cal", "brian", "ig_brian", "jason_duval", "lucia_caminos", "niko", "niko_bellic", "nikobellic", "ig_niko", "player_niko",
];

/// The people of a text, a line for each: a model's name, or `0x<key> <name>`; `;` and `#` begin a remark.
pub(crate) fn people_of(text: &str) -> Vec<(String, u64)> {
    let lines = text.trim_start_matches('\u{FEFF}').lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with([';', '#']));
    let one = |line: &str| {
        let (first, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match first.strip_prefix("0x").and_then(|h| u64::from_str_radix(h, 16).ok()) {
            Some(key) => (if rest.trim().is_empty() { first.to_owned() } else { rest.trim().to_owned() }, key),
            None => (line.to_owned(), model_key(line)),
        }
    };
    lines.map(one).collect()
}

/// What the title calls a model: the low half of the 128 bits of MurmurHash3 (x64, seed 0) of its name in small letters.
pub(crate) fn model_key(name: &str) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    fn fmix(mut k: u64) -> u64 {
        k ^= k >> 33;
        k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
        k ^= k >> 33;
        k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ (k >> 33)
    }
    let data = name.to_ascii_lowercase().into_bytes();
    let mix1 = |k: u64| k.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
    let mix2 = |k: u64| k.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
    let word = |bytes: &[u8]| bytes.iter().rev().fold(0u64, |v, &b| v << 8 | u64::from(b));
    let (mut h1, mut h2) = (0u64, 0u64);
    let blocks = data.chunks_exact(16);
    let tail = blocks.remainder();
    for block in blocks {
        h1 ^= mix1(word(&block[..8]));
        h1 = h1.rotate_left(27).wrapping_add(h2).wrapping_mul(5).wrapping_add(0x52dc_e729);
        h2 ^= mix2(word(&block[8..]));
        h2 = h2.rotate_left(31).wrapping_add(h1).wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    if tail.len() > 8 {
        h2 ^= mix2(word(&tail[8..]));
    }
    if !tail.is_empty() {
        h1 ^= mix1(word(&tail[..tail.len().min(8)]));
    }
    h1 ^= data.len() as u64;
    h2 ^= data.len() as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix(h1);
    h2 = fmix(h2);
    h1.wrapping_add(h2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_have_names_of_their_own() {
        assert!(ITEMS.len() <= 32);
        for (i, (id, _)) in ITEMS.iter().enumerate() {
            assert_eq!(index(id), Some(i), "{id}");
            assert!(crate::trainer::action_index(id).is_none(), "{id} is an option of the trainer's");
        }
        assert_eq!(TABLE.iter().map(|n| n.hash).collect::<std::collections::HashSet<_>>().len(), TABLE.len());
    }

    #[test]
    fn all_places_are_read() {
        let counts: Vec<_> = (0..PLACE_LISTS).map(|l| places(l).len()).collect();
        assert_eq!(counts, [28, 6, 28, 479, 108]);
        for l in 0..PLACE_LISTS {
            let names: std::collections::HashSet<_> = places(l).iter().map(|p| &p.0).collect();
            assert_eq!(names.len(), places(l).len(), "each has its own name");
        }
    }

    #[test]
    fn a_blink_goes_where_the_camera_looks() {
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3);
        let quarter = std::f32::consts::FRAC_PI_2;
        assert!(near(ahead([1.0, 2.0, 3.0], 0.0, 0.0, 10.0, 0.0), [1.0, 12.0, 3.0]));
        assert!(near(ahead([1.0, 2.0, 3.0], 0.0, quarter, 10.0, 0.5), [-9.0, 2.0, 3.5]));
        assert!(near(ahead([1.0, 2.0, 3.0], quarter, 1.0, 10.0, 0.0), [1.0, 2.0, 13.0]));
    }

    #[test]
    fn kept_places_come_back_from_their_file() {
        keep_from("2 1.5 -2 30\r\nnonsense\r\n9 1 1 1\r\n");
        assert_eq!(kept(), [None, Some([1.5, -2.0, 30.0]), None]);
        assert_eq!(kept_text(), "2 1.5 -2 30\r\n");
        *lock(&KEPT) = [None; SLOTS];
    }

    #[test]
    fn people_are_named_or_known_by_their_key() {
        let people = people_of("\u{FEFF}; a remark\r\n\r\nplayer_jason\r\n0x00000000000000FF Kisi 1\r\n0x10\r\n");
        assert_eq!(people, [("player_jason".into(), model_key("Player_Jason")), ("Kisi 1".into(), 255), ("0x10".into(), 16)]);
    }

    /// Two of the title's own list of vehicles.
    #[test]
    fn a_models_key_is_its_names_hash() {
        assert_eq!(model_key("airbus"), 0xEEBA_E6AD_3830_E800);
        assert_eq!(model_key("Sultan"), 0x17E4_7FD6_41C9_4862);
    }
}
