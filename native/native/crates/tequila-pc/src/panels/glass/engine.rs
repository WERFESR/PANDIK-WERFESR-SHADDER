//! What the settings menu asks of the engine it is in (the port's `settings/engine.rs` is its counterpart there).

pub(super) use super::{cam, cam_stage, menumouse};
pub(super) use tequila_input::{AutoCenterMode, auto_center_hook_active, mnk};

use std::time::{Duration, Instant};

use larp_game::panel::{Tongue, say, tongue};
use larp_game::settings::{Setting, When};

use super::{Opt, Pick, State, menu};
use crate::panels::tequila::{controls::Pad, menu::status as status_of, menu::previews as seen_at_once};
use crate::settings;

/// A control that only one engine has.
pub(super) struct More {
    pub(super) key: &'static str,
    pub(super) english: (&'static str, &'static str),
    pub(super) names: fn(Tongue) -> Vec<String>,
    pub(super) at: fn() -> usize,
    pub(super) take: fn(usize) -> Result<(), String>,
    pub(super) switch: bool,
    /// It is `bindings.ini`'s; else it counts until the game ends, and the launcher keeps it.
    pub(super) kept: bool,
}

pub(super) static MORE: &[More] = &[
    More {
        key: "AutoPadLayout",
        english: ("Find the controller's layout", "The keys fit the controller's layout by themselves. Off: the buttons you mapped go out as they are."),
        names: |t| vec![say(t, "Kapalı", "Off").into(), say(t, "Açık", "On").into()],
        at: || usize::from(mnk::auto_pad_layout_enabled()),
        take: |i| mnk::set_auto_pad_layout(i != 0).map(|_| ()),
        switch: true,
        kept: true,
    },
    More {
        key: "OtherLight",
        english: ("Other controllers' light", "The light of Xbox and other controllers. Auto: while there is no DualSense."),
        names: |t| pad_names(Pad::OtherLight, t),
        at: || Pad::OtherLight.at(),
        take: |i| pad_takes(Pad::OtherLight, i),
        switch: false,
        kept: false,
    },
    More {
        key: "LightBar",
        english: ("PlayStation light bar", "With the game: it changes with the police and your health."),
        names: |t| pad_names(Pad::LightBar, t),
        at: || Pad::LightBar.at(),
        take: |i| pad_takes(Pad::LightBar, i),
        switch: false,
        kept: false,
    },
    More {
        key: "Triggers",
        english: ("DualSense triggers", "How strongly the triggers resist and shake."),
        names: |t| pad_names(Pad::Triggers, t),
        at: || Pad::Triggers.at(),
        take: |i| pad_takes(Pad::Triggers, i),
        switch: false,
        kept: false,
    },
    More {
        key: "Speaker",
        english: ("DualSense speaker", "How much louder the controller's speaker is than the game's own mix."),
        names: |t| pad_names(Pad::Speaker, t),
        at: || Pad::Speaker.at(),
        take: |i| pad_takes(Pad::Speaker, i),
        switch: false,
        kept: false,
    },
];

fn pad_names(pad: Pad, t: Tongue) -> Vec<String> {
    let named = |word: &str| -> String {
        let (tr, en) = match word {
            "launch default" => ("Launcher'daki", "The launcher's"),
            "auto" => ("Otomatik", "Auto"),
            "dynamic" => ("Oyuna göre", "With the game"),
            "off" => ("Kapalı", "Off"),
            "blue" => ("Mavi", "Blue"),
            "magenta" => ("Mor", "Magenta"),
            "red" => ("Kırmızı", "Red"),
            "amber" => ("Turuncu", "Amber"),
            "white" => ("Beyaz", "White"),
            "strong" => ("Güçlü", "Strong"),
            "medium" => ("Orta", "Medium"),
            "weak" => ("Hafif", "Weak"),
            other => return pad.said(other),
        };
        say(t, tr, en).into()
    };
    pad.words().iter().map(|w| named(w)).collect()
}

fn pad_takes(pad: Pad, i: usize) -> Result<(), String> {
    pad.choose(i);
    Ok(())
}

/// Who the panel is by.
pub(super) const BY: &str = "PANDİK Native";

