//! The ready-made levels of the picture's quality (`larp_game::panel::LEVELS`) in the menu, and the way back from them: before a level takes
//! the place of what the player had set, that is put down in a file beside the settings (`grafik-ozel.ini`, which the launcher uses as well).
//!
//! One press would change some forty settings: what would change is shown first, and it is done when the player says yes ([`wants`], [`answer`]).

use std::path::PathBuf;

use larp_game::panel::{self, LEVEL_VALUES, LEVELS, Tongue, say};
use larp_game::settings::When;

use super::super::engine::{self, cam, change_all};
use super::{Pick, State};
use cam::Tone;

/// After the levels: the player's own choice.
pub(super) const OWN: usize = LEVELS.len();

/// The option of a level's key, if the menu may change it.
fn option(s: &State, key: &str) -> Option<usize> {
    s.opts.iter().position(|o| o.def.key == key && o.env.is_none())
}

fn text(s: &State, o: usize) -> &'static str {
    s.opts[o].wanted.map_or("default", |i| s.opts[o].def.choices[i].text)
}

/// The level that is set, or [`OWN`].
pub(super) fn now(s: &State) -> usize {
    let has = LEVEL_VALUES.iter().any(|v| option(s, v.0).is_some());
    panel::level(|key| option(s, key).map(|o| text(s, o).to_owned())).filter(|_| has).unwrap_or(OWN)
}

/// How many of a level's options are not at the game's own value.
fn set_apart(s: &State) -> usize {
    LEVEL_VALUES.iter().filter(|v| option(s, v.0).is_some_and(|o| s.opts[o].wanted.is_some())).count()
}

fn own_file(s: &State) -> PathBuf {
    s.path.with_file_name("grafik-ozel.ini")
}

fn keep_own(s: &State) {
    let mut out = String::from("; Kendi grafik ayarların. Hazır bir seviye seçilince buraya yazılır, Özel seçilince geri gelir.\r\n");
    for (key, _) in LEVEL_VALUES {
        if let Some(o) = option(s, key) {
            out.push_str(&format!("{key} = {}\r\n", text(s, o)));
        }
    }
    let path = own_file(s);
    if let Err(e) = std::fs::write(&path, out) {
        tracing::warn!(path = %path.display(), %e, "settings: the player's own picture settings not put down");
    }
}

fn read_own(s: &State) -> Vec<(usize, Pick)> {
    let kept = std::fs::read_to_string(own_file(s)).unwrap_or_default();
    kept.lines()
        .filter_map(|l| l.split_once('='))
        .filter_map(|(key, value)| {
            let key = key.trim();
            let o = option(s, key).filter(|_| LEVEL_VALUES.iter().any(|v| v.0 == key))?;
            Some((o, super::super::parse(s.opts[o].def, value.trim())?))
        })
        .collect()
}

fn give(s: &mut State, to: &[(usize, Pick)], tongue: Tongue, name: &str) {
    let was_own = now(s) == OWN && set_apart(s) > 0;
    if was_own {
        keep_own(s);
    }
    let Some(done) = change_all(s, to) else { return };
    let waits = match (done.later, tongue) {
        (0, Tongue::Turkish) => "hepsi hemen geçerli.".to_owned(),
        (0, Tongue::English) => "all in effect at once.".to_owned(),
        (n, Tongue::Turkish) => format!("{n} tanesi oyunu yeniden başlatınca geçerli."),
        (n, Tongue::English) => format!("{n} of them at the next start."),
    };
    s.menu.note = Some(match (done.changed, tongue) {
        (0, _) => (format!("{name}: {}", say(tongue, "zaten açık.", "already set.")), Tone::Plain),
        (n, Tongue::Turkish) => (format!("{name}: {n} ayar değişti, {waits}"), if done.later == 0 { Tone::Good } else { Tone::Soon }),
        (n, Tongue::English) => (format!("{name}: {n} settings changed, {waits}"), if done.later == 0 { Tone::Good } else { Tone::Soon }),
    });
}

