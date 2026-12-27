//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (who hears them
//! gives the buttons held at each poll), or by the mouse
//! (`pointer`). While it is open, and
//! until everything is let go after it closes, the title is given no pad
//! or keyboard input. It is drawn as glass (`cam`); what stands where, the Turkish words and the
//! ready-made levels are `larp_game::panel`'s. What is the engine's own is in `super::engine`, so that both engines have this menu.
//!
//! A value is changed in one of two ways. Left and right step it where it stands: it is saved and in effect once it was let
//! alone for a moment ([`SETTLES_AFTER`]), so that stepping past a value does not make the title rebuild its picture for it. Enter
//! opens it: then all four directions step it, Enter takes it and Escape leaves it as it was.

mod controls;
mod levels;

use std::time::{Duration, Instant};

use larp_game::panel::{self, SHEETS, Tongue, say, tongue};
use larp_game::settings::{Setting, Target, When};

use super::engine::{self, cam, cam_stage, change_all, menumouse, mnk, previews};
use super::{Opt, Pick, State, state};
use cam::{Control, Detail, Hit, Line, Part, Tone, View};
use controls::{ControlRow, Rebind};

/// The menu's actions, as bits of what is held.
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const CONFIRM: u32 = 0x10;
pub const BACK: u32 = 0x20;
pub const PREV_PAGE: u32 = 0x40;
pub const NEXT_PAGE: u32 = 0x80;
pub const TOGGLE: u32 = 0x100;
/// F7 switches the `first_person` option even when the menu is closed.
pub const FIRST_PERSON: u32 = 0x200;

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);
/// A value stepped where it stands is taken after this long without another step.
const SETTLES_AFTER: Duration = Duration::from_millis(600);
/// Leaving the game is asked for twice within this.
const SURE_WITHIN: Duration = Duration::from_secs(4);

const PAGES: usize = SHEETS.len() + 1;
const GRAPHICS: usize = 0;
const CONTROLS: usize = SHEETS.len();

/// A line of the foot, and what its colour says.
type Note = (String, Tone);

/// A line of a page.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Entry {
    /// In Turkish and in English.
    Heading(&'static str, &'static str),
    /// By its index into the state's options.
    Opt(usize),
    Control(ControlRow),
    /// The quality settings as the console has them.
    GamesOwn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leave {
    Restart,
    Exit,
}

const BUTTONS: [Leave; 2] = [Leave::Restart, Leave::Exit];

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    page: usize,
    /// Per page: the entry the cursor is on and the first one shown.
    cursor: [usize; PAGES],
    top: [usize; PAGES],
    /// The cursor is on the levels, on this one.
    on_levels: Option<usize>,
    /// While a value is being chosen: its index in the option's picks (0 the default for an option).
    edit: Option<usize>,
    /// It was stepped where it stands, and is taken then.
    settles: Option<Instant>,
    /// While listening for a key or Mouse1..Mouse5 click to rebind.
    rebind: Option<Rebind>,
    /// Swallow keys until all keys are released after a rebind finishes.
    rebind_swallow: bool,
    /// F5 and F6 at the last poll.
    leave_held: [bool; 2],
    /// The player is asked whether many settings are to change at once.
    asked: Option<levels::Asked>,
    /// Leaving was asked for once, then.
    sure: Option<(Leave, Instant)>,
    /// The scroll bar is held by the mouse.
    bar_held: bool,
    /// The knob of the slider on this line of those shown is.
    knob_held: Option<usize>,
    /// What was held at the last poll.
    held: u32,
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    /// Closed, and the title gets nothing until all is let go.
    swallow: bool,
    /// What came of the last thing done.
    note: Option<Note>,
}

fn index(pick: Pick) -> usize {
    pick.map_or(0, |i| i + 1)
}

fn pick(index: usize) -> Pick {
    index.checked_sub(1)
}

/// The entries of `page`.
fn entries(s: &State, page: usize) -> Vec<Entry> {
    let Some(sheet) = SHEETS.get(page) else { return controls::entries() };
    let shown = |o: &Opt| !o.def.ini_only();
    let mut out = Vec::new();
    for group in sheet.groups {
        let opts: Vec<Entry> =
            group.keys.iter().filter_map(|key| s.opts.iter().position(|o| o.def.key == *key && shown(o))).map(Entry::Opt).collect();
        if !opts.is_empty() {
            out.push(Entry::Heading(group.turkish, group.english));
            out.extend(opts);
        }
    }
    // (None is, as a test makes sure; one that was forgotten is still there to set.)
    if page + 1 == SHEETS.len() {
        out.extend((0..s.opts.len()).filter(|&o| shown(&s.opts[o]) && panel::place(s.opts[o].def.key).is_none()).map(Entry::Opt));
    }
    if page == GRAPHICS && !out.is_empty() {
        out.push(Entry::Heading("Sıfırlama", "Reset"));
        out.push(Entry::GamesOwn);
    }
    out
}

fn room(page: usize) -> usize {
    if page == GRAPHICS { cam::LINES_UNDER_LEVELS } else { cam::LINES }
}

