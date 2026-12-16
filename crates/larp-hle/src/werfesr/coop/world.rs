//! Co-op on the title's thread (`docs/werfesr-coop.md`, stages 1, 2 and 4): this player's state read and
//! sent, the other player shown.
//!
//! - **The other player on foot**: an ambient ped near this player is taken over (made a mission entity,
//!   its own events blocked, held still without collision) and put where the other player is, every update,
//!   a little ahead along their speed. No ped is created: the title's script has no `CREATE_PED` by that
//!   name in 1.0.2.1 and its async creator answers through the script machine's tasks.
//! - **The other player's vehicle**: the same model, made with the F4 menu's vehicle spawn (the title's own,
//!   ahead of this player), then found with `GET_CLOSEST_VEHICLE`, made a mission entity, held still without
//!   collision and put where the other player's vehicle is; the stand-in ped sits in its driver's seat.
//! - **Time**: the host's clock, sent now and then, set on the guest's side.
//!
//! Every native here is the scripthook-vi database's for 1.0.2.1 (cell layouts there), found in the retail
//! executable by the loader's test. Every call is checked: a failed or empty answer skips this update.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::net::{Link, Mode};
use super::wire::{PlayerState, VehicleState};
use crate::werfesr::actions::{self as act, Game, Request};

// Natives (hash; cells: scripthook-vi's database for 1.0.2.1).
/// () -> ped: 2.
const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
/// () -> ped: 2 (the other protagonist, never taken over).
const VI_GET_SECONDARY_PLAYER_PED: u64 = 0xDA47_D31E_9BE2_9968;
/// () -> vehicle: 2.
const GET_PLAYERS_LAST_VEHICLE: u64 = 0xF4F4_E615_D069_188D;
/// (entity: 2, alive) -> place: 2.
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
/// (entity: 2) -> float.
const GET_ENTITY_HEADING: u64 = 0x91D0_AAF8_3DCF_226A;
/// (entity: 2, order) -> rotation: 2.
const GET_ENTITY_ROTATION: u64 = 0x3CD3_4B70_1F63_5079;
/// (entity: 2) -> model key.
const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
/// (ped: 2, b1, b2, at get in) -> bool.
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
/// (entity: 2) -> bool.
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
/// (place: 2, radius, p4, p5, out ped: pointer, p7, p8, p9, ped type) -> found.
const GET_CLOSEST_PED: u64 = 0x5880_7E9B_3CC5_4789;
/// (place: 2, radius, model, flags) -> vehicle: 2.
const GET_CLOSEST_VEHICLE: u64 = 0xC9BA_E7E4_AD0B_A2FC;
/// (entity: 2, script host, grab from another script).
const SET_ENTITY_AS_MISSION_ENTITY: u64 = 0xF7D1_A791_23E6_3D77;
/// (ped: 2, on).
const SET_BLOCKING_OF_NON_TEMPORARY_EVENTS: u64 = 0x9268_240B_6075_56B2;
/// (entity: 2, on).
const SET_ENTITY_INVINCIBLE: u64 = 0x3BD9_0347_5A3C_78C9;
/// (ped: 2, on).
const SET_PED_CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F;
/// (ped: 2, p1, reset crouch).
const CLEAR_PED_TASKS_IMMEDIATELY: u64 = 0x834C_DF67_555C_B075;
/// (entity: 2, on).
const FREEZE_ENTITY_POSITION: u64 = 0x294E_68AB_8261_0485;
/// (entity: 2, on, keep physics).
const SET_ENTITY_COMPLETELY_DISABLE_COLLISION: u64 = 0xB7EC_78A5_1FA7_F137;
/// (entity: 2, place: 2, x, y, z, clear area, f6).
const SET_ENTITY_COORDS: u64 = 0xF9F5_FD94_F97B_C258;
/// (entity: 2, heading).
const SET_ENTITY_HEADING: u64 = 0xBA3B_9AE4_30D4_63F9;
/// (entity: 2, rotation: 2, order, p5).
const SET_ENTITY_ROTATION: u64 = 0x0121_BBE1_6337_CEB2;
/// (ped: 2, vehicle: 2, seat).
const SET_PED_INTO_VEHICLE: u64 = 0x61E3_F9C2_08A4_F29D;
/// (model) -> bool.
const IS_MODEL_A_VEHICLE: u64 = 0xD218_24F5_CAB0_9D98;
/// (model) -> bool.
const IS_MODEL_IN_CDIMAGE: u64 = 0x8E93_0071_290C_4928;
/// () -> int, three of them.
const GET_CLOCK_HOURS: u64 = 0x3D4E_6E66_37D3_0DF7;
const GET_CLOCK_MINUTES: u64 = 0x47DC_2440_B1E9_DDCE;
/// TASK_GO_TO_COORD_ANY_MEANS (ped: 2, place: 2, move blend ratio, vehicle: 2, keep moving, walking style, p8).
const TASK_GO_TO_COORD_ANY_MEANS: u64 = 0x8705_C177_A43B_B734;
/// SET_PED_DESIRED_HEADING (ped: 2, heading).
const SET_PED_DESIRED_HEADING: u64 = 0xD557_018F_55A5_8131;
/// SET_PED_KEEP_TASK (ped: 2, toggle).
const SET_PED_KEEP_TASK: u64 = 0xF043_FD10_68E2_C789;

