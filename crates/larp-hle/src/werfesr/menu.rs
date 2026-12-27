//! The menu F4 opens over the game: pages of switches, actions and lists that ask the title's thread for the game actions
//! (`super::actions`). Driven by the keyboard (arrows, Enter, Backspace or Esc, Tab and the page keys), a pad (d-pad, A, B, the shoulders)
//! or the mouse; while it is open the title gets none of them. Drawn as glass, like the settings menu (`larp_gpu::overlay::cam`).
//! What its items are called is in `super::words`.
//!
//! A value with arrows (the hour, the weather, the wanted level, the game's speed) is given to the title once it was let alone for a
//! moment, or at once with Enter.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use larp_game::panel::{Tongue, say, tongue};
use larp_gpu::overlay::cam::{Control, Detail, Hit, LINES, Line, Part, Tab, Tone, View};
use larp_gpu::overlay::cam_stage;

use super::actions::{self as act, Kept, Request};
use super::cheats;
use super::flags::{self as fl, CITIES, PLACE_LISTS};
use super::words;

const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(80);
/// A value stepped with the arrows reaches the title after this long without another step.
const SETTLES_AFTER: Duration = Duration::from_millis(700);
/// The page is looked at again this often while nothing is pressed: where the player is, what the title answered.
const LOOKS_EVERY: Duration = Duration::from_millis(200);

const VK_F4: u8 = 0x73;
const VK_BACK: u8 = 0x08;
const VK_TAB: u8 = 0x09;
const VK_RETURN: u8 = 0x0D;
const VK_ESCAPE: u8 = 0x1B;
const VK_PAGE_UP: u8 = 0x21;
const VK_PAGE_DOWN: u8 = 0x22;
const VK_LEFT: u8 = 0x25;
const VK_UP: u8 = 0x26;
const VK_RIGHT: u8 = 0x27;
const VK_DOWN: u8 = 0x28;

const UP: u32 = 1;
const DOWN: u32 = 2;
const LEFT: u32 = 4;
const RIGHT: u32 = 8;
const OK: u32 = 0x10;
const BACK: u32 = 0x20;
const PREVIOUS: u32 = 0x40;
const NEXT: u32 = 0x80;

/// Pad bits the menu is given: d-pad, A, B, the shoulders (in this order).
pub const PAD_UP: u32 = 1;
pub const PAD_DOWN: u32 = 2;
pub const PAD_LEFT: u32 = 4;
pub const PAD_RIGHT: u32 = 8;
pub const PAD_A: u32 = 0x10;
pub const PAD_B: u32 = 0x20;
pub const PAD_PREVIOUS: u32 = 0x40;
pub const PAD_NEXT: u32 = 0x80;

/// A vehicle the title has: its model's name, the kind it is listed under and its key.
struct Vehicle {
    name: String,
    kind: usize,
    key: u64,
}

/// The kinds of the vehicle list, and the models that are not of the first.
const KINDS: [(&str, &str, &[&str]); 5] = [
    ("Arabalar ve diğerleri", "Cars and others", &[]),
    (
        "Motosiklet ve küçük araçlar",
        "Motorcycles and small ones",
        &[
            "caddy2", "carbonrs", "cliffhanger", "cruiser", "eboost", "enduro", "fcr", "golfcarthotrod", "lectro", "manchez", "mobilityscooter", "nightblade2", "pulsebike", "scorcher", "lombike",
        ],
    ),
    (
        "Kamyon, otobüs ve iş araçları",
        "Trucks, buses and work",
        &[
            "airbus", "airmule", "airtug", "ambulance2", "apc", "benson", "biff", "bulldozer", "bus2_dmg", "bus2_frag", "crane", "crusher", "digger", "dump", "firetruk2", "forklift", "marshall", "rentalbus",
            "rubble", "ripley", "shuttle", "sprayer", "spreader", "muckspreader", "stockade", "taco", "tankercar", "telehandler", "towtruck", "tractor2", "burrito", "rumpo", "wastelander",
        ],
    ),
    ("Deniz araçları", "On water", &["coastguard", "inflatableflamingo", "pontoon", "seaenchantress", "swamp"]),
    (
        "Hava araçları, tren ve römork",
        "In the air, trains and trailers",
        &[
            "buzzard", "jet", "jet2", "lazer", "mallard", "polmav", "seacab", "seasparrow", "shamal", "freight", "freightgrain", "freighttrailer", "metrotrain2", "train", "traincar2", "baletrailer", "traileradvert",
            "trailerboats4", "trailerboats5", "trailerfuel", "trailergenerator", "trailergooseneck", "trailerjetfuel", "trailermotorbike", "trailersmoker", "trailertip", "trailerwyman",
        ],
    ),
];

/// The vehicles the title has (`vehicles.txt`), kind by kind.
fn vehicles() -> &'static [Vehicle] {
    static LIST: std::sync::OnceLock<Vec<Vehicle>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        let mut list: Vec<Vehicle> = include_str!("vehicles.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let (name, key) = l.split_once(' ')?;
                let key = u64::from_str_radix(key.trim().trim_start_matches("0x"), 16).ok()?;
                let kind = KINDS.iter().position(|k| k.2.contains(&name)).unwrap_or(0);
                Some(Vehicle { name: model_name(name), kind, key })
            })
            .collect();
        list.sort_by_key(|v| v.kind);
        list
    })
}

/// A model's name as a name: `carbonrs` is Carbonrs, `gauntlet4` Gauntlet 4.
fn model_name(model: &str) -> String {
    let mut out = String::new();
    let mut was_digit = false;
    for (i, c) in model.chars().enumerate() {
        let c = if c == '_' { ' ' } else { c };
        if c.is_ascii_digit() && !was_digit && i > 0 {
            out.push(' ');
        }
        was_digit = c.is_ascii_digit();
        if i == 0 { out.extend(c.to_uppercase()) } else { out.push(c) }
    }
    out
}

/// Character model names tried by default; the title says which it has (IS_MODEL_A_PED). More can be
/// written, one a line, in `werfesr-karakterler.txt` beside the settings.
const CHARACTERS: &[&str] = &[
    "player_jason", "player_lucia", "jason", "lucia", "ig_jason", "ig_lucia", "cs_jason", "cs_lucia", "chester", "ig_chester", "shanese", "ig_shanese", "vicki", "ig_vicki", "boobie", "ig_boobie", "dre_quan",
    "ig_dre_quan", "bae_luxe", "ig_bae_luxe", "raul", "ig_raul", "cal", "ig_cal", "brian", "ig_brian", "jason_duval", "lucia_caminos", "niko", "niko_bellic", "nikobellic", "ig_niko", "player_niko",
];

/// A page: an entry of the rail, or one of the lists behind it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Page {
    Player,
    Vehicle,
    Weapons,
    Teleport,
    World,
    Characters,
    Money,
    Cheats,
    Vehicles,
    Cities,
    Places(usize),
}