fn is_heading(entry: Option<&Entry>) -> bool {
    matches!(entry, Some(Entry::Heading(..)))
}

/// The entry the cursor is on.
fn current(s: &State) -> Option<Entry> {
    if s.menu.on_levels.is_some() {
        return None;
    }
    entries(s, s.menu.page).get(s.menu.cursor[s.menu.page]).copied()
}

/// The cursor on entry `at`, or the next one down (`by` -1: up) that is no heading; and the list where it shows.
fn put_cursor(s: &mut State, at: usize, by: isize) {
    let list = entries(s, s.menu.page);
    let page = s.menu.page;
    if list.is_empty() {
        s.menu.cursor[page] = 0;
        return;
    }
    let mut at = at.min(list.len() - 1);
    while is_heading(list.get(at)) {
        let next = at as isize + by;
        at = if (0..list.len() as isize).contains(&next) { next as usize } else { at + 1 };
    }
    s.menu.cursor[page] = at;
    let room = room(page);
    // (Its heading shows with the first line below it.)
    let from = if at > 0 && is_heading(list.get(at - 1)) { at - 1 } else { at };
    let top = &mut s.menu.top[page];
    *top = (*top).min(from).max((at + 1).saturating_sub(room)).min(list.len().saturating_sub(room));
}

/// Hide Native when the active profile, output or backend cannot use it.
/// Recheck on confirmation too, in case the backend changed while editing.
fn hidden(def: &Setting, index: usize) -> bool {
    matches!(def.target, Target::UpscalerScale)
        && pick(index).is_some_and(|i| def.choices[i].value == 1.0)
        && !engine::native_available()
}

fn is_fov(def: &Setting) -> bool {
    def.target == Target::FirstPersonFov
}

/// An option of the layer's that is either on or off, also when nothing is set: what it is then.
fn switch_default(def: &Setting) -> Option<bool> {
    let two = def.choices.len() == 2 && def.choices.iter().any(|c| c.text == "on") && def.choices.iter().any(|c| c.text == "off");
    match def.target.layer_default() {
        Some("on") if two => Some(true),
        Some("off") if two => Some(false),
        _ => None,
    }
}

/// Whether such an option is on, by its value.
fn switched(def: &Setting, value: Pick) -> bool {
    value.map_or_else(|| switch_default(def) == Some(true), |i| def.choices[i].text == "on")
}

/// A value as it is shown.
fn shown(opt: &Opt, value: Pick, t: Tongue) -> String {
    let def = opt.def;
    if let Some(i) = value {
        return panel::value(t, def.key, def.choices[i].text);
    }
    let named = |text: &str| {
        let known = def.choices.iter().any(|c| c.text == text);
        if known || def.key == "game_language" { panel::value(t, def.key, text) } else { text.to_owned() }
    };
    match (def.target, def.target.layer_default()) {
        (Target::FirstPersonFov, _) => say(t, "Oyunun", "Game's").into(),
        (Target::Upscaler | Target::FrameGenerator, _) => say(t, "Otomatik", "Auto").into(),
        (_, Some(own)) => named(own),
        (_, None) => match opt.title {
            Some(v) => format!("{} · {}", say(t, "Oyunun", "Game's"), named(&opt.number(v))),
            None => say(t, "Oyunun değeri", "Game's own").into(),
        },
    }
}

/// Fixed by the environment, or given at the launch alone: seen here, not changed.
fn fixed(opt: &Opt) -> bool {
    opt.env.is_some() || opt.def.at_launch()
}

/// How many values the entry has to step through, which one it has, and whether they are a row with two ends.
fn values_of(s: &State, entry: Entry) -> Option<(usize, usize, bool)> {
    match entry {
        Entry::Opt(o) if !fixed(&s.opts[o]) => {
            let opt = &s.opts[o];
            let mut at = index(opt.wanted);
            // A saved Native may have come from a different profile.
            // Open on the effective choice without overwriting the file.
            if hidden(opt.def, at) {
                at = index(opt.def.choices.iter().position(|c| c.text == "quality"));
            }
            Some((opt.def.choices.len() + 1, at, is_fov(opt.def)))
        }
        Entry::Control(row) if row.count() > 0 && row.heard() => {
            Some((row.count(), row.at(), matches!(row, ControlRow::AimSensitivity | ControlRow::StickSensitivity)))
        }
        _ => None,
    }
}

/// The value being chosen becomes `to`; one that can be seen before it is taken is.
fn set_edit(s: &mut State, entry: Entry, to: usize) {
    s.menu.edit = Some(to);
    if let Entry::Opt(o) = entry
        && previews(s.opts[o].def)
    {
        engine::look(s, o, pick(to));
    }
}

/// Leaves what was being chosen as it was.
fn cancel_edit(s: &mut State) {
    if s.menu.edit.take().is_some()
        && let Some(Entry::Opt(o)) = current(s)
        && previews(s.opts[o].def)
    {
        engine::unlook(s, o);
    }
    s.menu.settles = None;
    s.menu.knob_held = None;
}

