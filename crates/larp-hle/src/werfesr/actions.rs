//! The WERFESR MENU HUB's game actions, done by the title's own code on the title's own thread
//! (`LARP_WERFESR_MENU=1`).
//!
//! From ProjectLeonida/mandy (`apps/leonida/src/game_actions.rs`, GPL-3.0), where the title's cheat system was
//! found and these were seen working in the running title (run d179): the weather, the time of day, the wanted
//! level, the health cheat and the spawn of a vehicle of any model. `larp_loader::game_actions` finds the title's
//! functions by the patterns of their code and turns the title's once-a-frame call of its cheat input function
//! into a call of [`frame_hook`]. The menu (another thread) only queues a [`Request`]; the hook hands the title's
//! deferred-call queue (the one its own cheats go through) a function of ours, and that function does what was
//! asked where the title would run a cheat. Nothing of the title is called from a thread of ours.
//!
//! The script natives are found by the shape of their handlers (`larp_loader::natives`); their hashes and
//! argument layouts are modpapi/scripthook-vi's native database for build 1.0.2.1 (CC BY 4.0). The ones marked
//! there "verified" or "corroborated" only are called; what they do is checked in game by the user.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use larp_loader::game_actions::{self as places, Site, Sites};
use larp_loader::natives::Natives;

// Natives (hash: modpapi/scripthook-vi NativeDB, build 1794606036 = 1.0.2.1; confidence there; argument cells).
/// verified-medium; () -> the player's ped, a reference of two cells.
pub const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
/// verified-medium; (entity: 2, on).
const SET_ENTITY_INVINCIBLE: u64 = 0x3BD9_0347_5A3C_78C9;
/// verified-medium; (entity: 2, place: 2 (four packed floats), three axis flags, clear area, a float).
const SET_ENTITY_COORDS: u64 = 0xF9F5_FD94_F97B_C258;
/// verified-medium; (entity: 2, flag) -> a place, four packed floats in two cells.
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
/// verified-medium; (ped: 2).
const CLEAR_PLAYER_WANTED_LEVEL: u64 = 0x6D73_8559_B1B4_6693;
/// corroborated; (entity: 2, on).
const SET_ENTITY_VISIBLE: u64 = 0x37B2_7ED0_E86B_4B03;
/// corroborated; (ped: 2, on).
const SET_PED_CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F;
/// corroborated; (ped: 2, on).
const SET_PED_INFINITE_AMMO_CLIP: u64 = 0x4943_58BE_0455_E1F9;
/// corroborated; (scale: float).
const SET_TIME_SCALE: u64 = 0xAF7A_B7A9_697D_509F;
/// corroborated; (entity: 2) -> the model's 64-bit key.
const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
/// corroborated; () -> the player's index.
const GET_PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;
/// corroborated; (player, model key, flag).
const SET_PLAYER_MODEL: u64 = 0x895C_EAF9_12BF_C7FF;
/// corroborated; (model key, flag).
const REQUEST_MODEL: u64 = 0x9DB9_03CF_05D7_01C5;
/// corroborated; (model key) -> bool.
const HAS_MODEL_LOADED: u64 = 0x622A_2E49_ED7C_4747;
/// corroborated; (model key).
const SET_MODEL_AS_NO_LONGER_NEEDED: u64 = 0xD742_B065_B526_9106;
/// corroborated; (model key) -> bool.
const IS_MODEL_A_PED: u64 = 0x292E_8225_3C0F_6216;
/// corroborated; (model key) -> bool.
const IS_MODEL_IN_CDIMAGE: u64 = 0x8E93_0071_290C_4928;
/// verified-descriptive; () -> the other protagonist's ped, a reference of two cells (0 when there is none).
const VI_GET_SECONDARY_PLAYER_PED: u64 = 0xDA47_D31E_9BE2_9968;
/// unnamed in the database (player, ped: 2, three flags); Z-ROX's CHANGE_PLAYER_PED, called (0, ped, 0, 0, 0).
const CHANGE_PLAYER_PED: u64 = 0x0AB7_68C9_0340_657C;
/// CptnTrainer's; (ped: 2, level).
const SET_WANTED_LEVEL_FOR_PED: u64 = 0x88C9_7E5E_37D8_2C5F;
/// corroborated; ().
const CANCEL_ALL_POLICE_REPORTS: u64 = 0x898F_4E90_4B06_F050;
/// verified-high; (level): 0 while Never wanted is on (Z-ROX calls the same setter), 6 back.
const SET_MAX_WANTED_LEVEL: u64 = 0x11DC_91E6_D75B_42D3;
/// The title's reset of a ped's wanted state (ped pointer), which Z-ROX's Never wanted calls; its first bytes
/// (build 1.0.2.1) are compared before it is called.
const WANTED_RESET: (usize, [u8; 17]) =
    (0x03EB_8530, [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x85, 0xC9, 0x74, 0x42, 0x8B, 0xB9, 0x9C, 0x00, 0x00, 0x00]);
/// The ped pool (build 1.0.2.1, VIctory's `mousehook.rs`): storage at +0, element size (u32) at +8, capacity
/// (u32) at +0xc (the title reads it as its limit), flags at +0x28, the occupied mask (u32) at +0x30. An entity's
/// type (3: ped) at +0x30, its model info at +0x20, the model's 64-bit key at model info +0x60 (what
/// GET_ENTITY_MODEL returns, scripthook-vi), its place at +0x70.
const PED_POOL: usize = 0x0ABB_6918;
const NEAREST_METRES: f32 = 15.0;

/// The player's state as last read on the title's thread (`READ_EVERY` updates).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Status {
    pub in_vehicle: bool,
    pub on_bike: bool,
    /// Kilometres an hour, the player's (or the vehicle's, inside one) speed.
    pub speed_kmh: f32,
    /// The player's model key (0: not read).
    pub model: u64,
    pub hour: i32,
    pub minute: i32,
    pub loading: bool,
}

/// corroborated, confirmed in game (run 26); (entity: 2) -> float.
const GET_ENTITY_SPEED: u64 = 0x5ACC_207E_0494_5AEF;
/// inferred-high; (ped: 2) -> bool.
const IS_PED_ON_ANY_BIKE: u64 = 0x94C7_4948_338D_2A83;
/// corroborated; () -> bool.
const GET_IS_LOADING_SCREEN_ACTIVE: u64 = 0x6F9A_64F3_8E2B_40A7;

/// The title's deferred call takes four words: what the function is given, the function, how its argument is
/// copied into the queue and how the copy is dropped.
#[repr(C)]
struct Closure {
    data: *mut u32,
    call: unsafe extern "win64" fn(*mut u32),
    copy: unsafe extern "win64" fn(*mut u32, *const u32),
    drop: unsafe extern "win64" fn(*mut u32),
}