struct Entry {
    page: Page,
    icon: char,
    name: [&'static str; 2],
    about: [&'static str; 2],
}

const fn entry(page: Page, icon: char, name: [&'static str; 2], about: [&'static str; 2]) -> Entry {
    Entry { page, icon, name, about }
}

/// The rail.
static RAIL: &[Entry] = &[
    entry(Page::Player, '\u{E77B}', ["Oyuncu", "Player"], ["Can, polis, hareket ve görünüş.", "Health, police, moving and looks."]),
    entry(Page::Vehicle, '\u{E804}', ["Araç", "Vehicle"], ["Son bindiğin araç için geçerlidir.", "For the vehicle you were in last."]),
    entry(Page::Weapons, '\u{F272}', ["Silahlar", "Weapons"], ["Seçtiğin silah mermisiyle birlikte eline gelir.", "The weapon you choose comes with its ammunition."]),
    entry(Page::Teleport, '\u{E707}', ["Işınlanma", "Teleport"], ["Haritanın her yerine tek tuşla git.", "Anywhere on the map with one press."]),
    entry(Page::World, '\u{E909}', ["Dünya", "World"], ["Saat, hava, trafik ve yerçekimi.", "Time, weather, traffic and gravity."]),
    entry(Page::Characters, '\u{E716}', ["Karakter", "Character"], ["Başka birinin görünüşüne geç, sonra geri dön.", "Take somebody else's looks, and come back."]),
    entry(Page::Money, '\u{E8C7}', ["Para", "Money"], ["Oyunun kendi para hilesi kullanılır.", "With the game's own money cheat."]),
    entry(
        Page::Cheats,
        '\u{E945}',
        ["Oyunun hileleri", "The game's cheats"],
        ["Kodu menü girer. Oyun, bu kaydı hileli diye işaretler.", "The menu enters the code. The game marks the save as cheated."],
    ),
];

/// What a line does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do {
    Nothing,
    Open(Page),
    Kept(Kept),
    Flag(&'static fl::Flag),
    Once(&'static fl::Oneshot),
    Heal,
    Wanted,
    WantedClear,
    Scale,
    Spawn(usize),
    WeaponList,
    Weapon(usize),
    Waypoint,
    Lift(f32),
    Slot,
    SaveSpot,
    GoSpot,
    City(usize),
    Place(usize, usize),
    Hour,
    Hours(i32),
    ClockPaused(bool),
    Weather,
    WeatherFree,
    Switch,
    Nearest,
    SaveNearest,
    Original,
    Model(usize),
    Money(usize),
    Cheat(&'static cheats::Cheat),
}

struct Row {
    label: String,
    about: String,
    control: Control,
    act: Do,
    /// Why it cannot be done now.
    why: Option<&'static str>,
}

struct Menu {
    open: bool,
    page: Page,
    cursor: usize,
    top: usize,
    /// Where the cursor and the list were on the pages left.
    left_at: Option<HashMap<Page, (usize, usize)>>,
    held: u32,
    keys: Vec<u8>,
    pad: u32,
    repeat: Option<(u32, Instant)>,
    swallow: bool,
    /// Choices on lines with arrows: wanted level, hour, weather, time scale, saved place slot.
    wanted: i32,
    hour: i32,
    weather: usize,
    scale: usize,
    slot: usize,
    /// The choice that waits to be given to the title.
    settles: Option<(Do, Instant)>,
    saved: [Option<[f32; 3]>; 3],
    characters: Vec<(String, u64)>,
    note: Option<(String, Tone)>,
    last_seen: u32,
    looked: Option<Instant>,
    bar_held: bool,
    settings_dir: Option<PathBuf>,
}

static MENU: Mutex<Option<Menu>> = Mutex::new(None);

const SCALES: [f32; 4] = [1.0, 0.7, 0.5, 0.3];

fn with<T>(f: impl FnOnce(&mut Menu) -> T) -> T {
    let mut guard = MENU.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(|| Menu {
        open: false,
        page: Page::Player,
        cursor: 0,
        top: 0,
        left_at: None,
        held: 0,
        keys: Vec::new(),
        pad: 0,
        repeat: None,
        swallow: false,
        wanted: 0,
        hour: 12,
        weather: 0,
        scale: 0,
        slot: 0,
        settles: None,
        saved: [None; 3],
        characters: Vec::new(),
        note: None,
        last_seen: 0,
        looked: None,
        bar_held: false,
        settings_dir: None,
    }))
}

/// Where the settings file is: `werfesr-karakterler.txt` is read beside it.
pub fn set_settings_file(path: &std::path::Path) {
    with(|m| m.settings_dir = path.parent().map(PathBuf::from));
}

/// The saved people and the model names tried: `werfesr-karakterler.txt` (a line: `0x<key> <label>` for a
/// saved person, else a model name), then the built-in names.
fn characters(m: &Menu) -> Vec<(String, u64)> {
    let mut list: Vec<(String, u64)> = Vec::new();
    if let Some(file) = people_file(m) {
        match std::fs::read_to_string(&file) {
            Ok(text) => {
                for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';') && !l.starts_with('#')) {
                    let (first, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
                    match first.strip_prefix("0x").and_then(|h| u64::from_str_radix(h, 16).ok()) {
                        Some(key) => list.push((if rest.trim().is_empty() { format!("Kisi {key:#x}") } else { rest.trim().to_owned() }, key)),
                        None => list.push((line.to_owned(), act::model_key(line))),
                    }
                }
            }
            Err(_) => {
                let _ = std::fs::write(
                    &file,
                    "; F4 menusu: kaydedilen kisiler (0x<anahtar> <isim>) ve denenecek model adlari (ornek: player_jason).\r\n\
                     ; F4 > Karakter > Yanindaki kisiye donus, sonra Son donustugun kisiyi kaydet: buraya yazilir.\r\n",
                );
            }
        }
    }
    list.extend(CHARACTERS.iter().map(|n| ((*n).to_owned(), act::model_key(n))));
    let mut seen = std::collections::HashSet::new();
    list.retain(|(_, key)| seen.insert(*key));
    list
}

fn people_file(m: &Menu) -> Option<PathBuf> {
    m.settings_dir.as_ref().map(|d| d.join("werfesr-karakterler.txt"))
}

fn read_characters(m: &mut Menu) {
    m.characters = characters(m);
    act::ask(Request::CheckModels(m.characters.iter().map(|c| c.1).collect()));
}

/// Keeps the last person the player became in `werfesr-karakterler.txt`.
fn save_nearest(m: &mut Menu, t: Tongue) {
    let (Some(key), Some(file)) = (act::nearest(), people_file(m)) else { return };
    let n = m.characters.iter().filter(|c| c.0.starts_with("Kisi ")).count() + 1;
    let line = format!("0x{key:016X} Kisi {n}\r\n");
    use std::io::Write as _;
    let ok = std::fs::OpenOptions::new().create(true).append(true).open(&file).and_then(|mut f| f.write_all(line.as_bytes())).is_ok();
    read_characters(m);
    m.note = Some(if ok {
        (format!("{} {n}", say(t, "Listeye eklendi: Kişi", "Added to the list: Person")), Tone::Good)
    } else {
        (say(t, "Kaydedilemedi: werfesr-karakterler.txt yazılamıyor.", "Not saved: werfesr-karakterler.txt cannot be written.").into(), Tone::Danger)
    });
}

/// The lists of `PLACE_LISTS`, read once. Places of the same name are numbered.
fn places(i: usize) -> &'static [(String, [f32; 3])] {
    static LISTS: std::sync::OnceLock<Vec<Vec<(String, [f32; 3])>>> = std::sync::OnceLock::new();
    LISTS
        .get_or_init(|| {
            PLACE_LISTS
                .iter()
                .map(|(_, text)| {
                    let list = fl::places(text);
                    let count = |name: &str| list.iter().filter(|p| p.0 == name).count();
                    let mut so_far: HashMap<&str, usize> = HashMap::new();
                    list.iter()
                        .map(|(name, at)| {
                            let n = so_far.entry(name).or_default();
                            *n += 1;
                            let shown = if name == "waink_locations" { "WAiNK" } else { name };
                            (if count(name) > 1 { format!("{shown} {n}") } else { shown.to_owned() }, *at)
                        })
                        .collect()
                })
                .collect()
        })
        .get(i)
        .map_or(&[], Vec::as_slice)
}

/// Whether the menu is open.
pub fn open() -> bool {
    with(|m| m.open)
}

fn native_why(natives: &[u64], target: fl::Target) -> Option<&'static str> {
    let mut all: Vec<u64> = natives.to_vec();
    all.extend_from_slice(fl::target_natives(target));
    act::not_ready(&all, &[])
}