/// Takes the value being chosen.
fn settle(s: &mut State) {
    let entry = current(s);
    let Some(to) = s.menu.edit.take() else { return };
    s.menu.settles = None;
    s.menu.knob_held = None;
    match entry {
        Some(Entry::Opt(o)) if !hidden(s.opts[o].def, to) => change(s, o, pick(to)),
        Some(Entry::Control(row)) => take_control(s, row, to),
        _ => {}
    }
}

/// What was being chosen, when the player goes on to something else: stepped where it stands it is taken, else left.
fn leave_edit(s: &mut State) {
    if s.menu.settles.is_some() || s.menu.knob_held.is_some() {
        settle(s);
    } else {
        cancel_edit(s);
    }
}

/// The value one further (`by` 1) or back, of the one being chosen or of the one that is set.
fn step(s: &mut State, by: isize) {
    let Some(entry) = current(s) else { return };
    if let Some(on) = switch_of(s, entry) {
        if on != (by > 0) {
            flip(s, entry);
        }
        return;
    }
    let Some((count, now, ends)) = values_of(s, entry) else { return explain(s, entry) };
    let mut at = s.menu.edit.unwrap_or(now);
    for _ in 0..count {
        let next = at as isize + by;
        at = if ends { next.clamp(0, count as isize - 1) as usize } else { next.rem_euclid(count as isize) as usize };
        if !matches!(entry, Entry::Opt(o) if hidden(s.opts[o].def, at)) {
            break;
        }
    }
    set_edit(s, entry, at);
}

/// Steps the value where it stands.
fn nudge(s: &mut State, by: isize) {
    step(s, by);
    if s.menu.edit.is_some() {
        s.menu.settles = Some(Instant::now() + SETTLES_AFTER);
    }
}

/// Whether an entry is a switch, and on.
fn switch_of(s: &State, entry: Entry) -> Option<bool> {
    match entry {
        Entry::Opt(o) if !fixed(&s.opts[o]) => {
            switch_default(s.opts[o].def)?;
            Some(switched(s.opts[o].def, s.opts[o].wanted))
        }
        Entry::Control(row) if row.switch() && row.heard() => Some(row.at() != 0),
        _ => None,
    }
}

fn flip(s: &mut State, entry: Entry) {
    match entry {
        Entry::Opt(o) => {
            let def = s.opts[o].def;
            let to = if switched(def, s.opts[o].wanted) { "off" } else { "on" };
            change(s, o, def.choices.iter().position(|c| c.text == to));
        }
        Entry::Control(row) => take_control(s, row, usize::from(row.at() == 0)),
        _ => {}
    }
}

/// Why an entry cannot be changed here.
fn explain(s: &mut State, entry: Entry) {
    let t = tongue();
    s.menu.note = match entry {
        Entry::Opt(o) if s.opts[o].def.at_launch() => {
            Some((say(t, "Çözünürlük oyun kapalıyken launcher'dan seçilir.", "The resolution is chosen in the launcher, before the game starts.").into(), Tone::Soon))
        }
        Entry::Opt(o) => s.opts[o].env.as_ref().map(|_| (env_words(&s.opts[o], t), Tone::Soon)),
        Entry::Control(row) if !row.heard() => Some((
            say(t, "Klavye ve fare kapalı (bindings.ini içinde Enabled=1 olmalı).", "Mouse and keyboard are off (check Enabled=1 in bindings.ini).").into(),
            Tone::Danger,
        )),
        _ => None,
    };
}

fn env_words(opt: &Opt, t: Tongue) -> String {
    let name = opt.def.env.unwrap_or_default();
    match t {
        Tongue::Turkish => format!("Bunu launcher sabitliyor ({name}). Buradan değişmez."),
        Tongue::English => format!("Fixed by {name} in the environment: not changed here."),
    }
}

/// Enter on an entry.
fn enter(s: &mut State) {
    let Some(entry) = current(s) else { return };
    if switch_of(s, entry).is_some() {
        return flip(s, entry);
    }
    if let Some((_, now, _)) = values_of(s, entry) {
        return set_edit(s, entry, now);
    }
    let t = tongue();
    match entry {
        Entry::GamesOwn => levels::wants(s, levels::Step::GamesOwn, t),
        Entry::Control(ControlRow::Bind(i)) if mnk::enabled() => s.menu.rebind = Some(Rebind { control: i, wait_release: true }),
        Entry::Control(ControlRow::ResetDefaults) if mnk::enabled() => {
            s.menu.note = Some(match mnk::reset_defaults() {
                Ok(_) => (say(t, "Bütün kontroller ilk haline döndü.", "All controls are as they were at first.").into(), Tone::Good),
                Err(e) => (format!("{} ({e})", say(t, "Kaydedilemedi: bindings.ini yazılamıyor", "Not saved: bindings.ini cannot be written")), Tone::Danger),
            });
        }
        _ => explain(s, entry),
    }
}

