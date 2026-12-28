//! The trainer's menu (F4): pages of switches, actions, choices and lists over the picture, drawn as glass like the settings. What each option does is
//! the trainer's own affair ([`crate::trainer`]); here is where it stands, and how the keys, a pad and the mouse get to it.
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use larp_game::panel::{Tongue, say, tongue};

use super::cam::{Control, Detail, Hit, LINES, Line, Part, Tab, Tone, View};
use super::menu::{BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RIGHT, UP};
use super::{cam_stage, menumouse, trainer_words as words};
use super::pandik_words;
use crate::trainer::{self, ACTIONS, LOADOUTS, SEA_LEVELS, VEHICLE_CLASSES, WEAPON_CLASSES, WINDS, pandik, rows};

const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(80);
/// The page is looked at again this often while nothing is pressed.
const LOOKS_EVERY: Duration = Duration::from_millis(200);
const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// The key that gives a line a key of its own.
const KEY_FOR: u8 = b'K';

/// Lines under one heading (in Turkish and in English): options by their keys.
struct Group {
    name: [&'static str; 2],
    keys: &'static [&'static str],
}

const fn group(turkish: &'static str, english: &'static str, keys: &'static [&'static str]) -> Group {
    Group { name: [turkish, english], keys }
}

/// A page of the rail.
struct Entry {
    icon: char,
    name: [&'static str; 2],
    about: [&'static str; 2],
    groups: &'static [Group],
}

const SPAWN: usize = 2;
const WEAPONS: usize = 3;
const TELEPORT: usize = 5;
const WORLD: usize = 6;
const CHARACTER: usize = 7;
const CHEATS: usize = 9;

static RAIL: &[Entry] = &[
    Entry {
        icon: '\u{E77B}',
        name: ["Oyuncu", "Player"],
        about: ["Can, güç, hareket ve görünüş.", "Health, strength, moving and looks."],
        groups: &[
            group("Can", "Health", &["invincible", "heal", "fast_regen", "proofs", "no_fall_damage", "never_drown"]),
            group("Güç ve hareket", "Strength and moving", &["infinite_stamina", "infinite_focus", "ragdoll", "super_strength", "super_jump", "fast_run", "moon", "noclip"]),
            group("Görünüş ve hâl", "Looks and state", &["armour", "visibility", "hide_me", "wetness", "clean_up", "drunk"]),
            group("Çevre", "Around you", &["panic", "explode_look"]),
            group("Hepsi", "All of them", &["all_off"]),
        ],
    },
    Entry {
        icon: '\u{E804}',
        name: ["Araç", "Vehicle"],
        about: ["İçinde olduğun araç için geçerlidir.", "For the vehicle you are in."],
        groups: &[
            group("Bakım", "Care", &["fix_vehicle", "auto_repair", "always_clean", "make_filthy", "refuel", "infinite_fuel"]),
            group("Koruma", "Protection", &["invincible_vehicle", "no_dents", "tyres_never_burst", "seatbelt"]),
            group("Sürüş", "Driving", &["flip", "auto_flip", "boost", "unlimited_nitrous", "stop_vehicle", "freeze_vehicle", "strong_engine", "top_speed", "vehicle_jump"]),
            group("Son bindiğin araç", "The vehicle you were in last", &["last_vehicle", "explode_vehicle"]),
            group("Donanım", "Its parts", &["engine", "lights", "doors", "hazards", "sirens", "lock_vehicle", "neon", "invisible_vehicle", "radio_next", "remove_tracker"]),
        ],
    },
    Entry {
        icon: '\u{E710}',
        name: ["Araç çağır", "New vehicle"],
        about: ["Seçtiğin araç önüne gelir ve içine binersin. Çalıntı sayılmaz.", "It appears in front of you and you are put in it. It is not stolen."],
        groups: &[],
    },
    Entry {
        icon: '\u{F272}',
        name: ["Silahlar", "Weapons"],
        about: ["Seçtiğin silah mermisiyle birlikte silah çarkına gelir.", "The weapon you choose goes on your wheel, with ammunition."],
        groups: &[
            group("Mermi ve hasar", "Ammunition and damage", &["infinite_ammo", "endless_magazine", "max_ammo", "damage", "fire_ammo", "explosive_ammo"]),
            group("Bakım", "Care", &["no_weapon_wear", "clean_weapon"]),
        ],
    },
    Entry {
        icon: '\u{E72E}',
        name: ["Polis", "Police"],
        about: ["Yıldızlar ve polisin sana bakışı.", "Stars, and how the police see you."],
        groups: &[
            group("Aranma seviyesi", "Wanted level", &["clear_wanted", "wanted", "never_wanted"]),
            group("Tepki", "What they do", &["police_ignore", "no_crime", "everyone_ignores", "no_random_police"]),
            group("Şüpheli yıldızları", "Suspect stars", &["suspect", "lock_suspect_stars"]),
        ],
    },
    Entry {
        icon: '\u{E707}',
        name: ["Işınlanma", "Teleport"],
        about: ["Haritanın her yerine tek tuşla git.", "Anywhere on the map with one press."],
        groups: &[
            group("Harita", "The map", &["waypoint", "auto_waypoint", "objective"]),
            group("Yakında", "Nearby", &["nearest_road", "nearest_vehicle", "forward_5", "blink", "lift_10", "lift_50"]),
            group("Kendi yerin", "Your own place", &["save_position", "load_position", "go_back"]),
            group("Kalıcı kayıtlar", "Places that are kept", &["slot", "save_slot", "go_slot"]),
        ],
    },
    Entry {
        icon: '\u{E909}',
        name: ["Dünya", "World"],
        about: ["Saat, hava, deniz ve sokaklar.", "Time, weather, the sea and the streets."],
        groups: &[
            group("Saat", "Time", &["time_of_day", "hour_on", "hour_back", "clock_stopped", "sync_clock", "game_speed"]),
            group("Hava", "Weather", &["weather", "weather_rain", "wind", "weather_cycle", "lightning"]),
            group("Deniz", "The sea", &["waves", "sea_level"]),
            group("Sokaklar ve harita", "Streets and map", &["area_clear", "low_gravity", "no_trains", "nuke_waypoint", "reveal_map"]),
        ],
    },
    Entry {
        icon: '\u{E716}',
        name: ["Karakter", "Character"],
        about: ["Para, Jason ve Lucia.", "Money, Jason and Lucia."],
        groups: &[
            group("Para", "Money", &["add_cash"]),
            group("Jason ve Lucia", "Jason and Lucia", &["switch_character", "jason_profile", "lucia_profile"]),
            group("Başkasının görünüşü", "Somebody else's looks", &["nearest_person", "own_looks"]),
        ],
    },
    Entry {
        icon: '\u{E722}',
        name: ["Kamera", "Camera"],
        about: ["Fotoğraf, ekran ve ara sahneler.", "Pictures, the screen and cutscenes."],
        groups: &[
            group("Kamera", "Camera", &["fly_camera"]),
            group("Ekran", "The screen", &["hide_hud", "night_vision", "screen_look_next"]),
            group("Hikâye", "Story", &["skip_cutscenes", "auto_skip_fail"]),
        ],
    },
    Entry {
        icon: '\u{E734}',
        name: ["Oyunun hileleri", "The game's cheats"],
        about: ["Kodu menü girer. Oyun bu kaydı hileli diye işaretler.", "The menu enters the code. The game marks the save as cheated."],
        groups: &[],
    },
];

/// Where the menu is: a page of the rail, or a list behind one.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Rail(usize),
    Vehicles(usize),
    Weapons(usize),
    Cities,
    Places(usize),
    People,
}

impl Page {
    fn on_rail(self) -> usize {
        match self {
            Page::Rail(i) => i,
            Page::Vehicles(_) => SPAWN,
            Page::Weapons(_) => WEAPONS,
            Page::Cities | Page::Places(_) => TELEPORT,
            Page::People => CHARACTER,
        }
    }

