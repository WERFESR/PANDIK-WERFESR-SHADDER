//! The WERFESR MENU HUB: the menu F4 opens over the game (drawn by `larp_gpu::overlay`), whose items ask the
//! title's thread for the game actions (`super::actions`). Driven by the keyboard's arrows, Enter and Backspace
//! (or Esc), or a pad's d-pad, A and B; while it is open the title gets none of them.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

use super::actions::{self as act, Kept, Request};
use super::cheats;
use super::flags::{self as fl, CITIES, FLAGS, ONESHOTS, PLACE_LISTS};

const COLUMNS: u16 = 80;
const VISIBLE: usize = 16;
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(80);

const VK_F4: u8 = 0x73;
const VK_BACK: u8 = 0x08;
const VK_RETURN: u8 = 0x0D;
const VK_ESCAPE: u8 = 0x1B;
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

/// The vehicles the title has, by name (`vehicles.txt`).
fn vehicles() -> &'static [(&'static str, u64)] {
    static LIST: std::sync::OnceLock<Vec<(&'static str, u64)>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        include_str!("vehicles.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let (name, key) = l.split_once(' ')?;
                Some((name, u64::from_str_radix(key.trim().trim_start_matches("0x"), 16).ok()?))
            })
            .collect()
    })
}

/// Character model names tried by default; the title says which it has (IS_MODEL_A_PED). More can be
/// written, one a line, in `werfesr-karakterler.txt` beside the settings.
const CHARACTERS: &[&str] = &[
    "player_jason",
    "player_lucia",
    "jason",
    "lucia",
    "ig_jason",
    "ig_lucia",
    "cs_jason",
    "cs_lucia",
    "chester",
    "ig_chester",
    "shanese",
    "ig_shanese",
    "vicki",
    "ig_vicki",
    "boobie",
    "ig_boobie",
    "dre_quan",
    "ig_dre_quan",
    "bae_luxe",
    "ig_bae_luxe",
    "raul",
    "ig_raul",
    "cal",
    "ig_cal",
    "brian",
    "ig_brian",
    "jason_duval",
    "lucia_caminos",
    "niko",
    "niko_bellic",
    "nikobellic",
    "ig_niko",
    "player_niko",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Main,
    Player,
    Vehicle,
    Vehicles,
    Weapons,
    Money,
    Characters,
    World,
    Teleport,
    Cities,
    Places(usize),
    /// The title's own cheats: their groups, then one group (`cheats::GROUPS`).
    CheatGroups,
    Cheats(usize),
}

const MAIN: [(Page, &str); 10] = [
    (Page::Player, "Oyuncu"),
    (Page::CheatGroups, "Oyunun kendi hileleri (para, silah, arac...)"),
    (Page::Vehicle, "Arac: tamir, hasar, temizlik"),
    (Page::Vehicles, "Arac spawn"),
    (Page::Weapons, "Silahlar (istedigin silah, mermisiyle)"),
    (Page::Money, "Para (oyunun para hilesi)"),
    (Page::Characters, "Karakter degistir"),
    (Page::World, "Dunya: saat, hava, trafik, yayalar"),
    (Page::Teleport, "Isinlanma"),
    (Page::Cities, "Sehirlere isinlan"),
];