fn take_control(s: &mut State, row: ControlRow, to: usize) {
    let t = tongue();
    s.menu.note = Some(match row.take(to) {
        Ok(()) => (format!("{}: {}. {}", row.words(t).0, row.text(to, t), row.when(t).0), row.when(t).1),
        Err(e) => (format!("{} ({e})", say(t, "Kaydedilemedi: bindings.ini yazılamıyor", "Not saved: bindings.ini cannot be written")), Tone::Danger),
    });
}

/// The menu's share of a poll of the input (without raw keyboard keys).
pub fn input(held: u32, anything: bool) -> bool {
    input_with_keys(held, anything, &[])
}

/// The menu's share of a poll of the input: `held` actions, `anything` pressed,
/// and `raw_vks` (currently held keyboard virtual keys for live key rebinding).
/// Returns true if the title is to get no input from this poll.
pub fn input_with_keys(held: u32, anything: bool, raw_vks: &[u8]) -> bool {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return false;
    };
    engine::renew(s);
    if s.menu.open && controls::listen(s, held, raw_vks, tongue()) {
        s.menu.held = held;
        return true;
    }

    let pressed = held & !s.menu.held;
    s.menu.held = held;
    if pressed & FIRST_PERSON != 0
        && let Some(o) = s.opts.iter().position(|o| o.def.target == Target::FirstPerson)
    {
        change(s, o, Some(usize::from(!engine::first_person_on())));
        if s.menu.open {
            show(s);
        }
    }
    if pressed & TOGGLE != 0 {
        if s.menu.open {
            close(s);
        } else {
            s.menu.open = true;
            s.menu.swallow = false;
            menumouse::reset();
            // (The first of its kind may have been a heading.)
            put_cursor(s, s.menu.cursor[s.menu.page], 1);
            show(s);
        }
        return true;
    }
    if !s.menu.open {
        s.menu.leave_held = [false; 2];
        if s.menu.swallow && anything {
            return true;
        }
        s.menu.swallow = false;
        return false;
    }
    for (i, key) in [0x74, 0x75].into_iter().enumerate() {
        let down = raw_vks.contains(&key);
        if down && !std::mem::replace(&mut s.menu.leave_held[i], down) && s.menu.asked.is_none() {
            leave(s, BUTTONS[i]);
            show(s);
            return true;
        }
        s.menu.leave_held[i] = down;
    }
    let now = Instant::now();
    let mut act = pressed;
    match s.menu.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            s.menu.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => s.menu.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            s.menu.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }
    let mut changed = act != 0;
    if act != 0 {
        act_on(s, act);
    } else if s.menu.settles.is_some_and(|at| now >= at) && held & (LEFT | RIGHT) == 0 {
        settle(s);
        changed = true;
    }
    if s.menu.sure.is_some_and(|(_, at)| now >= at) {
        s.menu.sure = None;
        s.menu.note = None;
        changed = true;
    }
    if s.menu.open {
        changed |= pointer(s, menumouse::take());
    }
    if s.menu.open && changed {
        show(s);
    }
    true
}

fn turn_page(s: &mut State, page: usize) {
    leave_edit(s);
    s.menu.page = page % PAGES;
    s.menu.on_levels = None;
    s.menu.bar_held = false;
    s.menu.note = None;
    put_cursor(s, s.menu.cursor[s.menu.page], 1);
}

fn act_on(s: &mut State, act: u32) {
    s.menu.note = None;
    let by = |back: u32, on: u32| isize::from(act & on != 0) - isize::from(act & back != 0);
    if let Some(asked) = &mut s.menu.asked {
        // (Nothing else hears until it is answered.)
        if act & BACK != 0 {
            levels::answer(s, false, tongue());
        } else if act & CONFIRM != 0 {
            let yes = asked.on == 1;
            levels::answer(s, yes, tongue());
        } else if by(LEFT, RIGHT) != 0 {
            asked.on = usize::from(by(LEFT, RIGHT) > 0);
        } else if act & (UP | DOWN | PREV_PAGE | NEXT_PAGE) != 0 {
            asked.on ^= 1;
        }
        return;
    }
    if s.menu.edit.is_some() {
        // Opened with Enter all directions step the value; stepped where it stands, up and down go on to the next line.
        let opened = s.menu.settles.is_none();
        let along = if by(LEFT, RIGHT) != 0 || !opened { by(LEFT, RIGHT) } else { by(UP, DOWN) };
        if along != 0 {
            return if opened { step(s, along) } else { nudge(s, along) };
        }
        if act & BACK != 0 {
            return cancel_edit(s);
        }
        if act & CONFIRM != 0 {
            return settle(s);
        }
        leave_edit(s);
    }
    let page = s.menu.page;
    if act & (PREV_PAGE | NEXT_PAGE) != 0 {
        return turn_page(s, (page as isize + by(PREV_PAGE, NEXT_PAGE)).rem_euclid(PAGES as isize) as usize);
    }
    if act & BACK != 0 {
        return close(s);
    }
    let last = entries(s, page).len().saturating_sub(1);
    if let Some(aim) = s.menu.on_levels {
        let along = by(LEFT, RIGHT);
        if along != 0 {
            s.menu.on_levels = Some((aim as isize + along).rem_euclid(levels::OWN as isize + 1) as usize);
        } else if act & CONFIRM != 0 {
            levels::wants(s, levels::Step::Level(aim), tongue());
        } else if act & (UP | DOWN) != 0 {
            s.menu.on_levels = None;
            if act & DOWN != 0 { put_cursor(s, 0, 1) } else { put_cursor(s, last, -1) }
        }
        return;
    }
    let at = s.menu.cursor[page];
    let first = entries(s, page).iter().position(|e| !matches!(e, Entry::Heading(..))).unwrap_or(0);
    if act & UP != 0 {
        if at > first {
            put_cursor(s, at - 1, -1);
        } else if page == GRAPHICS {
            s.menu.top[page] = 0;
            s.menu.on_levels = Some(levels::now(s));
        } else {
            put_cursor(s, last, -1);
        }
    } else if act & DOWN != 0 {
        if at < last {
            put_cursor(s, at + 1, 1);
        } else if page == GRAPHICS {
            s.menu.top[page] = 0;
            s.menu.on_levels = Some(levels::now(s));
        } else {
            put_cursor(s, 0, 1);
        }
    } else if by(LEFT, RIGHT) != 0 {
        nudge(s, by(LEFT, RIGHT));
    } else if act & CONFIRM != 0 {
        enter(s);
    }
}

