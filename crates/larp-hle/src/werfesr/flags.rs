//! The menu's extra switches and one-shot actions, each as the natives that do it. From CptnTrainer
//! (CptnMathh, `victory-menu/src/game/actions.rs`, GPL-3.0-or-later), its items that are not marked [WIP]
//! there; the hashes are modpapi/scripthook-vi's native database for build 1.0.2.1 (CC BY 4.0). A float
//! argument is the f32's bits in the slot's low half.

/// What a native is called on: the player's ped (its reference, two slots), the player's index (one slot),
/// the player's last vehicle (its reference, two slots), or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Ped,
    Player,
    Vehicle,
    Global,
}

pub const PLAYER_ID: u64 = 0xBE0F_39BF_DF49_C015;
pub const GET_PLAYERS_LAST_VEHICLE: u64 = 0xF4F4_E615_D069_188D;
const SET_STAMINA_DEPLETION_MULTIPLIER: u64 = 0x7A27_6DB4_10A5_C2DD;
const SET_EVERYONE_IGNORE_PLAYER: u64 = 0x76DA_47AD_CB9C_F589;
const SET_PED_INFINITE_AMMO_ALL_WEAPONS: u64 = 0xB974_9640_0434_A90C;
const SET_PED_TO_PLAYER_WEAPON_DAMAGE_MODIFIER: u64 = 0xEE48_4EF5_2895_1B79;
const SET_PLAYER_SPECIAL_ABILITY_METER: u64 = 0x74C5_D2DA_F356_C98E;
pub const SET_VEHICLE_DAMAGE_ENABLED: u64 = 0x09BC_1070_B32D_8BD9;
pub const SET_VEHICLE_ENGINE_CAN_DEGRADE: u64 = 0x58E3_D977_B71B_3EC8;
pub const SET_VEHICLE_PARTS_DAMAGE_ENABLED: u64 = 0x5F3B_5E8B_3A87_F93A;
pub const SET_DISABLE_VEHICLE_PETROL_TANK_DAMAGE: u64 = 0x5DFF_E3EB_A86A_0418;
pub const SET_VEHICLE_ENGINE_HEALTH: u64 = 0x74B9_AB10_7423_A466;
pub const SET_VEHICLE_BODY_HEALTH: u64 = 0x0D73_985F_AA33_551B;
pub const SET_VEHICLE_PETROL_TANK_HEALTH: u64 = 0x1C41_36B3_954D_6E71;
const SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE: u64 = 0xE4B8_83B7_859A_CA96;
const SET_PED_GRAVITY: u64 = 0x4952_69F5_600B_B849;
const TURN_PLAYER_RADIO_OFF: u64 = 0xCCF4_C8D9_84F9_8D22;
const TURN_PLAYER_RADIO_ON: u64 = 0x5F75_7FE3_CEA9_DC72;
const SET_VEHICLE_FIXED: u64 = 0x562E_51A9_867E_ED7D;
const SET_VEHICLE_DIRT_LEVEL: u64 = 0x116E_A2F5_8A73_CB9F;
const PLACE_ENTITY_ON_GROUND_PROPERLY: u64 = 0x6188_D2D6_6A78_6EC4;
const SET_PED_ARMOUR: u64 = 0x3447_39AA_F8F2_9535;
const SET_PED_DRUNKNESS: u64 = 0xA4FB_052C_BF93_30AA;
const REFILL_AMMO_IN_CURRENT_PED_WEAPON: u64 = 0x543F_AA0B_F5D5_4848;
pub const IS_WAYPOINT_ACTIVE: u64 = 0x3954_A11B_DFD4_E440;
pub const GET_ACTIVE_WAYPOINT_COORDS: u64 = 0x3C08_78C4_D64C_F2F8;
pub const GET_GROUND_Z_AND_NORMAL: u64 = 0x9CE6_1954_D5D6_3565;
pub const REQUEST_COLLISION_AT_COORD: u64 = 0x9D5F_CC36_F5C8_DF0E;