/// Every native this module calls (for the loader's retail test and the menu's readiness).
pub const NATIVES: &[u64] = &[
    PLAYER_PED_ID,
    VI_GET_SECONDARY_PLAYER_PED,
    GET_PLAYERS_LAST_VEHICLE,
    GET_ENTITY_COORDS,
    GET_ENTITY_HEADING,
    GET_ENTITY_ROTATION,
    GET_ENTITY_MODEL,
    IS_PED_IN_ANY_VEHICLE,
    DOES_ENTITY_EXIST,
    GET_CLOSEST_PED,
    GET_CLOSEST_VEHICLE,
    SET_ENTITY_AS_MISSION_ENTITY,
    SET_BLOCKING_OF_NON_TEMPORARY_EVENTS,
    SET_ENTITY_INVINCIBLE,
    SET_PED_CAN_RAGDOLL,
    CLEAR_PED_TASKS_IMMEDIATELY,
    FREEZE_ENTITY_POSITION,
    SET_ENTITY_COMPLETELY_DISABLE_COLLISION,
    SET_ENTITY_COORDS,
    SET_ENTITY_HEADING,
    SET_ENTITY_ROTATION,
    SET_PED_INTO_VEHICLE,
    IS_MODEL_A_VEHICLE,
    IS_MODEL_IN_CDIMAGE,
    GET_CLOCK_HOURS,
    GET_CLOCK_MINUTES,
    TASK_GO_TO_COORD_ANY_MEANS,
    SET_PED_DESIRED_HEADING,
    SET_PED_KEEP_TASK,
];

/// How often this player's state goes out.
const SEND_EVERY: Duration = Duration::from_millis(50);
/// How often the host's clock goes out.
const CLOCK_EVERY: Duration = Duration::from_secs(10);
/// How far behind the other player's newest state they are shown: enough for the next one to have come,
/// so they move between two real states (`net::interpolate`).
const SHOW_BEHIND: Duration = Duration::from_millis(100);
/// How often a line about co-op goes to the log.
const REPORT_EVERY: Duration = Duration::from_secs(10);
/// How far around this player an ambient ped is looked for, and how often.
const PED_RADIUS: f32 = 60.0;
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// A vehicle spawn asked: how long to look for it, how far around this player, and how often to ask again.
const SPAWN_LOOK_FOR: Duration = Duration::from_secs(4);
const SPAWN_RADIUS: f32 = 30.0;
const SPAWN_AGAIN_AFTER: Duration = Duration::from_secs(6);
/// The stand-in on foot walks (`LARP_COOP_WALK`, on unless 0): the game's own walk to where the other
/// player is, asked again every [`WALK_EVERY`] (asked every frame it fights the ped's own walk and
/// twitches in place; gta6-coop's finding, MIT), put there at once when farther than [`WALK_JUMP_M`].
/// Off: held still without collision and placed each frame (it slides, legs still).
const WALK_EVERY: Duration = Duration::from_millis(250);
const WALK_JUMP_M: f32 = 20.0;
/// Nearer than this and slower than [`STAND_SPEED`]: it stands, turned the other player's way.
const WALK_NEAR_M: f32 = 1.2;
const STAND_SPEED: f32 = 0.4;
fn walk_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_COOP_WALK").map_or(true, |v| v.trim() != "0"))
}
/// The game's move blend ratio for a speed in metres a second: 1 walks, 2 runs, 3 sprints.
fn blend_for(speed: f32) -> f32 {
    if speed < 2.6 { 1.0 } else if speed < 5.8 { 2.0 } else { 3.0 }
}