/// What the menu asks the title's thread to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// One of the title's own cheats, by its number in the title's table.
    Cheat(u32),
    /// The player's wanted level; 0 clears it.
    Wanted(i32),
    Time { hour: i32, minute: i32, second: i32 },
    Hours(i32),
    ClockPaused(bool),
    /// The weather type with this index, kept until [`Request::WeatherFree`].
    Weather(u32),
    WeatherFree,
    /// A vehicle of this model key made by the title's vehicle spawn, ahead of the player.
    Spawn(u64),
    God(bool),
    Teleport([f32; 3]),
    Lift(f32),
    Visible(bool),
    Ragdoll(bool),
    InfiniteAmmo(bool),
    TimeScale(f32),
    /// The player becomes the ped of this model key (loaded first).
    Model(u64),
    /// Which of these model keys are peds the title has.
    CheckModels(Vec<u64>),
    /// A switch of `super::flags::FLAGS` on or off.
    Flag(&'static str, bool),
    /// A one-shot action of `super::flags::ONESHOTS`.
    Oneshot(&'static str),
    /// The player to the map's waypoint.
    Waypoint,
    /// The player becomes the other protagonist (Jason <-> Lucia), when that ped is in the world.
    SwitchProtagonist,
    /// The player becomes the nearest person (within [`NEAREST_METRES`]); its model key is kept for the menu.
    BecomeNearest,
    /// The weapons the title has, read again (`super::weapons`).
    WeaponList,
    /// This weapon (its hash) to the player, with ammo, in the hand (`super::weapons`).
    GiveWeapon(u32),
}

pub(super) struct Game {
    pub(super) base: usize,
    size: usize,
    sites: Sites,
    cheats_update: unsafe extern "win64" fn(),
    defer: unsafe extern "win64" fn(u32, *const Closure),
    natives: Natives,
}

static GAME: OnceLock<Game> = OnceLock::new();
static QUEUE: Mutex<VecDeque<Request>> = Mutex::new(VecDeque::new());
static FRAMES: AtomicU64 = AtomicU64::new(0);
static BROKEN: AtomicBool = AtomicBool::new(false);
static TICKET: AtomicU64 = AtomicU64::new(0);

/// Kept up on the title's thread while on.
static GOD: AtomicBool = AtomicBool::new(false);
static NEVER_WANTED: AtomicBool = AtomicBool::new(false);
static INVISIBLE: AtomicBool = AtomicBool::new(false);
static NO_RAGDOLL: AtomicBool = AtomicBool::new(false);
static AMMO: AtomicBool = AtomicBool::new(false);
static KEPT_AT: AtomicU64 = AtomicU64::new(0);
/// The switches of `super::flags::FLAGS` that are on.
static FLAGS_ON: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
/// A teleport whose ground was not streamed yet: the place, and the update of the next try and tries left.
static SNAP: Mutex<Option<([f32; 2], u64, u32)>> = Mutex::new(None);
const SNAP_EVERY: u64 = 45;
const KEEP_EVERY: u64 = 60;

/// Read on the title's thread for the menu.
static WANTED: AtomicI32 = AtomicI32::new(-1);
static HOUR: AtomicI32 = AtomicI32::new(-1);
static WORLD: Mutex<Option<[f32; 3]>> = Mutex::new(None);
/// What the player is doing, read with the rest for the Discord presence (`super::presence`).
static STATUS: Mutex<Option<Status>> = Mutex::new(None);
static READ_AT: AtomicU64 = AtomicU64::new(0);
const READ_EVERY: u64 = 15;
/// The player's model when the world first ran (the one to go back to), 0: not read yet.
static FIRST_MODEL: AtomicU64 = AtomicU64::new(0);
/// A model asked for and the update it was asked at.
static PENDING_MODEL: Mutex<Option<(u64, u64)>> = Mutex::new(None);
const MODEL_WAIT: u64 = 600;
/// The last answer of a [`Request::CheckModels`]: each key and whether it is a ped the title has.
static CHECKED: Mutex<Vec<(u64, bool)>> = Mutex::new(Vec::new());
/// The model of the last person the player became (`Request::BecomeNearest`), for the menu to keep.
static NEAREST: Mutex<Option<u64>> = Mutex::new(None);
/// Never wanted as last given to the title (it is given again when it changes).
static NEVER_GIVEN: AtomicBool = AtomicBool::new(false);
/// The last line about what was done, for the menu.
static LAST: Mutex<String> = Mutex::new(String::new());
static LAST_AT: AtomicU32 = AtomicU32::new(0);

/// Jenkins one-at-a-time of the lower-cased name: the title's hash of names (its weather types').
pub fn joaat(name: &str) -> u32 {
    let mut h = 0u32;
    for c in name.to_ascii_lowercase().bytes() {
        h = h.wrapping_add(u32::from(c));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// A model's key in the title: the low 64 bits of MurmurHash3_x64_128 (seed 0) of its lower-cased name
/// (kylepelham/El1xr's finding, checked by mandy against the 1.0.2.1 executable's vehicle cheats).
pub fn model_key(name: &str) -> u64 {
    murmur3_x64_128_low(&name.to_ascii_lowercase().into_bytes())
}

fn murmur3_x64_128_low(data: &[u8]) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    fn fmix(mut k: u64) -> u64 {
        k ^= k >> 33;
        k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
        k ^= k >> 33;
        k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ (k >> 33)
    }
    let mix1 = |k: u64| k.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
    let mix2 = |k: u64| k.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
    let (mut h1, mut h2) = (0u64, 0u64);
    let blocks = data.chunks_exact(16);
    let tail = blocks.remainder();
    for block in blocks {
        let k1 = u64::from_le_bytes(block[..8].try_into().expect("8 bytes"));
        let k2 = u64::from_le_bytes(block[8..].try_into().expect("8 bytes"));
        h1 ^= mix1(k1);
        h1 = h1.rotate_left(27).wrapping_add(h2).wrapping_mul(5).wrapping_add(0x52dc_e729);
        h2 ^= mix2(k2);
        h2 = h2.rotate_left(31).wrapping_add(h1).wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    let word = |bytes: &[u8]| bytes.iter().rev().fold(0u64, |v, &b| v << 8 | u64::from(b));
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

// Memory of the title's, through ReadProcessMemory / WriteProcessMemory on this process: a stale
// address gives a failed read, not a fault.
fn read<T: Copy + Default>(at: usize) -> Option<T> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if at < 0x1_0000 || at >> 47 != 0 {
        return None;
    }
    let mut value = T::default();
    let mut done = 0usize;
    // SAFETY: reads into `value`; an unreadable address fails the call.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, (&raw mut value).cast(), size_of::<T>(), &mut done) };
    (ok != 0 && done == size_of::<T>()).then_some(value)
}

fn write_u32(at: usize, value: u32) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if at < 0x1_0000 {
        return false;
    }
    let bytes = value.to_le_bytes();
    let mut done = 0usize;
    // SAFETY: writes four bytes of the title's data; an unwritable address fails the call.
    unsafe { WriteProcessMemory(GetCurrentProcess(), at as *const _, bytes.as_ptr().cast(), 4, &mut done) != 0 && done == 4 }
}

fn write_byte(at: usize, value: u8) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut done = 0usize;
    // SAFETY: writes one byte of the title's data; an unwritable address fails the call.
    unsafe { WriteProcessMemory(GetCurrentProcess(), at as *const _, (&raw const value).cast(), 1, &mut done) != 0 && done == 1 }
}

/// The most argument slots a native call passes.
const NATIVE_SLOTS: usize = 32;

/// A native's call context as its handler reads it: the argument slots, where the results go, and the argument
/// count; room after it for fields some handlers may use (after kylepelham/El1xr's `modmenu/natives.rs`).
#[repr(C)]
struct CallContext {
    args: *mut u64,
    ret: *mut u64,
    count: i32,
    rest: [u32; 23],
}

#[repr(C, align(16))]
struct Slots([u64; NATIVE_SLOTS]);

/// Calls the native handler at `entry` with `args`; its first four result slots.
///
/// # Safety
/// `entry` is a native handler of the title, called on a title thread with the arguments that native takes.
unsafe fn call_native(entry: usize, args: &[u64]) -> [u64; 4] {
    let mut slots = Slots([0; NATIVE_SLOTS]);
    let n = args.len().min(NATIVE_SLOTS);
    slots.0[..n].copy_from_slice(&args[..n]);
    let mut ret = Slots([0; NATIVE_SLOTS]);
    let mut context = CallContext { args: slots.0.as_mut_ptr(), ret: ret.0.as_mut_ptr(), count: n as i32, rest: [0; 23] };
    // SAFETY: the caller's contract: a handler, which takes one call context.
    let handler: unsafe extern "win64" fn(*mut CallContext) = unsafe { std::mem::transmute(entry) };
    // SAFETY: as above; the context and its slots live through the call.
    unsafe { handler(&mut context) };
    [ret.0[0], ret.0[1], ret.0[2], ret.0[3]]
}

/// Where a vehicle cheat's handler at `at` calls: `sub rsp, 28h; mov rcx, imm64` (the model's key), then
/// `call rel32`.
fn spawn_call_target(code: &[u8], at: usize) -> Option<usize> {
    let code = code.get(..19)?;
    if code[..6] != [0x48, 0x83, 0xEC, 0x28, 0x48, 0xB9] || code[14] != 0xE8 {
        return None;
    }
    let rel = i32::from_le_bytes(code[15..19].try_into().ok()?);
    (at + 19).checked_add_signed(rel as isize)
}

/// The weather names the menu offers, looked up in the title's table of weather types by their hash.
/// All nine are in the 1.0.2.1 title's table (its first 14 of 168; GTA V's EXTRASUNNY, CLEAR, FOGGY, SMOG and WINDY are not).
pub const WEATHER_NAMES: [&str; 9] = ["SUNNY", "CLOUDS", "OVERCAST", "MISTY", "FOG", "DRIZZLE", "RAIN", "SHOWER", "THUNDER"];

/// The title's cheat for health, armour and the vehicle's repair.
pub const CHEAT_HEALTH: u32 = 2;

struct Weather {
    hashes: Vec<u32>,
}

impl Game {
    fn at(&self, site: Site) -> Option<usize> {
        self.sites.get(site).map(|rva| self.base + rva)
    }

    fn ped(&self) -> Option<usize> {
        let ped = read::<u64>(self.at(Site::PlayerPed)?)? as usize;
        (ped > 0x10000).then_some(ped)
    }

    fn clock(&self) -> Option<(i32, i32, i32)> {
        let at = self.at(Site::ClockTime)?;
        let (h, m, s) = (read::<i32>(at)?, read::<i32>(at + 4)?, read::<i32>(at + 8)?);
        ((0..24).contains(&h) && (0..60).contains(&m) && (0..60).contains(&s)).then_some((h, m, s))
    }

    fn weather(&self) -> Option<Weather> {
        let count = read::<u32>(self.at(Site::Weather)?)? as usize;
        let types = read::<u64>(self.at(Site::WeatherTypes)?)? as usize;
        if count == 0 || count > 256 || types < 0x10000 {
            return None;
        }
        let hashes = (0..count).map(|i| read::<u32>(types + i * places::WEATHER_TYPE_STRIDE)).collect::<Option<Vec<u32>>>()?;
        Some(Weather { hashes })
    }

    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn wanted_level(&self, ped: usize) -> Option<i32> {
        // SAFETY: the address of the title's function, found by its pattern.
        let get: unsafe extern "win64" fn(u32) -> usize = unsafe { std::mem::transmute(self.at(Site::WantedGet)?) };
        let id = read::<u32>(ped + places::ENTITY_ID_AT)?;
        // SAFETY: the title's own lookup, called as the title's wanted-level function calls it.
        let state = unsafe { get(id) };
        if state < 0x10000 {
            return None;
        }
        read::<u32>(state + self.sites.get(Site::WantedLevelAt)?).map(|level| level as i32)
    }

    /// # Safety
    /// On the title's thread, from the deferred call, with the arguments that native takes.
    pub(super) unsafe fn native(&self, hash: u64, args: &[u64]) -> Result<[u64; 4], String> {
        let rva = self.natives.find(hash).ok_or_else(|| format!("native {hash:#018x} bu exe'de yok"))?;
        // SAFETY: a handler the scan found in the image; the rest is the caller's contract.
        Ok(unsafe { call_native(self.base + rva as usize, args) })
    }

    /// The player's ped as a script reference (two cells).
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn me(&self) -> Result<[u64; 2], String> {
        // SAFETY: forwarded; PLAYER_PED_ID takes nothing.
        let r = unsafe { self.native(PLAYER_PED_ID, &[]) }?;
        if r[0] == 0 {
            return Err("oyuncu yok".into());
        }
        Ok([r[0], r[1]])
    }

    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn world_position(&self) -> Option<[f32; 3]> {
        // SAFETY: forwarded.
        let me = unsafe { self.me() }.ok()?;
        // SAFETY: GET_ENTITY_COORDS with the reference's two cells and its flag.
        let out = unsafe { self.native(GET_ENTITY_COORDS, &[me[0], me[1], 1]) }.ok()?;
        let place = [out[0] as u32, (out[0] >> 32) as u32, out[1] as u32].map(f32::from_bits);
        place.iter().all(|c| c.is_finite() && c.abs() < 1.0e6).then_some(place)
    }

    /// The player's state for the presence: in a vehicle, on a bike, the speed, the model, the clock.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn status(&self, clock: Option<(i32, i32, i32)>) -> Status {
        let mut st = Status { hour: clock.map_or(-1, |c| c.0), minute: clock.map_or(-1, |c| c.1), ..Status::default() };
        // SAFETY: GET_IS_LOADING_SCREEN_ACTIVE takes nothing.
        st.loading = unsafe { self.native(GET_IS_LOADING_SCREEN_ACTIVE, &[]) }.is_ok_and(|r| r[0] as u8 != 0);
        // SAFETY: forwarded.
        let Ok(me) = (unsafe { self.me() }) else { return st };
        // SAFETY: IS_PED_IN_ANY_VEHICLE (ped: 2, b1, b2, at get in), as `actions` calls it elsewhere.
        st.in_vehicle = unsafe { self.native(super::flags::IS_PED_IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0]) }
            .is_ok_and(|r| r[0] as u32 != 0);
        if st.in_vehicle {
            // SAFETY: IS_PED_ON_ANY_BIKE (ped: 2).
            st.on_bike = unsafe { self.native(IS_PED_ON_ANY_BIKE, &me) }.is_ok_and(|r| r[0] as u8 != 0);
        }
        // SAFETY: GET_ENTITY_SPEED (entity: 2) -> a float in the first slot.
        if let Ok(r) = unsafe { self.native(GET_ENTITY_SPEED, &me) } {
            let ms = f32::from_bits(r[0] as u32);
            if ms.is_finite() && (0.0..200.0).contains(&ms) {
                st.speed_kmh = ms * 3.6;
            }
        }
        // SAFETY: GET_ENTITY_MODEL (entity: 2).
        st.model = unsafe { self.native(GET_ENTITY_MODEL, &me) }.map_or(0, |r| r[0]);
        st
    }

    /// CLEAR_AREA around the player: the place (x|y, z), 50 m, flag 0 (CptnTrainer's call).
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn clear_area(&self) -> Result<String, String> {
        // SAFETY: forwarded.
        let me = unsafe { self.me() }?;
        // SAFETY: GET_ENTITY_COORDS (entity: 2, flag).
        let at = unsafe { self.native(GET_ENTITY_COORDS, &[me[0], me[1], 1]) }?;
        // SAFETY: CLEAR_AREA (coords: 2, radius, flag).
        unsafe { self.native(super::flags::CLEAR_AREA, &[at[0], at[1], 50.0f32.to_bits() as u64, 0]) }?;
        Ok("cevre temizlendi (50 m)".into())
    }

    /// The map's fog lifted every 400 m over a 4 km square around the player (CptnTrainer's sweep).
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn reveal_map(&self) -> Result<String, String> {
        use super::flags as fl;
        // SAFETY: forwarded.
        let me = unsafe { self.me() }?;
        // SAFETY: GET_ENTITY_COORDS (entity: 2, flag).
        let at = unsafe { self.native(GET_ENTITY_COORDS, &[me[0], me[1], 1]) }?;
        let (x, y) = (f32::from_bits(at[0] as u32), f32::from_bits((at[0] >> 32) as u32));
        // SAFETY: SET_MINIMAP_FOW_SHOULD_UPDATE (toggle, hash).
        let _ = unsafe { self.native(fl::SET_MINIMAP_FOW_SHOULD_UPDATE, &[1, 0]) };
        let mut done = 0;
        for ix in -5..=5 {
            for iy in -5..=5 {
                let (bx, by) = ((x + ix as f32 * 400.0).to_bits() as u64, (y + iy as f32 * 400.0).to_bits() as u64);
                // SAFETY: SET_MINIMAP_FOW_REVEAL_COORDINATE (coords: 2, hash).
                if unsafe { self.native(fl::SET_MINIMAP_FOW_REVEAL_COORDINATE, &[bx | (by << 32), 0, 0]) }.is_ok() {
                    done += 1;
                }
            }
        }
        Ok(format!("harita acildi ({done} nokta)"))
    }

    /// The function the title's vehicle cheats call with their model's key, read from their code.
    fn spawn_function(&self) -> Result<usize, String> {
        let table = self.at(Site::CheatTable).ok_or("hile tablosu bulunamadi")?;
        let mut target = None;
        let mut seen = 0;
        for slot in 0..places::CHEATS as usize {
            let Some(handler) = read::<u64>(table + slot * 8).map(|v| v as usize) else { continue };
            if !(self.base..self.base + self.size).contains(&handler) {
                continue;
            }
            let Some(code) = read::<[u8; 19]>(handler) else { continue };
            let Some(to) = spawn_call_target(&code, handler) else { continue };
            if target.is_some_and(|t| t != to) {
                return Err("arac hileleri farkli fonksiyonlari cagiriyor".into());
            }
            target = Some(to);
            seen += 1;
        }
        match target {
            Some(to) if seen >= 2 && (self.base..self.base + self.size).contains(&to) => Ok(to),
            _ => Err(format!("oyunun arac spawn fonksiyonu bulunamadi ({seen})")),
        }
    }

    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn bool_native(&self, hash: u64, args: &[u64]) -> Result<bool, String> {
        // SAFETY: forwarded.
        Ok(unsafe { self.native(hash, args) }?[0] as u32 != 0)
    }

    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn perform(&self, request: &Request, frame: u64) -> Result<String, String> {
        let missing = "oyunda bunun kodu bulunamadi";
        match *request {
            Request::Cheat(number) => {
                if number >= places::CHEATS {
                    return Err(format!("hile {number} yok"));
                }
                let (Some(dispatch), Some(table)) = (self.at(Site::CheatDispatch), self.at(Site::CheatTable)) else {
                    return Err(missing.into());
                };
                let handler = read::<u64>(table + number as usize * 8).unwrap_or(0) as usize;
                if !(self.base..self.base + self.size).contains(&handler) {
                    return Err(format!("hile {number}: tablo girdisi oyunun kodu degil"));
                }
                // SAFETY: the address of the title's dispatcher, found by its pattern.
                let dispatch: unsafe extern "win64" fn(*const u32) = unsafe { std::mem::transmute(dispatch) };
                // SAFETY: what the title does with a typed cheat.
                unsafe { dispatch(&number) };
                Ok(format!("oyunun hilesi {number} calisti"))
            }
            Request::Wanted(level) => {
                let level = level.clamp(0, 6);
                let ped = self.ped().ok_or("oyuncu yok")?;
                let set = self.at(Site::WantedSet).ok_or(missing)?;
                // SAFETY: forwarded.
                let now = unsafe { self.wanted_level(ped) }.ok_or("oyuncunun aranma durumu yok")?;
                if now != level {
                    // SAFETY: the address of the title's function, found by its pattern.
                    let set: unsafe extern "win64" fn(usize, i32, u32, u32, u32) = unsafe { std::mem::transmute(set) };
                    // The flags the title's own two cheats pass: (0, 1, 1) to raise, (1, 1, 1) to lower.
                    // SAFETY: the title's function with the player's ped, as its cheats call it.
                    unsafe { set(ped, level, u32::from(level < now), 1, 1) };
                }
                if let Ok(me) = unsafe { self.me() } {
                    // SAFETY: SET_WANTED_LEVEL_FOR_PED (ped: 2, level), as CptnTrainer calls it.
                    let _ = unsafe { self.native(SET_WANTED_LEVEL_FOR_PED, &[me[0], me[1], level as u64]) };
                    if level == 0 {
                        // SAFETY: CLEAR_PLAYER_WANTED_LEVEL with the reference's two cells (the HUD's stars too),
                        // and the reports the police still has.
                        let _ = unsafe { self.native(CLEAR_PLAYER_WANTED_LEVEL, &me) };
                        let _ = unsafe { self.native(CANCEL_ALL_POLICE_REPORTS, &[]) };
                    }
                }
                if level == 0 {
                    // SAFETY: forwarded.
                    unsafe { self.wanted_reset(ped) };
                }
                // SAFETY: forwarded.
                let after = unsafe { self.wanted_level(ped) }.unwrap_or(-1);
                WANTED.store(after, Ordering::Relaxed);
                Ok(format!("aranma {now} -> {after}"))
            }
            Request::Time { hour, minute, second } => {
                if !((0..24).contains(&hour) && (0..60).contains(&minute) && (0..60).contains(&second)) {
                    return Err("gecersiz saat".into());
                }
                let set = self.at(Site::ClockSet).ok_or(missing)?;
                // SAFETY: the address of the title's function, found by its pattern.
                let set: unsafe extern "win64" fn(i32, i32, i32) = unsafe { std::mem::transmute(set) };
                // SAFETY: the title's own setter of the time of day, three numbers in range.
                unsafe { set(hour, minute, second) };
                HOUR.store(hour, Ordering::Relaxed);
                Ok(format!("saat {hour:02}:{minute:02}"))
            }
            Request::Hours(by) => {
                let (hour, minute, second) = self.clock().ok_or("saat okunamadi")?;
                // SAFETY: forwarded.
                unsafe { self.perform(&Request::Time { hour: (hour + by).rem_euclid(24), minute, second }, frame) }
            }
            Request::ClockPaused(paused) => {
                let at = self.at(Site::ClockPaused).ok_or(missing)?;
                // The title's own setter is this one store.
                if !write_byte(at, u8::from(paused)) {
                    return Err("saat anahtari yazilamadi".into());
                }
                Ok(if paused { "saat durdu" } else { "saat isliyor" }.into())
            }
            Request::Weather(index) => {
                let weather = self.weather().ok_or("hava tablosu okunamadi")?;
                if index as usize >= weather.hashes.len() {
                    return Err("bu hava tipi yok".into());
                }
                let force = self.at(Site::WeatherForce).ok_or(missing)?;
                // SAFETY: the address of the title's function, found by its pattern.
                let force: unsafe extern "win64" fn(u32, u32) = unsafe { std::mem::transmute(force) };
                // SAFETY: the title's own function, a type index below its count and no flag.
                unsafe { force(index, 0) };
                Ok(format!("hava tipi {index}"))
            }
            Request::WeatherFree => {
                let clear = self.at(Site::WeatherClear).ok_or(missing)?;
                // SAFETY: the address of the title's function, found by its pattern.
                let clear: unsafe extern "win64" fn() = unsafe { std::mem::transmute(clear) };
                // SAFETY: the title's own function, which takes nothing.
                unsafe { clear() };
                Ok("hava serbest".into())
            }
            Request::Spawn(key) => {
                self.ped().ok_or("oyuncu yok")?;
                let spawn = self.spawn_function()?;
                // SAFETY: the function the title's vehicle cheats call, taken from their code.
                let call: unsafe extern "win64" fn(u64) = unsafe { std::mem::transmute(spawn) };
                // SAFETY: what the title's vehicle cheats do on this thread.
                unsafe { call(key) };
                Ok(format!("arac {key:#018x} istendi"))
            }
            Request::God(on) => {
                // SAFETY: forwarded.
                let me = unsafe { self.me() }?;
                // SAFETY: SET_ENTITY_INVINCIBLE with the reference's two cells and on or off.
                unsafe { self.native(SET_ENTITY_INVINCIBLE, &[me[0], me[1], u64::from(on)]) }?;
                Ok(format!("olumsuzluk {}", if on { "acik" } else { "kapali" }))
            }
            Request::Teleport(to) => {
                // SAFETY: forwarded.
                let me = unsafe { self.me() }?;
                let mut to = to;
                if to[2].abs() < 0.5 {
                    // SAFETY: forwarded.
                    match unsafe { self.ground(to[0], to[1]) } {
                        Some(z) => to[2] = z + 0.5,
                        None => {
                            to[2] = 20.0;
                            *SNAP.lock().unwrap_or_else(|e| e.into_inner()) = Some(([to[0], to[1]], frame + SNAP_EVERY, 10));
                        }
                    }
                }
                let [x, y, z] = to.map(f32::to_bits);
                let place = [u64::from(x) | u64::from(y) << 32, u64::from(z)];
                // SAFETY: SET_ENTITY_COORDS with its nine cells (flags as mandy passes them).
                unsafe { self.native(SET_ENTITY_COORDS, &[me[0], me[1], place[0], place[1], 0, 0, 0, 1, 0]) }?;
                Ok(format!("isinlandi ({:.0}, {:.0}, {:.0})", to[0], to[1], to[2]))
            }
            Request::Lift(by) => {
                // SAFETY: forwarded.
                let [x, y, z] = unsafe { self.world_position() }.ok_or("oyuncunun yeri okunamadi")?;
                // SAFETY: forwarded.
                unsafe { self.perform(&Request::Teleport([x, y, z + by]), frame) }
            }
            Request::Visible(on) => {
                // SAFETY: forwarded.
                let me = unsafe { self.me() }?;
                // SAFETY: SET_ENTITY_VISIBLE (entity: 2, on).
                unsafe { self.native(SET_ENTITY_VISIBLE, &[me[0], me[1], u64::from(on)]) }?;
                Ok(if on { "gorunur" } else { "gorunmez" }.into())
            }
            Request::Ragdoll(on) => {
                // SAFETY: forwarded.
                let me = unsafe { self.me() }?;
                // SAFETY: SET_PED_CAN_RAGDOLL (ped: 2, on).
                unsafe { self.native(SET_PED_CAN_RAGDOLL, &[me[0], me[1], u64::from(on)]) }?;
                Ok(if on { "dusme acik" } else { "dusme kapali" }.into())
            }
            Request::InfiniteAmmo(on) => {
                // SAFETY: forwarded.
                let me = unsafe { self.me() }?;
                // SAFETY: SET_PED_INFINITE_AMMO_CLIP (ped: 2, on).
                unsafe { self.native(SET_PED_INFINITE_AMMO_CLIP, &[me[0], me[1], u64::from(on)]) }?;
                Ok(if on { "sinirsiz sarjor acik" } else { "sinirsiz sarjor kapali" }.into())
            }
            Request::TimeScale(scale) => {
                let scale = scale.clamp(0.1, 1.0);
                // SAFETY: SET_TIME_SCALE (float).
                unsafe { self.native(SET_TIME_SCALE, &[u64::from(scale.to_bits())]) }?;
                Ok(format!("oyun hizi {scale:.1}"))
            }
            Request::Model(key) => {
                // SAFETY: model natives with a model's key.
                let known = unsafe { self.bool_native(IS_MODEL_IN_CDIMAGE, &[key]) }?;
                let ped = unsafe { self.bool_native(IS_MODEL_A_PED, &[key]) }?;
                if !known || !ped {
                    return Err(format!("{key:#018x} oyunda bir karakter modeli degil"));
                }
                // SAFETY: REQUEST_MODEL (model, flag).
                unsafe { self.native(REQUEST_MODEL, &[key, 0]) }?;
                *PENDING_MODEL.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, frame));
                Ok("karakter modeli yukleniyor".into())
            }
            Request::CheckModels(ref keys) => {
                let mut answers = Vec::with_capacity(keys.len());
                for &key in keys {
                    // SAFETY: model natives with a model's key.
                    let ok = unsafe { self.bool_native(IS_MODEL_IN_CDIMAGE, &[key]) }.unwrap_or(false)
                        && unsafe { self.bool_native(IS_MODEL_A_PED, &[key]) }.unwrap_or(false);
                    answers.push((key, ok));
                }
                let found = answers.iter().filter(|a| a.1).count();
                *CHECKED.lock().unwrap_or_else(|e| e.into_inner()) = answers;
                Ok(format!("{found} karakter modeli oyunda var"))
            }
            Request::Flag(id, on) => {
                let f = super::flags::flag(id).ok_or("bilinmeyen secenek")?;
                {
                    let mut flags = FLAGS_ON.lock().unwrap_or_else(|e| e.into_inner());
                    flags.retain(|x| *x != id);
                    if on && f.keep {
                        flags.push(id);
                    }
                }
                FRAME_ON.store(
                    FLAGS_ON
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .iter()
                        .filter(|x| super::flags::flag(x).is_some_and(|f| f.frame))
                        .count(),
                    Ordering::Relaxed,
                );
                if id == "super_jump" {
                    SUPER_JUMP.store(on, Ordering::Relaxed);
                    JUMP_PUSHED.store(false, Ordering::Relaxed);
                }
                if id == "weather_cycle" {
                    WEATHER_CYCLE.store(on, Ordering::Relaxed);
                    *WEATHER_NEXT.lock().unwrap_or_else(|e| e.into_inner()) = None;
                }
                if id == "noclip" {
                    NOCLIP.store(on, Ordering::Relaxed);
                    *NOCLIP_LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    if !on {
                        // SAFETY: forwarded.
                        unsafe { self.noclip_release() };
                        return Ok("ucma modu kapandi".into());
                    }
                }
                let (hash, args) = if on { f.on } else { f.off };
                // SAFETY: forwarded; the native with its target's cells and its own.
                unsafe { self.native_on(f.target, hash, args) }?;
                for &also in f.also {
                    // SAFETY: as above.
                    let _ = unsafe { self.native_on(f.target, also, args) };
                }
                if id == "vehicle_god" {
                    // The vehicle itself invincible and its lives topped up (CptnTrainer: the damage switch alone
                    // left the engine's life falling).
                    use super::flags as fl;
                    let (yes, no) = (u64::from(on), u64::from(!on));
                    for (hash, args) in [
                        (SET_ENTITY_INVINCIBLE, [yes]),
                        (fl::SET_VEHICLE_ENGINE_CAN_DEGRADE, [no]),
                        (fl::SET_VEHICLE_PARTS_DAMAGE_ENABLED, [no]),
                        (fl::SET_DISABLE_VEHICLE_PETROL_TANK_DAMAGE, [yes]),
                    ] {
                        // SAFETY: as above.
                        let _ = unsafe { self.native_on(f.target, hash, &args) };
                    }
                    if on {
                        for hash in [fl::SET_VEHICLE_ENGINE_HEALTH, fl::SET_VEHICLE_BODY_HEALTH, fl::SET_VEHICLE_PETROL_TANK_HEALTH] {
                            // SAFETY: as above; a float health.
                            let _ = unsafe { self.native_on(f.target, hash, &[fl::F1000]) };
                        }
                    }
                }
                Ok(format!("{} {}", f.label, if on { "acik" } else { "kapali" }))
            }
            Request::Oneshot(id) => {
                let o = super::flags::oneshot(id).ok_or("bilinmeyen eylem")?;
                match id {
                    // SAFETY: forwarded.
                    "clear_area" => return unsafe { self.clear_area() },
                    // SAFETY: forwarded.
                    "reveal_map" => return unsafe { self.reveal_map() },
                    // SAFETY: forwarded.
                    "blink" => return unsafe { self.blink(frame) },
                    // SAFETY: forwarded.
                    "into_last_vehicle" => return unsafe { self.into_last_vehicle() },
                    // SAFETY: forwarded.
                    "explode_look" => return unsafe { self.explode_look() },
                    // SAFETY: forwarded.
                    "vehicle_jump" => return unsafe { self.vehicle_jump() },
                    "coop_goto" => {
                        let at = super::coop::world::remote_position().ok_or_else(|| format!("co-op: {}", super::coop::world::status()))?;
                        // SAFETY: forwarded; two metres beside the other player.
                        unsafe { self.perform(&Request::Teleport([at[0] + 2.0, at[1], at[2] + 0.5]), frame) }?;
                        return Ok("arkadasinin yanina isinlandin".into());
                    }
                    _ => {}
                }
                // SAFETY: forwarded; the native with its target's cells and its own.
                unsafe { self.native_on(o.target, o.hash, o.args) }?;
                for &also in super::flags::oneshot_also(id) {
                    // SAFETY: as above.
                    let _ = unsafe { self.native_on(o.target, also, o.args) };
                }
                Ok(format!("{}: tamam", o.label))
            }
            Request::WeaponList => {
                if !super::weapons::code_ok(self.base) {
                    return Err("oyunun silah kodu beklenen kod degil (baska surum?)".into());
                }
                // SAFETY: on the title's thread, from the deferred call; the code checked.
                let n = unsafe { super::weapons::refresh(self.base) }?;
                Ok(format!("{n} silah bulundu"))
            }
            Request::GiveWeapon(hash) => {
                if !super::weapons::code_ok(self.base) {
                    return Err("oyunun silah kodu beklenen kod degil (baska surum?)".into());
                }
                // SAFETY: as above.
                unsafe { super::weapons::give(self.base, hash) }
            }
            Request::BecomeNearest => {
                let key = self.nearest_model().ok_or("15 metre icinde kimse yok")?;
                *NEAREST.lock().unwrap_or_else(|e| e.into_inner()) = Some(key);
                // SAFETY: forwarded.
                unsafe { self.perform(&Request::Model(key), frame) }
            }
            Request::SwitchProtagonist => {
                // SAFETY: VI_GET_SECONDARY_PLAYER_PED takes nothing.
                let other = unsafe { self.native(VI_GET_SECONDARY_PLAYER_PED, &[]) }?;
                if other[0] == 0 {
                    return Err("diger karakter su an dunyada yok".into());
                }
                // SAFETY: CHANGE_PLAYER_PED (player 0, ped: 2, 0, 0, 0), as Z-ROX calls it.
                let done = unsafe { self.native(CHANGE_PLAYER_PED, &[0, other[0], other[1], 0, 0, 0]) }?;
                // A new ped: the kept-up switches are given again now.
                KEPT_AT.store(0, Ordering::Relaxed);
                if done[0] as u32 == 0 {
                    return Err("oyun karakter degisimini kabul etmedi".into());
                }
                Ok("diger karaktere gecildi".into())
            }
            Request::Waypoint => {
                use super::flags as fl;
                // SAFETY: both take nothing.
                let active = unsafe { self.native(fl::IS_WAYPOINT_ACTIVE, &[]) }?;
                if active[0] as u32 == 0 {
                    return Err("haritada isaret (waypoint) yok".into());
                }
                // SAFETY: as above.
                let out = unsafe { self.native(fl::GET_ACTIVE_WAYPOINT_COORDS, &[]) }?;
                let to = [out[0] as u32, (out[0] >> 32) as u32, out[1] as u32].map(f32::from_bits);
                if !to.iter().all(|c| c.is_finite() && c.abs() < 1.0e6) {
                    return Err("isaretin yeri okunamadi".into());
                }
                // SAFETY: forwarded.
                unsafe { self.perform(&Request::Teleport([to[0], to[1], 0.0]), frame) }
            }
        }
    }

    /// The native `hash` on `target` (its cells first), then `args`.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call, with the arguments that native takes.
    /// The entity the player moves: the vehicle when in one, else the ped.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn mover(&self) -> Result<[u64; 2], String> {
        use super::flags::{GET_PLAYERS_LAST_VEHICLE, IS_PED_IN_ANY_VEHICLE};
        // SAFETY: forwarded.
        let me = unsafe { self.me() }?;
        // SAFETY: IS_PED_IN_ANY_VEHICLE (ped: 2, b1, b2, at get in).
        let inside = unsafe { self.native(IS_PED_IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0]) }.is_ok_and(|r| r[0] as u32 != 0);
        if inside {
            // SAFETY: GET_PLAYERS_LAST_VEHICLE takes nothing.
            let v = unsafe { self.native(GET_PLAYERS_LAST_VEHICLE, &[]) }?;
            if v[0] != 0 {
                return Ok([v[0], v[1]]);
            }
        }
        Ok(me)
    }

    /// The gameplay camera's pitch and heading in radians, as the title gives them (its own SET_ENTITY_HEADING
    /// brings a heading within -pi to pi, and what makes the rotation ends in an arc tangent; build 1.0.2.1).
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn camera_rotation(&self) -> Option<(f32, f32)> {
        // SAFETY: GET_GAMEPLAY_CAM_ROT (order 2), a rotation packed as a place.
        let r = unsafe { self.native(super::flags::GET_GAMEPLAY_CAM_ROT, &[2]) }.ok()?;
        let (pitch, heading) = (f32::from_bits(r[0] as u32), f32::from_bits(r[1] as u32));
        (pitch.is_finite() && heading.is_finite() && pitch.abs() <= 4.0 && heading.abs() <= 13.0).then_some((pitch, heading))
    }

    /// One update of the flying mode: the player (or the vehicle) held still, without collision, and moved by
    /// the keys where the camera looks; nothing moves while a menu has the keys.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn noclip_step(&self) {
        use super::flags::{FREEZE_ENTITY_POSITION, SET_ENTITY_COMPLETELY_DISABLE_COLLISION, SET_ENTITY_HEADING};
        let now = std::time::Instant::now();
        let dt = {
            let mut last = NOCLIP_LAST.lock().unwrap_or_else(|e| e.into_inner());
            let dt = last.map_or(0.0, |t| now.duration_since(t).as_secs_f32()).min(0.1);
            *last = Some(now);
            dt
        };
        // SAFETY: forwarded.
        let Ok(it) = (unsafe { self.mover() }) else { return };
        // SAFETY: (entity: 2, on) and (entity: 2, on, keep physics), every update (a vehicle got into is held too).
        let _ = unsafe { self.native(FREEZE_ENTITY_POSITION, &[it[0], it[1], 1]) };
        let _ = unsafe { self.native(SET_ENTITY_COMPLETELY_DISABLE_COLLISION, &[it[0], it[1], 1, 0]) };
        // This engine has no settings::is_open: only the WERFESR menu holds the keys here.
        if super::menu::open() || dt == 0.0 {
            return;
        }
        // SAFETY: forwarded.
        let Some((pitch, heading)) = (unsafe { self.camera_rotation() }) else { return };
        let axis = |plus: i32, minus: i32| f32::from(i8::from(key_down(plus)) - i8::from(key_down(minus)));
        let (ahead, side, up) = (axis(0x57, 0x53), axis(0x44, 0x41), axis(0x20, 0x11));
        // SAFETY: GET_ENTITY_COORDS (entity: 2, alive).
        let Ok(out) = (unsafe { self.native(GET_ENTITY_COORDS, &[it[0], it[1], 1]) }) else { return };
        let at = [out[0] as u32, (out[0] >> 32) as u32, out[1] as u32].map(f32::from_bits);
        if !at.iter().all(|c| c.is_finite() && c.abs() < 1.0e6) {
            return;
        }
        let (forward, right) = camera_axes(pitch, heading);
        let speed = if key_down(0x10) { NOCLIP_FAST } else { NOCLIP_SPEED } * dt;
        let to: [f32; 3] = std::array::from_fn(|i| at[i] + (forward[i] * ahead + right[i] * side) * speed + if i == 2 { up * speed } else { 0.0 });
        if ahead != 0.0 || side != 0.0 || up != 0.0 {
            let p = packed(to);
            // SAFETY: SET_ENTITY_COORDS with its nine cells (no area cleared).
            let _ = unsafe { self.native(SET_ENTITY_COORDS, &[it[0], it[1], p[0], p[1], 0, 0, 0, 0, 0]) };
        }
        // SAFETY: (entity: 2, heading): faces where the camera looks.
        let _ = unsafe { self.native(SET_ENTITY_HEADING, &[it[0], it[1], u64::from(heading.to_bits())]) };
    }

    /// The flying mode off: the ped and the vehicle let go, with collision.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn noclip_release(&self) {
        use super::flags::{FREEZE_ENTITY_POSITION, GET_PLAYERS_LAST_VEHICLE, SET_ENTITY_COMPLETELY_DISABLE_COLLISION};
        let mut them = Vec::new();
        // SAFETY: forwarded.
        if let Ok(me) = unsafe { self.me() } {
            them.push(me);
        }
        // SAFETY: GET_PLAYERS_LAST_VEHICLE takes nothing.
        if let Ok(v) = unsafe { self.native(GET_PLAYERS_LAST_VEHICLE, &[]) }
            && v[0] != 0
        {
            them.push([v[0], v[1]]);
        }
        for it in them {
            // SAFETY: as in `noclip_step`, back off.
            let _ = unsafe { self.native(SET_ENTITY_COMPLETELY_DISABLE_COLLISION, &[it[0], it[1], 0, 0]) };
            let _ = unsafe { self.native(FREEZE_ENTITY_POSITION, &[it[0], it[1], 0]) };
        }
    }

    /// "Ileri isinlan": the player (or the vehicle) moved [`BLINK_METRES`] where the camera looks, level.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn blink(&self, frame: u64) -> Result<String, String> {
        // SAFETY: forwarded.
        let (_, heading) = unsafe { self.camera_rotation() }.ok_or("kamera okunamadi")?;
        // SAFETY: forwarded.
        let [x, y, z] = unsafe { self.world_position() }.ok_or("oyuncunun yeri okunamadi")?;
        let (forward, _) = camera_axes(0.0, heading);
        let to = [x + forward[0] * BLINK_METRES, y + forward[1] * BLINK_METRES, z + 0.5];
        // SAFETY: forwarded.
        unsafe { self.perform(&Request::Teleport(to), frame) }?;
        Ok(format!("{BLINK_METRES:.0} m ileri"))
    }

    /// An entity's velocity (GET_ENTITY_SPEED_VECTOR, not relative), when it reads as one.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call; `it` an entity's reference.
    unsafe fn velocity(&self, it: [u64; 2]) -> Option<[f32; 3]> {
        // SAFETY: (entity: 2, relative) -> a vector packed as a place.
        let v = unsafe { self.native(super::flags::GET_ENTITY_SPEED_VECTOR, &[it[0], it[1], 0]) }.ok()?;
        let v = [v[0] as u32, (v[0] >> 32) as u32, v[1] as u32].map(f32::from_bits);
        v.iter().all(|c| c.is_finite() && c.abs() < 1000.0).then_some(v)
    }

    /// One update of "Super ziplama": the first update of each jump sets the ped's velocity up by
    /// [`SUPER_JUMP_UP`] metres a second (and its run along a little faster).
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn jump_step(&self) {
        use super::flags::{IS_PED_JUMPING, SET_ENTITY_VELOCITY};
        // SAFETY: forwarded.
        let Ok(me) = (unsafe { self.me() }) else { return };
        // SAFETY: IS_PED_JUMPING (ped: 2).
        let jumping = unsafe { self.native(IS_PED_JUMPING, &[me[0], me[1]]) }.is_ok_and(|r| r[0] as u32 != 0);
        if !jumping {
            JUMP_PUSHED.store(false, Ordering::Relaxed);
            return;
        }
        if JUMP_PUSHED.swap(true, Ordering::Relaxed) {
            return;
        }
        // SAFETY: forwarded.
        let Some(v) = (unsafe { self.velocity(me) }) else { return };
        let p = packed([v[0] * 1.5, v[1] * 1.5, SUPER_JUMP_UP]);
        // SAFETY: SET_ENTITY_VELOCITY (entity: 2, velocity packed).
        let _ = unsafe { self.native(SET_ENTITY_VELOCITY, &[me[0], me[1], p[0], p[1]]) };
    }

    /// One update of "Hava kendiliginden degissin": every [`WEATHER_EVERY`], the next of
    /// [`WEATHER_NAMES`] the title has.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn weather_step(&self, frame: u64) {
        let now = std::time::Instant::now();
        {
            let mut next = WEATHER_NEXT.lock().unwrap_or_else(|e| e.into_inner());
            if next.is_some_and(|t| now < t) {
                return;
            }
            *next = Some(now + WEATHER_EVERY);
        }
        for _ in 0..WEATHER_NAMES.len() {
            let i = WEATHER_TURN.fetch_add(1, Ordering::Relaxed) as usize % WEATHER_NAMES.len();
            if let Some(index) = weather_index(WEATHER_NAMES[i]) {
                // SAFETY: forwarded.
                if unsafe { self.perform(&Request::Weather(index), frame) }.is_ok() {
                    tell(&format!("hava kendiliginden: {}", WEATHER_NAMES[i]));
                }
                return;
            }
        }
    }

    /// "Baktigin yere patlama": an explosion [`BLINK_METRES`] where the camera looks.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn explode_look(&self) -> Result<String, String> {
        // SAFETY: forwarded.
        let (pitch, heading) = unsafe { self.camera_rotation() }.ok_or("kamera okunamadi")?;
        // SAFETY: forwarded.
        let [x, y, z] = unsafe { self.world_position() }.ok_or("oyuncunun yeri okunamadi")?;
        let (forward, _) = camera_axes(pitch, heading);
        let at = [x + forward[0] * BLINK_METRES, y + forward[1] * BLINK_METRES, z + 1.0 + forward[2] * BLINK_METRES];
        let p = packed(at);
        let one = u64::from(1.0f32.to_bits());
        // SAFETY: ADD_EXPLOSION (place: 2, type 0, damage scale, audible, not invisible, camera shake).
        unsafe { self.native(super::flags::ADD_EXPLOSION, &[p[0], p[1], 0, one, 1, 0, one]) }?;
        Ok("patlama".into())
    }

    /// "Araci ziplat": the player's last vehicle pushed up, its run kept.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn vehicle_jump(&self) -> Result<String, String> {
        use super::flags::{GET_PLAYERS_LAST_VEHICLE, SET_ENTITY_VELOCITY};
        // SAFETY: GET_PLAYERS_LAST_VEHICLE takes nothing.
        let v = unsafe { self.native(GET_PLAYERS_LAST_VEHICLE, &[]) }?;
        if v[0] == 0 {
            return Err("son bindigin arac yok".into());
        }
        let it = [v[0], v[1]];
        // SAFETY: forwarded.
        let run = unsafe { self.velocity(it) }.unwrap_or([0.0; 3]);
        let p = packed([run[0], run[1], run[2].max(0.0) + VEHICLE_JUMP_UP]);
        // SAFETY: SET_ENTITY_VELOCITY (entity: 2, velocity packed).
        unsafe { self.native(SET_ENTITY_VELOCITY, &[it[0], it[1], p[0], p[1]]) }?;
        Ok("arac ziplatildi".into())
    }

    /// "Son bindigin araca isinlan": the player in the driver's seat of the last vehicle.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn into_last_vehicle(&self) -> Result<String, String> {
        use super::flags::{GET_PLAYERS_LAST_VEHICLE, SET_PED_INTO_VEHICLE};
        // SAFETY: forwarded.
        let me = unsafe { self.me() }?;
        // SAFETY: GET_PLAYERS_LAST_VEHICLE takes nothing.
        let v = unsafe { self.native(GET_PLAYERS_LAST_VEHICLE, &[]) }?;
        if v[0] == 0 {
            return Err("son bindigin arac yok".into());
        }
        // SAFETY: SET_PED_INTO_VEHICLE (ped: 2, vehicle: 2, seat -1 = the driver's).
        unsafe { self.native(SET_PED_INTO_VEHICLE, &[me[0], me[1], v[0], v[1], (-1i64) as u64]) }?;
        Ok("araca binildi".into())
    }

    unsafe fn native_on(&self, target: super::flags::Target, hash: u64, args: &[u64]) -> Result<[u64; 4], String> {
        use super::flags::{GET_PLAYERS_LAST_VEHICLE, PLAYER_ID, Target};
        let mut full = Vec::with_capacity(args.len() + 2);
        match target {
            // SAFETY: forwarded.
            Target::Ped => full.extend_from_slice(&unsafe { self.me() }?),
            // SAFETY: PLAYER_ID takes nothing and gives the index.
            Target::Player => full.push(unsafe { self.native(PLAYER_ID, &[]) }?[0]),
            Target::Vehicle => {
                // SAFETY: GET_PLAYERS_LAST_VEHICLE takes nothing.
                let v = unsafe { self.native(GET_PLAYERS_LAST_VEHICLE, &[]) }?;
                if v[0] == 0 {
                    return Err("oyuncunun yakininda arac yok".into());
                }
                full.extend_from_slice(&[v[0], v[1]]);
            }
            Target::Global => {}
        }
        full.extend_from_slice(args);
        // SAFETY: forwarded.
        unsafe { self.native(hash, &full) }
    }

    /// The title's own reset of the ped's wanted state (Z-ROX's), when its code is the one expected.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call; `ped` the player's ped.
    unsafe fn wanted_reset(&self, ped: usize) {
        let at = self.base + WANTED_RESET.0;
        // SAFETY: the title's mapped code, read only.
        if unsafe { std::slice::from_raw_parts(at as *const u8, WANTED_RESET.1.len()) } != WANTED_RESET.1 {
            return;
        }
        // SAFETY: the title's function (checked) with the player's ped, as Z-ROX calls it.
        unsafe { std::mem::transmute::<usize, unsafe extern "win64" fn(usize)>(at)(ped) };
    }

    /// Never wanted on or off: the title's highest wanted level 0 (or 6 back), and the flag Z-ROX sets in the
    /// player's wanted state (bit 5 of its u32 at +0x14).
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn never_wanted(&self, on: bool) {
        // SAFETY: SET_MAX_WANTED_LEVEL (level).
        let _ = unsafe { self.native(SET_MAX_WANTED_LEVEL, &[if on { 0 } else { 6 }]) };
        let (Some(ped), Some(get)) = (self.ped(), self.at(Site::WantedGet)) else { return };
        let Some(id) = read::<u32>(ped + places::ENTITY_ID_AT) else { return };
        // SAFETY: the title's own lookup (found by its pattern), as its wanted-level function calls it.
        let state = unsafe { std::mem::transmute::<usize, unsafe extern "win64" fn(u32) -> usize>(get)(id) };
        if let Some(flags) = read::<u32>(state + 0x14) {
            let flags = if on { flags | 0x20 } else { flags & !0x20 };
            write_u32(state + 0x14, flags);
        }
    }

    /// The model key of the person nearest the player (not the player), within [`NEAREST_METRES`].
    fn nearest_model(&self) -> Option<u64> {
        let me = self.ped()?;
        let here = read::<[f32; 3]>(me as usize + places::ENTITY_POSITION_AT)?;
        let pool = read::<u64>(self.base + PED_POOL)? as usize;
        let storage = read::<u64>(pool)? as usize;
        let elem = read::<u32>(pool + 8)? as usize;
        let capacity = (read::<u32>(pool + 0xc)? as usize).min(4096);
        let flags = read::<u64>(pool + 0x28)? as usize;
        let mask = read::<u32>(pool + 0x30)?;
        if storage < 0x1_0000 || flags < 0x1_0000 || !(0x80..=0x4_0000).contains(&elem) || mask == 0 {
            return None;
        }
        let mut best: Option<(f32, u64)> = None;
        for i in 0..capacity {
            let Some(flag) = read::<u32>(flags + i * 4) else { continue };
            if flag & mask != mask {
                continue;
            }
            let ped = storage + i * elem;
            if ped == me || read::<u8>(ped + 0x30) != Some(3) {
                continue;
            }
            let Some(p) = read::<[f32; 3]>(ped + places::ENTITY_POSITION_AT) else { continue };
            let d = ((p[0] - here[0]).powi(2) + (p[1] - here[1]).powi(2) + (p[2] - here[2]).powi(2)).sqrt();
            if !d.is_finite() || d > NEAREST_METRES || best.is_some_and(|b| b.0 <= d) {
                continue;
            }
            let Some(key) = read::<u64>(ped + 0x20).and_then(|info| read::<u64>(info as usize + 0x60)) else { continue };
            if key != 0 {
                best = Some((d, key));
            }
        }
        best.map(|b| b.1)
    }

    /// The ground's height at `(x, y)` when its collision has streamed in.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn ground(&self, x: f32, y: f32) -> Option<f32> {
        use super::flags::{GET_GROUND_Z_AND_NORMAL, REQUEST_COLLISION_AT_COORD};
        let xy = u64::from(x.to_bits()) | u64::from(y.to_bits()) << 32;
        // SAFETY: REQUEST_COLLISION_AT_COORD takes the place's two cells.
        let _ = unsafe { self.native(REQUEST_COLLISION_AT_COORD, &[xy, u64::from(0.0f32.to_bits())]) };
        let mut found = [0u64; 2];
        let mut normal = [0u64; 2];
        // Asked from high above, or the query looks under the map (CptnTrainer).
        let args = [
            xy,
            u64::from(3000.0f32.to_bits()),
            std::ptr::from_mut(&mut found) as usize as u64,
            std::ptr::from_mut(&mut normal) as usize as u64,
        ];
        // SAFETY: GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD writes two Vector3s through the two pointers (16 bytes each).
        let out = unsafe { self.native(GET_GROUND_Z_AND_NORMAL, &args) }.ok()?;
        let z = f32::from_bits(found[1] as u32);
        (out[0] as u32 != 0 && z.is_finite() && z.abs() > 0.01 && z.abs() < 1.0e5).then_some(z)
    }

    /// The model asked for, once it is loaded.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn finish_model(&self, frame: u64) -> Option<Result<String, String>> {
        let (key, asked) = (*PENDING_MODEL.lock().unwrap_or_else(|e| e.into_inner()))?;
        // SAFETY: HAS_MODEL_LOADED (model).
        let loaded = unsafe { self.bool_native(HAS_MODEL_LOADED, &[key]) }.unwrap_or(false);
        if !loaded {
            if frame > asked + MODEL_WAIT {
                *PENDING_MODEL.lock().unwrap_or_else(|e| e.into_inner()) = None;
                return Some(Err("karakter modeli yuklenemedi (zaman asimi)".into()));
            }
            return None;
        }
        *PENDING_MODEL.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let result = (|| {
            // SAFETY: GET_PLAYER_INDEX takes nothing.
            let player = unsafe { self.native(GET_PLAYER_INDEX, &[]) }?[0] & 0xFFFF_FFFF;
            // SAFETY: SET_PLAYER_MODEL (player, model, flag).
            unsafe { self.native(SET_PLAYER_MODEL, &[player, key, 0]) }?;
            // SAFETY: SET_MODEL_AS_NO_LONGER_NEEDED (model).
            let _ = unsafe { self.native(SET_MODEL_AS_NO_LONGER_NEEDED, &[key]) };
            Ok(format!("karakter degisti ({key:#018x})"))
        })();
        // The new ped is not invincible and so on: kept-up switches are given again now.
        KEPT_AT.store(0, Ordering::Relaxed);
        Some(result)
    }

    /// Our work on the title's thread: what was asked, then what is kept up.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn work(&self) {
        let frame = FRAMES.load(Ordering::Relaxed);
        let asked: Vec<Request> = QUEUE.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect();
        for request in asked {
            // SAFETY: forwarded.
            let line = match unsafe { self.perform(&request, frame) } {
                Ok(line) => line,
                Err(why) => format!("olmadi: {why}"),
            };
            tell(&line);
        }
        // SAFETY: forwarded.
        if let Some(result) = unsafe { self.finish_model(frame) } {
            tell(&result.unwrap_or_else(|why| format!("olmadi: {why}")));
        }
        if frame >= READ_AT.load(Ordering::Relaxed) + READ_EVERY {
            READ_AT.store(frame, Ordering::Relaxed);
            // SAFETY: forwarded.
            *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = unsafe { self.world_position() };
            if let Some(ped) = self.ped() {
                // SAFETY: forwarded.
                let level = unsafe { self.wanted_level(ped) }.unwrap_or(-1);
                WANTED.store(level, Ordering::Relaxed);
                let never = NEVER_WANTED.load(Ordering::Relaxed);
                if NEVER_GIVEN.swap(never, Ordering::Relaxed) != never || (never && level > 0) {
                    // SAFETY: forwarded.
                    unsafe { self.never_wanted(never) };
                }
                if never && level > 0 {
                    // SAFETY: forwarded.
                    let _ = unsafe { self.perform(&Request::Wanted(0), frame) };
                }
            }
            let clock = self.clock();
            if let Some((h, _, _)) = clock {
                HOUR.store(h, Ordering::Relaxed);
            }
            if super::presence::wanted() {
                // SAFETY: forwarded; read-only natives with the cells they take.
                *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = Some(unsafe { self.status(clock) });
            }
            if FIRST_MODEL.load(Ordering::Relaxed) == 0
                && let Ok(me) = unsafe { self.me() }
                // SAFETY: GET_ENTITY_MODEL (entity: 2).
                && let Ok(model) = unsafe { self.native(GET_ENTITY_MODEL, &me) }
                && model[0] != 0
            {
                FIRST_MODEL.store(model[0], Ordering::Relaxed);
            }
        }
        let snap = *SNAP.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(([x, y], at, left)) = snap
            && frame >= at
        {
            // SAFETY: forwarded.
            let next = match unsafe { self.ground(x, y) } {
                Some(z) => {
                    // SAFETY: forwarded.
                    let _ = unsafe { self.perform(&Request::Teleport([x, y, z + 0.5]), frame) };
                    None
                }
                None if left > 1 => Some(([x, y], frame + SNAP_EVERY, left - 1)),
                None => None,
            };
            *SNAP.lock().unwrap_or_else(|e| e.into_inner()) = next;
        }
        if NOCLIP.load(Ordering::Relaxed) {
            // SAFETY: forwarded.
            unsafe { self.noclip_step() };
        }
        if SUPER_JUMP.load(Ordering::Relaxed) {
            // SAFETY: forwarded.
            unsafe { self.jump_step() };
        }
        if WEATHER_CYCLE.load(Ordering::Relaxed) {
            // SAFETY: forwarded.
            unsafe { self.weather_step(frame) };
        }
        if super::coop::on() {
            // SAFETY: forwarded.
            unsafe { super::coop::world::step(self) };
        }
        // The "this frame" switches: every update.
        if FRAME_ON.load(Ordering::Relaxed) > 0 {
            let kept: Vec<&'static str> = FLAGS_ON.lock().unwrap_or_else(|e| e.into_inner()).clone();
            for f in kept.iter().filter_map(|id| super::flags::flag(id)).filter(|f| f.frame) {
                // SAFETY: forwarded.
                let _ = unsafe { self.native_on(f.target, f.on.0, f.on.1) };
                for &also in f.also {
                    // SAFETY: forwarded.
                    let _ = unsafe { self.native_on(f.target, also, f.on.1) };
                }
            }
        }
        if frame >= KEPT_AT.load(Ordering::Relaxed) + KEEP_EVERY {
            KEPT_AT.store(frame, Ordering::Relaxed);
            let kept: Vec<&'static str> = FLAGS_ON.lock().unwrap_or_else(|e| e.into_inner()).clone();
            for id in kept {
                if let Some(f) = super::flags::flag(id).filter(|f| !f.frame) {
                    // SAFETY: forwarded.
                    let _ = unsafe { self.native_on(f.target, f.on.0, f.on.1) };
                    for &also in f.also {
                        // SAFETY: forwarded.
                        let _ = unsafe { self.native_on(f.target, also, f.on.1) };
                    }
                }
            }
            for (on, request) in [
                (GOD.load(Ordering::Relaxed), Request::God(true)),
                (INVISIBLE.load(Ordering::Relaxed), Request::Visible(false)),
                (NO_RAGDOLL.load(Ordering::Relaxed), Request::Ragdoll(false)),
                (AMMO.load(Ordering::Relaxed), Request::InfiniteAmmo(true)),
            ] {
                if on {
                    // SAFETY: forwarded.
                    let _ = unsafe { self.perform(&request, frame) };
                }
            }
        }
    }
}