/// Builds the lines of a page.
struct Rows {
    list: Vec<Row>,
    t: Tongue,
}

impl Rows {
    fn heading(&mut self, turkish: &str, english: &str) {
        let label = if self.t == Tongue::Turkish { turkish } else { english };
        self.heading_of(label.to_owned());
    }

    fn heading_of(&mut self, label: String) {
        self.list.push(Row { label, about: String::new(), control: Control::Heading, act: Do::Nothing, why: None });
    }

    /// A line of `super::words`.
    fn item(&mut self, id: &str, control: Control, act: Do, why: Option<&'static str>) {
        let words = words::of(id);
        self.list.push(Row {
            label: words.map_or(id, |w| w.name(self.t)).to_owned(),
            about: words.map_or("", |w| w.about(self.t)).to_owned(),
            control,
            act,
            why,
        });
    }

    fn named(&mut self, label: String, about: &str, control: Control, act: Do, why: Option<&'static str>) {
        self.list.push(Row { label, about: about.to_owned(), control, act, why });
    }

    fn does(&self) -> Control {
        Control::Do(say(self.t, "Uygula", "Do it").into())
    }

    /// Switches and one-shots of `super::flags`, by their ids.
    fn of_flags(&mut self, ids: &[&str]) {
        for id in ids {
            if let Some(f) = fl::flag(id) {
                self.item(id, Control::Switch(act::flag_on(f.id)), Do::Flag(f), native_why(&[f.on.0, f.off.0], f.target));
            } else if let Some(o) = fl::oneshot(id) {
                let does = self.does();
                self.item(id, does, Do::Once(o), native_why(&[o.hash], o.target));
            }
        }
    }

    fn kept(&mut self, id: &str, which: Kept, why: Option<&'static str>) {
        self.item(id, Control::Switch(act::kept(which)), Do::Kept(which), why);
    }
}

fn spot(p: [f32; 3]) -> String {
    format!("{:.0}, {:.0}, {:.0}", p[0], p[1], p[2])
}