/// Rotation order the title's scripts use (z last).
const ORDER: u64 = 2;

type Ref = [u64; 2];

/// A place as the natives take it: (x | y << 32, z).
fn packed(p: [f32; 3]) -> Ref {
    [u64::from(p[0].to_bits()) | u64::from(p[1].to_bits()) << 32, u64::from(p[2].to_bits())]
}

/// A place (or rotation) as the natives give it back, if it is one.
fn unpacked(r: [u64; 4]) -> Option<[f32; 3]> {
    let p = [r[0] as u32, (r[0] >> 32) as u32, r[1] as u32].map(f32::from_bits);
    p.iter().all(|c| c.is_finite() && c.abs() < 1.0e6).then_some(p)
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}


/// The other player's vehicle on this side: its model and reference.
struct Car {
    model: u64,
    it: Ref,
}

/// A vehicle spawn asked for the other player's vehicle.
struct Spawning {
    model: u64,
    asked: Instant,
}

struct State {
    link: Link,
    /// This player's place at the last send, to send a speed.
    last_place: Option<([f32; 3], Instant)>,
    last_send: Option<Instant>,
    last_clock: Option<Instant>,
    /// The stand-in ped, and when one was last looked for.
    avatar: Option<Ref>,
    last_look: Option<Instant>,
    car: Option<Car>,
    /// Whether the stand-in sits in the vehicle's stand-in (let go of its hold while it does).
    seated: bool,
    /// When the stand-in was last asked to walk ([`WALK_EVERY`]).
    last_walk: Option<Instant>,
    spawning: Option<Spawning>,
    /// When the last spawn was asked (any model), so one is asked at most every [`SPAWN_AGAIN_AFTER`].
    last_spawn: Option<Instant>,
    /// What was said last in the log, so a state is said once.
    said: String,
    /// When the last report went to the log.
    last_report: Option<Instant>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// Set once opening the link failed: co-op stays off for the run.
static FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn say(s: &mut State, line: &str) {
    if s.said != line {
        line.clone_into(&mut s.said);
        tracing::info!("werfesr coop: {line}");
    }
}

/// The other player's last known place (the menu's "teleport to the other player").
pub fn remote_position() -> Option<[f32; 3]> {
    let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = guard.as_ref()?;
    s.link.latest().map(|r| r.state.vehicle.map_or(r.state.position, |v| v.position))
}

/// A line for the menu: the mode, and whether the other player is there.
pub fn status() -> String {
    let Some(mode) = super::mode() else { return "kapali (options.ini coop)".into() };
    if FAILED.load(std::sync::atomic::Ordering::Relaxed) {
        return "baglanti acilamadi (logda)".into();
    }
    let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let what = match mode {
        Mode::Echo => "echo testi".to_owned(),
        Mode::Host { port } => format!("host, port {port}"),
        Mode::Join { host, port } => format!("katil {host}:{port}"),
    };
    match guard.as_ref() {
        None => format!("{what}: oyun bekleniyor"),
        Some(s) if s.link.connected() => format!("{what}: bagli"),
        Some(_) => format!("{what}: arkadas bekleniyor"),
    }
}

/// One update of co-op, on the title's thread (`super::super::actions`), when `LARP_COOP` names a mode.
///
/// # Safety
/// On the title's thread, from the deferred call.
pub(in crate::werfesr) unsafe fn step(game: &Game) {
    use std::sync::atomic::Ordering;
    if FAILED.load(Ordering::Relaxed) {
        return;
    }
    let Some(mode) = super::mode() else { return };
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        match Link::open(mode.clone()) {
            Ok(link) => {
                tracing::info!(?mode, "werfesr coop: link open");
                *guard = Some(State {
                    link,
                    last_place: None,
                    last_send: None,
                    last_clock: None,
                    avatar: None,
                    last_look: None,
                    car: None,
                    seated: false,
                    last_walk: None,
                    spawning: None,
                    last_spawn: None,
                    said: String::new(),
                    last_report: None,
                });
            }
            Err(e) => {
                tracing::warn!(?mode, "werfesr coop: the link could not be opened ({e}); co-op off for this run");
                FAILED.store(true, Ordering::Relaxed);
                return;
            }
        }
    }
    let Some(s) = guard.as_mut() else { return };
    // SAFETY: forwarded.
    unsafe {
        send_mine(game, s);
        show_theirs(game, s);
    }
    report(s);
}

