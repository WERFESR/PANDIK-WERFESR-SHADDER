//! What the menu (F10) asks of the engine it is in. The menu's own files (`menu.rs`, `menu/`) are the same in the PC engine
//! (`native/`), which has another file of this name.

pub(super) use larp_gpu::overlay::{cam, cam_stage};

pub(super) use crate::menumouse;
pub(super) use crate::modules::gameinput::mnk;
pub(super) use crate::vehicle::{AutoCenterMode, auto_center_hook_active};

use larp_game::panel::{Tongue, say, tongue};
use larp_game::settings::{Setting, Target, When};

use super::{Opt, Pick, QUEUED, RUN_OUTPUT, State, menu, ours, ours_status, save_choices};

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

pub(super) static MORE: &[More] = &[];

/// Who the panel is by.
pub(super) const BY: &str = "PANDİK Port";

/// What came of [`change_all`].
pub(super) struct Done {
    pub(super) changed: usize,
    /// So many of them wait for the next start.
    pub(super) later: usize,
}

/// The options as they stand now (here nobody else changes them).
pub(super) fn renew(_: &mut State) {}

/// The file's values of several options become others, with one writing of the file; those that take effect while the title runs reach it
/// together. `None`: the file could not be written, and nothing changed.
pub(super) fn change_all(s: &mut State, to: &[(usize, Pick)]) -> Option<Done> {
    let to: Vec<(usize, Pick)> = to.iter().copied().filter(|&(o, to)| s.opts[o].wanted != to).collect();
    let mut done = Done { changed: to.len(), later: 0 };
    if to.is_empty() {
        return Some(done);
    }
    let text = |s: &State, (o, to): (usize, Pick)| to.map_or("default", |i| s.opts[o].def.choices[i].text);
    let lines: Vec<(&Setting, &str)> = to.iter().map(|&t| (s.opts[t.0].def, text(s, t))).collect();
    if let Err(e) = save_choices(&s.path, &mut s.file, &lines) {
        // A choice seen before it was taken goes back. All others
        // remain unapplied until the save succeeds, so retry stays possible.
        for &(o, _) in &to {
            if previews(s.opts[o].def) {
                unlook(s, o);
            }
        }
        let t = tongue();
        menu::says(s, say(t, "Kaydedilemedi: settings.ini yazılamıyor. Bir daha dene.", "Not saved: settings.ini cannot be written. Try again."), cam::Tone::Danger);
        tracing::warn!(path = %s.path.display(), %e, "settings: menu choice not saved");
        return None;
    }
    for (o, to) in to {
        let opt = &mut s.opts[o];
        let (was, def) = (opt.text(opt.wanted), opt.def);
        opt.wanted = to;
        let when = match opt.when(s.live) {
            w @ (When::Now | When::Reset) if !def.target.in_block() => {
                opt.running = to;
                ours(def.target, to.map(|i| def.choices[i].value));
                if w == When::Now { "at once, by the layer" } else { "at the title's frame reset, which the layer asks for" }.to_owned()
            }
            w @ (When::Now | When::Reset) => {
                opt.queued = Some(to);
                if w == When::Now { "at once" } else { "at once, by the title's frame reset" }.to_owned()
            }
            When::Start(why) => {
                done.later += 1;
                format!("at the next start ({why})")
            }
        };
        println!("settings       menu: {} {} -> {}, {when}; written to {}", def.key, was, opt.text(to), s.path.display());
    }
    if s.opts.iter().any(|o| o.queued.is_some()) {
        QUEUED.store(true, std::sync::atomic::Ordering::Release);
    }
    Some(done)
}

/// Whether the player sees a choice while going through them, before it is taken.
pub(super) fn previews(def: &Setting) -> bool {
    def.target == Target::FirstPersonFov
}

/// Shows choice `to` of option `o` without taking it.
pub(super) fn look(s: &mut State, o: usize, to: Pick) {
    let def = s.opts[o].def;
    ours(def.target, to.map(|i| def.choices[i].value));
}

/// ... and what is taken again.
pub(super) fn unlook(s: &mut State, o: usize) {
    ours(s.opts[o].def.target, s.opts[o].written());
}

/// How an option stands, where the engine can say.
pub(super) fn status(opt: &Opt) -> String {
    ours_status(opt.def.target)
}

/// Whether the engine knows where the option is in this build of the game.
pub(super) fn found(s: &State, opt: &Opt) -> bool {
    s.manager.is_some() || !opt.def.target.in_block()
}

/// The size of the picture this run makes.
pub(super) fn output() -> Option<(u32, u32)> {
    Some(RUN_OUTPUT.lock().unwrap_or_else(|e| e.into_inner()).size).filter(|s| s.0 > 0)
}

/// Whether the upscaler can do its work at the full size.
pub(super) fn native_available() -> bool {
    larp_gpu::dlss::native_available()
}

/// The card's own memory in bytes.
pub(super) fn card_memory() -> Option<u64> {
    larp_gpu::card_memory()
}

/// The console whose picture it is.
pub(super) fn console() -> &'static str {
    larp_gpu::console::current().name()
}

pub(super) fn first_person_on() -> bool {
    crate::firstperson::on()
}

pub(super) fn restart() {
    crate::modules::lifecycle::drain_saves();
    if let Ok(exe) = std::env::current_exe() {
        let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
        // Clear launcher-pinned FG overrides so settings.ini (DLSS <-> XeSS FG)
        // takes effect cleanly on restart, while keeping DLSS-INT8 FG ready for DLSS.
        let _ = std::process::Command::new(exe)
            .args(args)
            .env_remove("LARP_XESS_FG")
            .env_remove("LARP_MFG_UNLOCKER")
            .env("LARP_DLSS_INT8_FG", "1")
            .spawn();
    }
    larp_core::shortcuts::put_back_for_good();
    std::process::exit(0);
}

pub(super) fn exit() {
    crate::modules::lifecycle::drain_saves();
    larp_core::shortcuts::put_back_for_good();
    std::process::exit(0);
}