/// The lines of the page.
fn rows(m: &Menu, t: Tongue) -> Vec<Row> {
    let mut r = Rows { list: Vec::new(), t };
    let does = r.does();
    match m.page {
        Page::Player => {
            r.heading("Can ve zırh", "Health and armour");
            r.kept("god", Kept::God, act::not_ready(act::GOD_NATIVES, &[]));
            r.item("heal", does.clone(), Do::Heal, act::not_ready(&[], act::CHEAT_SITES));
            r.of_flags(&["armour", "proofs", "regen"]);
            r.kept("ragdoll", Kept::NoRagdoll, act::not_ready(act::RAGDOLL_NATIVES, &[]));
            r.heading("Polis", "Police");
            let why = act::not_ready(&[], act::WANTED_SITES);
            r.item("wanted", Control::Choice(stars(m.wanted, t)), Do::Wanted, why);
            r.item("wanted_clear", does.clone(), Do::WantedClear, why);
            r.kept("never", Kept::NeverWanted, act::not_ready(act::NEVER_NATIVES, act::WANTED_SITES));
            r.of_flags(&["police_ignore", "no_crime"]);
            r.heading("Hareket", "Moving");
            r.of_flags(&["noclip", "super_jump", "fast_run", "stamina", "focus", "moon"]);
            r.item("scale", Control::Choice(format!("{:.1}×", SCALES[m.scale])), Do::Scale, act::not_ready(act::SCALE_NATIVES, &[]));
            r.heading("Görünüş ve etraf", "Looks and people");
            r.kept("invisible", Kept::Invisible, act::not_ready(act::VISIBLE_NATIVES, &[]));
            r.of_flags(&["ghost", "noiseless", "panic", "clean_ped", "drunk", "explode_look"]);
        }
        Page::Vehicle => {
            r.heading("Yeni araç", "Another vehicle");
            r.item("vehicles", Control::Link(vehicles().len().to_string()), Do::Open(Page::Vehicles), None);
            r.of_flags(&["into_last_vehicle"]);
            r.heading("Bakım", "Care");
            r.of_flags(&["repair", "clean", "flip", "engine_on", "unlock"]);
            r.heading("Koruma", "Protection");
            r.of_flags(&["vehicle_god", "tyres", "fuel", "seatbelt"]);
            r.heading("Sürüş", "Driving");
            r.of_flags(&["vehicle_speed", "top_speed", "boost", "vehicle_jump", "radio_off", "explode_vehicle"]);
        }
        Page::Weapons => {
            r.heading("Mermi", "Ammunition");
            r.kept("clip", Kept::Ammo, act::not_ready(act::AMMO_NATIVES, &[]));
            r.of_flags(&["all_ammo", "max_ammo", "damage"]);
            let why = act::weapons_ready();
            let list = super::weapons::list();
            r.heading("Silah listesi", "The weapons");
            r.item("weapon_list", does, Do::WeaponList, why);
            let mut category = String::new();
            for (i, w) in list.iter().enumerate() {
                if w.category != category {
                    category = w.category.clone();
                    r.heading_of(weapon_kind(&category, t).to_owned());
                }
                r.named(
                    w.name.clone(),
                    say(t, "Silah, dolu mermisiyle eline gelir.", "The weapon comes to your hand, fully loaded."),
                    Control::Do(say(t, "Ver", "Give").into()),
                    Do::Weapon(i),
                    why,
                );
            }
        }
        Page::Teleport => {
            let why = act::not_ready(act::TELEPORT_NATIVES, &[]);
            r.heading("Yerin", "Your place");
            r.item("here", Control::Value(act::position().map_or("…".into(), spot)), Do::Nothing, None);
            let to_mark = native_why(&[fl::IS_WAYPOINT_ACTIVE, fl::GET_ACTIVE_WAYPOINT_COORDS, fl::GET_GROUND_Z_AND_NORMAL], fl::Target::Ped);
            r.item("waypoint", does.clone(), Do::Waypoint, to_mark.or(why));
            r.of_flags(&["blink"]);
            r.item("lift10", does.clone(), Do::Lift(10.0), why);
            r.item("lift50", does.clone(), Do::Lift(50.0), why);
            // The co-op teleport only while co-op is on.
            if super::coop::on() {
                r.of_flags(&["coop_goto"]);
            }
            r.heading("Hazır yerler", "Known places");
            r.item("cities", Control::Link(CITIES.len().to_string()), Do::Open(Page::Cities), None);
            for i in 0..PLACE_LISTS.len() {
                r.item(PLACE_IDS[i], Control::Link(places(i).len().to_string()), Do::Open(Page::Places(i)), None);
            }
            r.heading("Kendi kayıtların", "Your own places");
            let saved = m.saved[m.slot];
            r.item("slot", Control::Choice(format!("{} · {}", m.slot + 1, saved.map_or(say(t, "boş", "empty").into(), spot))), Do::Slot, None);
            r.item("save_spot", does.clone(), Do::SaveSpot, why.or_else(|| act::position().is_none().then_some(NOT_READ_YET)));
            r.item("go_spot", does, Do::GoSpot, why.or_else(|| saved.is_none().then_some(EMPTY_SLOT)));
        }
        Page::World => {
            let clock = act::not_ready(&[], act::CLOCK_SITES);
            r.heading("Saat", "Time");
            r.item("hour", Control::Choice(format!("{:02}:00", m.hour)), Do::Hour, clock);
            r.item("hour_on", does.clone(), Do::Hours(1), clock);
            r.item("hour_back", does.clone(), Do::Hours(-1), clock);
            let pause = act::not_ready(&[], act::PAUSE_SITES);
            r.item("clock_stop", does.clone(), Do::ClockPaused(true), pause);
            r.item("clock_go", does.clone(), Do::ClockPaused(false), pause);
            let sky = act::not_ready(&[], act::WEATHER_SITES);
            r.heading("Hava", "Weather");
            r.item("weather", Control::Choice(words::weather(act::WEATHER_NAMES[m.weather], t).into()), Do::Weather, sky);
            r.item("weather_free", does, Do::WeatherFree, sky);
            r.of_flags(&["rain", "weather_cycle", "lightning"]);
            r.heading("Sokaklar", "Streets");
            r.of_flags(&["no_traffic", "no_peds", "no_cops", "no_trains", "clear_area"]);
            r.heading("Dünya", "World");
            r.of_flags(&["low_gravity", "reveal_map"]);
        }
        Page::Characters => {
            let why = act::not_ready(act::MODEL_NATIVES, &[]);
            r.heading("Karakter", "Character");
            r.item("switch", does.clone(), Do::Switch, act::not_ready(act::SWITCH_NATIVES, &[]));
            r.item("nearest", does.clone(), Do::Nearest, why);
            r.item("save_nearest", does.clone(), Do::SaveNearest, why.or_else(|| act::nearest().is_none().then_some(NOBODY_YET)));
            r.item("original", does, Do::Original, why.or_else(|| (act::first_model() == 0).then_some(NO_ORIGINAL)));
            let checked = act::checked();
            let has = |key: u64| checked.iter().find(|c| c.0 == key).map(|c| c.1);
            // (A name of ours that this build of the game has not is no use to anybody.)
            let own = m.characters.iter().take_while(|c| !CHARACTERS.contains(&c.0.as_str())).count();
            let shown: Vec<usize> = (0..m.characters.len()).filter(|&i| i < own || has(m.characters[i].1) != Some(false)).collect();
            if !shown.is_empty() {
                r.heading("Kayıtlı kişiler ve karakterler", "Kept people and characters");
            }
            for i in shown {
                let (name, key) = &m.characters[i];
                let label = name.strip_prefix("Kisi ").map_or_else(|| words::character(name, t), |n| format!("{} {n}", say(t, "Kişi", "Person")));
                let (control, why) = match has(*key) {
                    Some(true) => (Control::Do(say(t, "Dönüş", "Become").into()), why),
                    Some(false) => (Control::Value(say(t, "Oyunda yok", "Not in the game").into()), why.or(Some(NO_MODEL))),
                    None => (Control::Value(say(t, "Bakılıyor…", "Looking…").into()), why),
                };
                r.named(label, say(t, "Bu karakterin görünüşünü alırsın.", "Take this character's looks."), control, Do::Model(i), why);
            }
        }
        Page::Money => {
            r.heading("Para ekle", "Add money");
            let adds = Control::Do(say(t, "Ekle", "Add").into());
            r.item("money1", adds.clone(), Do::Money(1), None);
            r.item("money4", adds, Do::Money(4), None);
        }
        Page::Cheats => {
            for (group, _) in cheats::GROUPS {
                let (turkish, english) = cheat_group(group);
                r.heading(turkish, english);
                for c in cheats::in_group(group) {
                    let label = words::of(c.name).map_or(c.label, |w| w.name(t)).to_owned();
                    let code: String = c.code.chars().map(|d| match d { 'U' => "↑ ", 'D' => "↓ ", 'L' => "← ", _ => "→ " }).collect();
                    let about = match t {
                        Tongue::Turkish => format!("Oyunun kendi hilesi. Menüyü kapatınca kodu girilir:\n{code}"),
                        Tongue::English => format!("The game's own cheat. Its code is entered once the menu is closed:\n{code}"),
                    };
                    r.named(label, &about, Control::Do(say(t, "Gir", "Enter").into()), Do::Cheat(c), None);
                }
            }
        }
        Page::Vehicles => {
            let why = act::not_ready(&[], act::CHEAT_SITES);
            let mut kind = usize::MAX;
            for (i, v) in vehicles().iter().enumerate() {
                if v.kind != kind {
                    kind = v.kind;
                    r.heading(KINDS[kind].0, KINDS[kind].1);
                }
                r.named(
                    v.name.clone(),
                    say(t, "Araç önüne gelir. Önünde boş yer olsun.", "It appears in front of you. Leave some room there."),
                    Control::Do(say(t, "Çağır", "Get").into()),
                    Do::Spawn(i),
                    why,
                );
            }
        }
        Page::Cities | Page::Places(_) => {
            let why = act::not_ready(act::TELEPORT_NATIVES, &[]);
            let goes = Control::Do(say(t, "Git", "Go").into());
            let mut line = |name: &str, at: [f32; 3], act| r.named(name.to_owned(), &format!("{} {}", say(t, "Haritadaki yeri:", "On the map:"), spot(at)), goes.clone(), act, why);
            match m.page {
                Page::Places(l) => places(l).iter().enumerate().for_each(|(i, (name, at))| line(name, *at, Do::Place(l, i))),
                _ => CITIES.iter().enumerate().for_each(|(i, (name, at))| line(name, *at, Do::City(i))),
            }
        }
    }
    r.list
}

const PLACE_IDS: [&str; 5] = ["place0", "place1", "place2", "place3", "place4"];
const _: () = assert!(PLACE_IDS.len() == PLACE_LISTS.len());

// Why some lines cannot be done yet (put into the menu's language by `reason`).
const NOT_READ_YET: &str = "yer daha okunmadi";
const EMPTY_SLOT: &str = "kayit bos";
const NOBODY_YET: &str = "once donus";
const NO_ORIGINAL: &str = "ilk model yok";
const NO_MODEL: &str = "model yok";

