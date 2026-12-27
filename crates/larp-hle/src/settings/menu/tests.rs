use super::levels::Step;
use super::*;
use crate::menumouse::Mouse;
use crate::settings::{BLOCK_SIZE, QUEUED, SETTINGS, applying, file, first_person_fov, load, ours, parse};
use larp_game::panel::{LEVEL_VALUES, LEVELS};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

/// Runs the test alone in a process of its own: what it touches is shared by all tests of this one.
fn alone(child: &str) -> bool {
    if std::env::var_os(child).is_some() {
        return true;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
        .env(child, "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success() && stdout.contains("1 passed;"), "{stdout}{}", String::from_utf8_lossy(&output.stderr));
    false
}

/// A menu over all options, or those of `keys`, saved in a file of this test.
fn menu_of(name: &str, keys: &[&str]) -> (State, PathBuf) {
    let root = std::env::temp_dir().join(format!("larp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir(&root).unwrap();
    let path = root.join("settings.ini");
    let opts = SETTINGS
        .iter()
        .filter(|d| keys.is_empty() || keys.contains(&d.key))
        .map(|def| Opt { def, wanted: None, running: None, queued: None, title: None, env: None })
        .collect();
    let menu = Menu { open: true, ..Menu::default() };
    let mut s = State { path: path.clone(), file: file::File::parse(""), opts, menu, manager: None, live: false, applied: false };
    put_cursor(&mut s, 0, 1);
    (s, path)
}

fn go_to(s: &mut State, key: &str) -> usize {
    let o = s.opts.iter().position(|o| o.def.key == key).unwrap();
    let page = panel::place(key).unwrap().0;
    turn_page(s, page);
    let at = entries(s, page).iter().position(|&e| e == Entry::Opt(o)).unwrap();
    put_cursor(s, at, 1);
    assert_eq!(current(s), Some(Entry::Opt(o)));
    o
}

fn slot(s: &State) -> usize {
    s.menu.cursor[s.menu.page] - s.menu.top[s.menu.page]
}

fn drop_all(path: PathBuf) {
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn every_option_is_on_one_page_and_every_control_is_there() {
    let (s, path) = menu_of("menu-all", &[]);
    let mut seen: Vec<usize> = Vec::new();
    for page in 0..SHEETS.len() {
        for entry in entries(&s, page) {
            if let Entry::Opt(o) = entry {
                assert!(!seen.contains(&o), "{} twice", s.opts[o].def.key);
                assert_eq!(panel::place(s.opts[o].def.key).unwrap().0, page);
                seen.push(o);
            }
        }
    }
    let all = s.opts.iter().filter(|o| !o.def.ini_only()).count();
    assert_eq!(seen.len(), all);
    let binds = entries(&s, CONTROLS).iter().filter(|e| matches!(e, Entry::Control(ControlRow::Bind(_)))).count();
    assert_eq!(binds, mnk::CONTROLS.len());
    // Each control has Turkish words of its own.
    for entry in entries(&s, CONTROLS) {
        if let Entry::Control(row) = entry {
            assert_ne!(row.words(Tongue::Turkish).0, "", "{row:?}");
            assert_ne!(row.words(Tongue::Turkish).1, row.words(Tongue::English).1, "{row:?}");
        }
    }
    drop_all(path);
}

#[test]
fn each_page_can_be_walked_and_drawn_in_both_languages() {
    let (mut s, path) = menu_of("menu-walk", &[]);
    for page in 0..PAGES {
        turn_page(&mut s, page);
        let list = entries(&s, page);
        let stops = list.iter().filter(|e| !matches!(e, Entry::Heading(..))).count();
        let start = s.menu.cursor[page];
        for _ in 0..stops {
            assert!(!is_heading(list.get(s.menu.cursor[page])));
            for t in [Tongue::Turkish, Tongue::English] {
                let v = view(&s, t);
                assert!(v.lines.len() <= room(page) && v.chosen.is_some_and(|c| c < v.lines.len()));
                assert!(!v.detail.title.is_empty() && !v.detail.about.is_empty(), "{:?}", current(&s));
            }
            act_on(&mut s, DOWN);
        }
        if page == GRAPHICS {
            assert_eq!(s.menu.on_levels, Some(levels::OWN), "past the last line are the levels");
            assert!(view(&s, Tongue::Turkish).levels.unwrap().focus);
            act_on(&mut s, DOWN);
        }
        assert_eq!(s.menu.cursor[page], start, "and around again");
        act_on(&mut s, UP);
        act_on(&mut s, DOWN);
        assert_eq!(s.menu.cursor[page], start);
    }
    assert!(!path.exists(), "nothing was saved");
    drop_all(path);
}

#[test]
fn a_level_sets_all_its_options_at_once_and_own_brings_the_players_back() {
    let (mut s, path) = menu_of("menu-levels", &[]);
    let value = |s: &State, key: &str| {
        let o = s.opts.iter().find(|o| o.def.key == key).unwrap();
        o.wanted.map_or("default", |i| o.def.choices[i].text)
    };
    assert_eq!(levels::now(&s), levels::OWN);
    // The player's own: two options.
    let shadow = go_to(&mut s, "directional_shadow_quality");
    let ultra = parse(s.opts[shadow].def, "ultra").unwrap();
    change(&mut s, shadow, ultra);
    let blur = go_to(&mut s, "motion_blur");
    change(&mut s, blur, Some(0));
    let blur_was = s.opts[blur].wanted;
    for l in 0..LEVELS.len() {
        levels::take(&mut s, Step::Level(l), Tongue::Turkish);
        assert_eq!(levels::now(&s), l);
        for (key, values) in LEVEL_VALUES {
            assert_eq!(value(&s, key), values[l], "{key}");
        }
        assert_eq!(s.opts[blur].wanted, blur_was, "a level leaves the camera's effects");
        let saved = file::File::parse(&std::fs::read_to_string(&path).unwrap());
        assert!(LEVEL_VALUES.iter().all(|(key, values)| {
            let has = saved.entries().find(|e| e.key == *key).map_or("default", |e| e.value);
            has == values[l]
        }));
    }
    // One option changed: it is the player's own again; that is what comes back after another level.
    let tree = go_to(&mut s, "tree_quality");
    change(&mut s, tree, None);
    assert_eq!(levels::now(&s), levels::OWN);
    levels::take(&mut s, Step::Level(0), Tongue::Turkish);
    levels::take(&mut s, Step::Level(2), Tongue::Turkish);
    levels::take(&mut s, Step::Level(levels::OWN), Tongue::Turkish);
    assert_eq!((levels::now(&s), value(&s, "tree_quality"), value(&s, "directional_shadow_quality")), (levels::OWN, "default", "ultra"));
    // And the console's own picture, and back from it.
    levels::take(&mut s, Step::GamesOwn, Tongue::Turkish);
    assert!(LEVEL_VALUES.iter().all(|v| value(&s, v.0) == "default"));
    levels::take(&mut s, Step::Level(levels::OWN), Tongue::Turkish);
    assert_eq!(value(&s, "directional_shadow_quality"), "ultra");
    drop_all(path);
}

#[test]
fn a_level_is_asked_for_before_it_is_taken() {
    let (mut s, path) = menu_of("menu-level-keys", &[]);
    act_on(&mut s, UP);
    assert_eq!(s.menu.on_levels, Some(levels::OWN));
    act_on(&mut s, RIGHT);
    act_on(&mut s, RIGHT);
    assert_eq!((s.menu.on_levels, levels::now(&s)), (Some(1), levels::OWN), "only aimed at");
    act_on(&mut s, CONFIRM);
    assert_eq!(levels::now(&s), levels::OWN, "asked, not done");
    let ask = view(&s, Tongue::Turkish).ask.unwrap();
    assert_eq!((ask.title.as_str(), ask.on), ("Düşük uygulansın mı?", 0));
    assert!(ask.points[0].0.starts_with(&format!("{} ayar değişir", levels::changes(&s, Step::Level(1)).0)), "{:?}", ask.points);
    // Enter alone leaves all as it is, and so does Escape, which does not close the menu either.
    act_on(&mut s, CONFIRM);
    assert!(s.menu.asked.is_none() && levels::now(&s) == levels::OWN && !path.exists());
    act_on(&mut s, CONFIRM);
    act_on(&mut s, BACK);
    assert!(s.menu.asked.is_none() && s.menu.open && levels::now(&s) == levels::OWN);
    // While it is asked the page stays as it is.
    act_on(&mut s, CONFIRM);
    act_on(&mut s, NEXT_PAGE);
    assert_eq!((s.menu.page, s.menu.asked.unwrap().on), (GRAPHICS, 1));
    act_on(&mut s, LEFT);
    assert_eq!(s.menu.asked.unwrap().on, 0);
    act_on(&mut s, RIGHT);
    act_on(&mut s, CONFIRM);
    assert_eq!((levels::now(&s), s.menu.asked), (1, None));
    // The one that is set changes nothing, so nothing is asked.
    act_on(&mut s, CONFIRM);
    assert_eq!((levels::now(&s), s.menu.asked), (1, None));
    clicked(&mut s, Some(Hit::Level(3)), [0.5; 2]);
    assert_eq!((levels::now(&s), s.menu.on_levels), (1, Some(3)));
    levels::answer(&mut s, true, Tongue::Turkish);
    assert_eq!(levels::now(&s), 3);
    act_on(&mut s, DOWN);
    assert!(s.menu.on_levels.is_none() && matches!(current(&s), Some(Entry::Opt(_))));
    drop_all(path);
}

#[test]
fn a_value_stepped_in_place_is_taken_after_a_moment_and_when_going_on() {
    let (mut s, path) = menu_of("menu-step", &[]);
    let o = go_to(&mut s, "tree_quality");
    act_on(&mut s, RIGHT);
    act_on(&mut s, RIGHT);
    assert_eq!((s.menu.edit, s.opts[o].wanted), (Some(2), None), "not saved while it is being stepped");
    assert!(s.menu.settles.is_some() && !path.exists());
    settle(&mut s);
    assert_eq!((s.menu.edit, s.opts[o].wanted), (None, Some(1)));
    act_on(&mut s, LEFT);
    act_on(&mut s, DOWN);
    assert_eq!((s.menu.edit, s.opts[o].wanted), (None, Some(0)), "taken on the way to the next line");
    act_on(&mut s, UP);
    act_on(&mut s, RIGHT);
    act_on(&mut s, BACK);
    assert_eq!((s.menu.open, s.menu.edit, s.opts[o].wanted), (true, None, Some(0)), "left as it was");
    act_on(&mut s, RIGHT);
    close(&mut s);
    assert_eq!(s.opts[o].wanted, Some(1), "closing takes it as well");
    drop_all(path);
}

#[test]
fn a_switch_turns_with_each_way_of_pressing_it() {
    let (mut s, path) = menu_of("menu-switch", &["vignette", "heat_haze"]);
    let o = go_to(&mut s, "vignette");
    let on = |s: &State| switched(s.opts[o].def, s.opts[o].wanted);
    assert!(on(&s), "on when nothing is set");
    act_on(&mut s, CONFIRM);
    assert!(!on(&s) && s.menu.edit.is_none());
    act_on(&mut s, LEFT);
    assert!(!on(&s));
    act_on(&mut s, RIGHT);
    assert!(on(&s));
    let line = slot(&s);
    line_clicked(&mut s, line, Part::Value);
    assert!(!on(&s));
    assert!(std::fs::read_to_string(&path).unwrap().contains("vignette = off"));
    drop_all(path);
}

#[test]
fn a_click_steps_opens_and_takes_a_value() {
    let keys = ["tree_quality", "tessellation", "imposter_quality"];
    let (mut s, path) = menu_of("menu-click", &keys);
    let [tree, tess, far] = keys.map(|k| go_to(&mut s, k));
    // The heading is line 0.
    line_clicked(&mut s, 2, Part::More);
    line_clicked(&mut s, 2, Part::More);
    assert_eq!((slot(&s), s.menu.edit, s.opts[tess].wanted), (2, Some(2), None));
    // A click on another line takes what was stepped; the value opens there; its arrows only choose; a second click on it takes it.
    line_clicked(&mut s, 3, Part::Value);
    assert_eq!((s.opts[tess].wanted, slot(&s), s.menu.edit), (Some(1), 3, Some(0)));
    line_clicked(&mut s, 3, Part::More);
    assert_eq!((s.menu.edit, s.opts[far].wanted), (Some(1), None));
    line_clicked(&mut s, 3, Part::Value);
    assert_eq!((s.menu.edit, s.opts[far].wanted), (None, Some(0)));
    // An opened value is left when the click goes elsewhere.
    line_clicked(&mut s, 3, Part::Value);
    line_clicked(&mut s, 3, Part::More);
    line_clicked(&mut s, 1, Part::Label);
    assert_eq!((s.opts[far].wanted, slot(&s), s.menu.edit), (Some(0), 1, Some(0)));
    // One of the values listed at the right.
    clicked(&mut s, Some(Hit::Pick(3)), [0.5; 2]);
    assert_eq!((s.menu.edit, s.opts[tree].wanted), (None, Some(2)));
    // A heading and what is below the last line do nothing.
    for line in [0, 9] {
        line_clicked(&mut s, line, Part::More);
        assert_eq!((slot(&s), s.menu.edit), (1, None));
    }
    drop_all(path);
}

#[test]
fn the_wheel_scrolls_and_a_right_click_goes_back() {
    let (mut s, path) = menu_of("menu-wheel", &[]);
    turn_page(&mut s, GRAPHICS);
    assert!(entries(&s, GRAPHICS).len() > room(GRAPHICS) + 3);
    assert!(!pointer(&mut s, Mouse::default()));
    assert!(pointer(&mut s, Mouse { wheel: -1, ..Mouse::default() }));
    assert_eq!(s.menu.top[GRAPHICS], 3);
    assert!(!is_heading(entries(&s, GRAPHICS).get(s.menu.cursor[GRAPHICS])));
    go_to(&mut s, "tree_quality");
    let top = s.menu.top[GRAPHICS];
    act_on(&mut s, CONFIRM);
    assert!(pointer(&mut s, Mouse { wheel: 1, ..Mouse::default() }));
    assert_eq!((s.menu.top[GRAPHICS], s.menu.edit), (top, Some(1)), "a value being chosen steps instead");
    pointer(&mut s, Mouse { right: true, ..Mouse::default() });
    assert!(s.menu.edit.is_none() && s.menu.open);
    // All the way down no heading is chosen.
    for _ in 0..40 {
        pointer(&mut s, Mouse { wheel: -1, ..Mouse::default() });
        assert!(!is_heading(entries(&s, GRAPHICS).get(s.menu.cursor[GRAPHICS])));
        let v = view(&s, Tongue::Turkish);
        assert!(v.chosen.is_some_and(|c| c < v.lines.len()));
    }
    pointer(&mut s, Mouse { right: true, ..Mouse::default() });
    assert!(!s.menu.open);
    assert!(!path.exists(), "nothing was saved");
    drop_all(path);
}

#[test]
fn leaving_the_game_is_asked_for_twice() {
    let (mut s, path) = menu_of("menu-leave", &["tree_quality"]);
    leave(&mut s, Leave::Exit);
    assert!(matches!(s.menu.sure, Some((Leave::Exit, _))) && s.menu.note.is_some());
    leave(&mut s, Leave::Restart);
    assert!(matches!(s.menu.sure, Some((Leave::Restart, _))), "another one is asked for anew");
    drop_all(path);
}

#[test]
fn what_the_launcher_fixed_is_seen_but_not_changed() {
    let (mut s, path) = menu_of("menu-env", &["hdr", "tree_quality"]);
    let o = go_to(&mut s, "hdr");
    s.opts[o].env = Some(("on".into(), 1.0));
    for act in [CONFIRM, RIGHT, LEFT] {
        act_on(&mut s, act);
        assert!(s.menu.note.is_some() && s.menu.edit.is_none() && s.opts[o].wanted.is_none());
    }
    let v = view(&s, Tongue::Turkish);
    let line = &v.lines[v.chosen.unwrap()];
    assert!(line.off && line.control == Control::Value("Açık".into()));
    drop_all(path);
}

#[test]
fn reflection_quality_waits_for_restart_in_both_directions() {
    // load and applying touch process-wide settings shared with other tests.
    if !alone("LARP_TEST_REFLECTION_RESTART") {
        return;
    }
    let root = std::env::temp_dir().join(format!("larp-reflections-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("settings.ini");
    std::fs::write(&path, "[untested]\nreflection_quality = default\n").unwrap();
    let apply = |title: i32| {
        let mut block = [0u8; BLOCK_SIZE];
        block[0x4c4..0x4c8].copy_from_slice(&title.to_le_bytes());
        // SAFETY: this test owns a complete, writable settings block.
        unsafe { applying(block.as_mut_ptr()) };
        i32::from_le_bytes(block[0x4c4..0x4c8].try_into().unwrap())
    };
    load(path.clone());
    assert_eq!(apply(0), 0);
    for (actions, saved, title, now, next) in
        [(&[LEFT][..], "ultra", 0, 0, 3), (&[RIGHT, RIGHT][..], "low", 1, 3, 0), (&[LEFT][..], "default", 1, 0, 1)]
    {
        {
            let mut guard = state();
            let s = guard.as_mut().unwrap();
            s.live = true;
            let o = go_to(s, "reflection_quality");
            act_on(s, CONFIRM);
            for &action in actions {
                act_on(s, action);
            }
            act_on(s, CONFIRM);
            let opt = &s.opts[o];
            assert!(matches!(opt.when(s.live), When::Start(_)));
            assert_ne!(opt.wanted, opt.running);
            assert_eq!(opt.queued, None);
            assert!(!QUEUED.load(Ordering::Acquire));
            assert!(opt_detail(s, o, Tongue::Turkish).status.is_some(), "it says what this run has");
        }
        assert_eq!(apply(title), now);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("[untested]\nreflection_quality = {saved}\n"));
        load(path.clone());
        assert_eq!(apply(1), next);
    }

    let mut guard = state();
    let s = guard.as_mut().unwrap();
    s.live = true;
    for (key, when) in [("mirror_quality", When::Reset), ("particle_quality", When::Now)] {
        let i = s.opts.iter().position(|o| o.def.key == key).unwrap();
        assert_eq!(s.opts[i].when(s.live), when);
        change(s, i, Some(1));
        assert_eq!(s.opts[i].queued, Some(Some(1)));
        assert!(QUEUED.swap(false, Ordering::AcqRel));
    }
    // A level queues all of its options for one update, but for those of the next start.
    levels::take(s, Step::Level(0), Tongue::Turkish);
    assert!(QUEUED.swap(false, Ordering::AcqRel));
    let waiting = s.opts.iter().filter(|o| o.queued.is_some()).count();
    assert!(waiting > 40, "{waiting}");
    drop(guard);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_field_of_view_is_seen_before_it_is_taken() {
    if !alone("LARP_TEST_FOV_MENU") {
        return;
    }
    let text = "[picture]\nfirst_person = off\n; preserve this\nfirst_person_fov = 91\n";
    let (mut s, path) = menu_of("menu-fov", &["first_person_fov"]);
    let o = go_to(&mut s, "first_person_fov");
    let def = s.opts[o].def;
    let saved = parse(def, "91").unwrap();
    s.file = file::File::parse(text);
    (s.opts[o].wanted, s.opts[o].running) = (saved, saved);
    ours(def.target, s.opts[o].written());
    assert_eq!(first_person_fov(), Some(91.0));
    let on_disk = || std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text).unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        act_on(&mut s, CONFIRM);
        act_on(&mut s, RIGHT);
        assert_eq!(first_person_fov(), Some(92.0));
        act_on(&mut s, CONFIRM);
        assert!(matches!(s.menu.note, Some((_, Tone::Danger))));
        assert_eq!((s.opts[o].wanted, s.opts[o].running), (saved, saved));
        assert_eq!(first_person_fov(), Some(91.0));
        assert_eq!(s.file.text(), text);
        drop(lock);
        assert_eq!(on_disk(), text);
    }
    // Stepped where it stands, then opened and left, then opened and taken.
    act_on(&mut s, RIGHT);
    assert_eq!(first_person_fov(), Some(92.0));
    assert_eq!(on_disk(), text);
    act_on(&mut s, BACK);
    assert_eq!(first_person_fov(), Some(91.0));
    act_on(&mut s, CONFIRM);
    act_on(&mut s, LEFT);
    act_on(&mut s, LEFT);
    act_on(&mut s, BACK);
    assert_eq!((first_person_fov(), s.menu.open), (Some(91.0), true));
    act_on(&mut s, CONFIRM);
    act_on(&mut s, RIGHT);
    act_on(&mut s, CONFIRM);
    assert_eq!(first_person_fov(), Some(92.0));
    assert_eq!(on_disk(), text.replace("91", "92"));

    // The knob: seen while it is held, saved once let go.
    let line = slot(&s);
    line_clicked(&mut s, line, Part::Track);
    for (i, choice) in def.choices.iter().enumerate() {
        slide(&mut s, (i + 1) as f32 / def.choices.len() as f32);
        assert_eq!(first_person_fov(), Some(choice.value as f32));
    }
    assert_eq!(on_disk(), text.replace("91", "92"));
    assert!(pointer(&mut s, Mouse::default()), "let go");
    assert!(s.menu.knob_held.is_none() && s.menu.edit.is_none());
    assert_eq!(on_disk(), text.replace("91", "120"));
    // At its right end it stays; at its left end is the game's own.
    act_on(&mut s, RIGHT);
    assert_eq!(first_person_fov(), Some(120.0));
    line_clicked(&mut s, line, Part::Track);
    slide(&mut s, 0.0);
    assert_eq!(first_person_fov(), None);
    pointer(&mut s, Mouse::default());
    assert_eq!((s.opts[o].running, first_person_fov()), (None, None));
    assert_eq!(on_disk(), text.replace("91", "default"));
    drop_all(path);
}

/// Writes some of the menu's panels to the folder `LARP_PANELS_TO`, for the pictures of them (`cam-lab`).
#[test]
#[ignore = "writes files"]
fn panels_for_pictures() {
    let Some(to) = std::env::var_os("LARP_PANELS_TO").map(PathBuf::from) else { return };
    let (mut s, path) = menu_of("pictures", &[]);
    let write = |name: &str, s: &State, t: Tongue| std::fs::write(to.join(format!("{name}.txt")), format!("{:#?}", view(s, t))).unwrap();
    let set = |s: &mut State, key: &str, text: &str| {
        if let Some(o) = s.opts.iter_mut().find(|o| o.def.key == key) {
            let v = parse(o.def, text).unwrap_or_else(|| panic!("{key} = {text}"));
            (o.wanted, o.running) = (v, v);
        }
    };
    for (key, values) in LEVEL_VALUES {
        set(&mut s, key, values[3]);
    }
    turn_page(&mut s, 0);
    write("f10-seviye", &s, Tongue::Turkish);
    levels::wants(&mut s, Step::Level(1), Tongue::Turkish);
    write("f10-soru", &s, Tongue::Turkish);
    s.menu.asked = Some(levels::Asked { step: Step::Level(4), on: 1 });
    write("f10-soru2", &s, Tongue::Turkish);
    s.menu.asked = None;
    for key in ["dlss_quality", "shadow_quality", "sharpening"] {
        if s.opts.iter().any(|o| o.def.key == key) {
            go_to(&mut s, key);
            write(&format!("f10-{key}"), &s, Tongue::Turkish);
        }
    }
    for page in 1..=CONTROLS {
        turn_page(&mut s, page);
        put_cursor(&mut s, 4, 1);
        write(&format!("f10-sayfa{page}"), &s, if page == 2 { Tongue::English } else { Tongue::Turkish });
    }
    drop_all(path);
}