    fn behind(self) -> Option<Page> {
        (!matches!(self, Page::Rail(_))).then(|| Page::Rail(self.on_rail()))
    }
}

/// What a line does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do {
    Nothing,
    Option(usize),
    Open(Page),
    Spawn(u64),
    Give(u32),
    Set(usize),
    /// One of the Port's options.
    Own(usize),
    /// To a place whose height is known.
    Go([f32; 3]),
    /// Somebody else's model.
    Become(u64),
    /// A cheat of the game's, so many times.
    Cheat(&'static str, usize),
}

struct Row {
    label: String,
    about: String,
    control: Control,
    act: Do,
}

#[derive(Default)]
struct Menu {
    open: bool,
    page: Option<Page>,
    cursor: usize,
    top: usize,
    /// Where each page was left.
    left_at: Vec<(Page, usize, usize)>,
    held: u32,
    repeat: Option<(u32, Instant)>,
    /// Closed, and the game gets nothing until all is let go.
    swallow: bool,
    looked: Option<Instant>,
    bar_held: bool,
    knob_held: Option<usize>,
    note: Option<(String, Tone)>,
    /// The line that waits for a key, and the keys that were down already.
    binds: Option<(usize, Vec<u8>)>,
    /// What the trainer said last.
    heard: String,
    /// The player's own places and people were read from their files.
    read: bool,
    /// People the player added, or became.
    people: Vec<(String, u64)>,
}

static MENU: Mutex<Option<Menu>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Menu) -> T) -> T {
    f(MENU.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Menu::default))
}

pub(super) fn is_open() -> bool {
    with(|m| m.open)
}

pub(super) fn close() {
    with(shut);
}

fn shut(m: &mut Menu) {
    (m.open, m.repeat, m.bar_held, m.knob_held, m.binds, m.swallow) = (false, None, false, None, None, true);
    cam_stage::hide();
}

fn page(m: &Menu) -> Page {
    m.page.unwrap_or(Page::Rail(0))
}

/// The options' file: the switches and keys are kept beside it.
fn settings() -> Option<PathBuf> {
    crate::settings::home().map(|home| home.join("settings.ini"))
}

/// Why nothing of the trainer can be used.
fn why_not(t: Tongue) -> Option<&'static str> {
    if trainer::locked() {
        return Some(say(t, "Hileler trainer.ini içinden kilitlenmiş (dont_tempt_me). Orada off yapıp oyunu yeniden başlat.", "Locked in trainer.ini (dont_tempt_me). Set it to off there and start the game again."));
    }
    (!trainer::ready()).then(|| say(t, "Oyun dünyası açılınca çalışır. Hiç açılmazsa oyunun sürümü 1.0.2.1 değildir.", "It works once the game's world is there. If it never does, the game is not build 1.0.2.1."))
}

/// How many steps a row that is a slider has, where it is, and what it says there.
fn slider(key: &str, at: usize, t: Tongue) -> Option<(usize, String)> {
    let comma = |s: String| if t == Tongue::Turkish { s.replace('.', ",") } else { s };
    match key {
        "wind" => Some((WINDS.len(), if at == 0 { say(t, "Havanın kendi", "The weather's own").into() } else { format!("{:.0} km/{}", WINDS[at.min(WINDS.len() - 1)] * 3.6, say(t, "sa", "h")) })),
        "weather_rain" => Some((11, if at == 0 { say(t, "Havanın kendi", "The weather's own").into() } else { words::pick(&format!("{}%", at * 10), t) })),
        "sea_level" => {
            let metres = SEA_LEVELS[at.min(SEA_LEVELS.len() - 1)];
            Some((SEA_LEVELS.len(), if metres == 0.0 { "Normal".into() } else { comma(format!("{metres:+} m")) }))
        }
        _ => None,
    }
}

fn option_row(i: usize, t: Tongue) -> Row {
    let key = ACTIONS[i].key;
    let (label, about) = words::of(key).map_or((key, ""), |w| (w.name(t), w.about(t)));
    let control = if trainer::is_list(i) {
        let (names, at) = trainer::list_names(i);
        match (slider(key, at, t), words::picks(key)) {
            (Some((steps, text)), _) => Control::Slider { text, at: at as f32 / (steps - 1).max(1) as f32 },
            (_, Some(picks)) => Control::Choice(picks.get(at).map_or("", |p| say(t, p.0, p.1)).into()),
            _ => Control::Choice(names.get(at).map(|n| words::pick(n, t)).unwrap_or_default()),
        }
    } else if ACTIONS[i].toggle {
        Control::Switch(trainer::is_on(i))
    } else {
        Control::Do(say(t, "Uygula", "Do it").into())
    };
    Row { label: label.into(), about: about.into(), control, act: Do::Option(i) }
}