fn reason(why: &str, t: Tongue) -> String {
    let own = match why {
        NOT_READ_YET => Some(("Yerin daha okunmadı.", "Your place is not known yet.")),
        EMPTY_SLOT => Some(("Bu kayıt boş. Önce bir yer kaydet.", "This slot is empty. Save a place first.")),
        NOBODY_YET => Some(("Önce yanındaki bir kişiye dönüş.", "Become somebody first.")),
        NO_ORIGINAL => Some(("Kendi karakterin daha okunmadı.", "Your own character is not known yet.")),
        NO_MODEL => Some(("Bu karakter oyunun bu sürümünde yok.", "This build of the game has no such character.")),
        _ => None,
    };
    own.map_or_else(|| words::said(why, t), |(tr, en)| say(t, tr, en).into())
}

fn stars(n: i32, t: Tongue) -> String {
    match n.clamp(0, 5) as usize {
        0 => say(t, "Yok", "None").into(),
        n => "★".repeat(n),
    }
}

fn weapon_kind(kind: &str, t: Tongue) -> &str {
    let (tr, en) = match kind {
        "Tabancalar" => ("Tabancalar", "Pistols"),
        "Uzun silahlar" => ("Uzun silahlar", "Long guns"),
        "Atilanlar" => ("Fırlatılanlar", "Thrown"),
        "Yakin dovus" => ("Yakın dövüş", "Melee"),
        "Ates silahlari" => ("Ateşli silahlar", "Firearms"),
        "Diger" => ("Diğer", "Other"),
        other => (other, other),
    };
    if t == Tongue::Turkish { tr } else { en }
}

fn cheat_group(group: cheats::Group) -> (&'static str, &'static str) {
    use cheats::Group::*;
    match group {
        Money => ("Para", "Money"),
        Player => ("Oyuncu", "Player"),
        Weapons => ("Silah ve mermi", "Weapons and ammunition"),
        Vehicle => ("Araç", "Vehicle"),
        World => ("Dünya", "World"),
        Cars => ("Araç çağırma", "Vehicles to get"),
    }
}

/// The menu's share of an input poll: `keys` held, the pads' buttons held (bits: [`PAD_UP`] and the rest).
/// True when the title is to get no input from this poll.
pub fn input(keys: &[u8], pad: u32) -> bool {
    with(|m| {
        let new_keys: Vec<u8> = keys.iter().copied().filter(|k| !m.keys.contains(k)).collect();
        let new_pad = pad & !m.pad;
        let anything = !keys.is_empty() || pad != 0;
        m.keys = keys.to_vec();
        m.pad = pad;
        let t = tongue();
        if new_keys.contains(&VK_F4) {
            if m.open {
                close(m);
            } else {
                m.open = true;
                m.swallow = false;
                crate::menumouse::reset();
                m.note = (!act::on()).then(|| {
                    (say(t, "Menü oyuna bağlanamadı, nedeni logda yazıyor.", "The menu is not connected to the game, see the log.").to_owned(), Tone::Danger)
                });
                m.last_seen = act::last().1;
                entered(m);
                put_cursor(m, m.cursor, 1);
                show(m);
            }
            return true;
        }
        if !m.open {
            if m.swallow && anything {
                return true;
            }
            m.swallow = false;
            return false;
        }
        let held = nav(keys, pad);
        let pressed = nav(&new_keys, new_pad);
        m.held = held;
        let now = Instant::now();
        let mut bits = pressed;
        let dirs = UP | DOWN | LEFT | RIGHT;
        match m.repeat {
            _ if pressed & dirs != 0 => m.repeat = Some((pressed & dirs, now + REPEAT_AFTER)),
            Some((d, _)) if held & d == 0 => m.repeat = None,
            Some((d, at)) if now >= at => {
                bits |= d;
                m.repeat = Some((d, now + REPEAT_EVERY));
            }
            _ => {}
        }
        let mut changed = bits != 0;
        if bits != 0 {
            act_on(m, bits);
        } else if m.settles.is_some_and(|(_, at)| now >= at) && held & (LEFT | RIGHT) == 0 {
            settle(m);
            changed = true;
        }
        if m.open {
            changed |= pointer(m, crate::menumouse::take());
        }
        // A new answer from the title's thread.
        let (line, count) = act::last();
        if count != m.last_seen {
            m.last_seen = count;
            let failed = line.starts_with("olmadi");
            m.note = Some((words::said(&line, t), if failed { Tone::Danger } else { Tone::Good }));
            changed = true;
        }
        if m.open && (changed || m.looked.is_none_or(|at| now >= at + LOOKS_EVERY)) {
            m.looked = Some(now);
            show(m);
        }
        true
    })
}

fn nav(keys: &[u8], pad: u32) -> u32 {
    let k = |vk: u8| keys.contains(&vk);
    let mut bits = 0;
    for (on, bit) in [
        (k(VK_UP) || pad & PAD_UP != 0, UP),
        (k(VK_DOWN) || pad & PAD_DOWN != 0, DOWN),
        (k(VK_LEFT) || pad & PAD_LEFT != 0, LEFT),
        (k(VK_RIGHT) || pad & PAD_RIGHT != 0, RIGHT),
        (k(VK_RETURN) || pad & PAD_A != 0, OK),
        (k(VK_BACK) || k(VK_ESCAPE) || pad & PAD_B != 0, BACK),
        (k(VK_PAGE_UP) || pad & PAD_PREVIOUS != 0, PREVIOUS),
        (k(VK_PAGE_DOWN) || k(VK_TAB) || pad & PAD_NEXT != 0, NEXT),
    ] {
        if on {
            bits |= bit;
        }
    }
    bits
}

fn close(m: &mut Menu) {
    settle(m);
    m.open = false;
    m.repeat = None;
    m.bar_held = false;
    m.swallow = true;
    cam_stage::hide();
}

/// The page a list is behind.
fn behind(page: Page) -> Option<Page> {
    match page {
        Page::Vehicles => Some(Page::Vehicle),
        Page::Cities | Page::Places(_) => Some(Page::Teleport),
        _ => None,
    }
}

fn on_rail(page: Page) -> usize {
    let page = behind(page).unwrap_or(page);
    RAIL.iter().position(|e| e.page == page).unwrap_or(0)
}

fn go(m: &mut Menu, page: Page) {
    settle(m);
    let left_at = m.left_at.get_or_insert_default();
    left_at.insert(m.page, (m.cursor, m.top));
    let (cursor, top) = left_at.get(&page).copied().unwrap_or_default();
    m.page = page;
    m.top = top;
    m.bar_held = false;
    m.note = None;
    entered(m);
    put_cursor(m, cursor, 1);
}

/// A page is there to be used: what it lists is asked for, and its choices begin at what is so in the game.
fn entered(m: &mut Menu) {
    match m.page {
        Page::Weapons if super::weapons::list().is_empty() && act::weapons_ready().is_none() => act::ask(Request::WeaponList),
        Page::Characters => read_characters(m),
        Page::World => m.hour = act::hour().clamp(0, 23),
        Page::Player => m.wanted = act::wanted().clamp(0, 5),
        _ => {}
    }
}