/// The mouse's share of a poll: the line under it is the selected one, the wheel scrolls (or steps a value
/// that was opened), a click does what is under it, a right click goes back.
/// True if the panel is to be drawn again.
fn pointer(s: &mut State, ms: menumouse::Mouse) -> bool {
    if ms.right {
        act_on(s, BACK);
        return true;
    }
    if let Some(slot) = s.menu.knob_held {
        drag(s, slot, ms.at);
        if !ms.down {
            settle(s);
        }
        return true;
    }
    if let Some(asked) = &mut s.menu.asked {
        s.menu.bar_held = false;
        if let Some(at) = ms.click {
            if let Some(Hit::Answer(i)) = cam_stage::hit(at) {
                levels::answer(s, i == 1, tongue());
                return true;
            }
        } else if ms.moved
            && let Some(Hit::Answer(i)) = ms.at.and_then(cam_stage::hit)
        {
            return std::mem::replace(&mut asked.on, i) != i;
        }
        return false;
    }
    let mut changed = false;
    s.menu.bar_held &= ms.down;
    if let Some(at) = ms.click {
        changed = true;
        s.menu.note = None;
        clicked(s, cam_stage::hit(at), at);
        if !s.menu.open {
            return true;
        }
    }
    let page = s.menu.page;
    let count = entries(s, page).len();
    let room = room(page);
    if s.menu.bar_held
        && let Some(down) = ms.at.and_then(cam_stage::scrolled)
    {
        let top = (down * count.saturating_sub(room) as f32).round() as usize;
        if top != s.menu.top[page] {
            scroll_to(s, top, s.menu.cursor[page]);
            changed = true;
        }
    }
    if ms.wheel != 0 {
        changed = true;
        if s.menu.edit.is_some() && s.menu.settles.is_none() {
            for _ in 0..ms.wheel.unsigned_abs().min(10) {
                act_on(s, if ms.wheel > 0 { RIGHT } else { LEFT });
            }
        } else {
            leave_edit(s);
            s.menu.on_levels = None;
            let (top, cursor) = menumouse::scroll(ms.wheel, s.menu.top[page], s.menu.cursor[page], count, room);
            scroll_to(s, top, cursor);
        }
    }
    let opened = s.menu.edit.is_some() && s.menu.settles.is_none();
    if (ms.moved || ms.wheel != 0)
        && !opened
        && s.menu.rebind.is_none()
        && !s.menu.bar_held
        && let Some(Hit::Line(slot, _)) = ms.at.and_then(cam_stage::hit)
    {
        changed |= point_at(s, slot);
    }
    changed
}

/// The list from `top` on, and the cursor on the line nearest to `cursor` that shows then.
fn scroll_to(s: &mut State, top: usize, cursor: usize) {
    let page = s.menu.page;
    let list = entries(s, page);
    let room = room(page);
    let mut at = cursor.clamp(top, (top + room).saturating_sub(1)).min(list.len().saturating_sub(1));
    if is_heading(list.get(at)) {
        at = if at + 1 < (top + room).min(list.len()) { at + 1 } else { at - 1 };
    }
    s.menu.top[page] = top;
    s.menu.cursor[page] = at;
}

/// The cursor on line `slot` of those shown. True if it was elsewhere.
fn point_at(s: &mut State, slot: usize) -> bool {
    let page = s.menu.page;
    let at = s.menu.top[page] + slot;
    let list = entries(s, page);
    if at >= list.len() || is_heading(list.get(at)) || (at == s.menu.cursor[page] && s.menu.on_levels.is_none()) {
        return false;
    }
    leave_edit(s);
    s.menu.on_levels = None;
    s.menu.cursor[page] = at;
    true
}

/// The knob of the slider on line `slot` follows the mouse.
fn drag(s: &mut State, slot: usize, at: Option<[f32; 2]>) {
    if let Some(along) = at.and_then(|at| cam_stage::along(slot, at)) {
        slide(s, along);
    }
}