// More of CptnTrainer's natives (its hashes; the ones scripthook-vi names agree) and a few the GTA6
// trainer from unknowncheats calls (names and arguments from scripthook-vi's database).
const SET_AMBIENT_PED_DENSITY_MULTIPLIER: u64 = 0x1DF5_91DA_54F2_AAC0;
const SET_PED_DENSITY_MULTIPLIER_THIS_FRAME: u64 = 0x20E1_0293_D13A_DD21;
const SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME: u64 = 0x03D8_4ECC_9F9C_8B14;
const SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME: u64 = 0x6F1E_15F3_E06E_2BBB;
const SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME: u64 = 0xC729_E2B5_0120_5689;
const SUPPRESS_CRIME_THIS_FRAME: u64 = 0x2A82_8C76_87AE_881B;
const SET_ALL_RANDOM_PEDS_FLEE_THIS_FRAME: u64 = 0xD0E2_14F5_2A3E_6759;
const SET_PLAYER_HEALTH_RECHARGE_MULTIPLIER: u64 = 0x1430_8F21_7766_3DBB;
const SET_VEHICLE_TYRES_CAN_BURST: u64 = 0xCAEF_901A_142F_5B16;
const SET_CUSTOM_VEHICLE_SPEED_MULTIPLIERS: u64 = 0x1B9C_1D15_8B72_0C17;
const SET_MIN_FUEL_LEVEL: u64 = 0x6B5A_E56C_DDA2_D72A;
const SET_PETROL_LEVEL_FRACTION: u64 = 0x27AF_2B2C_B362_AC7B;
const SET_NITROUS_LEVEL: u64 = 0xF860_8BD9_6BB7_A1E7;
const SET_VEHICLE_FORWARD_SPEED: u64 = 0x60ED_0918_0606_D50B;
const MODIFY_VEHICLE_TOP_SPEED: u64 = 0x8B35_3295_CA52_6C73;
const SET_VEHICLE_DOORS_LOCKED: u64 = 0xF8A2_AA26_6908_7595;
const SET_CREATE_RANDOM_COPS: u64 = 0xFDB2_AC92_EFD1_974D;
const SET_GRAVITY_LEVEL: u64 = 0x469B_4D71_49A5_CD26;
const DELETE_ALL_TRAINS: u64 = 0x7A0E_8008_5CED_F5EC;
const FORCE_LIGHTNING_FLASH: u64 = 0xAEF0_5F7F_C962_4A4D;
const CLEAR_PED_BLOOD_DAMAGE: u64 = 0x5A5B_A7E8_701D_D98A;
const CLEAR_PED_WETNESS: u64 = 0x255B_C181_638D_F889;
const CLEAR_PED_ENV_DIRT: u64 = 0x597B_AD5A_9A7A_26AA;
pub const CLEAR_AREA: u64 = 0x1588_2A4E_C477_D569;
pub const SET_MINIMAP_FOW_REVEAL_COORDINATE: u64 = 0xA991_3491_8CCB_7BFD;
pub const SET_MINIMAP_FOW_SHOULD_UPDATE: u64 = 0x0815_AC2C_9CD5_5EF4;

/// Every native of this module, for the test against the retail executable.
// Batch 2 (unknowncheats' movement and player group; argument layouts: scripthook-vi's database for 1.0.2.1).
/// (ped: 2, rate: float): the ped's animation speed, walking and running included.
pub const SET_PED_MOVE_RATE_OVERRIDE: u64 = 0x5AF5_C62E_F7A4_07F0;
/// (entity: 2, proofs: bits, special): what the entity takes no damage from.
pub const SET_ENTITY_PROOFS: u64 = 0x9076_F447_0511_F663;
/// (player ped: 2, on): the police take no notice of the player.
pub const SET_POLICE_IGNORE_PLAYER: u64 = 0x3CDC_5451_252F_7504;
/// (order) -> rotation in degrees, packed (x|y, z): pitch x, heading z.
pub const GET_GAMEPLAY_CAM_ROT: u64 = 0xA7D6_A859_FDAD_2D4A;
/// (entity: 2, on).
pub const FREEZE_ENTITY_POSITION: u64 = 0x294E_68AB_8261_0485;
/// (entity: 2, on, keep physics).
pub const SET_ENTITY_COMPLETELY_DISABLE_COLLISION: u64 = 0xB7EC_78A5_1FA7_F137;
/// (entity: 2, heading: float).
pub const SET_ENTITY_HEADING: u64 = 0xBA3B_9AE4_30D4_63F9;
/// (ped: 2, vehicle: 2, seat): -1 the driver's seat.
pub const SET_PED_INTO_VEHICLE: u64 = 0x61E3_F9C2_08A4_F29D;
/// (ped: 2, b1, b2, at get in) -> in a vehicle.
pub const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;