/// The cursor on line `at`, or the next one down (`by` -1: up) that is no heading; and the list where it shows.
fn put_cursor(m: &mut Menu, at: usize, by: isize) {
    let list = rows(m, tongue());
    let heading = |i: usize| list.get(i).is_some_and(|r| r.control == Control::Heading);
    if list.is_empty() {
        (m.cursor, m.top) = (0, 0);
        return;
    }
    let mut at = at.min(list.len() - 1);
    while heading(at) {
        let next = at as isize + by;
        at = if (0..list.len() as isize).contains(&next) { next as usize } else { at + 1 };
    }
    m.cursor = at;
    let from = if at > 0 && heading(at - 1) { at - 1 } else { at };
    m.top = m.top.min(from).max((at + 1).saturating_sub(LINES)).min(list.len().saturating_sub(LINES));
}

fn act_on(m: &mut Menu, bits: u32) {
    let t = tongue();
    let list = rows(m, t);
    let last = list.len().saturating_sub(1);
    let first = list.iter().position(|r| r.control != Control::Heading).unwrap_or(0);
    if bits & UP != 0 {
        settle(m);
        if m.cursor > first { put_cursor(m, m.cursor - 1, -1) } else { put_cursor(m, last, -1) }
    } else if bits & DOWN != 0 {
        settle(m);
        if m.cursor < last { put_cursor(m, m.cursor + 1, 1) } else { put_cursor(m, 0, 1) }
    } else if bits & (PREVIOUS | NEXT) != 0 {
        let by = if bits & NEXT != 0 { 1 } else { RAIL.len() - 1 };
        go(m, RAIL[(on_rail(m.page) + by) % RAIL.len()].page);
    } else if bits & BACK != 0 {
        if m.settles.take().is_some() {
            entered(m);
        } else if let Some(page) = behind(m.page) {
            go(m, page);
        } else {
            close(m);
        }
    } else if let Some(row) = list.get(m.cursor) {
        let (act, why) = (row.act, row.why);
        let side = if bits & RIGHT != 0 { 1 } else { -1 };
        if let Some(why) = why {
            m.note = Some((reason(why, t), Tone::Soon));
        } else if bits & OK != 0 {
            m.note = None;
            m.settles = None;
            choose(m, act, t);
        } else if let Control::Switch(on) = row.control {
            if on != (side > 0) {
                m.note = None;
                choose(m, act, t);
            }
        } else {
            step(m, act, side);
        }
    }
}

/// A choice one further, or back.
fn step(m: &mut Menu, act: Do, by: i32) {
    let around = |at: usize, n: usize| (at as i32 + by).rem_euclid(n as i32) as usize;
    match act {
        Do::Wanted => m.wanted = (m.wanted + by).clamp(0, 5),
        Do::Scale => m.scale = around(m.scale, SCALES.len()),
        Do::Hour => m.hour = (m.hour + by).rem_euclid(24),
        Do::Weather => m.weather = around(m.weather, act::WEATHER_NAMES.len()),
        Do::Slot => {
            m.slot = around(m.slot, m.saved.len());
            return;
        }
        _ => return,
    }
    m.note = None;
    m.settles = Some((act, Instant::now() + SETTLES_AFTER));
}

/// The choice that waited is given to the title.
fn settle(m: &mut Menu) {
    if let Some((act, _)) = m.settles.take() {
        choose(m, act, tongue());
    }
}

fn choose(m: &mut Menu, act: Do, t: Tongue) {
    let asked = |what: &str| Some((format!("{what} {}", say(t, "isteniyor…", "is on its way…")), Tone::Plain));
    let toggle = |which: Kept, make: fn(bool) -> Request| {
        let on = !act::kept(which);
        act::set_kept(which, on);
        act::ask(make(on));
    };
    match act {
        Do::Nothing => {}
        Do::Slot => step(m, act, 1),
        Do::Open(page) => go(m, page),
        Do::Kept(Kept::God) => toggle(Kept::God, Request::God),
        Do::Kept(Kept::Invisible) => toggle(Kept::Invisible, |on| Request::Visible(!on)),
        Do::Kept(Kept::NoRagdoll) => toggle(Kept::NoRagdoll, |on| Request::Ragdoll(!on)),
        Do::Kept(Kept::Ammo) => toggle(Kept::Ammo, Request::InfiniteAmmo),
        Do::Kept(Kept::NeverWanted) => {
            let on = !act::kept(Kept::NeverWanted);
            act::set_kept(Kept::NeverWanted, on);
            if on {
                act::ask(Request::Wanted(0));
            }
        }
        Do::Flag(f) => act::set_flag(f.id, !act::flag_on(f.id)),
        Do::Once(o) => act::ask(Request::Oneshot(o.id)),
        Do::Heal => act::ask(Request::Cheat(act::CHEAT_HEALTH)),
        Do::Wanted => act::ask(Request::Wanted(m.wanted)),
        Do::WantedClear => {
            m.wanted = 0;
            act::ask(Request::Wanted(0));
        }
        Do::Scale => act::ask(Request::TimeScale(SCALES[m.scale])),
        Do::Spawn(i) => {
            if let Some(v) = vehicles().get(i) {
                m.note = asked(&v.name);
                act::ask(Request::Spawn(v.key));
            }
        }
        Do::WeaponList => {
            m.note = Some((say(t, "Silah listesi okunuyor…", "Reading the weapons…").into(), Tone::Plain));
            act::ask(Request::WeaponList);
        }
        Do::Weapon(i) => {
            if let Some(w) = super::weapons::list().get(i) {
                m.note = asked(&w.name);
                act::ask(Request::GiveWeapon(w.hash));
            }
        }
        Do::Waypoint => act::ask(Request::Waypoint),
        Do::Lift(metres) => act::ask(Request::Lift(metres)),
        Do::SaveSpot => {
            m.saved[m.slot] = act::position();
            m.note = Some((format!("{} {}", say(t, "Bu yer kaydedildi, kayıt", "This place is saved in slot"), m.slot + 1), Tone::Good));
        }
        Do::GoSpot => {
            if let Some(to) = m.saved[m.slot] {
                act::ask(Request::Teleport([to[0], to[1], to[2] + 1.0]));
            }
        }
        Do::City(i) => {
            if let Some((_, to)) = CITIES.get(i) {
                act::ask(Request::Teleport(*to));
            }
        }
        Do::Place(list, i) => {
            if let Some((_, to)) = places(list).get(i) {
                act::ask(Request::Teleport(*to));
            }
        }
        Do::Hour => act::ask(Request::Time { hour: m.hour, minute: 0, second: 0 }),
        Do::Hours(by) => {
            m.hour = (act::hour().clamp(0, 23) + by).rem_euclid(24);
            act::ask(Request::Hours(by));
        }
        Do::ClockPaused(on) => act::ask(Request::ClockPaused(on)),
        Do::Weather => match act::weather_index(act::WEATHER_NAMES[m.weather]) {
            Some(index) => act::ask(Request::Weather(index)),
            None => m.note = Some((say(t, "Oyunda bu hava yok.", "The game has no such weather.").into(), Tone::Soon)),
        },
        Do::WeatherFree => act::ask(Request::WeatherFree),
        Do::Switch => act::ask(Request::SwitchProtagonist),
        Do::Nearest => {
            m.note = Some((say(t, "Yanındaki kişi aranıyor…", "Looking for somebody near you…").into(), Tone::Plain));
            act::ask(Request::BecomeNearest);
        }
        Do::SaveNearest => save_nearest(m, t),
        Do::Original => act::ask(Request::Model(act::first_model())),
        Do::Model(i) => {
            if let Some((name, key)) = m.characters.get(i) {
                m.note = asked(&words::character(name, t));
                act::ask(Request::Model(*key));
            }
        }
        Do::Money(times) => entered_code(m, cheats::play_code("URDLULDR", times), t),
        Do::Cheat(c) => entered_code(m, cheats::play(c), t),
    }
}