/// Now and then a line for the log: the link, the counts, the stand-ins, how far the other player is.
fn report(s: &mut State) {
    let now = Instant::now();
    if s.last_report.is_some_and(|t| now.duration_since(t) < REPORT_EVERY) {
        return;
    }
    s.last_report = Some(now);
    let (sent, received) = s.link.counts();
    let mine = s.last_place.map(|(p, _)| p);
    let theirs = s.link.latest().map(|r| r.state.vehicle.map_or(r.state.position, |v| v.position));
    let apart = mine.zip(theirs).map(|(a, b)| format!("{:.0} m", distance(a, b)));
    tracing::info!(
        mode = ?s.link.mode(),
        connected = s.link.connected(),
        peer = ?s.link.peer(),
        sent,
        received,
        stand_in = s.avatar.is_some(),
        vehicle = s.car.as_ref().map(|c| format!("{:#018x}", c.model)),
        seated = s.seated,
        apart = apart.as_deref().unwrap_or("-"),
        "werfesr coop: report"
    );
}

/// # Safety
/// On the title's thread.
unsafe fn call(game: &Game, hash: u64, args: &[u64]) -> Option<[u64; 4]> {
    // SAFETY: forwarded; each caller passes the native's cells.
    unsafe { game.native(hash, args) }.ok()
}

/// A reference the title gave, if it is one.
fn reference(r: [u64; 4]) -> Option<Ref> {
    (r[0] != 0).then_some([r[0], r[1]])
}

/// # Safety
/// On the title's thread.
unsafe fn exists(game: &Game, it: Ref) -> bool {
    // SAFETY: DOES_ENTITY_EXIST (entity: 2).
    unsafe { call(game, DOES_ENTITY_EXIST, &it) }.is_some_and(|r| r[0] as u32 != 0)
}

/// # Safety
/// On the title's thread.
unsafe fn place_of(game: &Game, it: Ref) -> Option<[f32; 3]> {
    // SAFETY: GET_ENTITY_COORDS (entity: 2, alive).
    unsafe { call(game, GET_ENTITY_COORDS, &[it[0], it[1], 1]) }.and_then(unpacked)
}

/// This player's state, sent [`SEND_EVERY`] (and the clock, by the host).
///
/// # Safety
/// On the title's thread.
unsafe fn send_mine(game: &Game, s: &mut State) {
    let now = Instant::now();
    if s.last_send.is_some_and(|t| now.duration_since(t) < SEND_EVERY) {
        return;
    }
    // SAFETY: the natives with their cells (see the constants).
    let Some(me) = (unsafe { call(game, PLAYER_PED_ID, &[]) }).and_then(reference) else { return };
    let Some(position) = (unsafe { place_of(game, me) }) else { return };
    let heading = unsafe { call(game, GET_ENTITY_HEADING, &me) }.map_or(0.0, |r| f32::from_bits(r[0] as u32));
    let model = unsafe { call(game, GET_ENTITY_MODEL, &me) }.map_or(0, |r| r[0]);
    let velocity = match s.last_place {
        Some((was, at)) if now.duration_since(at) > Duration::from_millis(1) => {
            let dt = now.duration_since(at).as_secs_f32();
            let v: [f32; 3] = std::array::from_fn(|i| (position[i] - was[i]) / dt);
            // A teleport is no speed.
            if v.iter().all(|c| c.abs() < 120.0) { v } else { [0.0; 3] }
        }
        _ => [0.0; 3],
    };
    s.last_place = Some((position, now));
    let inside = unsafe { call(game, IS_PED_IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0]) }.is_some_and(|r| r[0] as u32 != 0);
    let vehicle = if inside {
        unsafe { vehicle_state(game, s, velocity) }
    } else {
        None
    };
    s.link.send(PlayerState { position, heading: if heading.is_finite() { heading } else { 0.0 }, velocity, model, vehicle });
    s.last_send = Some(now);
    if matches!(s.link.mode(), Mode::Host { .. }) && s.link.connected() && s.last_clock.is_none_or(|t| now.duration_since(t) >= CLOCK_EVERY) {
        let hour = unsafe { call(game, GET_CLOCK_HOURS, &[]) }.map(|r| r[0] as u32);
        let minute = unsafe { call(game, GET_CLOCK_MINUTES, &[]) }.map(|r| r[0] as u32);
        if let (Some(hour), Some(minute)) = (hour, minute)
            && hour < 24
            && minute < 60
        {
            s.link.send_clock(hour as u8, minute as u8);
        }
        s.last_clock = Some(now);
    }
}