fn slide(s: &mut State, along: f32) {
    if let Some(entry) = current(s)
        && let Some((count, ..)) = values_of(s, entry)
    {
        let to = (along * (count - 1) as f32).round() as usize;
        if s.menu.edit != Some(to) {
            set_edit(s, entry, to);
        }
    }
}

fn clicked(s: &mut State, hit: Option<Hit>, at: [f32; 2]) {
    match hit {
        Some(Hit::Tab(page)) => turn_page(s, page),
        Some(Hit::Close) => close(s),
        Some(Hit::Button(i)) => {
            leave_edit(s);
            if let Some(&what) = BUTTONS.get(i) {
                leave(s, what);
            }
        }
        Some(Hit::Level(level)) => {
            leave_edit(s);
            s.menu.on_levels = Some(level);
            levels::wants(s, levels::Step::Level(level), tongue());
        }
        Some(Hit::Bar) => {
            leave_edit(s);
            s.menu.on_levels = None;
            s.menu.bar_held = true;
        }
        Some(Hit::Line(slot, part)) => {
            line_clicked(s, slot, part);
            if part == Part::Track && s.menu.edit.is_some() {
                drag(s, slot, Some(at));
            }
        }
        Some(Hit::Pick(i)) => {
            if let Some(entry) = current(s)
                && let Some((count, ..)) = values_of(s, entry)
                && i < count
            {
                set_edit(s, entry, i);
                settle(s);
            }
        }
        Some(Hit::Back | Hit::Panel | Hit::Answer(_) | Hit::Veil) | None => leave_edit(s),
    }
}

/// A click on line `slot` of those shown. An arrow steps the value; the rest of the line
/// is Enter: it switches, or opens the value for choosing, or takes the one being chosen.
fn line_clicked(s: &mut State, slot: usize, part: Part) {
    let page = s.menu.page;
    let at = s.menu.top[page] + slot;
    let list = entries(s, page);
    if at >= list.len() || is_heading(list.get(at)) {
        return;
    }
    point_at(s, slot);
    let opened = s.menu.edit.is_some() && s.menu.settles.is_none();
    match part {
        Part::Less | Part::More => {
            let by = if part == Part::More { 1 } else { -1 };
            if opened { step(s, by) } else { nudge(s, by) }
        }
        Part::Track => {
            if let Some((_, now, _)) = values_of(s, list[at]) {
                s.menu.settles = None;
                s.menu.edit = Some(s.menu.edit.unwrap_or(now));
                s.menu.knob_held = Some(slot);
            } else {
                explain(s, list[at]);
            }
        }
        Part::Label | Part::Value if s.menu.edit.is_some() => settle(s),
        Part::Label | Part::Value => enter(s),
    }
}

fn close(s: &mut State) {
    leave_edit(s);
    mnk::set_capturing_rebind(false);
    s.menu.open = false;
    s.menu.rebind = None;
    s.menu.rebind_swallow = false;
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.asked = None;
    s.menu.sure = None;
    s.menu.bar_held = false;
    s.menu.swallow = true;
    cam_stage::hide();
}

/// The game is left once it was asked for twice: a slip of the finger does not cost the player's progress.
fn leave(s: &mut State, what: Leave) {
    let now = Instant::now();
    if s.menu.sure.take().is_some_and(|(was, until)| was == what && now < until) {
        match what {
            Leave::Restart => engine::restart(),
            Leave::Exit => engine::exit(),
        }
        // (An engine that ends in its own time is still here.)
        return;
    }
    let t = tongue();
    s.menu.sure = Some((what, now + SURE_WITHIN));
    s.menu.note = Some(match what {
        Leave::Restart => (say(t, "Oyun yeniden başlatılsın mı? Onaylamak için bir daha bas.", "Restart the game? Press once more.").into(), Tone::Warn),
        Leave::Exit => (say(t, "Oyundan çıkılsın mı? Onaylamak için bir daha bas.", "Leave the game? Press once more.").into(), Tone::Danger),
    });
}

/// The file's value of option `o` becomes `to`: written to the file at
/// once, and given to the title at once or at the next start.
fn change(s: &mut State, o: usize, to: Pick) {
    let Some(done) = change_all(s, &[(o, to)]) else { return };
    let t = tongue();
    let opt = &s.opts[o];
    let when = if done.later > 0 {
        (say(t, "Oyunu yeniden başlatınca geçerli.", "Takes effect at the next start."), Tone::Soon)
    } else {
        (say(t, "Kaydedildi.", "Saved."), Tone::Good)
    };
    if done.changed > 0 {
        s.menu.note = Some((format!("{}: {}. {}", name_of(opt.def, t).0, shown(opt, to, t), when.0), when.1));
    }
}

/// A line for the foot of the panel.
pub(super) fn says(s: &mut State, what: &str, tone: Tone) {
    s.menu.note = Some((what.to_owned(), tone));
}