/// The player page's own rows before the switches and one-shots of `super::flags`.
const PLAYER_OWN: usize = 9;
/// The player's switches and one-shots (the vehicle's are on the vehicle page).
fn player_flags() -> impl Iterator<Item = &'static fl::Flag> {
    FLAGS.iter().filter(|f| matches!(f.target, fl::Target::Ped | fl::Target::Player))
}
fn player_oneshots() -> impl Iterator<Item = &'static fl::Oneshot> {
    // The co-op teleport only while co-op is on.
    ONESHOTS.iter().filter(|o| matches!(o.target, fl::Target::Ped | fl::Target::Player) && (o.id != "coop_goto" || super::coop::on()))
}
/// The world page's switches and one-shots after its own rows.
fn world_items() -> Vec<VehicleItem> {
    let mut v: Vec<VehicleItem> =
        FLAGS.iter().filter(|f| f.target == fl::Target::Global && f.id != "radio_off").map(VehicleItem::Switch).collect();
    v.extend(ONESHOTS.iter().filter(|o| o.target == fl::Target::Global).map(VehicleItem::Once));
    v
}
/// The world page's own rows before `world_items`.
const WORLD_OWN: usize = 7;
fn vehicle_items() -> Vec<VehicleItem> {
    let mut v: Vec<VehicleItem> = ONESHOTS.iter().filter(|o| o.target == fl::Target::Vehicle).map(VehicleItem::Once).collect();
    v.extend(FLAGS.iter().filter(|f| f.target == fl::Target::Vehicle || f.id == "radio_off").map(VehicleItem::Switch));
    v
}
enum VehicleItem {
    Once(&'static fl::Oneshot),
    Switch(&'static fl::Flag),
}
/// The money cheat ($250,000 each time), entered once or four times.
const MONEY_TIMES: [(&str, usize); 2] = [("+250.000 $ (oyunun para hilesi)", 1), ("+1.000.000 $ (hileyi 4 kez gir)", 4)];

#[allow(dead_code)]
const MONEY_STEPS: [(&str, u32, bool); 5] = [
    ("Nakit +10.000", 10_000, false),
    ("Nakit +100.000", 100_000, false),
    ("Nakit +1.000.000", 1_000_000, false),
    ("Banka +100.000", 100_000, true),
    ("Banka +1.000.000", 1_000_000, true),
];

fn native_why(natives: &[u64], target: fl::Target) -> Option<&'static str> {
    let mut all: Vec<u64> = natives.to_vec();
    all.extend_from_slice(fl::target_natives(target));
    act::not_ready(&all, &[])
}

struct Menu {
    open: bool,
    page: Page,
    cursor: usize,
    top: usize,
    /// Where the cursor was on the main page.
    main_cursor: usize,
    held: u32,
    keys: Vec<u8>,
    pad: u32,
    repeat: Option<(u32, Instant)>,
    swallow: bool,
    /// Choices on rows with `< >`: wanted level, hour, weather, time scale, saved place slot.
    wanted: i32,
    hour: i32,
    weather: usize,
    scale: usize,
    slot: usize,
    saved: [Option<[f32; 3]>; 3],
    characters: Vec<(String, u64)>,
    checked_for: u32,
    note: String,
    last_seen: u32,
    settings_dir: Option<PathBuf>,
}

static MENU: Mutex<Option<Menu>> = Mutex::new(None);

const SCALES: [f32; 4] = [1.0, 0.7, 0.5, 0.3];

fn with<T>(f: impl FnOnce(&mut Menu) -> T) -> T {
    let mut guard = MENU.lock().unwrap_or_else(|e| e.into_inner());
    let m = guard.get_or_insert_with(|| Menu {
        open: false,
        page: Page::Main,
        cursor: 0,
        top: 0,
        main_cursor: 0,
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
        saved: [None; 3],
        characters: Vec::new(),
        checked_for: 0,
        note: String::new(),
        last_seen: 0,
        settings_dir: None,
    });
    f(m)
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
                    "; WERFESR MENU HUB: kaydedilen kisiler (0x<anahtar> <isim>) ve denenecek model adlari (ornek: player_jason).\r\n\
                     ; F4 > Karakter degistir > Yakindaki kisiye donus, sonra Son donustugun kisiyi kaydet: buraya yazilir.\r\n",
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

/// Keeps the last person the player became in `werfesr-karakterler.txt`.
fn save_nearest(m: &mut Menu) {
    let Some(key) = act::nearest() else {
        m.note = "Once Yakindaki kisiye donus".into();
        return;
    };
    let Some(file) = people_file(m) else { return };
    let n = m.characters.iter().filter(|c| c.0.starts_with("Kisi ")).count() + 1;
    let line = format!("0x{key:016X} Kisi {n}\r\n");
    use std::io::Write as _;
    let ok = std::fs::OpenOptions::new().create(true).append(true).open(&file).and_then(|mut f| f.write_all(line.as_bytes())).is_ok();
    m.characters = characters(m);
    act::ask(Request::CheckModels(m.characters.iter().map(|c| c.1).collect()));
    m.note = if ok { format!("Kaydedildi: Kisi {n}") } else { "Kaydedilemedi".into() };
}

/// Character page rows before the list.
const CHARACTER_OWN: usize = 4;

/// A place list of `PLACE_LISTS`, read once.
fn places(i: usize) -> &'static [(String, [f32; 3])] {
    static LISTS: std::sync::OnceLock<Vec<Vec<(String, [f32; 3])>>> = std::sync::OnceLock::new();
    LISTS.get_or_init(|| PLACE_LISTS.iter().map(|(_, text)| fl::places(text)).collect()).get(i).map_or(&[], Vec::as_slice)
}

/// Whether the menu is open.
pub fn open() -> bool {
    with(|m| m.open)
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
        if new_keys.contains(&VK_F4) {
            if m.open {
                close(m);
            } else {
                m.open = true;
                m.swallow = false;
                crate::menumouse::reset();
                m.note = if act::on() { String::new() } else { "Menu oyun koduna baglanamadi (logda neden yaziyor).".into() };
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
        let mut act_bits = pressed;
        let dirs = UP | DOWN | LEFT | RIGHT;
        match m.repeat {
            _ if pressed & dirs != 0 => m.repeat = Some((pressed & dirs, now + REPEAT_AFTER)),
            Some((d, _)) if held & d == 0 => m.repeat = None,
            Some((d, at)) if now >= at => {
                act_bits |= d;
                m.repeat = Some((d, now + REPEAT_EVERY));
            }
            _ => {}
        }
        if act_bits != 0 {
            act_on(m, act_bits);
        }
        mouse(m);
        // A new answer from the title's thread, or the page's values: the panel again now and then.
        let (line, count) = act::last();
        if count != m.last_seen {
            m.last_seen = count;
            m.note = line;
        }
        if m.open {
            show(m);
        }
        true
    })
}

/// The panel's row of the list's first visible item (after the title, the caption and the line).
const FIRST_ITEM_ROW: usize = 3;
/// The value's column on an item's row (`show`).
const VALUE_COLUMN: u16 = 47;

/// The item at a point of the window, with the column there.
fn item_at(m: &Menu, count: usize, at: [f32; 2]) -> Option<(usize, u16)> {
    let (row, column) = overlay::grid_hit(at)?;
    let slot = row.checked_sub(FIRST_ITEM_ROW).filter(|&s| s < VISIBLE)?;
    Some((m.top + slot, column)).filter(|&(i, _)| i < count)
}

/// The mouse: the item under it is the selected one, the wheel scrolls, a left click does the item (on an
/// arrow of `< value >` it steps the value), a right click goes back.
fn mouse(m: &mut Menu) {
    let ms = crate::menumouse::take();
    if !m.open {
        return;
    }
    if ms.wheel != 0 || ms.moved || ms.click.is_some() {
        let list = rows(m);
        if ms.wheel != 0 {
            (m.top, m.cursor) = crate::menumouse::scroll(ms.wheel, m.top, m.cursor, list.len(), VISIBLE);
        }
        if (ms.moved || ms.wheel != 0)
            && let Some((i, _)) = ms.at.and_then(|at| item_at(m, list.len(), at))
        {
            m.cursor = i;
        }
        if let Some((i, column)) = ms.click.and_then(|at| item_at(m, list.len(), at)) {
            m.cursor = i;
            act_on(m, match crate::menumouse::arrow(&list[i].1, VALUE_COLUMN, column) {
                -1 => LEFT,
                1 => RIGHT,
                _ => OK,
            });
        }
    }
    if ms.right && m.open {
        act_on(m, BACK);
    }
}

/// Pad bits the menu is given: d-pad, A, B (in this order).
pub const PAD_UP: u32 = 1;
pub const PAD_DOWN: u32 = 2;
pub const PAD_LEFT: u32 = 4;
pub const PAD_RIGHT: u32 = 8;
pub const PAD_A: u32 = 0x10;
pub const PAD_B: u32 = 0x20;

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
    ] {
        if on {
            bits |= bit;
        }
    }
    bits
}