/// The vehicle this player is in (never the other player's stand-in).
///
/// # Safety
/// On the title's thread.
unsafe fn vehicle_state(game: &Game, s: &State, velocity: [f32; 3]) -> Option<VehicleState> {
    // SAFETY: the natives with their cells.
    let v = unsafe { call(game, GET_PLAYERS_LAST_VEHICLE, &[]) }.and_then(reference)?;
    if s.car.as_ref().is_some_and(|c| c.it == v) {
        return None;
    }
    let model = unsafe { call(game, GET_ENTITY_MODEL, &v) }?[0];
    let position = unsafe { place_of(game, v) }?;
    let rotation = unsafe { call(game, GET_ENTITY_ROTATION, &[v[0], v[1], ORDER]) }.and_then(unpacked)?;
    (model != 0).then_some(VehicleState { model, position, rotation, velocity })
}

/// The other player shown: their stand-in ped where they are, in their vehicle when they are in one.
///
/// # Safety
/// On the title's thread.
unsafe fn show_theirs(game: &Game, s: &mut State) {
    if let Some((hour, minute)) = s.link.take_clock() {
        act::ask(Request::Time { hour: i32::from(hour), minute: i32::from(minute), second: 0 });
    }
    let Some(remote) = s.link.sample(SHOW_BEHIND) else {
        if s.avatar.is_some() || s.car.is_some() {
            say(s, "arkadas gitti: yerine gecenler birakildi");
            // SAFETY: forwarded.
            unsafe { let_go(game, s) };
        }
        return;
    };
    // SAFETY: forwarded.
    let Some(avatar) = (unsafe { avatar(game, s) }) else { return };
    match remote.vehicle {
        Some(v) => {
            // SAFETY: forwarded.
            unsafe { show_vehicle(game, s, avatar, &v) };
        }
        None if walk_on() => {
            // SAFETY: forwarded.
            unsafe { walk(game, s, avatar, &remote) };
        }
        None => {
            let to = remote.position;
            // SAFETY: the natives with their cells (an entity's place set; it leaves a vehicle it sits in).
            unsafe {
                let p = packed(to);
                call(game, SET_ENTITY_COORDS, &[avatar[0], avatar[1], p[0], p[1], 0, 0, 0, 0, 0]);
                call(game, SET_ENTITY_HEADING, &[avatar[0], avatar[1], u64::from(remote.heading.to_bits())]);
                if s.seated {
                    // Out of the vehicle: held still without collision again.
                    s.seated = false;
                    call(game, FREEZE_ENTITY_POSITION, &[avatar[0], avatar[1], 1]);
                    call(game, SET_ENTITY_COMPLETELY_DISABLE_COLLISION, &[avatar[0], avatar[1], 1, 0]);
                }
            }
            say(s, "arkadas yaya olarak gosteriliyor");
        }
    }
}