/// A row of one of the Port's options.
fn own_row(i: usize, t: Tongue) -> Row {
    let (id, kind) = pandik::ITEMS[i];
    let (label, about) = pandik_words::option(id, t);
    let control = match kind {
        pandik::Kind::Switch => Control::Switch(pandik::is_on(i)),
        pandik::Kind::Once => Control::Do(say(t, "Uygula", "Do it").into()),
        pandik::Kind::Pick(_) => Control::Choice(own_pick(i, pandik::picked(i), t)),
    };
    Row { label: label.into(), about: about.into(), control, act: Do::Own(i) }
}

/// What a pick of the Port's options is called.
fn own_pick(i: usize, at: usize, t: Tongue) -> String {
    if pandik::ITEMS[i].0 == "slot" {
        let there = match pandik::kept()[at] {
            Some([x, y, _]) => format!("{x:.0}, {y:.0}"),
            None => say(t, "boş", "empty").into(),
        };
        return format!("{} · {there}", at + 1);
    }
    let speed = pandik::SPEEDS[at];
    if speed == 1.0 { "Normal".into() } else { words::pick(&format!("{:.0}%", speed * 100.0), t) }
}

/// Where the player is, and the game's clock.
fn here(t: Tongue) -> Vec<Row> {
    let Some(now) = pandik::status().filter(|_| trainer::ready()) else { return Vec::new() };
    let read = |label: &str, about: &str, value: String| Row { label: label.into(), about: about.into(), control: Control::Value(value), act: Do::Nothing };
    let mut out = vec![read(say(t, "Şu anki yerin", "Where you are"), say(t, "Haritadaki yerin: doğu, kuzey ve yükseklik.", "Your place on the map: east, north and height."), format!("{:.0}, {:.0}, {:.0}", now.at[0], now.at[1], now.at[2]))];
    if let Some([h, minute]) = now.clock {
        out.push(read(say(t, "Oyunda saat", "The game's clock"), say(t, "Oyun dünyasındaki saat.", "What time it is in the game."), format!("{h:02}:{minute:02}")));
    }
    out
}

/// The people the player can become: those the game has, of the known names and of the player's own.
fn people(m: &Menu, t: Tongue) -> Vec<(String, u64)> {
    let known = pandik::PEOPLE.iter().map(|name| (pandik_words::person(name, t), pandik::model_key(name)));
    let mut out: Vec<(String, u64)> = Vec::new();
    for (name, model) in known.chain(m.people.iter().cloned()) {
        if out.iter().all(|p| p.1 != model) {
            out.push((name, model));
        }
    }
    out
}