fn close(m: &mut Menu) {
    m.open = false;
    m.repeat = None;
    m.swallow = true;
    overlay::hide();
}

/// The rows of the page: label, value, and why it cannot be done (dimmed) if it cannot.
fn rows(m: &Menu) -> Vec<(String, String, Option<&'static str>)> {
    let check = |natives: &[u64], sites: &[larp_loader::game_actions::Site]| act::not_ready(natives, sites);
    let toggle = |on: bool| if on { "[x]" } else { "[ ]" }.to_owned();
    match m.page {
        Page::Main => MAIN.iter().map(|(_, name)| ((*name).to_owned(), ">".to_owned(), None)).collect(),
        Page::Player => vec![
            ("Olumsuzluk (god mode)".into(), toggle(act::kept(Kept::God)), check(act::GOD_NATIVES, &[])),
            ("Can + zirh + arac tamiri".into(), String::new(), check(&[], act::CHEAT_SITES)),
            (
                "Aranma seviyesi".into(),
                format!("< {} >  (su an {})", m.wanted, act::wanted().max(0)),
                check(&[], act::WANTED_SITES),
            ),
            ("Aranmayi temizle".into(), String::new(), check(&[], act::WANTED_SITES)),
            ("Hic aranma".into(), toggle(act::kept(Kept::NeverWanted)), check(act::NEVER_NATIVES, act::WANTED_SITES)),
            ("Gorunmezlik".into(), toggle(act::kept(Kept::Invisible)), check(act::VISIBLE_NATIVES, &[])),
            ("Dusmeme (ragdoll kapali)".into(), toggle(act::kept(Kept::NoRagdoll)), check(act::RAGDOLL_NATIVES, &[])),
            ("Sinirsiz sarjor".into(), toggle(act::kept(Kept::Ammo)), check(act::AMMO_NATIVES, &[])),
            ("Oyun hizi (yavas cekim)".into(), format!("< {:.1}x >", SCALES[m.scale]), check(act::SCALE_NATIVES, &[])),
        ]
        .into_iter()
        .chain(player_flags().map(|f| (f.label.to_owned(), toggle(act::flag_on(f.id)), native_why(&[f.on.0, f.off.0], f.target))))
        .chain(player_oneshots().map(|o| (o.label.to_owned(), String::new(), native_why(&[o.hash], o.target))))
        .collect(),
        Page::Vehicle => vehicle_items()
            .into_iter()
            .map(|item| match item {
                VehicleItem::Once(o) => (o.label.to_owned(), String::new(), native_why(&[o.hash], o.target)),
                VehicleItem::Switch(f) => (f.label.to_owned(), toggle(act::flag_on(f.id)), native_why(&[f.on.0, f.off.0], f.target)),
            })
            .collect(),
        Page::Money => MONEY_TIMES
            .iter()
            .map(|(label, _)| ((*label).to_owned(), "URDLULDR".to_owned(), None))
            .collect(),
        Page::CheatGroups => cheats::GROUPS
            .iter()
            .map(|(g, name)| ((*name).to_owned(), format!("{} >", cheats::in_group(*g).count()), None))
            .collect(),
        Page::Cheats(g) => cheats::GROUPS
            .get(g)
            .map(|(group, _)| cheats::in_group(*group).map(|c| (c.label.to_owned(), c.code.to_owned(), None)).collect())
            .unwrap_or_default(),
        Page::Cities => {
            let why = check(act::TELEPORT_NATIVES, &[]);
            CITIES.iter().map(|(name, _)| ((*name).to_owned(), ">".to_owned(), why)).collect()
        }
        Page::Places(i) => {
            let why = check(act::TELEPORT_NATIVES, &[]);
            places(i).iter().map(|(name, _)| (name.clone(), String::new(), why)).collect()
        }
        Page::Vehicles => {
            let why = check(&[], act::CHEAT_SITES);
            vehicles().iter().map(|(name, _)| ((*name).to_owned(), "spawn".to_owned(), why)).collect()
        }
        Page::Weapons => {
            let why = act::weapons_ready();
            let list = super::weapons::list();
            let mut rows = vec![(
                "Listeyi oyundan oku / yenile".to_owned(),
                if list.is_empty() { "bos".to_owned() } else { format!("{} silah", list.len()) },
                why,
            )];
            rows.extend(list.into_iter().map(|w| (format!("{}: {}", w.category, w.name), "ver".to_owned(), why)));
            rows
        }
        Page::Characters => {
            let why = check(act::MODEL_NATIVES, &[]);
            let checked = act::checked();
            let mut list = vec![
                ("Diger karaktere gec (Jason <-> Lucia)".to_owned(), String::new(), check(act::SWITCH_NATIVES, &[])),
                ("Yakindaki kisiye donus (15 m)".to_owned(), String::new(), why),
                (
                    "Son donustugun kisiyi kaydet".to_owned(),
                    String::new(),
                    why.or_else(|| act::nearest().is_none().then_some("Once Yakindaki kisiye donus")),
                ),
                (
                    "Orijinal karaktere don".to_owned(),
                    String::new(),
                    why.or_else(|| (act::first_model() == 0).then_some("Orijinal model daha okunmadi")),
                ),
            ];
            list.extend(m.characters.iter().map(|(name, key)| {
                let state = checked.iter().find(|c| c.0 == *key).map(|c| c.1);
                let value = match state {
                    Some(true) => "var",
                    Some(false) => "yok",
                    None => "...",
                };
                (name.clone(), value.to_owned(), why.or_else(|| (state == Some(false)).then_some("Oyunda bu model yok")))
            }));
            list
        }
        Page::World => vec![
            ("Saat".into(), format!("< {:02}:00 >  (su an {:02})", m.hour, act::hour().max(0)), check(&[], act::CLOCK_SITES)),
            ("+1 saat".into(), String::new(), check(&[], act::CLOCK_SITES)),
            ("-1 saat".into(), String::new(), check(&[], act::CLOCK_SITES)),
            ("Saati durdur".into(), "ac".into(), check(&[], act::PAUSE_SITES)),
            ("Saati calistir".into(), "ac".into(), check(&[], act::PAUSE_SITES)),
            ("Hava".into(), format!("< {} >", act::WEATHER_NAMES[m.weather]), check(&[], act::WEATHER_SITES)),
            ("Havayi serbest birak".into(), String::new(), check(&[], act::WEATHER_SITES)),
        ]
        .into_iter()
        .chain(world_items().into_iter().map(|item| match item {
            VehicleItem::Once(o) => (o.label.to_owned(), String::new(), native_why(&[o.hash], o.target)),
            VehicleItem::Switch(f) => (f.label.to_owned(), toggle(act::flag_on(f.id)), native_why(&[f.on.0, f.off.0], f.target)),
        }))
        .collect(),
        Page::Teleport => {
            let why = check(act::TELEPORT_NATIVES, &[]);
            let here = act::position().map_or("?".to_owned(), |p| format!("{:.0} {:.0} {:.0}", p[0], p[1], p[2]));
            let saved = |i: usize| m.saved[i].map_or("bos".to_owned(), |p| format!("{:.0} {:.0} {:.0}", p[0], p[1], p[2]));
            vec![
                ("Su anki yer".into(), here, None),
                ("Haritadaki isarete (waypoint) git".into(), String::new(), native_why(&[fl::IS_WAYPOINT_ACTIVE, fl::GET_ACTIVE_WAYPOINT_COORDS, fl::GET_GROUND_Z_AND_NORMAL], fl::Target::Ped).or(why)),
                ("10 metre yukari".into(), String::new(), why),
                ("50 metre yukari".into(), String::new(), why),
                ("Kayit yeri".into(), format!("< {} >  {}", m.slot + 1, saved(m.slot)), None),
                ("Buraya kaydet".into(), String::new(), why.or_else(|| act::position().is_none().then_some("Yer daha okunmadi"))),
                ("Kayitli yere git".into(), String::new(), why.or_else(|| m.saved[m.slot].is_none().then_some("Bu kayit bos"))),
            ]
            .into_iter()
            .chain(PLACE_LISTS.iter().map(|(name, _)| ((*name).to_owned(), ">".to_owned(), None)))
            .collect()
        }
    }
}