/// The stand-in on foot, walking (`walk_on`): far, or just out of a vehicle, it is put where the other
/// player is; nearer, the game's walk (or run, or sprint, by their speed) to a little ahead of them,
/// asked every [`WALK_EVERY`]; standing, it turns their way.
///
/// # Safety
/// On the title's thread.
unsafe fn walk(game: &Game, s: &mut State, avatar: Ref, remote: &PlayerState) {
    let to = remote.position;
    let speed = (remote.velocity[0] * remote.velocity[0] + remote.velocity[1] * remote.velocity[1]).sqrt();
    // SAFETY: forwarded.
    let here = unsafe { place_of(game, avatar) };
    let far = here.is_none_or(|h| distance(h, to) > WALK_JUMP_M);
    // SAFETY: the natives with their cells.
    unsafe {
        if s.seated || far {
            // Out of the vehicle (an entity placed leaves the vehicle it sits in), or far: put there.
            s.seated = false;
            let p = packed(to);
            call(game, SET_ENTITY_COORDS, &[avatar[0], avatar[1], p[0], p[1], 0, 0, 0, 0, 0]);
            call(game, SET_ENTITY_HEADING, &[avatar[0], avatar[1], u64::from(remote.heading.to_bits())]);
            s.last_walk = None;
            say(s, "arkadas yaya: yanina konuldu");
            return;
        }
        let now = Instant::now();
        if s.last_walk.is_some_and(|t| now.duration_since(t) < WALK_EVERY) {
            return;
        }
        s.last_walk = Some(now);
        let near = here.is_some_and(|h| distance(h, to) < WALK_NEAR_M);
        if near && speed < STAND_SPEED {
            call(game, SET_PED_DESIRED_HEADING, &[avatar[0], avatar[1], u64::from(remote.heading.to_bits())]);
            say(s, "arkadas yaya: duruyor");
            return;
        }
        // A quarter second ahead, where they will be when the next ask comes.
        let ahead = [to[0] + remote.velocity[0] * 0.25, to[1] + remote.velocity[1] * 0.25, to[2]];
        let p = packed(ahead);
        let blend = blend_for(speed);
        // TASK_GO_TO_COORD_ANY_MEANS: ped, place, move blend ratio, no vehicle (0, 0), keep moving no,
        // walking style none, p8 (gta6-coop gives 2.0).
        call(
            game,
            TASK_GO_TO_COORD_ANY_MEANS,
            &[avatar[0], avatar[1], p[0], p[1], u64::from(blend.to_bits()), 0, 0, 0, 0, u64::from(2.0f32.to_bits())],
        );
        say(s, if blend >= 2.0 { "arkadas yaya: kosuyor" } else { "arkadas yaya: yuruyor" });
    }
}

/// The stand-in ped: the one taken over, or a new one when it is gone (looked for at most every second).
///
/// # Safety
/// On the title's thread.
unsafe fn avatar(game: &Game, s: &mut State) -> Option<Ref> {
    if let Some(a) = s.avatar {
        // SAFETY: forwarded.
        if unsafe { exists(game, a) } {
            return Some(a);
        }
        s.avatar = None;
    }
    let now = Instant::now();
    if s.last_look.is_some_and(|t| now.duration_since(t) < LOOK_EVERY) {
        return None;
    }
    s.last_look = Some(now);
    // SAFETY: the natives with their cells.
    let me = unsafe { call(game, PLAYER_PED_ID, &[]) }.and_then(reference)?;
    let partner = unsafe { call(game, VI_GET_SECONDARY_PLAYER_PED, &[]) }.and_then(reference);
    let here = unsafe { place_of(game, me) }?;
    // Out: room for a reference and more, zeroed.
    let mut out = [0u64; 8];
    let p = packed(here);
    // SAFETY: GET_CLOSEST_PED (place: 2, radius, p4, p5, out pointer, p7, p8, p9, any ped type).
    let found = unsafe {
        call(game, GET_CLOSEST_PED, &[p[0], p[1], u64::from(PED_RADIUS.to_bits()), 1, 1, out.as_mut_ptr() as u64, 0, 0, 0, u64::MAX])
    }
    .is_some_and(|r| r[0] as u32 != 0);
    let it: Ref = [out[0], out[1]];
    if !found || it[0] == 0 || it == me || Some(it) == partner {
        say(s, "arkadasin yerine gececek bir yaya araniyor (yakinda yaya yok)");
        return None;
    }
    // SAFETY: the natives with their cells: the ped kept (mission entity), its own events blocked, unhurt,
    // without ragdoll, its tasks cleared, held still without collision.
    unsafe {
        call(game, SET_ENTITY_AS_MISSION_ENTITY, &[it[0], it[1], 1, 1]);
        call(game, SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &[it[0], it[1], 1]);
        call(game, SET_ENTITY_INVINCIBLE, &[it[0], it[1], 1]);
        call(game, SET_PED_CAN_RAGDOLL, &[it[0], it[1], 0]);
        call(game, CLEAR_PED_TASKS_IMMEDIATELY, &[it[0], it[1], 0, 0]);
        if walk_on() {
            // It walks (`walk`): free to move, with collision, keeping the tasks it is given.
            call(game, SET_PED_KEEP_TASK, &[it[0], it[1], 1]);
        } else {
            call(game, FREEZE_ENTITY_POSITION, &[it[0], it[1], 1]);
            call(game, SET_ENTITY_COMPLETELY_DISABLE_COLLISION, &[it[0], it[1], 1, 0]);
        }
    }
    s.last_walk = None;
    say(s, "arkadasin yerine bir yaya alindi");
    s.avatar = Some(it);
    Some(it)
}