// Batch 3 (ideas from Menyoo DX12's feature list; hashes, argument cells and confidence ("corroborated" or
// better, each) from scripthook-vi's database for 1.0.2.1).
/// (ped: 2) -> bool: the ped is in a jump.
pub const IS_PED_JUMPING: u64 = 0xFF5F_4068_3125_43A6;
/// (entity: 2, relative) -> its velocity, packed as a place (x | y << 32, z).
pub const GET_ENTITY_SPEED_VECTOR: u64 = 0x95BE_623A_0D24_F67E;
/// (entity: 2, velocity: 2 (packed)).
pub const SET_ENTITY_VELOCITY: u64 = 0x9169_2E90_E366_4484;
/// (place: 2 (packed), type, damage scale: float, audible, invisible, camera shake: float).
pub const ADD_EXPLOSION: u64 = 0x6256_DACF_8290_A709;
/// (vehicle: 2, audible, invisible, entity: 2).
const EXPLODE_VEHICLE: u64 = 0x13A8_9628_8A23_1261;
/// (vehicle: 2, on, at once, no auto start).
const SET_VEHICLE_ENGINE_ON: u64 = 0x3465_D187_49B3_05EB;
/// (entity: 2, alpha 0-255, skin) and (entity: 2).
const SET_ENTITY_ALPHA: u64 = 0xE261_8458_F208_96D4;
const RESET_ENTITY_ALPHA: u64 = 0xB886_2654_8BB4_610B;
/// (intensity: float; below 0 the weather's own again).
const SET_RAIN: u64 = 0xD97C_F029_E6C2_03FA;
/// () -> the rain's level: a harmless call for switches the actions run themselves.
const GET_RAIN_LEVEL: u64 = 0x3ECF_DDB4_6CE4_A0B3;

pub const BATCH3_NATIVES: &[u64] = &[
    IS_PED_JUMPING,
    GET_ENTITY_SPEED_VECTOR,
    SET_ENTITY_VELOCITY,
    ADD_EXPLOSION,
    EXPLODE_VEHICLE,
    SET_VEHICLE_ENGINE_ON,
    SET_ENTITY_ALPHA,
    RESET_ENTITY_ALPHA,
    SET_RAIN,
    GET_RAIN_LEVEL,
];
const F_MINUS_1: u64 = (-1.0f32).to_bits() as u64;

pub const BATCH2_NATIVES: &[u64] = &[
    SET_PED_MOVE_RATE_OVERRIDE,
    SET_ENTITY_PROOFS,
    SET_POLICE_IGNORE_PLAYER,
    GET_GAMEPLAY_CAM_ROT,
    FREEZE_ENTITY_POSITION,
    SET_ENTITY_COMPLETELY_DISABLE_COLLISION,
    SET_ENTITY_HEADING,
    SET_PED_INTO_VEHICLE,
    IS_PED_IN_ANY_VEHICLE,
];

/// Every proof bit (bullet, fire, explosion, collision, melee, steam, drowning and the rest).
const ALL_PROOFS: u64 = 0xFFFF;
const F13: u64 = 1.3f32.to_bits() as u64;

pub const BATCH_NATIVES: &[u64] = &[
    SET_AMBIENT_PED_DENSITY_MULTIPLIER,
    SET_PED_DENSITY_MULTIPLIER_THIS_FRAME,
    SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME,
    SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME,
    SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME,
    SUPPRESS_CRIME_THIS_FRAME,
    SET_ALL_RANDOM_PEDS_FLEE_THIS_FRAME,
    SET_PLAYER_HEALTH_RECHARGE_MULTIPLIER,
    SET_VEHICLE_TYRES_CAN_BURST,
    SET_CUSTOM_VEHICLE_SPEED_MULTIPLIERS,
    SET_MIN_FUEL_LEVEL,
    SET_PETROL_LEVEL_FRACTION,
    SET_NITROUS_LEVEL,
    SET_VEHICLE_FORWARD_SPEED,
    MODIFY_VEHICLE_TOP_SPEED,
    SET_VEHICLE_DOORS_LOCKED,
    SET_CREATE_RANDOM_COPS,
    SET_GRAVITY_LEVEL,
    DELETE_ALL_TRAINS,
    FORCE_LIGHTNING_FLASH,
    CLEAR_PED_BLOOD_DAMAGE,
    CLEAR_PED_WETNESS,
    CLEAR_PED_ENV_DIRT,
    CLEAR_AREA,
    SET_MINIMAP_FOW_REVEAL_COORDINATE,
    SET_MINIMAP_FOW_SHOULD_UPDATE,
];