fn act_on(m: &mut Menu, bits: u32) {
    let list = rows(m);
    let count = list.len().max(1);
    let at = m.cursor.min(count - 1);
    if bits & UP != 0 {
        m.cursor = (at + count - 1) % count;
    } else if bits & DOWN != 0 {
        m.cursor = (at + 1) % count;
    } else if bits & BACK != 0 {
        if m.page == Page::Main {
            close(m);
            return;
        }
        if let Page::Places(i) = m.page {
            m.page = Page::Teleport;
            m.cursor = 7 + i;
            m.top = 0;
        } else if let Page::Cheats(g) = m.page {
            m.page = Page::CheatGroups;
            m.cursor = g;
            m.top = 0;
        } else {
            m.page = Page::Main;
            m.cursor = m.main_cursor;
            m.top = 0;
        }
    } else if bits & (LEFT | RIGHT) != 0 {
        let step: i32 = if bits & RIGHT != 0 { 1 } else { -1 };
        match (m.page, at) {
            (Page::Player, 2) => m.wanted = (m.wanted + step).clamp(0, 5),
            (Page::Player, 8) => m.scale = (m.scale as i32 + step).rem_euclid(SCALES.len() as i32) as usize,
            (Page::World, 0) => m.hour = (m.hour + step).rem_euclid(24),
            (Page::World, 5) => m.weather = (m.weather as i32 + step).rem_euclid(act::WEATHER_NAMES.len() as i32) as usize,
            (Page::Teleport, 4) => m.slot = (m.slot as i32 + step).rem_euclid(3) as usize,
            _ => {}
        }
    } else if bits & OK != 0 {
        if let Some((_, _, Some(why))) = list.get(at) {
            m.note = (*why).to_owned();
        } else {
            choose(m, at);
        }
    }
    let at = m.cursor;
    if at < m.top {
        m.top = at;
    } else if at >= m.top + VISIBLE {
        m.top = at + 1 - VISIBLE;
    }
}