/// Why the weapons page cannot be used now, if it cannot (build 1.0.2.1's code, the actions on).
pub fn weapons_ready() -> Option<&'static str> {
    if let Some(why) = not_ready(&[], &[]) {
        return Some(why);
    }
    let game = GAME.get()?;
    (!super::weapons::code_ok(game.base)).then_some("Oyunun silah kodu beklenen kod degil (baska surum?)")
}


fn tell(line: &str) {
    println!("werfesr menu   {line}");
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = line.to_owned();
    LAST_AT.fetch_add(1, Ordering::Relaxed);
}

/// Whether the title's thread has something of ours to do this frame.
fn work_waits(frame: u64) -> bool {
    QUEUE.try_lock().is_ok_and(|q| !q.is_empty())
        || PENDING_MODEL.try_lock().is_ok_and(|p| p.is_some())
        || SNAP.try_lock().is_ok_and(|p| p.is_some())
        || frame >= READ_AT.load(Ordering::Relaxed) + READ_EVERY
        || frame >= KEPT_AT.load(Ordering::Relaxed) + KEEP_EVERY
        || FRAME_ON.load(Ordering::Relaxed) > 0
        || NOCLIP.load(Ordering::Relaxed)
        || SUPER_JUMP.load(Ordering::Relaxed)
        || WEATHER_CYCLE.load(Ordering::Relaxed)
        || super::coop::on()
}