/// What changes many settings at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// A level by its number, or the player's own settings ([`OWN`]).
    Level(usize),
    /// Each of a level's options is the game's own again: the picture of the console it plays.
    GamesOwn,
}

/// A step the player is asked about, and the answer the cursor is on (0: no, 1: yes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Asked {
    pub(super) step: Step,
    pub(super) on: usize,
}

/// The settings a step gives. `None`: there is nothing to go back to.
fn gives(s: &State, step: Step) -> Option<Vec<(usize, Pick)>> {
    Some(match step {
        Step::Level(level) if level < OWN => LEVEL_VALUES
            .iter()
            .filter_map(|(key, values)| {
                let o = option(s, key)?;
                Some((o, super::super::parse(s.opts[o].def, values[level])?))
            })
            .collect(),
        Step::Level(_) => {
            let kept = read_own(s);
            if (now(s) == OWN && set_apart(s) > 0) || kept.is_empty() {
                return None;
            }
            kept
        }
        Step::GamesOwn => LEVEL_VALUES.iter().filter_map(|v| Some((option(s, v.0)?, None))).collect(),
    })
}

fn name(step: Step, tongue: Tongue) -> &'static str {
    match step {
        Step::Level(level) => LEVELS.get(level).map_or(say(tongue, "Özel", "Own"), |l| say(tongue, l.turkish, l.english)),
        Step::GamesOwn => say(tongue, "Konsolun kendi görüntüsü", "The console's own picture"),
    }
}

/// How many settings a step changes, and how many of those wait for the next start.
pub(super) fn changes(s: &State, step: Step) -> (usize, usize) {
    let to = gives(s, step).unwrap_or_default();
    let changed = to.iter().filter(|&&(o, to)| s.opts[o].wanted != to);
    changed.fold((0, 0), |(all, later), &(o, _)| (all + 1, later + usize::from(matches!(s.opts[o].when(s.live), When::Start(_)))))
}

/// The player pressed a step: it is asked for, if it would change anything.
pub(super) fn wants(s: &mut State, step: Step, tongue: Tongue) {
    if gives(s, step).is_none() || changes(s, step).0 == 0 {
        // (Only words come of it.)
        return take(s, step, tongue);
    }
    s.menu.note = None;
    s.menu.asked = Some(Asked { step, on: 0 });
}

/// The question was answered.
pub(super) fn answer(s: &mut State, yes: bool, tongue: Tongue) {
    let Some(asked) = s.menu.asked.take() else { return };
    if yes {
        take(s, asked.step, tongue);
    } else {
        s.menu.note = Some((say(tongue, "Vazgeçildi, hiçbir ayar değişmedi.", "Left as it was: nothing changed.").into(), Tone::Plain));
    }
}

/// A step is done.
pub(super) fn take(s: &mut State, step: Step, tongue: Tongue) {
    match gives(s, step) {
        Some(to) => give(s, &to, tongue, name(step, tongue)),
        None => s.menu.note = Some((say(tongue, "Özel: aşağıdaki ayarları istediğin gibi değiştir.", "Own: set the options below as you like.").into(), Tone::Plain)),
    }
}