fn choose(m: &mut Menu, at: usize) {
    let toggle = |which: Kept, make: fn(bool) -> Request| {
        let on = !act::kept(which);
        act::set_kept(which, on);
        act::ask(make(on));
    };
    match m.page {
        Page::Main => {
            let Some((page, _)) = MAIN.get(at) else { return };
            m.main_cursor = at;
            m.page = *page;
            m.cursor = 0;
            m.top = 0;
            if *page == Page::Weapons && super::weapons::list().is_empty() && act::weapons_ready().is_none() {
                m.note = "Silah listesi okunuyor...".into();
                act::ask(Request::WeaponList);
            }
            if *page == Page::Characters {
                m.characters = characters(m);
                act::ask(Request::CheckModels(m.characters.iter().map(|c| c.1).collect()));
                m.checked_for += 1;
            }
        }
        Page::Player => match at {
            0 => toggle(Kept::God, Request::God),
            1 => act::ask(Request::Cheat(act::CHEAT_HEALTH)),
            2 => act::ask(Request::Wanted(m.wanted)),
            3 => act::ask(Request::Wanted(0)),
            4 => {
                let on = !act::kept(Kept::NeverWanted);
                act::set_kept(Kept::NeverWanted, on);
                if on {
                    act::ask(Request::Wanted(0));
                }
            }
            5 => toggle(Kept::Invisible, |on| Request::Visible(!on)),
            6 => toggle(Kept::NoRagdoll, |on| Request::Ragdoll(!on)),
            7 => toggle(Kept::Ammo, Request::InfiniteAmmo),
            8 => act::ask(Request::TimeScale(SCALES[m.scale])),
            i => {
                let flags: Vec<&fl::Flag> = player_flags().collect();
                let shots: Vec<&fl::Oneshot> = player_oneshots().collect();
                let i = i - PLAYER_OWN;
                if let Some(f) = flags.get(i) {
                    act::set_flag(f.id, !act::flag_on(f.id));
                } else if let Some(o) = shots.get(i - flags.len()) {
                    act::ask(Request::Oneshot(o.id));
                }
            }
        },
        Page::Vehicle => match vehicle_items().get(at) {
            Some(VehicleItem::Once(o)) => act::ask(Request::Oneshot(o.id)),
            Some(VehicleItem::Switch(f)) => act::set_flag(f.id, !act::flag_on(f.id)),
            None => {}
        },
        Page::Money => {
            if let Some((label, times)) = MONEY_TIMES.get(at) {
                m.note = if cheats::play_code("URDLULDR", *times) {
                    format!("{label}: kod giriliyor, menuyu kapatip bekle")
                } else {
                    "Sira dolu: onceki kodlar bitsin".into()
                };
            }
        }
        Page::CheatGroups => {
            if at < cheats::GROUPS.len() {
                m.page = Page::Cheats(at);
                m.cursor = 0;
                m.top = 0;
            }
        }
        Page::Cheats(g) => {
            let Some((group, _)) = cheats::GROUPS.get(g) else { return };
            if let Some(cheat) = cheats::in_group(*group).nth(at) {
                m.note = if cheats::play(cheat) {
                    format!("{}: kod giriliyor ({})", cheat.label, cheat.code)
                } else {
                    "Sira dolu: onceki kodlar bitsin".into()
                };
            }
        }
        Page::Cities => {
            if let Some((name, to)) = CITIES.get(at) {
                m.note = format!("{name}'e isinlaniliyor");
                act::ask(Request::Teleport(*to));
            }
        }
        Page::Places(i) => {
            if let Some((name, to)) = places(i).get(at) {
                m.note = format!("{name}'e isinlaniliyor");
                act::ask(Request::Teleport(*to));
            }
        }
        Page::Vehicles => {
            if let Some((name, key)) = vehicles().get(at) {
                m.note = format!("{name} isteniyor...");
                act::ask(Request::Spawn(*key));
            }
        }
        Page::Weapons => {
            if at == 0 {
                m.note = "Silah listesi okunuyor...".into();
                act::ask(Request::WeaponList);
            } else if let Some(w) = super::weapons::list().get(at - 1) {
                m.note = format!("{} isteniyor...", w.name);
                act::ask(Request::GiveWeapon(w.hash));
            }
        }
        Page::Characters => {
            if at == 0 {
                act::ask(Request::SwitchProtagonist);
            } else if at == 1 {
                m.note = "Yakindaki kisi araniyor...".into();
                act::ask(Request::BecomeNearest);
            } else if at == 2 {
                save_nearest(m);
            } else if at == 3 {
                act::ask(Request::Model(act::first_model()));
            } else if let Some((name, key)) = m.characters.get(at - CHARACTER_OWN) {
                m.note = format!("{name} yukleniyor...");
                act::ask(Request::Model(*key));
            }
        }
        Page::World => match at {
            0 => act::ask(Request::Time { hour: m.hour, minute: 0, second: 0 }),
            1 => act::ask(Request::Hours(1)),
            2 => act::ask(Request::Hours(-1)),
            3 => act::ask(Request::ClockPaused(true)),
            4 => act::ask(Request::ClockPaused(false)),
            5 => match act::weather_index(act::WEATHER_NAMES[m.weather]) {
                Some(index) => act::ask(Request::Weather(index)),
                None => m.note = format!("Oyunda {} adli hava tipi yok", act::WEATHER_NAMES[m.weather]),
            },
            6 => act::ask(Request::WeatherFree),
            _ => match world_items().get(at - WORLD_OWN) {
                Some(VehicleItem::Once(o)) => act::ask(Request::Oneshot(o.id)),
                Some(VehicleItem::Switch(f)) => act::set_flag(f.id, !act::flag_on(f.id)),
                None => {}
            },
        },
        Page::Teleport => match at {
            1 => act::ask(Request::Waypoint),
            2 => act::ask(Request::Lift(10.0)),
            3 => act::ask(Request::Lift(50.0)),
            5 => {
                m.saved[m.slot] = act::position();
                m.note = format!("Kayit {} alindi", m.slot + 1);
            }
            6 => {
                if let Some(to) = m.saved[m.slot] {
                    act::ask(Request::Teleport([to[0], to[1], to[2] + 1.0]));
                }
            }
            i if i >= 7 && i - 7 < PLACE_LISTS.len() => {
                m.page = Page::Places(i - 7);
                m.cursor = 0;
                m.top = 0;
            }
            _ => {}
        },
    }
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span { column, text: text.into(), tone }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

fn show(m: &Menu) {
    let list = rows(m);
    let count = list.len();
    let at = m.cursor.min(count.saturating_sub(1));
    let mut out = vec![row(Band::Title, vec![span(1, "WERFESR MENU HUB", Tone::Heading), span(64, "made by WERFESR", Tone::Value)])];
    let caption = match m.page {
        Page::Main => "Ana menu",
        Page::Player => "Oyuncu",
        Page::Vehicles => "Arac spawn (oyunun kendi spawn'i, oyuncunun onune)",
        Page::Weapons => "Silahlar: oyunun silah listesi, secilen mermisiyle eline gelir",
        Page::Characters => "Karakter degistir (yakindaki kisiye donus, kayitli kisiler)",
        Page::World => "Dunya: saat, hava, trafik, yayalar",
        Page::Teleport => "Isinlanma",
        Page::Vehicle => "Arac (son bindigin ya da yanindaki)",
        Page::Money => "Para: oyunun kendi hilesi, kodu menu girer",
        Page::CheatGroups => "Oyunun hileleri: kodu menu girer (kayit 'hileli' isaretlenir)",
        Page::Cheats(g) => cheats::GROUPS.get(g).map_or("Hileler", |p| p.1),
        Page::Cities => "Sehirlere isinlan",
        Page::Places(i) => PLACE_LISTS.get(i).map_or("Yerler", |p| p.0),
    };
    out.push(row(Band::Plain, vec![span(1, caption, Tone::Dim), span(72, format!("{}/{}", at + 1, count), Tone::Dim)]));
    out.push(row(Band::Rule, Vec::new()));
    for slot in 0..VISIBLE {
        let i = m.top + slot;
        let Some((label, value, why)) = list.get(i) else {
            out.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let selected = i == at;
        let label_tone = if why.is_some() { Tone::Dim } else if selected { Tone::Heading } else { Tone::Text };
        out.push(row(
            if selected { Band::Selected } else { Band::Plain },
            vec![span(2, label.clone(), label_tone), span(VALUE_COLUMN, value.clone(), if why.is_some() { Tone::Dim } else { Tone::Value })],
        ));
    }
    out.push(row(Band::Rule, Vec::new()));
    let why = list.get(at).and_then(|r| r.2).unwrap_or("");
    out.push(row(Band::Plain, vec![span(1, why, Tone::Fixed)]));
    out.push(row(Band::Plain, vec![span(1, m.note.clone(), Tone::Later)]));
    let hints = if m.page == Page::Main {
        "Ok/fare sec  Enter/A/tik ac  Esc/B/sag tik kapat  F4 gizle"
    } else {
        "Ok/fare sec  Sol/Sag/< > deger  Enter/A/tik yap  Esc/B/sag tik geri"
    };
    out.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel { columns: COLUMNS, rows: out });
}