/// The flying mode (`flags` "noclip"): on, and when it last moved the player.
static NOCLIP: AtomicBool = AtomicBool::new(false);
static NOCLIP_LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// Metres a second, and with Shift held.
const NOCLIP_SPEED: f32 = 12.0;
const NOCLIP_FAST: f32 = 40.0;
/// How far "Ileri isinlan" goes.
const BLINK_METRES: f32 = 25.0;
/// "Super ziplama" (`flags` "super_jump"): on, and whether this jump was pushed already.
static SUPER_JUMP: AtomicBool = AtomicBool::new(false);
static JUMP_PUSHED: AtomicBool = AtomicBool::new(false);
/// The push up of a super jump and of "Araci ziplat", metres a second.
const SUPER_JUMP_UP: f32 = 14.0;
const VEHICLE_JUMP_UP: f32 = 10.0;
/// "Hava kendiliginden degissin" (`flags` "weather_cycle"): on, when the next change is due, and the turn.
static WEATHER_CYCLE: AtomicBool = AtomicBool::new(false);
static WEATHER_NEXT: Mutex<Option<std::time::Instant>> = Mutex::new(None);
static WEATHER_TURN: AtomicU32 = AtomicU32::new(0);
const WEATHER_EVERY: std::time::Duration = std::time::Duration::from_secs(180);