/// The other player's vehicle: the same model where theirs is, the stand-in in its driver's seat.
///
/// # Safety
/// On the title's thread.
unsafe fn show_vehicle(game: &Game, s: &mut State, avatar: Ref, v: &VehicleState) {
    // The stand-in of another model (they changed vehicles): let go.
    if s.car.as_ref().is_some_and(|c| c.model != v.model) {
        // SAFETY: forwarded.
        unsafe { let_go_car(game, s) };
    }
    if let Some(car) = &s.car
        // SAFETY: forwarded.
        && !unsafe { exists(game, car.it) }
    {
        s.car = None;
    }
    if s.car.is_none() {
        // SAFETY: forwarded.
        unsafe { get_car(game, s, v.model) };
    }
    let Some(car) = s.car.as_ref().map(|c| c.it) else {
        // Until it is there, the stand-in stands where the vehicle is.
        let p = packed(v.position);
        // SAFETY: SET_ENTITY_COORDS with its cells.
        unsafe { call(game, SET_ENTITY_COORDS, &[avatar[0], avatar[1], p[0], p[1], 0, 0, 0, 0, 0]) };
        return;
    };
    let p = packed(v.position);
    let r = packed(v.rotation);
    // SAFETY: the natives with their cells: the vehicle placed and turned, the stand-in in the driver's seat.
    unsafe {
        call(game, SET_ENTITY_COORDS, &[car[0], car[1], p[0], p[1], 0, 0, 0, 0, 0]);
        call(game, SET_ENTITY_ROTATION, &[car[0], car[1], r[0], r[1], ORDER, 1]);
        if !s.seated {
            // A ped held still does not sit down: its hold let go first; the seat holds it then.
            call(game, FREEZE_ENTITY_POSITION, &[avatar[0], avatar[1], 0]);
            call(game, SET_ENTITY_COMPLETELY_DISABLE_COLLISION, &[avatar[0], avatar[1], 0, 0]);
            call(game, SET_PED_INTO_VEHICLE, &[avatar[0], avatar[1], car[0], car[1], u64::MAX]);
            s.seated = true;
        }
    }
    say(s, "arkadas araclada gosteriliyor");
}

/// The other player's vehicle made: the spawn asked (the title's own, ahead of this player), then the new
/// vehicle of that model looked for around this player and taken.
///
/// # Safety
/// On the title's thread.
unsafe fn get_car(game: &Game, s: &mut State, model: u64) {
    let now = Instant::now();
    if let Some(sp) = &s.spawning
        && sp.model == model
        && now.duration_since(sp.asked) < SPAWN_LOOK_FOR
    {
        // SAFETY: forwarded.
        if let Some(it) = unsafe { find_new_vehicle(game, s, model) } {
            // SAFETY: the natives with their cells: kept, unhurt, held still without collision.
            unsafe {
                call(game, SET_ENTITY_AS_MISSION_ENTITY, &[it[0], it[1], 1, 1]);
                call(game, SET_ENTITY_INVINCIBLE, &[it[0], it[1], 1]);
                call(game, FREEZE_ENTITY_POSITION, &[it[0], it[1], 1]);
                call(game, SET_ENTITY_COMPLETELY_DISABLE_COLLISION, &[it[0], it[1], 1, 0]);
            }
            s.car = Some(Car { model, it });
            s.spawning = None;
            say(s, "arkadasin araci olusturuldu");
        }
        return;
    }
    if s.last_spawn.is_some_and(|t| now.duration_since(t) < SPAWN_AGAIN_AFTER) {
        return;
    }
    // Only a vehicle model the title has.
    // SAFETY: model natives with a model key.
    let vehicle = unsafe { call(game, IS_MODEL_IN_CDIMAGE, &[model]) }.is_some_and(|r| r[0] as u32 != 0)
        && unsafe { call(game, IS_MODEL_A_VEHICLE, &[model]) }.is_some_and(|r| r[0] as u32 != 0);
    s.last_spawn = Some(now);
    if !vehicle {
        say(s, &format!("arkadasin araci ({model:#018x}) bu oyunda yok"));
        return;
    }
    act::ask(Request::Spawn(model));
    s.spawning = Some(Spawning { model, asked: now });
}