fn entered_code(m: &mut Menu, queued: bool, t: Tongue) {
    m.note = Some(match (queued, t) {
        (true, Tongue::Turkish) => (format!("Sırada {} kod var. Menüyü kapat, kendiliğinden girilir.", cheats::busy()), Tone::Good),
        (true, Tongue::English) => (format!("Codes waiting: {}. Close the menu and they are entered.", cheats::busy()), Tone::Good),
        (false, _) => (say(t, "Sıra dolu. Menüyü kapat, öndeki kodlar girilsin.", "Enough codes are waiting. Close the menu first.").into(), Tone::Soon),
    });
}

/// The mouse: the line under it is the selected one, the wheel scrolls, a left click does what is under it, a right click goes back.
/// True if anything came of it.
fn pointer(m: &mut Menu, ms: crate::menumouse::Mouse) -> bool {
    if ms.right {
        act_on(m, BACK);
        return true;
    }
    let mut changed = false;
    m.bar_held &= ms.down;
    if let Some(hit) = ms.click.and_then(cam_stage::hit) {
        changed = true;
        clicked(m, hit);
        if !m.open {
            return true;
        }
    }
    let moves = ms.wheel != 0 || ms.moved || m.bar_held;
    if !moves {
        return changed;
    }
    let count = rows(m, tongue()).len();
    if ms.wheel != 0 {
        settle(m);
        let (top, cursor) = crate::menumouse::scroll(ms.wheel, m.top, m.cursor, count, LINES);
        scroll_to(m, top, cursor);
        changed = true;
    }
    if m.bar_held {
        if let Some(down) = ms.at.and_then(cam_stage::scrolled) {
            let top = (down * count.saturating_sub(LINES) as f32).round() as usize;
            changed |= top != m.top;
            scroll_to(m, top, m.cursor);
        }
    } else if let Some(Hit::Line(slot, _)) = ms.at.and_then(cam_stage::hit) {
        changed |= point_at(m, slot);
    }
    changed
}

/// The list from `top` on, and the cursor on the line nearest to `cursor` that shows then.
fn scroll_to(m: &mut Menu, top: usize, cursor: usize) {
    let list = rows(m, tongue());
    let end = (top + LINES).min(list.len());
    let mut at = cursor.clamp(top, end.saturating_sub(1).max(top));
    if list.get(at).is_some_and(|r| r.control == Control::Heading) {
        at = if at + 1 < end { at + 1 } else { at.saturating_sub(1) };
    }
    (m.top, m.cursor) = (top, at);
}

/// The cursor on line `slot` of those shown. True if it was elsewhere.
fn point_at(m: &mut Menu, slot: usize) -> bool {
    let at = m.top + slot;
    let there = rows(m, tongue()).get(at).is_some_and(|r| r.control != Control::Heading);
    if !there || at == m.cursor {
        return false;
    }
    settle(m);
    m.cursor = at;
    true
}

fn clicked(m: &mut Menu, hit: Hit) {
    match hit {
        Hit::Tab(i) => {
            if let Some(entry) = RAIL.get(i) {
                go(m, entry.page);
            }
        }
        Hit::Back => act_on(m, BACK),
        Hit::Close => close(m),
        Hit::Bar => m.bar_held = true,
        Hit::Line(slot, part) => {
            point_at(m, slot);
            if m.cursor == m.top + slot {
                act_on(m, match part {
                    Part::Less => LEFT,
                    Part::More => RIGHT,
                    _ => OK,
                });
            }
        }
        _ => {}
    }
}

/// What is so in the game now, for the lines that change it.
fn state_of(row: &Row, t: Tongue) -> Option<(String, Tone)> {
    let now = say(t, "Şu an:", "Now:");
    match (row.act, &row.control) {
        (Do::Wanted, _) => Some((format!("{now} {}", stars(act::wanted(), t)), Tone::Plain)),
        (Do::Hour, _) if act::hour() >= 0 => Some((format!("{now} {:02}:00", act::hour()), Tone::Plain)),
        (Do::Money(_) | Do::Cheat(_), _) if cheats::busy() > 0 => Some((
            match t {
                Tongue::Turkish => format!("Sırada {} kod var, menü kapanınca girilir", cheats::busy()),
                Tongue::English => format!("Codes waiting for the menu to close: {}", cheats::busy()),
            },
            Tone::Soon,
        )),
        (_, Control::Switch(on)) => Some(if *on { (say(t, "Açık", "On").into(), Tone::Good) } else { (say(t, "Kapalı", "Off").into(), Tone::Plain) }),
        _ => None,
    }
}

fn view(m: &Menu, t: Tongue) -> View {
    let list = rows(m, t);
    let total = list.len();
    let rail = on_rail(m.page);
    let entry = &RAIL[rail];
    let i = usize::from(t == Tongue::English);
    let (title, about) = match m.page {
        Page::Vehicles => (words::of("vehicles"), None),
        Page::Cities => (words::of("cities"), None),
        Page::Places(l) => (words::of(PLACE_IDS[l.min(PLACE_IDS.len() - 1)]), None),
        _ => (None, Some((entry.name[i], entry.about[i]))),
    };
    let (title, about) = about.unwrap_or_else(|| title.map_or(("", ""), |w| (w.name(t), w.about(t))));
    let detail = list.get(m.cursor).map_or_else(Detail::default, |row| Detail {
        title: row.label.clone(),
        about: row.about.clone(),
        when: state_of(row, t),
        status: row.why.map(|why| (reason(why, t), Tone::Soon)),
        ..Detail::default()
    });
    let hint = |key: &str, tr, en| (key.to_owned(), say(t, tr, en).to_owned());
    let mut hints = vec![hint("↑ ↓", "Seç", "Select")];
    if matches!(list.get(m.cursor).map(|r| &r.control), Some(Control::Choice(_) | Control::Switch(_))) {
        hints.push(hint("← →", "Değiştir", "Change"));
    }
    hints.extend([hint("Enter", "Uygula", "Do it"), hint("Tab", "Sayfa", "Page"), if behind(m.page).is_some() { hint("Esc", "Geri", "Back") } else { hint("Esc", "Kapat", "Close") }]);
    View {
        name: say(t, "Hile menüsü", "Trainer").into(),
        by: "PANDİK Port".into(),
        tabs: RAIL.iter().map(|e| Tab { icon: e.icon, label: e.name[i].into() }).collect(),
        tab: rail,
        title: title.into(),
        about: about.into(),
        back: behind(m.page).is_some(),
        levels: None,
        lines: list
            .into_iter()
            .skip(m.top)
            .take(LINES)
            .map(|r| Line { label: r.label, control: r.control, off: r.why.is_some(), changed: false, tone: Tone::Plain })
            .collect(),
        chosen: m.cursor.checked_sub(m.top),
        top: m.top,
        total,
        editing: m.settles.is_some(),
        detail,
        note: m.note.clone(),
        hints,
        buttons: Vec::new(),
        ask: None,
    }
}