fn key_down(vk: i32) -> bool {
    // SAFETY: a plain query of the key's state.
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk) as u16 & 0x8000 != 0 }
}

/// A place as the natives take it: (x | y << 32, z).
fn packed(p: [f32; 3]) -> [u64; 2] {
    [u64::from(p[0].to_bits()) | u64::from(p[1].to_bits()) << 32, u64::from(p[2].to_bits())]
}

/// Where a pitch and heading (radians, as the camera's) look: forward, and right on the ground.
fn camera_axes(pitch: f32, heading: f32) -> ([f32; 3], [f32; 3]) {
    let (p, h) = (pitch, heading);
    ([-h.sin() * p.cos(), h.cos() * p.cos(), p.sin()], [h.cos(), h.sin(), 0.0])
}

/// Switches on that are given to the title every update (`Flag::frame`).
static FRAME_ON: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The title's update step calls this in place of its cheat input function.
extern "win64" fn frame_hook() {
    let Some(game) = GAME.get() else { return };
    // SAFETY: the title's own function, called where the title called it, with what it takes: nothing.
    unsafe { (game.cheats_update)() };
    let frame = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    if BROKEN.load(Ordering::Relaxed) || !work_waits(frame) {
        return;
    }
    let closure = Closure { data: TICKET.as_ptr().cast(), call: deferred, copy: copy_ticket, drop: drop_ticket };
    // SAFETY: the title's deferred call, as its cheat input function calls it for a typed cheat.
    unsafe { (game.defer)(places::CHEAT_QUEUE, &closure) };
}