/// A vehicle of `model` near this player that is not the one this player was last in.
///
/// # Safety
/// On the title's thread.
unsafe fn find_new_vehicle(game: &Game, s: &State, model: u64) -> Option<Ref> {
    // SAFETY: the natives with their cells.
    let me = unsafe { call(game, PLAYER_PED_ID, &[]) }.and_then(reference)?;
    let mine = unsafe { call(game, GET_PLAYERS_LAST_VEHICLE, &[]) }.and_then(reference);
    let here = unsafe { place_of(game, me) }?;
    let p = packed(here);
    // Flags tried in turn: the title's own filters are not known for 1.0.2.1; the model is checked below.
    for flags in [0u64, 70, 127] {
        // SAFETY: GET_CLOSEST_VEHICLE (place: 2, radius, model, flags).
        let found = unsafe { call(game, GET_CLOSEST_VEHICLE, &[p[0], p[1], u64::from(SPAWN_RADIUS.to_bits()), model, flags]) }
            .and_then(reference);
        if let Some(it) = found
            && Some(it) != mine
            && s.car.as_ref().is_none_or(|c| c.it != it)
            // SAFETY: GET_ENTITY_MODEL (entity: 2).
            && unsafe { call(game, GET_ENTITY_MODEL, &it) }.is_some_and(|r| r[0] == model)
            && unsafe { place_of(game, it) }.is_some_and(|at| distance(at, here) <= SPAWN_RADIUS)
        {
            return Some(it);
        }
    }
    None
}

/// The stand-ins let go: the ped given back to the world (moving, colliding), the vehicle too.
///
/// # Safety
/// On the title's thread.
unsafe fn let_go(game: &Game, s: &mut State) {
    if let Some(a) = s.avatar.take()
        // SAFETY: forwarded.
        && unsafe { exists(game, a) }
    {
        // SAFETY: the natives with their cells, back off.
        unsafe {
            call(game, SET_ENTITY_COMPLETELY_DISABLE_COLLISION, &[a[0], a[1], 0, 0]);
            call(game, FREEZE_ENTITY_POSITION, &[a[0], a[1], 0]);
            call(game, SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &[a[0], a[1], 0]);
            call(game, SET_ENTITY_INVINCIBLE, &[a[0], a[1], 0]);
            call(game, SET_PED_KEEP_TASK, &[a[0], a[1], 0]);
        }
    }
    // SAFETY: forwarded.
    unsafe { let_go_car(game, s) };
    s.spawning = None;
}

/// # Safety
/// On the title's thread.
unsafe fn let_go_car(game: &Game, s: &mut State) {
    s.seated = false;
    if let Some(car) = s.car.take()
        // SAFETY: forwarded.
        && unsafe { exists(game, car.it) }
    {
        let c = car.it;
        // SAFETY: the natives with their cells, back off: the vehicle stays where it is, as any other.
        unsafe {
            call(game, SET_ENTITY_COMPLETELY_DISABLE_COLLISION, &[c[0], c[1], 0, 0]);
            call(game, FREEZE_ENTITY_POSITION, &[c[0], c[1], 0]);
            call(game, SET_ENTITY_INVINCIBLE, &[c[0], c[1], 0]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_pack_as_the_natives_read_them() {
        let p = [12.5, -300.25, 41.0];
        let r = packed(p);
        assert_eq!(unpacked([r[0], r[1], 0, 0]), Some(p));
        assert_eq!(unpacked([u64::from(f32::NAN.to_bits()), 0, 0, 0]), None);
    }


    #[test]
    fn every_native_is_listed_once() {
        let mut v = NATIVES.to_vec();
        v.sort_unstable();
        v.dedup();
        assert_eq!(v.len(), NATIVES.len());
    }
}