/// The question as it is shown.
pub(super) fn question(s: &State, asked: Asked, tongue: Tongue) -> cam::Ask {
    let turkish = tongue == Tongue::Turkish;
    let called = name(asked.step, tongue);
    let (title, text) = match asked.step {
        Step::Level(level) if level < OWN => (
            if turkish { format!("{called} uygulansın mı?") } else { format!("Set to {called}?") },
            say(tongue, LEVELS[level].about_turkish, LEVELS[level].about_english).to_owned(),
        ),
        Step::Level(_) => (
            say(tongue, "Kendi ayarların geri gelsin mi?", "Bring back your own settings?").to_owned(),
            say(tongue, "Bir seviye seçmeden önceki grafik ayarların geri yüklenir.", "The picture settings you had before a level was chosen come back.").to_owned(),
        ),
        Step::GamesOwn => (
            say(tongue, "Konsolun görüntüsüne dönülsün mü?", "Back to the console's own picture?").to_owned(),
            match tongue {
                Tongue::Turkish => format!("Bütün kalite ayarları {} üzerindeki değerine döner.", engine::console()),
                Tongue::English => format!("All quality settings are as on {} again.", engine::console()),
            },
        ),
    };
    let (changed, later) = changes(s, asked.step);
    let mut points = vec![(
        match (tongue, later) {
            (Tongue::Turkish, 0) => format!("{changed} ayar değişir, hepsi hemen geçerli olur. Görüntü bir an donabilir."),
            (Tongue::English, 0) => format!("{changed} settings change, all at once. The picture may stop for a moment."),
            (Tongue::Turkish, n) if n == changed => format!("{changed} ayar değişir; oyunu yeniden başlatınca geçerli olur."),
            (Tongue::English, n) if n == changed => format!("{changed} settings change, at the next start."),
            (Tongue::Turkish, n) => format!("{changed} ayar değişir; {n} tanesi oyunu yeniden başlatınca geçerli olur."),
            (Tongue::English, n) => format!("{changed} settings change; {n} of them at the next start."),
        },
        if later == 0 { Tone::Good } else { Tone::Soon },
    )];
    let card = engine::card_memory().map(|bytes| bytes as f64 / f64::from(1u32 << 30));
    if let Step::Level(level) = asked.step
        && level < OWN
        && let (Some(card), Some(needs)) = (card, panel::level_needs(level))
        && card + 0.6 < f64::from(needs)
    {
        points.push((
            if turkish {
                format!("Kartında {card:.0} GB bellek var, bu seviye {needs} GB ister: FPS çok düşebilir, oyun kapanabilir.")
            } else {
                format!("Your card has {card:.0} GB, this level wants {needs} GB: it may run very slowly or close.")
            },
            Tone::Danger,
        ));
    }
    if now(s) == OWN && set_apart(s) > 0 {
        points.push((say(tongue, "Şu anki ayarların saklanır: Özel'e basınca geri gelir.", "What you have now is kept: choose Own to have it back.").into(), Tone::Plain));
    }
    cam::Ask { icon: '\u{E9CE}', title, text, points, answers: [say(tongue, "Vazgeç", "Cancel").into(), say(tongue, "Evet, uygula", "Yes, apply").into()], on: asked.on }
}

fn about(s: &State, level: usize, tongue: Tongue) -> String {
    if let Some(l) = LEVELS.get(level) {
        return say(tongue, l.about_turkish, l.about_english).into();
    }
    let console = engine::console();
    match (set_apart(s), now(s) == OWN, tongue) {
        (0, true, Tongue::Turkish) => format!("Bütün kalite ayarları oyunun kendi değerinde: gerçek {console} görüntüsü."),
        (0, true, Tongue::English) => format!("All settings are the game's own: the picture of a real {console}."),
        (n, true, Tongue::Turkish) => format!("Kendi seçimin: {n} ayar değiştirilmiş, gerisi {console} değerinde."),
        (n, true, Tongue::English) => format!("Your own choice: {n} settings changed, the others as on {console}."),
        (_, false, Tongue::Turkish) => "Seviye seçmeden önceki kendi ayarların geri gelir.".into(),
        (_, false, Tongue::English) => "Your own settings from before the level come back.".into(),
    }
}

pub(super) fn view(s: &State, tongue: Tongue) -> cam::Levels {
    let at = now(s);
    let aim = s.menu.on_levels;
    let mut names: Vec<String> = LEVELS.iter().map(|l| say(tongue, l.turkish, l.english).into()).collect();
    names.push(say(tongue, "Özel", "Own").into());
    cam::Levels { names, at, focus: aim.is_some(), aim: aim.unwrap_or(at), about: about(s, aim.unwrap_or(at), tongue) }
}