unsafe extern "win64" fn deferred(_ticket: *mut u32) {
    let Some(game) = GAME.get() else { return };
    // SAFETY: this is the deferred call, on the title's thread.
    if catch_unwind(AssertUnwindSafe(|| unsafe { game.work() })).is_err() {
        BROKEN.store(true, Ordering::Relaxed);
        eprintln!("werfesr menu: the menu's work in the title failed; nothing more is done there");
    }
}

unsafe extern "win64" fn copy_ticket(to: *mut u32, from: *const u32) {
    if !to.is_null() && !from.is_null() {
        // SAFETY: the queue's storage for one entry and our ticket: four bytes each.
        unsafe { to.write_unaligned(from.read_unaligned()) };
    }
}

unsafe extern "win64" fn drop_ticket(_ticket: *mut u32) {}

// What the menu (another thread) reads and asks.

pub fn ask(request: Request) {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner()).push_back(request);
}

/// Whether the actions run (the title's code was found and its update step hooked).
pub fn on() -> bool {
    GAME.get().is_some()
}

/// Why something cannot be done now, if it cannot.
pub fn not_ready(natives: &[u64], sites: &[Site]) -> Option<&'static str> {
    let Some(game) = GAME.get() else { return Some("Menu kapali: oyunun kodu bulunamadi") };
    if BROKEN.load(Ordering::Relaxed) {
        return Some("Durdu: bir hata oldu (logda)");
    }
    if FRAMES.load(Ordering::Relaxed) == 0 {
        return Some("Oyun daha yukleniyor");
    }
    if !game.sites.has(sites) || natives.iter().any(|&h| game.natives.find(h).is_none()) {
        return Some("Bu exe'de bulunamadi");
    }
    None
}

