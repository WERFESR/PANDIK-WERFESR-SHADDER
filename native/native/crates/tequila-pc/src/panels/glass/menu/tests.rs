//! The settings menu over this engine's own settings. (What the menu itself does is tested where it comes from; here is what lies between.)
use super::*;
use crate::settings;
use larp_game::panel::{LEVEL_VALUES, LEVELS};
use larp_game::settings::SETTINGS;
use std::path::PathBuf;

/// Runs the test alone in a process of its own: the settings are one for all tests of this one.
fn alone(child: &str) -> bool {
    if std::env::var_os(child).is_some() {
        return true;
    }
    let mut run = std::process::Command::new(std::env::current_exe().unwrap());
    for name in SETTINGS.iter().filter_map(|d| d.env) {
        run.env_remove(name);
    }
    let output = run.args(["--exact", std::thread::current().name().unwrap(), "--nocapture"]).env(child, "1").output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success() && stdout.contains("1 passed;"), "{stdout}{}", String::from_utf8_lossy(&output.stderr));
    false
}

/// The settings, in a file of this test, and the menu over them.
fn menu_of(name: &str) -> (State, PathBuf) {
    let root = std::env::temp_dir().join(format!("pandik-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir(&root).unwrap();
    let path = root.join("settings.ini");
    settings::load(path.clone());
    let menu = Menu { open: true, ..Menu::default() };
    let mut s = State { path: path.clone(), opts: Vec::new(), menu, live: true, tried: None, renewed: None };
    engine::renew(&mut s);
    put_cursor(&mut s, 0, 1);
    (s, path)
}

/// What the file has of an option.
fn kept(path: &std::path::Path, key: &str) -> String {
    let text = std::fs::read_to_string(path).unwrap();
    let line = text.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == key));
    line.map_or("default".into(), |(_, v)| v.split(';').next().unwrap().trim().to_owned())
}

fn go_to(s: &mut State, key: &str) -> usize {
    let o = s.opts.iter().position(|o| o.def.key == key).unwrap();
    let page = panel::place(key).unwrap().0;
    turn_page(s, page);
    let at = entries(s, page).iter().position(|&e| e == Entry::Opt(o)).unwrap();
    put_cursor(s, at, 1);
    o
}