const F10: u64 = 10.0f32.to_bits() as u64;
const F15: u64 = 1.5f32.to_bits() as u64;
const F30: u64 = 30.0f32.to_bits() as u64;

pub const F0: u64 = 0.0f32.to_bits() as u64;
pub const F1: u64 = 1.0f32.to_bits() as u64;
const F5: u64 = 5.0f32.to_bits() as u64;
pub const F1000: u64 = 1000.0f32.to_bits() as u64;

/// A switch: what it is called on, the native and its arguments (after the target's) while on and while off,
/// and whether it is given to the title again now and then while on (a ped or vehicle made anew loses it).
#[derive(Debug, PartialEq)]
pub struct Flag {
    pub id: &'static str,
    pub label: &'static str,
    pub target: Target,
    pub on: (u64, &'static [u64]),
    pub off: (u64, &'static [u64]),
    pub keep: bool,
    /// Given to the title every update while on (a "this frame" native).
    pub frame: bool,
    /// More natives called on the same target with the same arguments as `on` / `off`.
    pub also: &'static [u64],
}

pub static FLAGS: &[Flag] = &[
    Flag {
        // Handled in `super::actions` (every update while on): moved with the keys where the camera looks.
        id: "noclip",
        label: "Ucma modu / noclip (WASD, Space yukari, Ctrl asagi, Shift hizli)",
        target: Target::Ped,
        on: (FREEZE_ENTITY_POSITION, &[1]),
        off: (FREEZE_ENTITY_POSITION, &[0]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "fast_run",
        label: "Hizli kosu ve yuruyus (x1.3)",
        target: Target::Ped,
        on: (SET_PED_MOVE_RATE_OVERRIDE, &[F13]),
        off: (SET_PED_MOVE_RATE_OVERRIDE, &[F1]),
        keep: true,
        frame: true,
        also: &[],
    },
    Flag {
        id: "proofs",
        label: "Hasar almaz: kursun, ates, patlama, carpma, dovus, bogulma",
        target: Target::Ped,
        on: (SET_ENTITY_PROOFS, &[ALL_PROOFS, 0]),
        off: (SET_ENTITY_PROOFS, &[0, 0]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "police_ignore",
        label: "Polis seni gormezden gelsin",
        target: Target::Ped,
        on: (SET_POLICE_IGNORE_PLAYER, &[1]),
        off: (SET_POLICE_IGNORE_PLAYER, &[0]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "stamina",
        label: "Sinirsiz dayaniklilik",
        target: Target::Ped,
        on: (SET_STAMINA_DEPLETION_MULTIPLIER, &[F0]),
        off: (SET_STAMINA_DEPLETION_MULTIPLIER, &[F1]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "noiseless",
        label: "Kimse umursamasin",
        target: Target::Ped,
        on: (SET_EVERYONE_IGNORE_PLAYER, &[1]),
        off: (SET_EVERYONE_IGNORE_PLAYER, &[0]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "focus",
        label: "Sinirsiz odak",
        target: Target::Ped,
        on: (SET_PLAYER_SPECIAL_ABILITY_METER, &[0, F1]),
        off: (SET_PLAYER_SPECIAL_ABILITY_METER, &[0, F1]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "all_ammo",
        label: "Tum silahlara sinirsiz mermi",
        target: Target::Ped,
        on: (SET_PED_INFINITE_AMMO_ALL_WEAPONS, &[1]),
        off: (SET_PED_INFINITE_AMMO_ALL_WEAPONS, &[0]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "damage",
        label: "Guclu atis (hasar x5)",
        target: Target::Ped,
        on: (SET_PED_TO_PLAYER_WEAPON_DAMAGE_MODIFIER, &[F5]),
        off: (SET_PED_TO_PLAYER_WEAPON_DAMAGE_MODIFIER, &[F1]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "seatbelt",
        label: "Emniyet kemeri (aractan ucma)",
        target: Target::Ped,
        on: (SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE, &[0]),
        off: (SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE, &[1]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "moon",
        label: "Ay yercekimi",
        target: Target::Ped,
        on: (SET_PED_GRAVITY, &[0]),
        off: (SET_PED_GRAVITY, &[1]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "vehicle_god",
        label: "Arac hasar almasin",
        target: Target::Vehicle,
        on: (SET_VEHICLE_DAMAGE_ENABLED, &[0]),
        off: (SET_VEHICLE_DAMAGE_ENABLED, &[1]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "radio_off",
        label: "Radyo kapali",
        target: Target::Global,
        on: (TURN_PLAYER_RADIO_OFF, &[]),
        off: (TURN_PLAYER_RADIO_ON, &[]),
        keep: false,
        frame: false,
        also: &[],
    },
    // The player.
    Flag {
        id: "no_crime",
        label: "Suclar bildirilmesin (polis gelmez)",
        target: Target::Ped,
        on: (SUPPRESS_CRIME_THIS_FRAME, &[0xFFFF_FFFF, 0, 0, 0]),
        off: (SUPPRESS_CRIME_THIS_FRAME, &[0xFFFF_FFFE, 0, 0, 0]),
        keep: true,
        frame: true,
        also: &[],
    },
    Flag {
        id: "regen",
        label: "Can hizli dolsun (x10)",
        target: Target::Player,
        on: (SET_PLAYER_HEALTH_RECHARGE_MULTIPLIER, &[F10]),
        off: (SET_PLAYER_HEALTH_RECHARGE_MULTIPLIER, &[F1]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "panic",
        label: "Etraftaki herkes kacsin",
        target: Target::Ped,
        on: (SET_ALL_RANDOM_PEDS_FLEE_THIS_FRAME, &[]),
        off: (SET_ALL_RANDOM_PEDS_FLEE_THIS_FRAME, &[]),
        keep: true,
        frame: true,
        also: &[],
    },
    // The vehicle.
    Flag {
        id: "vehicle_speed",
        label: "Arac hizi x1.5",
        target: Target::Vehicle,
        on: (SET_CUSTOM_VEHICLE_SPEED_MULTIPLIERS, &[F15, F15, F15]),
        off: (SET_CUSTOM_VEHICLE_SPEED_MULTIPLIERS, &[F1, F1, F1]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "tyres",
        label: "Lastikler patlamasin",
        target: Target::Vehicle,
        on: (SET_VEHICLE_TYRES_CAN_BURST, &[0]),
        off: (SET_VEHICLE_TYRES_CAN_BURST, &[1]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "fuel",
        label: "Sinirsiz yakit ve nitro",
        target: Target::Vehicle,
        on: (SET_MIN_FUEL_LEVEL, &[F1]),
        off: (SET_MIN_FUEL_LEVEL, &[F0]),
        keep: true,
        frame: false,
        also: &[SET_PETROL_LEVEL_FRACTION, SET_NITROUS_LEVEL],
    },
    // The world.
    Flag {
        id: "no_traffic",
        label: "Trafik yok",
        target: Target::Global,
        on: (SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME, &[F0]),
        off: (SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME, &[F1]),
        keep: true,
        frame: true,
        also: &[SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME, SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME],
    },
    Flag {
        id: "no_peds",
        label: "Yaya yok",
        target: Target::Global,
        on: (SET_PED_DENSITY_MULTIPLIER_THIS_FRAME, &[F0]),
        off: (SET_PED_DENSITY_MULTIPLIER_THIS_FRAME, &[F1]),
        keep: true,
        frame: true,
        also: &[SET_AMBIENT_PED_DENSITY_MULTIPLIER],
    },
    Flag {
        id: "no_cops",
        label: "Rastgele polis cikmasin",
        target: Target::Global,
        on: (SET_CREATE_RANDOM_COPS, &[0]),
        off: (SET_CREATE_RANDOM_COPS, &[1]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "low_gravity",
        label: "Dusuk yercekimi (dunya)",
        target: Target::Global,
        on: (SET_GRAVITY_LEVEL, &[1]),
        off: (SET_GRAVITY_LEVEL, &[0]),
        keep: true,
        frame: false,
        also: &[],
    },
    // Batch 3.
    Flag {
        // Handled in `super::actions` (every update while on): a jump gets a push up.
        id: "super_jump",
        label: "Super ziplama (dusus hasari icin 'Hasar almaz'i da ac)",
        target: Target::Ped,
        on: (IS_PED_JUMPING, &[]),
        off: (IS_PED_JUMPING, &[]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "ghost",
        label: "Hayalet (yari saydam karakter)",
        target: Target::Ped,
        on: (SET_ENTITY_ALPHA, &[100, 0]),
        off: (RESET_ENTITY_ALPHA, &[]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        id: "rain",
        label: "Yagmur yagdir",
        target: Target::Global,
        on: (SET_RAIN, &[F1]),
        off: (SET_RAIN, &[F_MINUS_1]),
        keep: true,
        frame: false,
        also: &[],
    },
    Flag {
        // Handled in `super::actions`: the next weather of the menu's list every few minutes.
        id: "weather_cycle",
        label: "Hava kendiliginden degissin (3 dakikada bir)",
        target: Target::Global,
        on: (GET_RAIN_LEVEL, &[]),
        off: (GET_RAIN_LEVEL, &[]),
        keep: true,
        frame: false,
        also: &[],
    },
];

/// A one-shot action: its target, native and arguments (after the target's).
#[derive(Debug, PartialEq)]
pub struct Oneshot {
    pub id: &'static str,
    pub label: &'static str,
    pub target: Target,
    pub hash: u64,
    pub args: &'static [u64],
}

pub static ONESHOTS: &[Oneshot] = &[
    // Handled in `super::actions`.
    Oneshot { id: "blink", label: "Ileri isinlan (baktigin yone 25 m)", target: Target::Ped, hash: GET_GAMEPLAY_CAM_ROT, args: &[] },
    Oneshot { id: "into_last_vehicle", label: "Son bindigin araca isinlan (sofor koltugu)", target: Target::Ped, hash: SET_PED_INTO_VEHICLE, args: &[] },
    // Handled in `super::actions` (co-op, `super::coop`).
    Oneshot { id: "coop_goto", label: "Co-op: arkadasinin yanina isinlan", target: Target::Ped, hash: SET_PED_INTO_VEHICLE, args: &[] },
    Oneshot { id: "armour", label: "Tam zirh", target: Target::Ped, hash: SET_PED_ARMOUR, args: &[100] },
    Oneshot { id: "max_ammo", label: "Mermiyi doldur", target: Target::Ped, hash: REFILL_AMMO_IN_CURRENT_PED_WEAPON, args: &[] },
    Oneshot { id: "drunk", label: "Sarhos ol", target: Target::Ped, hash: SET_PED_DRUNKNESS, args: &[1, F1] },
    Oneshot { id: "repair", label: "Araci tamir et", target: Target::Vehicle, hash: SET_VEHICLE_FIXED, args: &[] },
    Oneshot { id: "clean", label: "Araci temizle", target: Target::Vehicle, hash: SET_VEHICLE_DIRT_LEVEL, args: &[F0] },
    Oneshot { id: "flip", label: "Araci duzelt (ters donduyse)", target: Target::Vehicle, hash: PLACE_ENTITY_ON_GROUND_PROPERLY, args: &[1] },
    Oneshot { id: "clean_ped", label: "Kan, islaklik ve kiri temizle", target: Target::Ped, hash: CLEAR_PED_BLOOD_DAMAGE, args: &[] },
    Oneshot { id: "boost", label: "Hiz patlamasi (anlik)", target: Target::Vehicle, hash: SET_VEHICLE_FORWARD_SPEED, args: &[F30, 0] },
    Oneshot { id: "top_speed", label: "Azami hizi artir (x1.5)", target: Target::Vehicle, hash: MODIFY_VEHICLE_TOP_SPEED, args: &[F15] },
    Oneshot { id: "unlock", label: "Kapi kilitlerini ac", target: Target::Vehicle, hash: SET_VEHICLE_DOORS_LOCKED, args: &[1] },
    Oneshot { id: "clear_area", label: "Cevreyi temizle (50 m)", target: Target::Global, hash: CLEAR_AREA, args: &[] },
    Oneshot { id: "reveal_map", label: "Haritayi ac (4 km)", target: Target::Global, hash: SET_MINIMAP_FOW_REVEAL_COORDINATE, args: &[] },
    Oneshot { id: "lightning", label: "Yildirim caktir", target: Target::Global, hash: FORCE_LIGHTNING_FLASH, args: &[] },
    Oneshot { id: "no_trains", label: "Trenleri kaldir", target: Target::Global, hash: DELETE_ALL_TRAINS, args: &[] },
    // Batch 3. Handled in `super::actions`.
    Oneshot { id: "explode_look", label: "Baktigin yere patlama (25 m)", target: Target::Ped, hash: ADD_EXPLOSION, args: &[] },
    Oneshot { id: "vehicle_jump", label: "Araci ziplat", target: Target::Vehicle, hash: SET_ENTITY_VELOCITY, args: &[] },
    // Batch 3, plain calls.
    Oneshot { id: "engine_on", label: "Motoru aninda calistir", target: Target::Vehicle, hash: SET_VEHICLE_ENGINE_ON, args: &[1, 1, 0] },
    Oneshot { id: "explode_vehicle", label: "Son binilen araci patlat (icindeysen sen de)", target: Target::Vehicle, hash: EXPLODE_VEHICLE, args: &[1, 0, 0, 0] },
];

/// More natives a one-shot calls on the same target with the same arguments.
pub fn oneshot_also(id: &str) -> &'static [u64] {
    match id {
        "clean_ped" => &[CLEAR_PED_WETNESS, CLEAR_PED_ENV_DIRT],
        _ => &[],
    }
}

pub fn flag(id: &str) -> Option<&'static Flag> {
    FLAGS.iter().find(|f| f.id == id)
}

pub fn oneshot(id: &str) -> Option<&'static Oneshot> {
    ONESHOTS.iter().find(|o| o.id == id)
}

/// The natives of a target.
pub fn target_natives(target: Target) -> &'static [u64] {
    match target {
        Target::Ped => &[super::actions::PLAYER_PED_ID],
        Target::Player => &[PLAYER_ID],
        Target::Vehicle => &[GET_PLAYERS_LAST_VEHICLE],
        Target::Global => &[],
    }
}

/// Teleport places: the cities (CptnTrainer, measured in game) and its lists of places (name, x, y, z).
pub const CITIES: &[(&str, [f32; 3])] = &[
    ("Vice City", [-701.0, 1130.7, 3.2]),
    ("Vice Beach", [1711.3, 1502.9, 5.1]),
    ("Leonida Keys", [-2888.6, -6388.4, 4.8]),
    ("Grassrivers", [-4901.0, -2512.8, 2.8]),
    ("Ambrosia", [-2878.4, 4182.5, 23.7]),
    ("Port Gellhorn", [-6348.0, 3608.4, 8.1]),
    ("Mount Kalaga", [-4023.0, 7205.6, 65.7]),
];

/// A list of places, from CptnTrainer's `data/*.txt` (`{"name":..,"x":..,"y":..,"z":..},` a line).
pub fn places(text: &'static str) -> Vec<(String, [f32; 3])> {
    text.lines()
        .filter_map(|line| {
            let field = |key: &str| -> Option<&str> {
                let at = line.find(&format!("\"{key}\":"))? + key.len() + 3;
                let rest = &line[at..];
                let end = rest.find([',', '}']).unwrap_or(rest.len());
                Some(rest[..end].trim().trim_matches('"'))
            };
            let num = |key: &str| field(key)?.parse::<f32>().ok().filter(|v| v.is_finite());
            Some((field("name")?.to_owned(), [num("x")?, num("y")?, num("z").unwrap_or(0.0)]))
        })
        .collect()
}

pub const PLACE_LISTS: &[(&str, &str)] = &[
    ("Benzersiz araclar", include_str!("places/uniquevehicle.txt")),
    ("Vice City dukkanlari", include_str!("places/easyvicecityshop.txt")),
    ("Kolay sirlar (easter egg)", include_str!("places/eastereggs.txt")),
    ("Koleksiyon kartlari", include_str!("places/card.txt")),
    ("WAiNK tarama noktalari", include_str!("places/wand.txt")),
];