pub const CHEAT_SITES: &[Site] = &[Site::CheatDispatch, Site::CheatTable, Site::PlayerPed];
pub const WANTED_SITES: &[Site] = &[Site::WantedSet, Site::WantedGet, Site::WantedLevelAt, Site::PlayerPed];
pub const CLOCK_SITES: &[Site] = &[Site::ClockSet, Site::ClockTime];
pub const PAUSE_SITES: &[Site] = &[Site::ClockPaused];
pub const WEATHER_SITES: &[Site] =
    &[Site::WeatherForce, Site::WeatherClear, Site::Weather, Site::WeatherTypes];
pub const GOD_NATIVES: &[u64] = &[PLAYER_PED_ID, SET_ENTITY_INVINCIBLE];
pub const TELEPORT_NATIVES: &[u64] = &[PLAYER_PED_ID, SET_ENTITY_COORDS, GET_ENTITY_COORDS];
pub const VISIBLE_NATIVES: &[u64] = &[PLAYER_PED_ID, SET_ENTITY_VISIBLE];
pub const RAGDOLL_NATIVES: &[u64] = &[PLAYER_PED_ID, SET_PED_CAN_RAGDOLL];
pub const AMMO_NATIVES: &[u64] = &[PLAYER_PED_ID, SET_PED_INFINITE_AMMO_CLIP];
pub const SCALE_NATIVES: &[u64] = &[SET_TIME_SCALE];
pub const SWITCH_NATIVES: &[u64] = &[VI_GET_SECONDARY_PLAYER_PED, CHANGE_PLAYER_PED];
pub const NEVER_NATIVES: &[u64] = &[SET_MAX_WANTED_LEVEL];
pub const MODEL_NATIVES: &[u64] = &[
    PLAYER_PED_ID,
    GET_PLAYER_INDEX,
    SET_PLAYER_MODEL,
    REQUEST_MODEL,
    HAS_MODEL_LOADED,
    SET_MODEL_AS_NO_LONGER_NEEDED,
    IS_MODEL_A_PED,
    IS_MODEL_IN_CDIMAGE,
    GET_ENTITY_MODEL,
];