#[test]
fn every_option_of_this_engine_has_its_line_and_its_words() {
    if !alone("PANDIK_TEST_ALL") {
        return;
    }
    let (mut s, path) = menu_of("all");
    let mut missing = Vec::new();
    let mut seen = Vec::new();
    for page in 0..SHEETS.len() {
        for entry in entries(&s, page) {
            if let Entry::Opt(o) = entry {
                assert!(!seen.contains(&s.opts[o].def.key), "{} twice", s.opts[o].def.key);
                seen.push(s.opts[o].def.key);
            }
        }
    }
    missing.extend(s.opts.iter().map(|o| o.def.key).filter(|k| !seen.contains(k)));
    println!("without a line: {missing:?}");
    assert!(missing.iter().all(|k| SETTINGS.iter().any(|d| d.key == *k && d.ini_only())), "{missing:?}");
    for page in 0..PAGES {
        turn_page(&mut s, page);
        let list = entries(&s, page);
        let (stops, start) = (list.iter().filter(|e| !matches!(e, Entry::Heading(..))).count(), s.menu.cursor[page]);
        for _ in 0..stops {
            for t in [Tongue::Turkish, Tongue::English] {
                let v = view(&s, t);
                assert!(v.chosen.is_some_and(|c| c < v.lines.len()));
                assert!(!v.detail.title.is_empty() && !v.detail.about.is_empty(), "{:?}", current(&s));
            }
            act_on(&mut s, DOWN);
        }
        if page == GRAPHICS {
            act_on(&mut s, DOWN);
        }
        assert_eq!(s.menu.cursor[page], start);
    }
    // The controls only this engine has.
    let more = entries(&s, CONTROLS).iter().filter(|e| matches!(e, Entry::Control(ControlRow::More(_)))).count();
    assert_eq!(more, engine::MORE.len());
    for m in engine::MORE {
        assert!((m.at)() < (m.names)(Tongue::Turkish).len(), "{}", m.key);
        assert_eq!((m.names)(Tongue::Turkish).len(), (m.names)(Tongue::English).len());
    }
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn a_level_reaches_the_engine_and_the_file_and_own_brings_the_players_back() {
    if !alone("PANDIK_TEST_LEVELS") {
        return;
    }
    let (mut s, path) = menu_of("levels");
    let engines = |key: &str| {
        let all = settings::shown();
        let o = all.iter().find(|o| o.def.key == key).unwrap();
        o.pick.map_or("default", |i| o.def.choices[i].text)
    };
    let tree = go_to(&mut s, "tree_quality");
    change(&mut s, tree, Some(1));
    let own = engines("tree_quality");
    assert_eq!((own, kept(&path, "tree_quality").as_str()), (s.opts[tree].def.choices[1].text, own));
    for l in 0..LEVELS.len() {
        levels::take(&mut s, levels::Step::Level(l), Tongue::Turkish);
        assert_eq!(levels::now(&s), l);
        for (key, values) in LEVEL_VALUES {
            assert_eq!((engines(key), kept(&path, key).as_str()), (values[l], values[l]), "{key}");
        }
    }
    levels::take(&mut s, levels::Step::Level(levels::OWN), Tongue::Turkish);
    assert_eq!((levels::now(&s), engines("tree_quality"), kept(&path, "tree_quality").as_str()), (levels::OWN, own, own));
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn what_is_only_looked_at_is_not_chosen() {
    if !alone("PANDIK_TEST_LOOK") {
        return;
    }
    let (mut s, path) = menu_of("look");
    let engines = |key: &str| settings::shown().iter().find(|o| o.def.key == key).unwrap().pick;
    let o = go_to(&mut s, "first_person_fov");
    assert!(previews(s.opts[o].def), "it can be seen at once");
    engine::look(&mut s, o, Some(2));
    (s.renewed, s.opts[o].running) = (None, None);
    engine::renew(&mut s);
    let o = s.opts.iter().position(|o| o.def.key == "first_person_fov").unwrap();
    assert_eq!((engines("first_person_fov"), s.opts[o].wanted), (Some(2), None));
    engine::unlook(&mut s, o);
    assert_eq!((engines("first_person_fov"), kept(&path, "first_person_fov").as_str()), (None, "default"));
    // ... and chosen it is.
    engine::look(&mut s, o, Some(2));
    assert_eq!(change_all(&mut s, &[(o, Some(2))]).map(|d| d.changed), Some(1));
    assert_eq!((engines("first_person_fov"), kept(&path, "first_person_fov")), (Some(2), s.opts[o].def.choices[2].text.into()));
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn both_menus_open_with_their_keys_and_one_at_a_time() {
    if !alone("PANDIK_TEST_KEYS") {
        return;
    }
    use crate::panels::glass::{IN_A_TEST, input, on, trainer_menu};
    use crate::panels::f1;
    IN_A_TEST.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(on());
    let (_, path) = menu_of("keys");
    const F10: u8 = 0x79;
    const F4: u8 = 0x73;
    let title = cam_stage::shown;
    assert!(!input(0, 0, &[]) && !title());
    assert!(input(f1::TOGGLE, 0, &[F10]) && input(0, 0, &[]) && title());
    assert!(!trainer_menu::is_open());
    // The trainer takes the settings' place, and the settings the trainer's.
    assert!(input(0, 0, &[F4]) && input(0, 0, &[]) && trainer_menu::is_open() && title());
    assert!(input(f1::TOGGLE, 0, &[F10]) && !trainer_menu::is_open());
    assert!(input(0, 0, &[]) && title(), "the settings are there");
    // Escape closes them, and the game gets nothing of that press.
    assert!(input(f1::BACK, 0, &[0x1b]));
    assert!(!input(0, 0, &[]) && !title());
    // Alt+F4 is the window's.
    assert!(!input(0, 0, &[0xa4, F4]) && !trainer_menu::is_open());
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}