/// An option's name and what it does.
fn name_of(def: &'static Setting, t: Tongue) -> (&'static str, &'static str) {
    match t {
        Tongue::Turkish => panel::turkish(def.key).unwrap_or((def.label, def.about)),
        Tongue::English => (def.label, def.about),
    }
}

fn when_words(when: When, t: Tongue) -> Note {
    match when {
        When::Now => (say(t, "Hemen geçerli", "Takes effect at once").into(), Tone::Good),
        When::Reset => (say(t, "Hemen geçerli, görüntü bir an yenilenir", "Takes effect at once; the picture is set up again").into(), Tone::Good),
        When::Start(_) => (say(t, "Oyunu yeniden başlatınca geçerli", "Takes effect at the next start").into(), Tone::Soon),
    }
}

fn opt_detail(s: &State, o: usize, t: Tongue) -> Detail {
    let opt = &s.opts[o];
    let (title, about) = name_of(opt.def, t);
    let mut detail = Detail { title: title.into(), about: about.into(), ..Detail::default() };
    if opt.def.at_launch() {
        detail.when = Some((say(t, "Oyun kapalıyken launcher'dan seçilir", "Chosen in the launcher, before the game starts").into(), Tone::Soon));
        return detail;
    }
    if opt.env.is_some() {
        detail.when = Some((env_words(opt, t), Tone::Soon));
        return detail;
    }
    let when = opt.when(s.live);
    let live = matches!(when, When::Now | When::Reset);
    detail.when = Some(when_words(when, t));
    detail.status = if !engine::found(s, opt) {
        Some((say(t, "Oyunun bu sürümünde bu ayarın yeri bilinmiyor, değişmez.", "This build of the game is not known: not changed.").into(), Tone::Danger))
    } else if opt.wanted != opt.running && !live {
        Some((format!("{} {}", say(t, "Bu açılışta geçerli olan:", "In effect now:"), shown(opt, opt.running, t)), Tone::Plain))
    } else {
        Some(panel::said(engine::status(opt), t)).filter(|w| !w.is_empty()).map(|w| (w, Tone::Plain))
    };
    if is_fov(opt.def) {
        return detail;
    }
    if switch_default(opt.def).is_none() {
        detail.values = (0..=opt.def.choices.len()).map(|i| own_value(opt, pick(i), t)).collect();
        detail.value = Some(s.menu.edit.unwrap_or(index(opt.wanted)));
    }
    detail
}

/// A value in the list of all: the first is the one that is there with nothing set.
fn own_value(opt: &Opt, value: Pick, t: Tongue) -> String {
    let text = shown(opt, value, t);
    if value.is_none() && opt.def.target.layer_default().is_some() { format!("{} · {text}", say(t, "Varsayılan", "Default")) } else { text }
}

fn opt_line(s: &State, o: usize, edit: Option<usize>, t: Tongue) -> Line {
    let opt = &s.opts[o];
    let value = edit.map_or(opt.wanted, pick);
    let control = if opt.def.at_launch() {
        Control::Value(engine::output().map(|(w, h)| format!("{w} × {h}")).unwrap_or_default())
    } else if let Some((text, _)) = &opt.env {
        Control::Value(panel::value(t, opt.def.key, text))
    } else if is_fov(opt.def) {
        Control::Slider { text: shown(opt, value, t), at: index(value) as f32 / opt.def.choices.len().max(1) as f32 }
    } else if switch_default(opt.def).is_some() {
        Control::Switch(switched(opt.def, value))
    } else {
        Control::Choice(shown(opt, value, t))
    };
    Line { label: name_of(opt.def, t).0.into(), control, off: fixed(opt), changed: value.is_some(), tone: Tone::Plain }
}