fn rows_of(m: &Menu, t: Tongue) -> Vec<Row> {
    let heading = |name: [&'static str; 2]| Row { label: say(t, name[0], name[1]).into(), about: String::new(), control: Control::Heading, act: Do::Nothing };
    let list = |name: &'static str, count: usize, about: &str, act| Row { label: words::class(name, t).into(), about: about.into(), control: Control::Link(count.to_string()), act };
    let mut out = Vec::new();
    match page(m) {
        Page::Rail(at) => {
            for g in RAIL[at].groups {
                out.push(heading(g.name));
                out.extend(g.keys.iter().filter_map(|key| trainer::action_index(key).map(|i| option_row(i, t)).or_else(|| pandik::index(key).map(|i| own_row(i, t)))));
            }
            if at == SPAWN {
                out.push(heading(["Araç türleri", "Kinds of vehicles"]));
                let about = say(t, "Bu türdeki araçların listesini açar.", "Opens the list of this kind.");
                out.extend(VEHICLE_CLASSES.iter().enumerate().map(|(c, of)| list(of.key, of.vehicles.len(), about, Do::Open(Page::Vehicles(c)))));
            }
            if at == WEAPONS {
                out.push(heading(["Hazır setler", "Sets of weapons"]));
                let about = say(t, "Setteki silahların hepsi sırayla silah çarkına gelir.", "All weapons of the set go on your wheel, one after another.");
                out.extend(LOADOUTS.iter().enumerate().map(|(i, of)| Row { label: words::class(of.key, t).into(), about: about.into(), control: Control::Do(say(t, "Ver", "Give").into()), act: Do::Set(i) }));
                out.push(heading(["Silah türleri", "Kinds of weapons"]));
                let about = say(t, "Bu türdeki silahların listesini açar.", "Opens the list of this kind.");
                out.extend(WEAPON_CLASSES.iter().enumerate().map(|(c, of)| list(of.key, of.weapons.len(), about, Do::Open(Page::Weapons(c)))));
            }
            let link = |label: String, count: usize, about: &str, to| Row { label, about: about.into(), control: Control::Link(count.to_string()), act: Do::Open(to) };
            if at == TELEPORT {
                out.push(heading(["Bilinen yerler", "Known places"]));
                let (cities, about) = pandik_words::list("cities", t);
                out.push(link(cities.into(), pandik::CITIES.len(), about, Page::Cities));
                out.extend((0..pandik::PLACE_LISTS).map(|l| {
                    let (name, about) = pandik_words::list(pandik::list_name(l), t);
                    link(name.into(), pandik::places(l).len(), about, Page::Places(l))
                }));
                let now = here(t);
                if !now.is_empty() {
                    out.push(heading(["Şu an", "Now"]));
                    out.extend(now);
                }
            }
            if at == CHARACTER {
                let about = say(t, "Oyunun bu sürümünde olan kişilerin listesini açar.", "Opens the list of the people this build of the game has.");
                let there = people(m, t).iter().filter(|p| pandik::there(p.1) == Some(true)).count();
                let mut row = link(say(t, "Bilinen kişiler", "Known people").into(), there, about, Page::People);
                if there == 0 {
                    row.control = Control::Link(String::new());
                }
                out.push(row);
            }
            if at == CHEATS {
                for (name, cheats) in pandik_words::CHEATS {
                    out.push(heading(*name));
                    out.extend(cheats.iter().map(|c| {
                        let code: String = c.code.chars().map(|d| match d { 'U' => "↑ ", 'D' => "↓ ", 'L' => "← ", _ => "→ " }).collect();
                        let about = match (c.times, t) {
                            (1, Tongue::Turkish) => format!("Oyunun kendi hilesi. Menüyü kapatınca kodu kendiliğinden girilir: {code}"),
                            (1, Tongue::English) => format!("The game's own cheat. Its code is entered once the menu is closed: {code}"),
                            (n, Tongue::Turkish) => format!("Aynı hile arka arkaya {n} kez girilir. Menüyü kapatınca başlar, 10 saniye kadar sürer: {code}"),
                            (n, Tongue::English) => format!("The same cheat {n} times. It begins once the menu is closed and takes about 10 seconds: {code}"),
                        };
                        Row { label: say(t, c.name[0], c.name[1]).into(), about, control: Control::Do(say(t, "Gir", "Enter").into()), act: Do::Cheat(c.code, c.times) }
                    }));
                }
            }
        }
        Page::Vehicles(c) => {
            let stage = trainer::spawn_stage();
            let about = say(t, "Araç önüne gelir ve içine binersin. Önünde boş yer olsun.", "It appears in front of you and you are put in it. Leave some room there.");
            out.extend(VEHICLE_CLASSES[c].vehicles.iter().map(|&(name, _, key)| {
                let control = match stage.filter(|s| s.0 == key).map(|s| s.1) {
                    Some(trainer::SpawnStage::Asked) => Control::Value(say(t, "Sırada…", "Waiting…").into()),
                    Some(trainer::SpawnStage::Loading) => Control::Value(say(t, "Yükleniyor…", "Loading…").into()),
                    Some(trainer::SpawnStage::Placing) => Control::Value(say(t, "Yerleşiyor…", "Placing…").into()),
                    None => Control::Do(say(t, "Çağır", "Get").into()),
                };
                Row { label: name.into(), about: about.into(), control, act: Do::Spawn(key) }
            }));
        }
        Page::Cities | Page::Places(_) => {
            let about = say(t, "Oraya ışınlanırsın. Araçtaysan aracınla birlikte. Dönmek için Işınlanma sayfasında geri dön seçeneği var.", "Takes you there, with your vehicle if you are in one. The way back is on the teleport page.");
            let row = |name: &str, at: [f32; 3]| Row { label: name.into(), about: about.into(), control: Control::Do(say(t, "Git", "Go").into()), act: Do::Go(at) };
            match page(m) {
                Page::Places(l) => out.extend(pandik::places(l).iter().map(|(name, at)| row(name, *at))),
                _ => out.extend(pandik::CITIES.iter().map(|(name, at)| row(name, *at))),
            }
        }
        Page::People => {
            let about = say(t, "Onun görünüşünü alırsın. Kendi hâline dönmek için bir önceki sayfada Kendi görünüşüne dön var. Görevdeyken yapma.", "You get their looks. The page before this one has the way back. Not during a mission.");
            out.extend(people(m, t).into_iter().filter(|p| pandik::there(p.1) == Some(true)).map(|(name, model)| Row { label: name, about: about.into(), control: Control::Do(say(t, "Ol", "Become").into()), act: Do::Become(model) }));
            if out.is_empty() {
                let (label, about) = (say(t, "Oyuna soruluyor…", "Asking the game…"), say(t, "Oyunda hangi kişilerin olduğu oyuna soruluyor. Oyun dünyası açık olmalı.", "The game is asked whom it has. Its world must be there."));
                out.push(Row { label: label.into(), about: about.into(), control: Control::Value(String::new()), act: Do::Nothing });
            }
        }
        Page::Weapons(c) => {
            let about = say(t, "Silah, mermisiyle birlikte silah çarkına gelir.", "It goes on your weapon wheel, with ammunition.");
            out.extend(WEAPON_CLASSES[c].weapons.iter().map(|&(name, id)| Row { label: name.into(), about: about.into(), control: Control::Do(say(t, "Ver", "Give").into()), act: Do::Give(id) }));
        }
    }
    out
}

fn is_heading(row: Option<&Row>) -> bool {
    row.is_some_and(|r| r.control == Control::Heading)
}

/// The cursor on line `at`, or the next one down (`by` -1: up) that is no heading; and the list where it shows.
fn put_cursor(m: &mut Menu, at: usize, by: isize) {
    let list = rows_of(m, tongue());
    if list.is_empty() {
        (m.cursor, m.top) = (0, 0);
        return;
    }
    let mut at = at.min(list.len() - 1);
    while is_heading(list.get(at)) {
        let next = at as isize + by;
        at = if (0..list.len() as isize).contains(&next) { next as usize } else { at + 1 };
    }
    m.cursor = at;
    let from = if at > 0 && is_heading(list.get(at - 1)) { at - 1 } else { at };
    m.top = m.top.min(from).max((at + 1).saturating_sub(LINES)).min(list.len().saturating_sub(LINES));
}

fn go(m: &mut Menu, to: Page) {
    let from = page(m);
    m.left_at.retain(|l| l.0 != from);
    m.left_at.push((from, m.cursor, m.top));
    let (cursor, top) = m.left_at.iter().find(|l| l.0 == to).map_or((0, 0), |l| (l.1, l.2));
    (m.page, m.top, m.bar_held, m.note) = (Some(to), top, false, None);
    put_cursor(m, cursor, 1);
}

/// A row that runs what it is at with Enter; the others count as they are stepped.
fn runs(i: usize) -> bool {
    match trainer::group_of(i) {
        Some(_) => !trainer::is_held_group(i),
        None => !trainer::is_list(i) || matches!(ACTIONS[i].key, "jason_profile" | "lucia_profile"),
    }
}

/// One further (or back) on a list row; whether that went to the game.
fn step(m: &mut Menu, i: usize, back: bool) {
    let Some(file) = settings() else { return };
    let said = rows::step(&file, i, back);
    // (Only what went wrong is said there.)
    let trouble = trainer::is_held_group(i) && said != rows::label(i);
    m.note = trouble.then_some((said, Tone::Danger));
}

fn ask(m: &mut Menu, name: &str, t: Tongue, f: impl FnOnce()) {
    trainer::forget_last();
    m.heard.clear();
    m.note = Some((format!("{name} {}", say(t, "isteniyor…", "is on its way…")), Tone::Plain));
    f();
}

fn choose(m: &mut Menu, row: &Row, t: Tongue) {
    match row.act {
        Do::Nothing => {}
        Do::Open(to) => go(m, to),
        _ if why_not(t).is_some() => m.note = why_not(t).map(|w| (w.into(), Tone::Soon)),
        Do::Spawn(key) => ask(m, &row.label, t, || trainer::spawn_vehicle(key)),
        Do::Give(id) => ask(m, &row.label, t, || trainer::give_weapon(id)),
        Do::Set(i) => ask(m, &row.label, t, || trainer::give_loadout(i)),
        Do::Go(to) => ask(m, &row.label, t, || pandik::go(to)),
        Do::Become(model) => ask(m, &row.label, t, || pandik::become_one(model)),
        Do::Cheat(code, times) => {
            let taken = tequila_input::cheats::enter(code, times);
            let n = tequila_input::cheats::waiting();
            m.note = Some(match (taken, t) {
                (true, Tongue::Turkish) => (format!("Sırada {n} kod var. Menüyü kapat, kendiliğinden girilir."), Tone::Good),
                (true, Tongue::English) => (format!("Codes waiting: {n}. Close the menu and they are entered."), Tone::Good),
                (false, _) => (say(t, "Sıra dolu. Önce menüyü kapat da bekleyenler girilsin.", "Enough codes wait. Close the menu so that they are entered.").into(), Tone::Soon),
            });
        }
        Do::Own(i) => match pandik::ITEMS[i].1 {
            pandik::Kind::Switch => {
                pandik::turn(i, !pandik::is_on(i));
                m.note = None;
            }
            pandik::Kind::Once => ask(m, &row.label, t, || pandik::fire(i)),
            pandik::Kind::Pick(_) => pandik::pick(i, false),
        },
        Do::Option(i) if rows::is_all_off(i) => {
            let Some(file) = settings() else { return };
            rows::all_off(&file);
            let (said, _) = words::done("all_off", t);
            m.note = Some((said.into(), Tone::Good));
        }
        Do::Option(i) if ACTIONS[i].toggle => {
            let Some(file) = settings() else { return };
            m.note = rows::set(&file, i, !trainer::is_on(i)).map(|_| (say(t, "Kaydedilemedi: trainer.ini yazılamıyor.", "Not saved: trainer.ini cannot be written.").into(), Tone::Danger));
        }
        Do::Option(i) if runs(i) => ask(m, &row.label, t, || trainer::fire(i)),
        Do::Option(i) => step(m, i, false),
    }
}

fn act_on(m: &mut Menu, act: u32) {
    let t = tongue();
    let list = rows_of(m, t);
    let last = list.len().saturating_sub(1);
    let first = list.iter().position(|r| r.control != Control::Heading).unwrap_or(0);
    if act & UP != 0 {
        if m.cursor > first { put_cursor(m, m.cursor - 1, -1) } else { put_cursor(m, last, -1) }
    } else if act & DOWN != 0 {
        if m.cursor < last { put_cursor(m, m.cursor + 1, 1) } else { put_cursor(m, 0, 1) }
    } else if act & (PREV_PAGE | NEXT_PAGE) != 0 {
        let by = if act & NEXT_PAGE != 0 { 1 } else { RAIL.len() - 1 };
        go(m, Page::Rail((page(m).on_rail() + by) % RAIL.len()));
    } else if act & BACK != 0 {
        match page(m).behind() {
            Some(to) => go(m, to),
            None => shut(m),
        }
    } else if let Some(row) = list.get(m.cursor) {
        if act & CONFIRM != 0 {
            return choose(m, row, t);
        }
        let on = act & RIGHT != 0;
        match (row.act, &row.control) {
            (Do::Option(_) | Do::Own(_), Control::Switch(is)) if *is != on => choose(m, row, t),
            (Do::Own(i), Control::Choice(_)) if why_not(t).is_none() => pandik::pick(i, !on),
            (Do::Option(i), Control::Choice(_) | Control::Slider { .. }) => match why_not(t) {
                Some(why) => m.note = Some((why.into(), Tone::Soon)),
                None => step(m, i, !on),
            },
            _ => {}
        }
    }
}

/// A line gets a key of its own: the next one that goes down, with Ctrl, Shift or Alt if they are held. Whether that is over.
fn listens(m: &mut Menu, keys: &[u8], t: Tongue) -> bool {
    const ESCAPE: u8 = 0x1B;
    const DELETE: u8 = 0x2E;
    let Some((i, before)) = &mut m.binds else { return false };
    let i = *i;
    before.retain(|k| keys.contains(k));
    let fresh = |k: &&u8| !before.contains(k) && trainer::modifier_of(**k) == 0;
    let Some(&vk) = keys.iter().find(fresh) else { return false };
    m.binds = None;
    let Some(file) = settings() else { return true };
    let name = words::of(ACTIONS[i].key).map_or("", |w| w.name(t));
    // (The game's, Tequila's and this menu's own.)
    let taken = matches!(vk, 0x0D | 0x70..=0x74 | 0x76 | 0x78..=0x7A);
    let to = if vk == DELETE { 0 } else { u16::from(vk) | trainer::modifiers_held(keys, vk) };
    m.note = Some(match vk {
        ESCAPE => (say(t, "Tuş değişmedi.", "The key stays as it was.").into(), Tone::Plain),
        _ if taken => (say(t, "Bu tuşu menüler kullanıyor, başka bir tuş seç.", "The menus use this key. Choose another.").into(), Tone::Soon),
        _ => match rows::bind_key(&file, i, to) {
            Err(_) => (say(t, "Kaydedilemedi: trainer.ini yazılamıyor.", "Not saved: trainer.ini cannot be written.").into(), Tone::Danger),
            Ok(()) if to == 0 => (format!("{name}: {}", say(t, "tuşu kaldırıldı.", "no key.")), Tone::Good),
            Ok(()) => (format!("{name}: {}", rows::key_name(to)), Tone::Good),
        },
    });
    true
}

/// The menu's share of a poll: F4 went down, what pads ask, the keys that are down. Whether the game is to get nothing of it.
pub(super) fn input(f4: bool, pads: u32, keys: &[u8]) -> bool {
    with(|m| {
        let t = tongue();
        let held = pads | of_keys(keys);
        let pressed = held & !std::mem::replace(&mut m.held, held);
        if f4 {
            if m.open {
                shut(m);
            } else {
                (m.open, m.swallow, m.note) = (true, false, None);
                menumouse::reset();
                m.heard = trainer::last();
                put_cursor(m, m.cursor, 1);
                show(m);
            }
            return true;
        }
        if !m.open {
            m.swallow &= !keys.is_empty() || pads != 0;
            return m.swallow;
        }
        if m.binds.is_some() {
            if listens(m, keys, t) {
                m.held = held;
                show(m);
            }
            return true;
        }
        let now = Instant::now();
        let mut act = pressed;
        match m.repeat {
            _ if pressed & DIRECTIONS != 0 => {
                let d = pressed & DIRECTIONS;
                m.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
            }
            Some((d, _)) if held & d == 0 => m.repeat = None,
            Some((d, at)) if now >= at => {
                act |= d;
                m.repeat = Some((d, now + REPEAT_EVERY));
            }
            _ => {}
        }
        let mut changed = act != 0;
        if keys.contains(&KEY_FOR)
            && let Some(Do::Option(i)) = rows_of(m, t).get(m.cursor).map(|r| r.act)
        {
            m.binds = Some((i, keys.to_vec()));
            m.note = Some((say(t, "Atamak istediğin tuşa bas. Ctrl, Shift ya da Alt ile birlikte olabilir.", "Press the key you want, with Ctrl, Shift or Alt if you like.").into(), Tone::Soon));
            changed = true;
        } else if act != 0 {
            act_on(m, act);
        }
        if m.open {
            changed |= pointer(m, menumouse::take());
        }
        if m.open && (changed || m.looked.is_none_or(|at| now >= at + LOOKS_EVERY)) {
            m.looked = Some(now);
            keeps(m);
            hear(m, t);
            show(m);
        }
        true
    })
}

/// The player's own places and people: read once, and written when there is something new.
fn keeps(m: &mut Menu) {
    let Some(home) = crate::settings::home() else { return };
    let (places, folk) = (home.join("pandik-places.txt"), home.join("pandik-people.txt"));
    if !std::mem::replace(&mut m.read, true) {
        if let Ok(text) = std::fs::read_to_string(&places) {
            pandik::keep_from(&text);
        }
        m.people = std::fs::read_to_string(&folk).map(|text| pandik::people_of(&text)).unwrap_or_default();
    }
    let written = |file: &std::path::Path, text: String| {
        if let Err(e) = std::fs::write(file, text) {
            tracing::warn!("trainer: {} cannot be written: {e}", file.display());
        }
    };
    if pandik::kept_anew() {
        written(&places, pandik::kept_text());
    }
    if let Some(model) = pandik::last_person()
        && !people(m, Tongue::Turkish).iter().any(|p| p.1 == model)
    {
        let name = format!("Kişi {}", m.people.len() + 1);
        m.people.push((name.clone(), model));
        let before = std::fs::read_to_string(&folk).unwrap_or_else(|_| "; Dönüşülecek kişiler, her satırda bir: model adı ya da 0x<model> <ad>.\r\n".into());
        written(&folk, format!("{before}0x{model:016X} {name}\r\n"));
        pandik::look_for(people(m, Tongue::Turkish).iter().map(|p| p.1).collect());
    }
    if page(m).on_rail() == CHARACTER && trainer::ready() && people(m, Tongue::Turkish).iter().any(|p| pandik::there(p.1).is_none()) {
        pandik::look_for(people(m, Tongue::Turkish).iter().map(|p| p.1).collect());
    }
}

fn of_keys(keys: &[u8]) -> u32 {
    let of = |&vk: &u8| match vk {
        0x26 => UP,
        0x28 => DOWN,
        0x25 => LEFT,
        0x27 => RIGHT,
        0x0D => CONFIRM,
        0x08 | 0x1B => BACK,
        0x21 => PREV_PAGE,
        0x22 | 0x09 => NEXT_PAGE,
        _ => 0,
    };
    keys.iter().map(of).fold(0, |all, one| all | one)
}

/// What the game answered.
fn hear(m: &mut Menu, t: Tongue) {
    let last = trainer::last();
    if last == m.heard {
        return;
    }
    let own = last.strip_prefix("pandik.done.").map(|what| pandik_words::done(what, t));
    if let Some((said, good)) = own.or_else(|| last.strip_prefix("trainer.done.").map(|what| words::done(what, t))) {
        if !said.is_empty() {
            m.note = Some((said.into(), if good { Tone::Good } else { Tone::Soon }));
        }
    }
    m.heard = last;
}

/// The mouse: the line under it is the chosen one, the wheel scrolls, a left click does what is under it, a right click goes back.
fn pointer(m: &mut Menu, ms: menumouse::Mouse) -> bool {
    if ms.right {
        act_on(m, BACK);
        return true;
    }
    if let Some(slot) = m.knob_held {
        slide(m, slot, ms.at);
        if !ms.down {
            m.knob_held = None;
        }
        return true;
    }
    let mut changed = false;
    m.bar_held &= ms.down;
    if let Some(at) = ms.click
        && let Some(hit) = cam_stage::hit(at)
    {
        changed = true;
        clicked(m, hit, at);
        if !m.open {
            return true;
        }
    }
    let count = rows_of(m, tongue()).len();
    if ms.wheel != 0 {
        let (top, cursor) = menumouse::scroll(ms.wheel, m.top, m.cursor, count, LINES);
        scroll_to(m, top, cursor);
        changed = true;
    }
    if m.bar_held {
        if let Some(down) = ms.at.and_then(cam_stage::scrolled) {
            let top = (down * count.saturating_sub(LINES) as f32).round() as usize;
            changed |= top != m.top;
            scroll_to(m, top, m.cursor);
        }
    } else if (ms.moved || ms.wheel != 0)
        && let Some(Hit::Line(slot, _)) = ms.at.and_then(cam_stage::hit)
    {
        changed |= point_at(m, slot);
    }
    changed
}

fn scroll_to(m: &mut Menu, top: usize, cursor: usize) {
    let list = rows_of(m, tongue());
    let end = (top + LINES).min(list.len());
    let mut at = cursor.clamp(top, end.saturating_sub(1).max(top));
    if is_heading(list.get(at)) {
        at = if at + 1 < end { at + 1 } else { at.saturating_sub(1) };
    }
    (m.top, m.cursor) = (top, at);
}

fn point_at(m: &mut Menu, slot: usize) -> bool {
    let at = m.top + slot;
    let list = rows_of(m, tongue());
    if at >= list.len() || is_heading(list.get(at)) || at == m.cursor {
        return false;
    }
    m.cursor = at;
    true
}

/// The knob of the slider on line `slot` follows the mouse.
fn slide(m: &mut Menu, slot: usize, at: Option<[f32; 2]>) {
    let Some(along) = at.and_then(|at| cam_stage::along(slot, at)) else { return };
    let t = tongue();
    let Some(Do::Option(i)) = rows_of(m, t).get(m.top + slot).map(|r| r.act) else { return };
    let Some((steps, _)) = slider(ACTIONS[i].key, 0, t) else { return };
    let to = (along * (steps - 1) as f32).round() as usize;
    for _ in 0..steps {
        let now = trainer::list_names(i).1;
        if now == to {
            break;
        }
        step(m, i, now > to);
    }
}

fn clicked(m: &mut Menu, hit: Hit, at: [f32; 2]) {
    match hit {
        Hit::Tab(i) if i < RAIL.len() => go(m, Page::Rail(i)),
        Hit::Back => act_on(m, BACK),
        Hit::Close => shut(m),
        Hit::Bar => m.bar_held = true,
        Hit::Line(slot, part) => {
            point_at(m, slot);
            if m.cursor != m.top + slot {
                return;
            }
            match part {
                Part::Track if why_not(tongue()).is_none() => {
                    m.knob_held = Some(slot);
                    slide(m, slot, Some(at));
                }
                Part::Less => act_on(m, LEFT),
                Part::More => act_on(m, RIGHT),
                _ => act_on(m, CONFIRM),
            }
        }
        _ => {}
    }
}

fn view(m: &Menu, t: Tongue) -> View {
    let list = rows_of(m, t);
    let (total, here, i) = (list.len(), page(m), usize::from(t == Tongue::English));
    let entry = &RAIL[here.on_rail()];
    let title = match here {
        Page::Rail(_) => entry.name[i],
        Page::Vehicles(c) => words::class(VEHICLE_CLASSES[c].key, t),
        Page::Weapons(c) => words::class(WEAPON_CLASSES[c].key, t),
        Page::Cities => pandik_words::list("cities", t).0,
        Page::Places(l) => pandik_words::list(pandik::list_name(l), t).0,
        Page::People => say(t, "Bilinen kişiler", "Known people"),
    };
    let off = why_not(t);
    let detail = list.get(m.cursor).map_or_else(Detail::default, |row| {
        let mut d = Detail { title: row.label.clone(), about: row.about.clone(), ..Detail::default() };
        d.when = match &row.control {
            Control::Switch(true) => Some((say(t, "Açık", "On").into(), Tone::Good)),
            Control::Switch(false) => Some((say(t, "Kapalı", "Off").into(), Tone::Plain)),
            _ => None,
        };
        if let Do::Own(n) = row.act
            && let pandik::Kind::Pick(of) = pandik::ITEMS[n].1
        {
            d.values = (0..of).map(|at| own_pick(n, at, t)).collect();
            d.value = Some(pandik::picked(n));
        }
        if let Do::Cheat(..) = row.act
            && let n @ 1.. = tequila_input::cheats::waiting()
        {
            d.status = Some((if t == Tongue::Turkish { format!("Sırada {n} kod var, menü kapanınca girilir") } else { format!("Codes waiting for the menu to close: {n}") }, Tone::Plain));
        }
        if let Do::Option(n) = row.act {
            if let Some(picks) = words::picks(ACTIONS[n].key) {
                d.values = picks.iter().map(|p| say(t, p.0, p.1).into()).collect();
                d.value = Some(trainer::list_names(n).1);
                if runs(n) {
                    d.when = Some((say(t, "Seç, sonra Enter'a bas", "Choose, then press Enter").into(), Tone::Plain));
                }
            }
            let key = trainer::key(n);
            let key = if key == 0 { say(t, "atanmadı, K ile ata", "none, press K to set one").into() } else { rows::key_name(key) };
            d.status = Some((format!("{} {key}", say(t, "Kısayol:", "Key:")), Tone::Plain));
        }
        if let Some(why) = off
            && !matches!(row.act, Do::Open(_))
        {
            d.status = Some((why.into(), Tone::Soon));
        }
        d
    });
    let hint = |key: &str, tr, en| (key.to_owned(), say(t, tr, en).to_owned());
    let hints = if m.binds.is_some() {
        vec![hint("Esc", "Vazgeç", "Leave it"), hint("Del", "Tuşu kaldır", "No key")]
    } else {
        let mut hints = vec![hint("↑ ↓", "Seç", "Select")];
        if matches!(list.get(m.cursor).map(|r| &r.control), Some(Control::Choice(_) | Control::Switch(_) | Control::Slider { .. })) {
            hints.push(hint("← →", "Değiştir", "Change"));
        }
        hints.push(hint("Enter", "Uygula", "Do it"));
        if matches!(list.get(m.cursor).map(|r| r.act), Some(Do::Option(_))) {
            hints.push(hint("K", "Tuş ata", "Set a key"));
        }
        hints.extend([hint("Tab", "Sayfa", "Page"), if here.behind().is_some() { hint("Esc", "Geri", "Back") } else { hint("Esc", "Kapat", "Close") }]);
        hints
    };
    let lines = list
        .into_iter()
        .skip(m.top)
        .take(LINES)
        .map(|r| {
            let off = off.is_some() && !matches!(r.act, Do::Open(_) | Do::Nothing);
            Line { label: r.label, control: r.control, off, changed: false, tone: Tone::Plain }
        })
        .collect();
    View {
        name: say(t, "Hile menüsü", "Trainer").into(),
        by: super::engine::BY.into(),
        tabs: RAIL.iter().map(|e| Tab { icon: e.icon, label: e.name[i].into() }).collect(),
        tab: here.on_rail(),
        title: title.into(),
        about: entry.about[i].into(),
        back: here.behind().is_some(),
        levels: None,
        lines,
        chosen: m.cursor.checked_sub(m.top),
        top: m.top,
        total,
        editing: false,
        detail,
        note: m.note.clone(),
        ask: None,
        hints,
        buttons: Vec::new(),
    }
}

fn show(m: &Menu) {
    cam_stage::show(view(m, tongue()));
}


#[cfg(test)]
mod tests {
    use super::*;

    fn at(page: Page) -> Menu {
        let mut m = Menu { open: true, page: Some(page), ..Menu::default() };
        put_cursor(&mut m, 0, 1);
        m
    }

    fn pages() -> Vec<Page> {
        let rail = (0..RAIL.len()).map(Page::Rail);
        let classes = (0..VEHICLE_CLASSES.len()).map(Page::Vehicles).chain((0..WEAPON_CLASSES.len()).map(Page::Weapons));
        rail.chain(classes).chain([Page::Cities, Page::People]).chain((0..pandik::PLACE_LISTS).map(Page::Places)).collect()
    }

    #[test]
    fn every_option_is_there_once_with_words_in_both_languages() {
        let mut seen = Vec::new();
        for page in pages() {
            for t in [Tongue::Turkish, Tongue::English] {
                for row in rows_of(&at(page), t) {
                    assert!(!row.label.is_empty(), "{page:?} {:?}", row.act);
                    assert!(row.control == Control::Heading || !row.about.is_empty(), "{page:?} {}", row.label);
                }
            }
            seen.extend(rows_of(&at(page), Tongue::Turkish).iter().map(|r| r.act).filter(|a| *a != Do::Nothing));
        }
        for (i, a) in ACTIONS.iter().enumerate() {
            let there = seen.iter().filter(|s| **s == Do::Option(i)).count();
            assert_eq!(there, usize::from(!trainer::in_group(i)), "{}", a.key);
        }
        assert_eq!(seen.iter().filter(|a| matches!(a, Do::Spawn(_))).count(), VEHICLE_CLASSES.iter().map(|c| c.vehicles.len()).sum::<usize>());
        assert_eq!(seen.iter().filter(|a| matches!(a, Do::Give(_))).count(), WEAPON_CLASSES.iter().map(|c| c.weapons.len()).sum::<usize>());
        assert_eq!(seen.iter().filter(|a| matches!(a, Do::Set(_))).count(), LOADOUTS.len());
        for (i, item) in pandik::ITEMS.iter().enumerate() {
            assert_eq!(seen.iter().filter(|s| **s == Do::Own(i)).count(), 1, "{}", item.0);
        }
        for w in words::WORDS {
            assert!(trainer::action_index(w.key).is_some(), "{} is no option", w.key);
        }
    }

    #[test]
    fn every_pick_has_its_words() {
        for (i, a) in ACTIONS.iter().enumerate().filter(|(i, _)| trainer::is_list(*i)) {
            let (names, _) = trainer::list_names(i);
            if let Some(picks) = words::picks(a.key) {
                assert_eq!(picks.len(), names.len(), "{}", a.key);
            } else if slider(a.key, 0, Tongue::Turkish).is_none() {
                for name in names {
                    assert_ne!(words::pick(&name, Tongue::Turkish), name, "{}", a.key);
                }
            } else {
                assert_eq!(slider(a.key, 0, Tongue::Turkish).unwrap().0, names.len(), "{}", a.key);
            }
        }
        for line in include_str!("../../trainer/pandik.rs").split("\"pandik.done.").skip(1) {
            let what = line.split('"').next().unwrap();
            for t in [Tongue::Turkish, Tongue::English] {
                assert!(!pandik_words::done(what, t).0.is_empty(), "{what}");
            }
        }
        // All that the trainer can answer.
        let said = include_str!("../../../../../locales/en.json");
        for line in said.lines().filter_map(|l| l.trim().strip_prefix("\"trainer.done.")) {
            let what = line.split('"').next().unwrap();
            // (Those of a list are seen on their line.)
            if !matches!(what, "time" | "rain" | "wind" | "weather" | "weather_cycle" | "waves" | "sea") {
                assert!(!words::done(what, Tongue::Turkish).0.is_empty(), "{what}");
            }
        }
    }

    #[test]
    fn each_page_can_be_walked_and_left() {
        for page in pages() {
            let mut m = at(page);
            let stops = rows_of(&m, Tongue::Turkish).iter().filter(|r| r.control != Control::Heading).count();
            let start = m.cursor;
            for _ in 0..stops {
                let v = view(&m, Tongue::Turkish);
                assert!(v.lines.len() <= LINES && v.chosen.is_some_and(|c| c < v.lines.len()), "{page:?}");
                assert!(!is_heading(rows_of(&m, Tongue::Turkish).get(m.cursor)));
                act_on(&mut m, DOWN);
            }
            assert_eq!(m.cursor, start, "{page:?}");
        }
        let mut m = at(Page::Rail(SPAWN));
        act_on(&mut m, CONFIRM);
        assert_eq!(page_of(&m), Page::Vehicles(0));
        act_on(&mut m, BACK);
        assert_eq!(page_of(&m), Page::Rail(SPAWN));
        act_on(&mut m, BACK);
        assert!(!m.open);
    }

    /// What a player sees of each page, as files in the folder `LARP_TEST_PICTURES` names; every page can be drawn all the same.
    #[test]
    fn each_page_is_drawn() {
        let to = std::env::var_os("LARP_TEST_PICTURES").map(std::path::PathBuf::from);
        let all = if to.is_some() { pages() } else { vec![Page::Rail(TELEPORT), Page::Rail(CHEATS), Page::Places(0), Page::People] };
        for page in all {
            let scene = super::super::cam::render(&view(&at(page), Tongue::Turkish), [1920, 1080]);
            assert!(scene.texels.iter().any(|t| t[3] > 0), "{page:?}");
            if let Some(to) = &to {
                let texels = scene.flat().iter().map(|&[r, g, b, a]| u32::from_be_bytes([a, r, g, b])).collect();
                let name: String = format!("f4-{page:?}.png").replace(['(', ')'], "_");
                crate::panels::f1::tests::png(&to.join(name), scene.size, &crate::panels::Pane { at: [0, 0], size: scene.size, texels });
            }
        }
    }

    fn page_of(m: &Menu) -> Page {
        page(m)
    }

    #[test]
    fn a_slider_goes_where_the_knob_is_put() {
        let i = trainer::action_index("sea_level").unwrap();
        assert_eq!(slider("sea_level", trainer::list_names(i).1, Tongue::Turkish).unwrap().1, "Normal");
        assert_eq!(slider("sea_level", 0, Tongue::Turkish).unwrap().1, "-100 m");
        assert_eq!(slider("sea_level", 21, Tongue::Turkish).unwrap().1, "+0,5 m");
        assert_eq!(slider("wind", 4, Tongue::Turkish).unwrap().1, "36 km/sa");
        assert_eq!(slider("weather_rain", 3, Tongue::Turkish).unwrap().1, "%30");
    }
}