/// What came of [`change_all`].
pub(super) struct Done {
    pub(super) changed: usize,
    /// So many of them wait for the next start.
    pub(super) later: usize,
}

/// The options as they stand now: the first-person key and others change them too. (A look now and then does.)
pub(super) fn renew(s: &mut State) {
    const EVERY: Duration = Duration::from_millis(250);
    let now = Instant::now();
    if s.renewed.is_none_or(|at| now >= at + EVERY) {
        look_again(s, now);
    }
}

fn look_again(s: &mut State, now: Instant) {
    s.renewed = Some(now);
    s.opts = settings::shown()
        .into_iter()
        .map(|o| {
            // (What is only tried out was not chosen.)
            let wanted = s.tried.filter(|t| t.0 == o.def.key).map_or(o.pick, |t| t.1);
            Opt { def: o.def, wanted, running: o.running, title: o.own, env: o.fixed.map(|f| (f.0, 0.0)) }
        })
        .collect();
}

/// The file's values of several options become others, with one writing of the file; what can counts at once. `None`: nothing changed.
pub(super) fn change_all(s: &mut State, to: &[(usize, Pick)]) -> Option<Done> {
    let tried = s.tried.take();
    let was = |o: &Opt| tried.filter(|t| t.0 == o.def.key).map_or(o.wanted, |t| t.1);
    let to: Vec<(&'static Setting, Pick)> = to.iter().filter(|&&(o, to)| was(&s.opts[o]) != to).map(|&(o, to)| (s.opts[o].def, to)).collect();
    let done = Done { changed: to.len(), later: to.iter().filter(|(def, _)| matches!(settings::when_of(def), When::Start(_))).count() };
    if let Err(why) = settings::choose_all(&to) {
        let t = tongue();
        menu::says(s, say(t, "Kaydedilemedi: settings.ini yazılamıyor. Oyun kapanana kadar geçerli.", "Not saved: settings.ini cannot be written. It counts until the game ends."), cam::Tone::Danger);
        tracing::warn!("menu: {why}");
        look_again(s, Instant::now());
        return None;
    }
    look_again(s, Instant::now());
    Some(done)
}

/// Whether the player sees a choice while going through them, before it is taken.
pub(super) fn previews(def: &Setting) -> bool {
    seen_at_once(def)
}

/// Shows choice `to` of option `o` without taking it.
pub(super) fn look(s: &mut State, o: usize, to: Pick) {
    let (key, was) = (s.opts[o].def.key, s.opts[o].wanted);
    s.tried.get_or_insert((key, was));
    if let Err(why) = settings::try_pick(key, to) {
        tracing::warn!("menu: {key}: {why}");
    }
}

/// ... and what is taken again.
pub(super) fn unlook(s: &mut State, _: usize) {
    if let Some((key, was)) = s.tried.take()
        && let Err(why) = settings::try_pick(key, was)
    {
        tracing::warn!("menu: {key}: {why}");
    }
}

/// How an option stands, where the engine can say.
pub(super) fn status(opt: &Opt) -> String {
    settings::shown().iter().find(|o| o.def.key == opt.def.key).map(status_of).unwrap_or_default()
}

/// (All that is shown is known in the one build of the game that runs here.)
pub(super) fn found(_: &State, _: &Opt) -> bool {
    true
}

/// The size of the picture this run makes.
pub(super) fn output() -> Option<(u32, u32)> {
    settings::picture()
}

/// (Every size is there: the engine draws as much as is asked of it.)
pub(super) fn native_available() -> bool {
    true
}

/// The card's own memory in bytes.
pub(super) fn card_memory() -> Option<u64> {
    Some(crate::render::card_memory()).filter(|&bytes| bytes > 0)
}

/// The console whose picture it is.
pub(super) fn console() -> &'static str {
    let small = std::env::var("LARP_CONSOLE").is_ok_and(|which| which.trim().eq_ignore_ascii_case("series-s"));
    if small { "Xbox Series S" } else { "Xbox Series X" }
}

pub(super) fn first_person_on() -> bool {
    crate::engine::first_person::on()
}

pub(super) fn restart() {
    crate::system::again(Vec::new(), Vec::new());
}

pub(super) fn exit() {
    crate::system::end("the player left it by the menu");
}