pub fn set_kept(which: Kept, on: bool) {
    let flag = match which {
        Kept::God => &GOD,
        Kept::NeverWanted => &NEVER_WANTED,
        Kept::Invisible => &INVISIBLE,
        Kept::NoRagdoll => &NO_RAGDOLL,
        Kept::Ammo => &AMMO,
    };
    flag.store(on, Ordering::Relaxed);
}

pub fn kept(which: Kept) -> bool {
    match which {
        Kept::God => &GOD,
        Kept::NeverWanted => &NEVER_WANTED,
        Kept::Invisible => &INVISIBLE,
        Kept::NoRagdoll => &NO_RAGDOLL,
        Kept::Ammo => &AMMO,
    }
    .load(Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    God,
    NeverWanted,
    Invisible,
    NoRagdoll,
    Ammo,
}

/// Whether a switch of `super::flags::FLAGS` is on (as asked).
pub fn flag_on(id: &str) -> bool {
    FLAGS_ON.lock().unwrap_or_else(|e| e.into_inner()).contains(&id) || ONCE_ON.lock().unwrap_or_else(|e| e.into_inner()).contains(&id)
}

/// Asks for a switch on or off (`super::flags::FLAGS`).
pub fn set_flag(id: &'static str, on: bool) {
    let mut once = ONCE_ON.lock().unwrap_or_else(|e| e.into_inner());
    once.retain(|x| *x != id);
    if on {
        once.push(id);
    }
    drop(once);
    ask(Request::Flag(id, on));
}

/// Switches asked on (kept up or not), for the menu's boxes.
static ONCE_ON: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// The image's base (for `super::money`).
pub fn base() -> Option<usize> {
    GAME.get().map(|g| g.base)
}

/// Whether a native was found in this executable.
pub fn has_native(hash: u64) -> bool {
    GAME.get().is_some_and(|g| g.natives.find(hash).is_some())
}

pub fn wanted() -> i32 {
    WANTED.load(Ordering::Relaxed)
}

pub fn hour() -> i32 {
    HOUR.load(Ordering::Relaxed)
}

/// The player's state last read (`Status`), for the Discord presence.
pub fn status() -> Option<Status> {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn position() -> Option<[f32; 3]> {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner())
}

/// The model of the last person the player became.
pub fn nearest() -> Option<u64> {
    *NEAREST.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn first_model() -> u64 {
    FIRST_MODEL.load(Ordering::Relaxed)
}

pub fn checked() -> Vec<(u64, bool)> {
    CHECKED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The last line about what was done, and a count that changes with each.
pub fn last() -> (String, u32) {
    (LAST.lock().unwrap_or_else(|e| e.into_inner()).clone(), LAST_AT.load(Ordering::Relaxed))
}

/// The index of a weather name in the title's table, when it has one; a number is that index.
pub fn weather_index(name: &str) -> Option<u32> {
    let hashes = GAME.get()?.weather()?.hashes;
    if let Ok(at) = name.parse::<u32>() {
        return ((at as usize) < hashes.len()).then_some(at);
    }
    hashes.iter().position(|&h| h == joaat(name)).map(|i| i as u32)
}

/// The name hashes of the title's weathers, in its order; empty while it has no table.
pub fn weathers() -> Vec<u32> {
    GAME.get().and_then(|g| g.weather()).map(|w| w.hashes).unwrap_or_default()
}

/// With `LARP_WERFESR_MENU=1`: finds the title's code in the image just mapped and hooks its cheat update.
///
/// # Safety
/// `base` is the title's mapped image, and none of its code runs yet.
pub unsafe fn install(base: usize) {
    if !places::wanted() {
        return;
    }
    // SAFETY: forwarded; the hook is a function of this program.
    let (sites, hooked) = unsafe { places::install(base, frame_hook as extern "win64" fn() as usize) };
    for line in &sites.missing {
        println!("werfesr menu   bulunamadi: {line}");
    }
    if let Err(why) = hooked {
        println!("werfesr menu   kapali: {why}");
        return;
    }
    let (Some(update), Some(defer)) = (sites.get(Site::CheatsUpdate), sites.get(Site::Defer)) else { return };
    // SAFETY: the image's headers.
    let (size, _) = unsafe { places::sections(base) };
    let game = Game {
        base,
        size,
        // SAFETY: the addresses of the title's functions, found by their patterns.
        cheats_update: unsafe { std::mem::transmute::<usize, unsafe extern "win64" fn()>(base + update) },
        // SAFETY: as above.
        defer: unsafe { std::mem::transmute::<usize, unsafe extern "win64" fn(u32, *const Closure)>(base + defer) },
        sites,
        // SAFETY: the mapped image, none of its code running yet.
        natives: unsafe { larp_loader::natives::find(base) },
    };
    println!(
        "werfesr menu   acik (F4): oyunun hile adimi baglandi; {} / {} yer bulundu; {} native",
        game.sites.count(),
        places::SITES,
        game.natives.len()
    );
    let _ = GAME.set(game);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_keys_match_the_titles_vehicle_list() {
        // From the vehicle list (scripthook-vi, keys read from the title).
        assert_eq!(model_key("airbus"), 0xEEBA_E6AD_3830_E800);
        assert_eq!(model_key("Sultan"), 0x17E4_7FD6_41C9_4862);
    }

    #[test]
    fn a_vehicle_cheat_gives_the_spawn_it_calls() {
        let mut code = vec![0x48, 0x83, 0xEC, 0x28, 0x48, 0xB9];
        code.extend(0x1122_3344_5566_7788u64.to_le_bytes());
        code.push(0xE8);
        code.extend(0x100i32.to_le_bytes());
        assert_eq!(spawn_call_target(&code, 0x1000), Some(0x1000 + 19 + 0x100));
        code[0] = 0x90;
        assert_eq!(spawn_call_target(&code, 0x1000), None);
    }
}

#[cfg(test)]
mod noclip_tests {
    use super::{camera_axes, packed};

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    /// Heading 0 looks north (+Y), a quarter turn west (-X), as the title's headings turn; right is on the ground.
    #[test]
    fn the_camera_axes_follow_the_titles_headings() {
        let (f, r) = camera_axes(0.0, 0.0);
        assert!(near(f, [0.0, 1.0, 0.0]) && near(r, [1.0, 0.0, 0.0]));
        let (f, r) = camera_axes(0.0, std::f32::consts::FRAC_PI_2);
        assert!(near(f, [-1.0, 0.0, 0.0]) && near(r, [0.0, 1.0, 0.0]));
        let (f, _) = camera_axes(std::f32::consts::FRAC_PI_2, 0.0);
        assert!(near(f, [0.0, 0.0, 1.0]));
    }

    #[test]
    fn a_place_is_packed_as_the_natives_read_it() {
        let p = packed([1.0, 2.0, 3.0]);
        assert_eq!(p[0] as u32, 1.0f32.to_bits());
        assert_eq!((p[0] >> 32) as u32, 2.0f32.to_bits());
        assert_eq!(p[1] as u32, 3.0f32.to_bits());
    }
}