/// The menu as it stands.
fn view(s: &State, t: Tongue) -> View {
    let page = s.menu.page;
    let list = entries(s, page);
    let (top, room) = (s.menu.top[page], room(page));
    let on = s.menu.on_levels.is_none().then_some(s.menu.cursor[page]);
    let lines = list
        .iter()
        .enumerate()
        .skip(top)
        .take(room)
        .map(|(i, &entry)| {
            let edit = s.menu.edit.filter(|_| on == Some(i));
            match entry {
                Entry::Heading(tr, en) => Line { label: say(t, tr, en).into(), control: Control::Heading, ..Line::default() },
                Entry::Opt(o) => opt_line(s, o, edit, t),
                Entry::Control(row) => row.line(edit, on == Some(i) && s.menu.rebind.is_some(), t),
                Entry::GamesOwn => Line {
                    label: say(t, "Konsolun kendi görüntüsüne dön", "Back to the console's own picture").into(),
                    control: Control::Do(say(t, "Uygula", "Apply").into()),
                    ..Line::default()
                },
            }
        })
        .collect();
    let detail = match on.and_then(|i| list.get(i)).copied() {
        Some(Entry::Opt(o)) => opt_detail(s, o, t),
        Some(Entry::Control(row)) => {
            let (title, about) = row.words(t);
            let mut detail = Detail { title: title.into(), about: about.into(), when: Some(row.when(t)), ..Detail::default() };
            match row {
                ControlRow::Bind(i) => {
                    detail.when = Some(if s.menu.rebind.is_some() {
                        (say(t, "Klavyeden bir tuşa ya da fare tuşuna bas. Esc vazgeçer, Delete tuşu kaldırır.", "Press a key or a mouse button. Esc leaves it, Delete takes it away.").into(), Tone::Soon)
                    } else {
                        (say(t, "Değiştirmek için Enter'a bas", "Press Enter to change it").into(), Tone::Plain)
                    });
                    detail.status = Some((format!("{} {}", say(t, "İlk hali:", "At first:"), mnk::CONTROLS[i].default_text), Tone::Plain));
                }
                row if row.count() > 2 && row.count() <= 6 => {
                    detail.values = row.values(t);
                    detail.value = Some(s.menu.edit.unwrap_or_else(|| row.at()));
                }
                _ => {}
            }
            detail
        }
        Some(Entry::GamesOwn) => Detail {
            title: say(t, "Konsolun kendi görüntüsü", "The console's own picture").into(),
            about: match t {
                Tongue::Turkish => format!(
                    "Kalite ayarlarının hepsi {} üzerindeki değerine döner. Çözünürlük, büyütücü ve kamera efektleri değişmez. Kendi ayarların saklanır; yukarıdan Özel'i seçince geri gelir.",
                    engine::console()
                ),
                Tongue::English => format!(
                    "All quality settings are as on {}. Resolution, upscaler and camera effects stay. Your own settings are kept: choose Own above to have them back.",
                    engine::console()
                ),
            },
            ..Detail::default()
        },
        _ if s.menu.on_levels.is_some() => Detail {
            title: say(t, "Hazır seviyeler", "Ready-made levels").into(),
            about: say(
                t,
                "Bir seviye seçince aşağıdaki kalite ayarlarının hepsi birden değişir. Çözünürlük, büyütücü, kare üretimi ve kamera efektleri aynı kalır. Tek bir ayarı değiştirirsen seviye Özel olur.",
                "A level changes all quality settings below at once. Resolution, upscaler, frame generation and camera effects stay. Change a single one and the level becomes Own.",
            )
            .into(),
            when: Some((say(t, "Enter'a basınca önce sorar", "Enter asks first").into(), Tone::Plain)),
            ..Detail::default()
        },
        _ => Detail::default(),
    };
    let sheet = SHEETS.get(page);
    let mut tabs: Vec<cam::Tab> = SHEETS.iter().map(|x| cam::Tab { icon: x.icon, label: say(t, x.turkish, x.english).into() }).collect();
    tabs.push(cam::Tab { icon: '\u{E7FC}', label: say(t, "Kontroller", "Controls").into() });
    let hint = |key: &str, tr, en| (key.to_owned(), say(t, tr, en).to_owned());
    let hints = if s.menu.asked.is_some() {
        vec![hint("← →", "Seç", "Select"), hint("Enter", "Tamam", "OK"), hint("Esc", "Vazgeç", "Cancel")]
    } else if s.menu.rebind.is_some() {
        vec![hint("Esc", "Vazgeç", "Leave it"), hint("Del", "Tuşu kaldır", "No key")]
    } else if s.menu.edit.is_some() && s.menu.settles.is_none() {
        vec![hint("← →", "Değiştir", "Change"), hint("Enter", "Uygula", "Take it"), hint("Esc", "Vazgeç", "Leave it")]
    } else {
        vec![hint("↑ ↓", "Seç", "Select"), hint("← →", "Değiştir", "Change"), hint("Enter", "Aç", "Open"), hint("Tab", "Sayfa", "Page"), hint("Esc", "Kapat", "Close")]
    };
    View {
        name: say(t, "Ayarlar", "Settings").into(),
        by: engine::BY.into(),
        tabs,
        tab: page,
        title: sheet.map_or(say(t, "Kontroller", "Controls"), |x| say(t, x.turkish, x.english)).into(),
        about: sheet
            .map_or(say(t, "Fare, sürüş ve bütün tuşlar. Değişen her şey hemen kaydedilir.", "The mouse, driving and every key. Each change is saved at once."), |x| {
                say(t, x.about_turkish, x.about_english)
            })
            .into(),
        back: false,
        levels: (page == GRAPHICS).then(|| levels::view(s, t)),
        lines,
        chosen: on.and_then(|i| i.checked_sub(top)),
        top,
        total: list.len(),
        editing: s.menu.edit.is_some(),
        detail,
        note: s.menu.note.clone().or_else(|| (page == CONTROLS).then(|| controls::file_note(t))),
        hints,
        buttons: vec![
            cam::Button { key: "F5".into(), label: say(t, "Yeniden başlat", "Restart").into(), tone: Tone::Plain },
            cam::Button { key: "F6".into(), label: say(t, "Oyundan çık", "Leave game").into(), tone: Tone::Danger },
        ],
        ask: s.menu.asked.map(|asked| levels::question(s, asked, t)),
    }
}

/// The panel for the menu as it stands, shown from the next present.
fn show(s: &State) {
    cam_stage::show(view(s, tongue()));
}

#[cfg(test)]
mod tests;