fn show(m: &Menu) {
    cam_stage::show(view(m, tongue()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All pages: those on the rail and those behind them.
    fn pages() -> Vec<Page> {
        let mut all: Vec<Page> = RAIL.iter().map(|e| e.page).collect();
        all.extend([Page::Vehicles, Page::Cities]);
        all.extend((0..PLACE_LISTS.len()).map(Page::Places));
        all
    }

    fn fresh<T>(f: impl FnOnce(&mut Menu) -> T) -> T {
        with(|m| {
            m.open = true;
            m.page = Page::Player;
            (m.cursor, m.top, m.note, m.settles) = (0, 0, None, None);
            put_cursor(m, 0, 1);
            f(m)
        })
    }

    #[test]
    fn nothing_of_the_menu_was_lost_and_nothing_is_there_twice() {
        fresh(|m| {
            let mut acts: Vec<Do> = Vec::new();
            for page in pages() {
                m.page = page;
                for t in [Tongue::Turkish, Tongue::English] {
                    for row in rows(m, t).iter().filter(|r| r.control != Control::Heading) {
                        assert!(!row.label.is_empty() && !row.about.is_empty(), "{page:?} {:?}", row.act);
                    }
                }
                acts.extend(rows(m, Tongue::Turkish).iter().map(|r| r.act).filter(|a| *a != Do::Nothing));
            }
            for f in fl::FLAGS {
                assert_eq!(acts.iter().filter(|a| **a == Do::Flag(f)).count(), 1, "{}", f.id);
            }
            for o in fl::ONESHOTS.iter().filter(|o| o.id != "coop_goto") {
                assert_eq!(acts.iter().filter(|a| **a == Do::Once(o)).count(), 1, "{}", o.id);
            }
            for c in cheats::CHEATS {
                assert_eq!(acts.iter().filter(|a| **a == Do::Cheat(c)).count(), 1, "{}", c.name);
            }
            for which in [Kept::God, Kept::Invisible, Kept::NoRagdoll, Kept::Ammo, Kept::NeverWanted] {
                assert_eq!(acts.iter().filter(|a| **a == Do::Kept(which)).count(), 1, "{which:?}");
            }
            assert_eq!(acts.iter().filter(|a| matches!(a, Do::Spawn(_))).count(), include_str!("vehicles.txt").lines().filter(|l| !l.starts_with('#') && !l.is_empty()).count());
            assert_eq!(acts.iter().filter(|a| matches!(a, Do::Place(..))).count(), PLACE_LISTS.iter().map(|p| fl::places(p.1).len()).sum::<usize>());
            for one in [
                Do::Heal, Do::Wanted, Do::WantedClear, Do::Scale, Do::WeaponList, Do::Waypoint, Do::Lift(10.0), Do::Lift(50.0), Do::Slot, Do::SaveSpot, Do::GoSpot, Do::Hour, Do::Hours(1), Do::Hours(-1),
                Do::ClockPaused(true), Do::ClockPaused(false), Do::Weather, Do::WeatherFree, Do::Switch, Do::Nearest, Do::SaveNearest, Do::Original, Do::Money(1), Do::Money(4), Do::City(6),
            ] {
                assert_eq!(acts.iter().filter(|a| **a == one).count(), 1, "{one:?}");
            }
            m.open = false;
        });
    }

    #[test]
    fn every_page_can_be_walked_with_the_cursor_on_a_line_that_shows() {
        fresh(|m| {
            for page in pages() {
                go(m, page);
                let count = rows(m, Tongue::Turkish).len();
                for bits in std::iter::repeat_n(DOWN, count + 2).chain(std::iter::repeat_n(UP, count + 2)) {
                    act_on(m, bits);
                    let v = view(m, Tongue::Turkish);
                    let line = &v.lines[v.chosen.unwrap()];
                    assert!(line.control != Control::Heading, "{page:?} {}", m.cursor);
                    assert_eq!(v.detail.title, line.label);
                }
            }
            m.open = false;
        });
    }

    #[test]
    fn lists_open_behind_their_page_and_back_leads_to_where_it_was() {
        fresh(|m| {
            go(m, Page::Teleport);
            let at = rows(m, Tongue::Turkish).iter().position(|r| r.act == Do::Open(Page::Places(3))).unwrap();
            put_cursor(m, at, 1);
            act_on(m, OK);
            assert_eq!(m.page, Page::Places(3));
            assert!(view(m, Tongue::Turkish).back && view(m, Tongue::Turkish).tab == on_rail(Page::Teleport));
            act_on(m, BACK);
            assert_eq!((m.page, m.cursor, m.open), (Page::Teleport, at, true));
            act_on(m, NEXT);
            assert_eq!(m.page, Page::World);
            act_on(m, PREVIOUS);
            assert_eq!((m.page, m.cursor), (Page::Teleport, at));
            clicked(m, Hit::Tab(0));
            assert_eq!(m.page, Page::Player);
            act_on(m, BACK);
            assert!(!m.open);
        });
    }

    #[test]
    fn a_stepped_choice_waits_and_back_leaves_it() {
        fresh(|m| {
            go(m, Page::Teleport);
            step(m, Do::Slot, 1);
            assert!(m.settles.is_none(), "a slot is only looked at");
            m.scale = 0;
            step(m, Do::Scale, 1);
            assert!(matches!(m.settles, Some((Do::Scale, _))) && m.scale == 1);
            act_on(m, BACK);
            assert!(m.settles.is_none() && m.open && m.page == Page::Teleport);
            m.scale = 0;
            m.open = false;
        });
    }

    #[test]
    fn model_names_read_like_names() {
        assert_eq!(model_name("gauntlet4"), "Gauntlet 4");
        assert_eq!(model_name("bus2_dmg"), "Bus 2 dmg");
        let all = vehicles();
        for (i, kind) in KINDS.iter().enumerate() {
            assert!(all.iter().any(|v| v.kind == i), "{}", kind.0);
            for model in kind.2 {
                assert!(all.iter().any(|v| v.kind == i && v.name == model_name(model)), "{model}");
            }
        }
    }

    /// Writes the menu's pages to the folder `LARP_PANELS_TO`, for the pictures of them (`cam-lab`).
    #[test]
    #[ignore = "writes files"]
    fn panels_for_pictures() {
        let Some(to) = std::env::var_os("LARP_PANELS_TO").map(PathBuf::from) else { return };
        fresh(|m| {
            for (i, page) in pages().into_iter().enumerate() {
                go(m, page);
                (0..i.min(3)).for_each(|_| act_on(m, DOWN));
                let mut v = view(m, Tongue::Turkish);
                // (There is no game here, so nothing is ready.)
                for (k, line) in v.lines.iter_mut().enumerate() {
                    line.off = false;
                    if let Control::Switch(on) = &mut line.control {
                        *on = k % 3 == 1;
                    }
                }
                v.detail.status = None;
                std::fs::write(to.join(format!("f4-{i:02}.txt")), format!("{v:#?}")).unwrap();
            }
            m.open = false;
        });
    }
}
