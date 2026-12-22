//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls), or by the mouse
//! (`pointer`, `crate::menumouse`). While it is open, and
//! until everything is let go after it closes, the title is given no pad
//! or keyboard input. Drawn by `larp_gpu::overlay`.

mod fov;

use std::time::{Duration, Instant};

use larp_game::settings::{Page, Target, When};
use larp_gpu::overlay::{self, Band, Row, Span, Tone};
use larp_gpu::overlay::modern::{MenuRowView, MenuView};

use crate::modules::gameinput::mnk;
use crate::vehicle::AutoCenterMode;

use super::{Pick, QUEUED, State, file, save_choice, state};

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

const COLUMNS: u16 = 100;
/// Options shown at once; the list scrolls past them.
const VISIBLE: usize = 14;
const LABEL_AT: u16 = 2;
const VALUE_AT: u16 = 32;
const WHEN_AT: u16 = 54;
/// Rows of the selected option's description (used by tests).
#[allow(dead_code)]
const ABOUT_ROWS: usize = 2;

const PAGES: [Page; 2] = [Page::Picture, Page::Untested];
const CONTROLS_PAGE: usize = 2;
const PAGE_COUNT: usize = 3;

const AIM_SENS_STEPS: &[f32] = &[
    0.0004, 0.0006, 0.0008, 0.0010, 0.0012, 0.0015, 0.0018, 0.0022, 0.0026, 0.0030, 0.0040, 0.0050,
    0.0060,
];

const STICK_SENS_STEPS: &[f32] = &[0.045, 0.075, 0.100, 0.135, 0.175, 0.220, 0.280, 0.350];

#[derive(Clone, Copy, Debug)]
enum ControlRow {
    AimSensitivity,
    StickSensitivity,
    InvertY,
    SprintMode,
    KeyboardDriving,
    VehicleAutoCenter,
    NativeActions,
    WheelWeaponSwitch,
    PromptStyle,
    Bind(usize),
    ResetDefaults,
}

fn control_rows() -> Vec<ControlRow> {
    let mut rows = vec![
        ControlRow::AimSensitivity,
        ControlRow::StickSensitivity,
        ControlRow::InvertY,
        ControlRow::SprintMode,
        ControlRow::KeyboardDriving,
        ControlRow::VehicleAutoCenter,
        ControlRow::NativeActions,
        ControlRow::WheelWeaponSwitch,
        ControlRow::PromptStyle,
    ];
    for i in 0..mnk::CONTROLS.len() {
        rows.push(ControlRow::Bind(i));
    }
    rows.push(ControlRow::ResetDefaults);
    rows
}

fn nearest_idx(steps: &[f32], cur: f32) -> usize {
    steps
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (*a - cur).abs().total_cmp(&(*b - cur).abs()))
        .map_or(0, |(i, _)| i)
}

#[derive(Clone, Copy, Debug)]
struct Rebind {
    control_idx: usize,
    /// Wait for the Enter/A press that started rebinding to be released first.
    wait_release: bool,
}

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    page: usize,
    /// Per page: the option the cursor is on and the first one shown.
    cursor: [usize; PAGE_COUNT],
    top: [usize; PAGE_COUNT],
    /// While a value is being chosen: its index in the option's picks
    /// (0 the default on settings pages).
    edit: Option<usize>,
    /// Present only while the FOV row is visible in the Picture panel.
    slider: Option<fov::Slider>,
    /// While listening for a key or Mouse1..Mouse5 click to rebind.
    rebind: Option<Rebind>,
    /// Swallow keys until all keys are released after a rebind finishes.
    rebind_swallow: bool,
    /// Left-button held state for F10 header-bar button click edge detection.
    header_lmb_held: bool,
    /// Tracks whether F5 / F6 were held on the previous poll inside F10.
    header_f5_held: bool,
    header_f6_held: bool,
    /// The scroll bar is held by the mouse.
    bar_held: bool,
    /// What was held at the last poll.
    held: u32,
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    /// Closed, and the title gets nothing until all is let go.
    swallow: bool,
    /// A line for the next panel (status / feedback note).
    note: Option<String>,
}

/// The options of settings page `page`, by index into the state's: not one given
/// at the launch alone.
fn on_page(s: &State, page: usize) -> Vec<usize> {
    (0..s.opts.len())
        .filter(|&i| s.opts[i].def.page == PAGES[page] && !s.opts[i].def.at_launch() && !s.opts[i].def.ini_only())
        .collect()
}

fn index(pick: Pick) -> usize {
    pick.map_or(0, |i| i + 1)
}

fn pick(index: usize) -> Pick {
    index.checked_sub(1)
}

/// Hide Native when the active profile, output or backend cannot use it.
/// Recheck on confirmation too, in case the backend changed while editing.
fn hidden(def: &larp_game::settings::Setting, index: usize) -> bool {
    matches!(def.target, Target::UpscalerScale)
        && pick(index).is_some_and(|i| def.choices[i].value == 1.0)
        && !larp_gpu::dlss::native_available()
}

/// The next choice from `from` by `step` (1 or `n - 1`) of `n`, past those
/// the menu leaves out.
fn step_choice(def: &larp_game::settings::Setting, from: usize, step: usize, n: usize) -> usize {
    let mut at = from;
    for _ in 0..n {
        at = (at + step) % n;
        if !hidden(def, at) {
            break;
        }
    }
    at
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

    // While listening for a rebind, capture the next keyboard key or Mouse1..Mouse5 click.
    if s.menu.open
        && let Some(mut rb) = s.menu.rebind
    {
        // The wheel and the clicks are the rebind's here (`mnk::take_rebind_mouse_vk`).
        crate::menumouse::reset();
        if rb.wait_release {
            mnk::set_capturing_rebind(false);
            let _ = mnk::take_rebind_mouse_vk();
            if (held & CONFIRM) == 0 && raw_vks.is_empty() {
                rb.wait_release = false;
                s.menu.rebind = Some(rb);
                mnk::set_capturing_rebind(true);
            }
            s.menu.held = held;
            return true;
        }
        let is_modifier = |vk: u8| matches!(vk, 0x10..=0x12 | 0xA0..=0xA5);
        let key_vk = mnk::take_rebind_mouse_vk()
            .or_else(|| raw_vks.iter().copied().find(|&vk| vk != 0 && !is_modifier(vk)))
            .or_else(|| raw_vks.iter().copied().find(|&vk| vk != 0));
        if let Some(vk) = key_vk {
            mnk::set_capturing_rebind(false);
            if vk == 0x79 /* VK_F10 */ {
                close(s);
                s.menu.held = held;
                return true;
            }
            s.menu.rebind = None;
            s.menu.rebind_swallow = true;
            let meta = mnk::CONTROLS[rb.control_idx];
            if vk == 0x1B /* Esc */ {
                s.menu.note = Some("Rebind cancelled.".to_owned());
            } else if vk == 0x2E /* Delete */ {
                s.menu.note = Some(match mnk::set_binding(meta.key, None) {
                    Ok(path) => format!(
                        "Cleared {} (saved {}).",
                        meta.label,
                        path.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Cleared {}, could not save ({e}).", meta.label),
                });
            } else {
                let name = mnk::vk_name(vk);
                s.menu.note = Some(match mnk::set_binding(meta.key, Some(vk)) {
                    Ok(path) => format!(
                        "Bound {} -> {name} ({}).",
                        meta.label,
                        path.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Could not bind {} -> {name} ({e}).", meta.label),
                });
            }
            show(s);
        }
        s.menu.held = held;
        return true;
    }

    if s.menu.open && s.menu.rebind_swallow {
        let _ = mnk::take_rebind_mouse_vk();
        crate::menumouse::reset();
        if raw_vks.is_empty() && held == 0 {
            s.menu.rebind_swallow = false;
        }
        s.menu.held = held;
        return true;
    }

    let pressed = held & !s.menu.held;
    s.menu.held = held;
    if pressed & FIRST_PERSON != 0
        && let Some(o) = s.opts.iter().position(|o| o.def.target == Target::FirstPerson)
    {
        change(s, o, Some(usize::from(!crate::firstperson::on())));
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
            crate::menumouse::reset();
            show(s);
        }
        return true;
    }
    if !s.menu.open {
        s.menu.header_lmb_held = false;
        s.menu.header_f5_held = false;
        s.menu.header_f6_held = false;
        if s.menu.swallow && anything {
            return true;
        }
        s.menu.swallow = false;
        return false;
    }
    // Header-bar quick actions (always visible in F10 across all tabs):
    // F5 or click [F5 Restart] -> clean restart; F6 or click [F6 Exit] -> clean exit.
    let f5_down = raw_vks.contains(&0x74);
    let f6_down = raw_vks.contains(&0x75);
    let f5_pressed = f5_down && !s.menu.header_f5_held;
    let f6_pressed = f6_down && !s.menu.header_f6_held;
    s.menu.header_f5_held = f5_down;
    s.menu.header_f6_held = f6_down;
    if f5_pressed {
        perform_restart();
        return true;
    }
    if f6_pressed {
        perform_exit();
        return true;
    }
    if let Some(action) = fov::check_header_click(&mut s.menu.header_lmb_held) {
        match action {
            overlay::HeaderAction::Restart => perform_restart(),
            overlay::HeaderAction::Exit => perform_exit(),
        }
        return true;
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
    if act != 0 {
        act_on(s, act);
        if s.menu.open {
            show(s);
        }
    } else if fov::mouse(s) {
        show(s);
    }
    if s.menu.open && pointer(s, crate::menumouse::take()) && s.menu.open {
        show(s);
    }
    true
}

/// The entries of `page`.
fn entry_count(s: &State, page: usize) -> usize {
    if page == CONTROLS_PAGE { control_rows().len() } else { page_entries(s, page).len() }
}

/// Drops a value being chosen, unsaved.
fn leave_edit(s: &mut State) {
    if s.menu.edit.is_some() {
        fov::cancel(s);
        s.menu.edit = None;
    }
}

/// The mouse's share of a poll: the row under it is the selected one, the wheel scrolls (or steps a value
/// being chosen), a click does what is under it, a right click goes back. The slider's knob is `fov::mouse`'s.
/// True if the panel is to be drawn again.
fn pointer(s: &mut State, ms: crate::menumouse::Mouse) -> bool {
    use overlay::MenuHit;
    if fov::dragging(s) {
        return false;
    }
    if ms.right {
        act_on(s, BACK);
        return true;
    }
    let mut changed = false;
    s.menu.bar_held &= ms.down;
    if let Some(at) = ms.click {
        changed = true;
        match overlay::menu_hit(at) {
            Some(MenuHit::Page(page)) => {
                leave_edit(s);
                s.menu.page = page;
                s.menu.note = None;
            }
            Some(MenuHit::Close) => {
                close(s);
                return true;
            }
            Some(MenuHit::Bar) => {
                leave_edit(s);
                s.menu.bar_held = true;
            }
            Some(MenuHit::Row(slot, part)) => row_clicked(s, slot, part),
            None => leave_edit(s),
        }
    }
    let page = s.menu.page;
    let count = entry_count(s, page);
    if s.menu.bar_held
        && let Some(down) = ms.at.and_then(overlay::menu_bar_at)
    {
        let top = (down * count.saturating_sub(VISIBLE) as f32).round() as usize;
        changed |= top != s.menu.top[page];
        s.menu.top[page] = top;
        s.menu.cursor[page] = s.menu.cursor[page].clamp(top, top + VISIBLE - 1).min(count.saturating_sub(1));
    }
    if ms.wheel != 0 {
        changed = true;
        if s.menu.edit.is_some() {
            for _ in 0..ms.wheel.unsigned_abs().min(10) {
                act_on(s, if ms.wheel > 0 { RIGHT } else { LEFT });
            }
        } else {
            (s.menu.top[page], s.menu.cursor[page]) =
                crate::menumouse::scroll(ms.wheel, s.menu.top[page], s.menu.cursor[page], count, VISIBLE);
        }
    }
    if (ms.moved || ms.wheel != 0)
        && s.menu.edit.is_none()
        && s.menu.rebind.is_none()
        && !s.menu.bar_held
        && let Some(MenuHit::Row(slot, _)) = ms.at.and_then(overlay::menu_hit)
    {
        let at = s.menu.top[page] + slot;
        if at < count && at != s.menu.cursor[page] {
            s.menu.cursor[page] = at;
            s.menu.note = None;
            changed = true;
        }
    }
    changed
}

/// A click on row `slot` of those shown. An arrow steps the value and saves it at once; the rest of the row
/// is Enter: it opens the value for choosing, or confirms the one being chosen.
fn row_clicked(s: &mut State, slot: usize, part: overlay::MenuPart) {
    use overlay::MenuPart::{Badge, Next, Previous};
    let page = s.menu.page;
    let at = s.menu.top[page] + slot;
    if at >= entry_count(s, page) {
        return;
    }
    if at != s.menu.cursor[page] {
        leave_edit(s);
        s.menu.cursor[page] = at;
    }
    if page != CONTROLS_PAGE
        && let Some(PageEntry::Opt(o)) = page_entries(s, page).get(at).copied()
        && s.opts[o].def.target == Target::FirstPersonFov
    {
        if part == Badge {
            fov::reset(s, o);
        }
        return;
    }
    let step = match part {
        Previous => LEFT,
        Next => RIGHT,
        _ => return act_on(s, CONFIRM),
    };
    if s.menu.edit.is_some() {
        return act_on(s, step);
    }
    act_on(s, CONFIRM);
    // (Not one fixed by the environment, nor a key to bind.)
    if s.menu.edit.is_some() {
        act_on(s, step);
        act_on(s, CONFIRM);
    }
}

fn close(s: &mut State) {
    fov::cancel(s);
    s.menu.slider = None;
    mnk::set_capturing_rebind(false);
    s.menu.open = false;
    s.menu.edit = None;
    s.menu.rebind = None;
    s.menu.rebind_swallow = false;
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.bar_held = false;
    s.menu.swallow = true;
    overlay::hide();
}

fn control_choice_count(row: ControlRow) -> usize {
    match row {
        ControlRow::AimSensitivity => AIM_SENS_STEPS.len(),
        ControlRow::StickSensitivity => STICK_SENS_STEPS.len(),
        ControlRow::InvertY
        | ControlRow::KeyboardDriving
        | ControlRow::NativeActions
        | ControlRow::WheelWeaponSwitch => 2,
        ControlRow::SprintMode => mnk::SprintMode::ALL.len(),
        ControlRow::VehicleAutoCenter => 3,
        ControlRow::PromptStyle => mnk::PromptMode::ALL.len(),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => 0,
    }
}

fn control_current_idx(row: ControlRow) -> usize {
    match row {
        ControlRow::AimSensitivity => nearest_idx(AIM_SENS_STEPS, mnk::aim_sensitivity()),
        ControlRow::StickSensitivity => nearest_idx(STICK_SENS_STEPS, mnk::stick_sensitivity()),
        ControlRow::InvertY => usize::from(mnk::invert_y()),
        ControlRow::SprintMode => mnk::SprintMode::ALL
            .iter()
            .position(|&m| m == mnk::sprint_mode())
            .unwrap_or(0),
        ControlRow::KeyboardDriving => usize::from(mnk::keyboard_driving_setting()),
        ControlRow::VehicleAutoCenter => match mnk::vehicle_auto_center_mode() {
            AutoCenterMode::Off => 0,
            AutoCenterMode::Auto => 1,
            AutoCenterMode::On => 2,
        },
        ControlRow::NativeActions => usize::from(mnk::native_actions_enabled()),
        ControlRow::WheelWeaponSwitch => usize::from(mnk::wheel_weapon_switch_enabled()),
        ControlRow::PromptStyle => mnk::PromptMode::ALL
            .iter()
            .position(|&m| m == mnk::prompt_mode())
            .unwrap_or(0),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => 0,
    }
}

fn control_choice_text(row: ControlRow, idx: usize) -> String {
    match row {
        ControlRow::AimSensitivity => {
            format!("{:.4}", AIM_SENS_STEPS[idx.min(AIM_SENS_STEPS.len() - 1)])
        }
        ControlRow::StickSensitivity => {
            format!("{:.3}", STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)])
        }
        ControlRow::InvertY
        | ControlRow::KeyboardDriving
        | ControlRow::NativeActions
        | ControlRow::WheelWeaponSwitch => {
            if idx != 0 { "on" } else { "off" }.to_owned()
        }
        ControlRow::SprintMode => mnk::SprintMode::ALL
            .get(idx)
            .copied()
            .unwrap_or_default()
            .as_str()
            .to_owned(),
        ControlRow::VehicleAutoCenter => match idx {
            0 => "off",
            1 => "auto (1.5s)",
            _ => "on",
        }
        .to_owned(),
        ControlRow::PromptStyle => mnk::PromptMode::ALL
            .get(idx)
            .copied()
            .unwrap_or_default()
            .as_str()
            .to_owned(),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => String::new(),
    }
}

fn apply_control_choice(s: &mut State, row: ControlRow, idx: usize) {
    let file_label = |p: &std::path::Path| {
        p.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("bindings.ini")
            .to_owned()
    };
    let res = match row {
        ControlRow::AimSensitivity => {
            let v = AIM_SENS_STEPS[idx.min(AIM_SENS_STEPS.len() - 1)];
            mnk::set_aim_sensitivity(v).map(|p| format!("AimSensitivity -> {v:.4} ({})", file_label(&p)))
        }
        ControlRow::StickSensitivity => {
            let v = STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)];
            mnk::set_stick_sensitivity(v).map(|p| format!("Sensitivity -> {v:.3} ({})", file_label(&p)))
        }
        ControlRow::InvertY => {
            let on = idx != 0;
            mnk::set_invert_y(on).map(|p| {
                format!("InvertY -> {} ({})", if on { "on" } else { "off" }, file_label(&p))
            })
        }
        ControlRow::SprintMode => {
            let mode = mnk::SprintMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_sprint_mode(mode)
                .map(|p| format!("SprintMode -> {} ({})", mode.as_str(), file_label(&p)))
        }
        ControlRow::KeyboardDriving => {
            let on = idx != 0;
            mnk::set_keyboard_driving(on).map(|p| {
                format!("KeyboardDriving -> {} ({})", if on { "on" } else { "off" }, file_label(&p))
            })
        }
        ControlRow::VehicleAutoCenter => {
            let mode = match idx {
                0 => AutoCenterMode::Off,
                1 => AutoCenterMode::Auto,
                _ => AutoCenterMode::On,
            };
            mnk::set_vehicle_auto_center_mode(mode)
                .map(|p| format!("VehicleAutoCenter -> {} ({})", mode.as_str(), file_label(&p)))
        }
        ControlRow::NativeActions => {
            let on = idx != 0;
            mnk::set_native_actions_enabled(on).map(|p| {
                format!("NativeActions -> {} ({})", if on { "on" } else { "off" }, file_label(&p))
            })
        }
        ControlRow::WheelWeaponSwitch => {
            let on = idx != 0;
            mnk::set_wheel_weapon_switch_enabled(on).map(|p| {
                format!(
                    "WheelWeaponSwitch -> {} ({})",
                    if on { "on" } else { "off" },
                    file_label(&p)
                )
            })
        }
        ControlRow::PromptStyle => {
            let mode = mnk::PromptMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_prompt_mode(mode).map(|p| {
                format!("Prompts -> {} (next start, {})", mode.as_str(), file_label(&p))
            })
        }
        ControlRow::Bind(_) | ControlRow::ResetDefaults => return,
    };
    s.menu.note = Some(match res {
        Ok(msg) => msg,
        Err(e) => format!("Could not save bindings.ini ({e})."),
    });
}

fn act_on_controls(s: &mut State, act: u32) {
    let list = control_rows();
    let at = s.menu.cursor[CONTROLS_PAGE].min(list.len().saturating_sub(1));
    let Some(&row) = list.get(at) else { return };
    s.menu.note = None;

    if let Some(e) = s.menu.edit {
        let n = control_choice_count(row).max(1);
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some((e + n - 1) % n);
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some((e + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            apply_control_choice(s, row, e);
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }

    if act & UP != 0 {
        s.menu.cursor[CONTROLS_PAGE] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[CONTROLS_PAGE] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (s.menu.page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (s.menu.page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        if !mnk::enabled() {
            s.menu.note = Some("Mouse & Keyboard inactive (check Enabled=1 or bindings.ini syntax).".to_owned());
            return;
        }
        match row {
            ControlRow::Bind(i) => {
                s.menu.rebind = Some(Rebind { control_idx: i, wait_release: true });
                return;
            }
            ControlRow::ResetDefaults => {
                s.menu.note = Some(match mnk::reset_defaults() {
                    Ok(p) => format!(
                        "Reset controls to defaults ({}).",
                        p.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Could not reset bindings.ini ({e})."),
                });
            }
            _ => s.menu.edit = Some(control_current_idx(row)),
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }

    let page = s.menu.page;
    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

#[derive(Clone, Copy, Debug)]
enum PageEntry {
    Opt(usize),
    RestartGame,
    ExitGame,
}

fn page_entries(s: &State, page: usize) -> Vec<PageEntry> {
    // Restart and Exit live permanently in the F10 top Header Bar (F5 / F6 or click).
    on_page(s, page).into_iter().map(PageEntry::Opt).collect()
}

fn perform_restart() {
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
    std::process::exit(0);
}

fn perform_exit() {
    crate::modules::lifecycle::drain_saves();
    std::process::exit(0);
}

fn act_on(s: &mut State, act: u32) {
    let page = s.menu.page;
    if page == CONTROLS_PAGE {
        act_on_controls(s, act);
        return;
    }
    let list = page_entries(s, page);
    if list.is_empty() {
        return;
    }
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let item = list[at];
    s.menu.note = None;
    if let Some(e) = s.menu.edit {
        let PageEntry::Opt(o) = item else {
            s.menu.edit = None;
            return;
        };
        let def = s.opts[o].def;
        if def.target == Target::FirstPersonFov {
            fov::adjust(s, o, e, act);
            return;
        }
        let n = def.choices.len() + 1;
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some(step_choice(def, e, n - 1, n));
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some(step_choice(def, e, 1, n));
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            if !hidden(def, e) {
                change(s, o, pick(e));
            }
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.cursor[page] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[page] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        match item {
            PageEntry::RestartGame => {
                perform_restart();
                return;
            }
            PageEntry::ExitGame => {
                perform_exit();
                return;
            }
            PageEntry::Opt(o) => match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
                Some(var) => {
                    s.menu.note = Some(format!(
                        "Fixed by {var} in the environment: not changed here."
                    ))
                }
                None => {
                    let opt = &s.opts[o];
                    let current = index(opt.wanted);
                    // A saved Native may have come from a different profile.
                    // Open on the effective choice without overwriting the file.
                    s.menu.edit = Some(if hidden(opt.def, current) {
                        index(opt.def.choices.iter().position(|c| c.text == "quality"))
                    } else {
                        current
                    });
                }
            },
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }
    let page = s.menu.page;
    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

/// The file's value of option `o` becomes `to`: written to the file at
/// once, and given to the title at once or at the next start.
fn change(s: &mut State, o: usize, to: Pick) {
    let opt = &mut s.opts[o];
    if opt.wanted == to {
        return;
    }
    let (was, def) = (opt.text(opt.wanted), opt.def);
    let text = to.map_or("default", |i| def.choices[i].text);
    if let Err(e) = save_choice(&s.path, &mut s.file, def, text) {
        // The FOV slider previews before confirmation. All other choices
        // remain unapplied until the save succeeds, so retry stays possible.
        if def.target == Target::FirstPersonFov {
            super::ours(def.target, opt.written());
        }
        s.menu.note = Some("Could not save settings.ini. Check file access and try again.".into());
        tracing::warn!(path = %s.path.display(), %e, "settings: menu choice not saved");
        return;
    }
    opt.wanted = to;
    let saved = format!("written to {}", s.path.display());
    let when = match opt.when(s.live) {
        w @ (When::Now | When::Reset) if !def.target.in_block() => {
            opt.running = to;
            super::ours(def.target, to.map(|i| def.choices[i].value));
            if w == When::Now { "at once, by the layer" } else { "at the title's frame reset, which the layer asks for" }
                .to_owned()
        }
        w @ (When::Now | When::Reset) => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            if w == When::Now { "at once" } else { "at once, by the title's frame reset" }.to_owned()
        }
        When::Start(why) => format!("at the next start ({why})"),
    };
    println!(
        "settings       menu: {} {} -> {}, {when}; {saved}",
        def.key,
        was,
        opt.text(to)
    );
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("one line at least");
        if !line.is_empty() && line.len() + 1 + word.len() > width {
            lines.push(word.to_owned());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

#[allow(dead_code)]
fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span { column, text: text.into(), tone }
}

#[allow(dead_code)]
fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

#[allow(dead_code)]
fn rule() -> Row {
    row(Band::Rule, Vec::new())
}

fn when_text(when: When) -> (&'static str, Tone) {
    match when {
        When::Now => ("Now", Tone::Now),
        When::Reset => ("Now, Resets", Tone::Now),
        When::Start(_) => ("Next start", Tone::Later),
    }
}

fn control_row_view(r: ControlRow) -> (&'static str, String, &'static str, &'static str) {
    match r {
        ControlRow::AimSensitivity => (
            "Aim sensitivity",
            format!("{:.4}", mnk::aim_sensitivity()),
            "now",
            "1:1 native mouse sensitivity (rad/count). Hotkeys: [ / ] adjust live.",
        ),
        ControlRow::StickSensitivity => (
            "Stick sensitivity",
            format!("{:.3}", mnk::stick_sensitivity()),
            "now",
            "Mouse-to-right-stick speed (used on weapon wheel and Alt RightStickMouse).",
        ),
        ControlRow::InvertY => (
            "Invert Y",
            if mnk::invert_y() { "on" } else { "off" }.to_owned(),
            "now",
            "Invert vertical 1:1 mouse aiming.",
        ),
        ControlRow::SprintMode => (
            "Sprint mode",
            mnk::sprint_mode().as_str().to_owned(),
            "now",
            "Optional Auto-Sprint mode: tap (auto-tap A), holda (hold A), click/hold (LS for Standard FPS).",
        ),
        ControlRow::KeyboardDriving => (
            "Keyboard driving",
            if mnk::keyboard_driving_setting() { "on" } else { "off" }.to_owned(),
            "now",
            "W/S gas/brake or throttle, Shift/Ctrl lean or pitch, Space handbrake/boat jump, Q/E yaw, G gear. F5 toggles.",
        ),
        ControlRow::VehicleAutoCenter => (
            "Vehicle auto-center",
            match mnk::vehicle_auto_center_mode() {
                AutoCenterMode::Off => "off",
                AutoCenterMode::Auto => "auto (1.5s)",
                AutoCenterMode::On => "on",
            }
            .to_owned(),
            if crate::vehicle::auto_center_hook_active() { "now" } else { "next start" },
            "Vehicle follow camera: auto (1.5s mouse hold), off (never), or on (stock). F8 cycles live.",
        ),
        ControlRow::NativeActions => (
            "Native PC actions",
            if mnk::native_actions_enabled() { "on" } else { "off" }.to_owned(),
            "now",
            "Surgical GTA VI native controls: wheel weapon switch, H headlights, G quick-throw, X shoulder, Ctrl dive, RMB car aim.",
        ),
        ControlRow::WheelWeaponSwitch => (
            "Wheel weapon switch",
            if mnk::wheel_weapon_switch_enabled() { "on" } else { "off" }.to_owned(),
            "now",
            "Scroll wheel cycles weapons on foot and items inside Weapon Wheel (Map zoom and Menus unaffected).",
        ),
        ControlRow::PromptStyle => (
            "Button prompts",
            mnk::prompt_mode().as_str().to_owned(),
            "next start",
            "On-screen icon style: auto (PC key caps with bindings.ini), keys, xbox, or playstation.",
        ),
        ControlRow::Bind(i) => {
            let m = mnk::CONTROLS[i];
            (m.label, mnk::format_binding(m.key), "rebind", m.about)
        }
        ControlRow::ResetDefaults => (
            "Reset controls to defaults",
            "press Enter".to_owned(),
            "now",
            "Restore all default Mouse & Keyboard settings and bindings in bindings.ini.",
        ),
    }
}

fn show_controls(s: &State) {
    let list = control_rows();
    let at = s.menu.cursor[CONTROLS_PAGE].min(list.len().saturating_sub(1));
    let top = s.menu.top[CONTROLS_PAGE];

    let about_text = list.get(at).map_or("", |&item| control_row_view(item).3);
    let detail_title = list.get(at).map_or("Controls", |&item| control_row_view(item).0);
    let effect_text = if s.menu.rebind.is_some() {
        "Press any keyboard key or Mouse1..Mouse5 to bind. Esc cancels; Delete clears.".to_owned()
    } else if let Some(ControlRow::Bind(i)) = list.get(at).copied() {
        format!("Default: {}. Saves immediately to bindings.ini.", mnk::CONTROLS[i].default_text)
    } else {
        "Applies immediately and saves to bindings.ini.".to_owned()
    };
    let status = s.menu.note.clone().unwrap_or_else(|| match mnk::bindings_path() {
        Some(p) => format!("File: {}", p.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")),
        None => "M&K inactive (check bindings.ini).".to_owned(),
    });

    let mut rows = Vec::with_capacity(VISIBLE);
    for slot in 0..VISIBLE {
        let Some(&item) = list.get(top + slot) else { break };
        let selected = top + slot == at;
        let (label, value, when, _) = control_row_view(item);
        let when_tone = match when {
            "next start" => Tone::Later,
            "rebind" => Tone::Dim,
            _ => Tone::Now,
        };
        let (val_str, badge_str, badge_t, editing) = if selected && s.menu.rebind.is_some() {
            ("Press key...".to_owned(), "Listening".to_owned(), Tone::Later, true)
        } else if let Some(e) = s.menu.edit.filter(|_| selected) {
            (control_choice_text(item, e), when.to_owned(), when_tone, true)
        } else {
            (value, when.to_owned(), when_tone, false)
        };
        rows.push(MenuRowView {
            label: label.to_owned(),
            value: val_str,
            badge: badge_str,
            badge_tone: badge_t,
            selected,
            editing,
            is_action: matches!(item, ControlRow::ResetDefaults),
            is_danger: false,
            slider: None,
        });
    }

    overlay::show_modern_menu(MenuView {
        page: CONTROLS_PAGE,
        section_title: "CONTROLS & KEYBINDS".to_owned(),
        section_subtitle: "WERFESR — Live Mouse & Keyboard, Driving Auto-Center & Keybinds.".to_owned(),
        cursor_index: at,
        total_items: list.len(),
        top_index: top,
        visible_count: VISIBLE,
        rows,
        detail_title: detail_title.to_owned(),
        detail_about: about_text.to_owned(),
        detail_effect: effect_text,
        detail_effect_tone: if s.menu.rebind.is_some() { Tone::Later } else { Tone::Now },
        detail_status: status,
        editing_mode: s.menu.edit.is_some(),
        rebind_mode: s.menu.rebind.is_some(),
        fov_edit_mode: false,
    });
}

/// The panel for the menu as it stands, shown from the next present.
fn show(s: &mut State) {
    let page = s.menu.page;
    let mut previous = s.menu.slider.take();
    if page == CONTROLS_PAGE {
        show_controls(s);
        return;
    }
    let list = page_entries(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let top = s.menu.top[page];

    let selected_entry = list.get(at).copied();
    let selected_opt = match selected_entry {
        Some(PageEntry::Opt(o)) => Some(&s.opts[o]),
        _ => None,
    };
    let (detail_title, about_text) = match selected_entry {
        Some(PageEntry::RestartGame) => (
            "Restart game",
            "Flushes pending saves cleanly and relaunches the game immediately with your updated settings (including DLSS / XeSS FG switches).",
        ),
        Some(PageEntry::ExitGame) => (
            "Exit game",
            "Flushes pending saves cleanly and exits the game back to your desktop.",
        ),
        Some(PageEntry::Opt(o)) => (s.opts[o].def.label, s.opts[o].def.about),
        None => ("Settings", ""),
    };
    let (effect, effect_tone, state_line) = match selected_entry {
        Some(PageEntry::RestartGame) => ("Press Enter to relaunch now.".to_owned(), Tone::Later, String::new()),
        Some(PageEntry::ExitGame) => ("Press Enter to close cleanly.".to_owned(), Tone::Rgb([0xF8, 0x71, 0x71]), String::new()),
        Some(PageEntry::Opt(o)) => {
            let o = &s.opts[o];
            match (&o.env, o.def.env) {
                (Some((text, _)), Some(var)) => (
                    format!("Fixed by {var}={text} in the environment."),
                    Tone::Fixed,
                    if o.def.target == Target::UpscalerScale {
                        super::ours_status(o.def.target)
                    } else {
                        String::new()
                    },
                ),
                _ => {
                    let when = o.when(s.live);
                    let tone = if matches!(when, When::Now | When::Reset) { Tone::Now } else { Tone::Later };
                    let running = if o.wanted != o.running && !matches!(when, When::Now | When::Reset) {
                        format!("This run: {}.", o.text(o.running))
                    } else {
                        super::ours_status(o.def.target)
                    };
                    (file::when(when), tone, running)
                }
            }
        }
        None => (String::new(), Tone::Dim, String::new()),
    };
    let mut status_line = s.menu.note.clone().unwrap_or(state_line);
    if s.menu.note.is_none() && s.manager.is_none() && selected_opt.is_some_and(|o| o.def.target.in_block()) {
        status_line = "No hooks for this build: title fields unchanged.".to_owned();
    }

    let mut rows = Vec::with_capacity(VISIBLE);
    for slot in 0..VISIBLE {
        let Some(&entry) = list.get(top + slot) else { break };
        let selected = top + slot == at;
        match entry {
            PageEntry::RestartGame => {
                rows.push(MenuRowView {
                    label: "Restart game".to_owned(),
                    value: "Relaunch now".to_owned(),
                    badge: "Action".to_owned(),
                    badge_tone: Tone::Later,
                    selected,
                    editing: false,
                    is_action: true,
                    is_danger: false,
                    slider: None,
                });
            }
            PageEntry::ExitGame => {
                rows.push(MenuRowView {
                    label: "Exit game".to_owned(),
                    value: "Close to desktop".to_owned(),
                    badge: "Action".to_owned(),
                    badge_tone: Tone::Later,
                    selected,
                    editing: false,
                    is_action: true,
                    is_danger: true,
                    slider: None,
                });
            }
            PageEntry::Opt(o) => {
                let opt = &s.opts[o];
                if opt.def.target == Target::FirstPersonFov {
                    let edit = s.menu.edit.filter(|_| selected);
                    let value = edit.map_or(opt.wanted, pick);
                    let norm = (index(value) as f32) / (opt.def.choices.len().max(1) as f32);
                    rows.push(MenuRowView {
                        label: opt.def.label.to_owned(),
                        value: opt.text(value),
                        badge: "Now".to_owned(),
                        badge_tone: Tone::Now,
                        selected,
                        editing: edit.is_some(),
                        is_action: false,
                        is_danger: false,
                        slider: Some((norm, value.is_some())),
                    });
                    if selected || s.menu.edit.is_none() {
                        s.menu.slider = Some(previous.take().unwrap_or_else(|| fov::Slider::new(top + slot, o)));
                    }
                    continue;
                }
                let (val_str, badge_str, badge_t, editing) = match (&opt.env, s.menu.edit.filter(|_| selected)) {
                    (Some((text, _)), _) => (text.clone(), "Env".to_owned(), Tone::Fixed, false),
                    (None, Some(e)) => {
                        let (w, t) = when_text(opt.when(s.live));
                        (opt.text(pick(e)), w.to_owned(), t, true)
                    }
                    (None, None) => {
                        let (w, t) = when_text(opt.when(s.live));
                        (opt.text(opt.wanted), w.to_owned(), t, false)
                    }
                };
                rows.push(MenuRowView {
                    label: opt.def.label.to_owned(),
                    value: val_str,
                    badge: badge_str,
                    badge_tone: badge_t,
                    selected,
                    editing,
                    is_action: false,
                    is_danger: false,
                    slider: None,
                });
            }
        }
    }

    let (section_title, section_subtitle) = match PAGES[page] {
        Page::Picture => ("PICTURE SETTINGS", "WERFESR — Picture, Upscaling, Frame Gen & First-Person (F7)."),
        Page::Untested => ("EXTENDED SETTINGS", "WERFESR — Extended engine, shadows & world quality controls."),
    };
    overlay::show_modern_menu(MenuView {
        page,
        section_title: section_title.to_owned(),
        section_subtitle: section_subtitle.to_owned(),
        cursor_index: at,
        total_items: list.len(),
        top_index: top,
        visible_count: VISIBLE,
        rows,
        detail_title: detail_title.to_owned(),
        detail_about: about_text.to_owned(),
        detail_effect: effect,
        detail_effect_tone: effect_tone,
        detail_status: status_line,
        editing_mode: s.menu.edit.is_some(),
        rebind_mode: false,
        fov_edit_mode: s.menu.edit.is_some() && selected_opt.is_some_and(|o| o.def.target == Target::FirstPersonFov),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflection_quality_waits_for_restart_in_both_directions() {
        use crate::settings::{BLOCK_SIZE, applying, load};
        use std::sync::atomic::Ordering;

        // load and applying touch process-wide settings shared with other tests.
        const CHILD: &str = "LARP_TEST_REFLECTION_RESTART";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed;"),
                "{stdout}{}",
                String::from_utf8_lossy(&output.stderr)
            );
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
        for (actions, saved, title, current, next) in [
            (&[LEFT][..], "ultra", 0, 0, 3),
            (&[RIGHT, RIGHT][..], "low", 1, 3, 0),
            (&[LEFT][..], "default", 1, 0, 1),
        ] {
            {
                let mut guard = state();
                let s = guard.as_mut().unwrap();
                s.live = true;
                s.menu.page = 1;
                let rows = on_page(s, 1);
                let row = rows.iter()
                    .position(|&i| s.opts[i].def.key == "reflection_quality")
                    .unwrap();
                s.menu.cursor[1] = row;
                act_on(s, CONFIRM);
                for &action in actions {
                    act_on(s, action);
                }
                act_on(s, CONFIRM);
                let opt = &s.opts[rows[row]];
                assert_eq!(when_text(opt.when(s.live)).0, "Next start");
                assert_ne!(opt.wanted, opt.running);
                assert_eq!(opt.queued, None);
                assert!(!QUEUED.load(Ordering::Acquire));
            }
            assert_eq!(apply(title), current);
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                format!("[untested]\nreflection_quality = {saved}\n")
            );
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
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    /// A picture page of `n` options with choices of their own, saved in a file of this test.
    fn menu_of(name: &str, n: usize) -> (State, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("larp-{name}-{}.ini", std::process::id()));
        let opts = larp_game::settings::SETTINGS
            .iter()
            .filter(|d| d.page == Page::Untested && d.target.in_block() && !d.at_launch() && !d.ini_only())
            .filter(|d| d.choices.len() > 1)
            .take(n)
            .map(|def| crate::settings::Opt { def, wanted: None, running: None, queued: None, title: None, env: None })
            .collect();
        let menu = Menu { open: true, page: 1, ..Menu::default() };
        (State { path: path.clone(), file: file::File::parse(""), opts, menu, manager: None, live: false, applied: false }, path)
    }

    #[test]
    fn a_click_steps_opens_and_confirms_a_value() {
        use overlay::MenuPart;
        let (mut s, path) = menu_of("mouse-click", 3);
        assert_eq!(s.opts.len(), 3);
        // The arrows save at once, from the default on and back to it.
        row_clicked(&mut s, 1, MenuPart::Next);
        assert_eq!((s.menu.cursor[1], s.menu.edit, s.opts[1].wanted), (1, None, Some(0)));
        assert!(std::fs::read_to_string(&path).unwrap().contains(s.opts[1].def.key));
        row_clicked(&mut s, 1, MenuPart::Previous);
        assert_eq!(s.opts[1].wanted, None);
        // The value opens; its arrows only choose; a second click on it confirms.
        row_clicked(&mut s, 2, MenuPart::Value);
        assert_eq!((s.menu.cursor[1], s.menu.edit), (2, Some(0)));
        row_clicked(&mut s, 2, MenuPart::Next);
        assert_eq!((s.menu.edit, s.opts[2].wanted), (Some(1), None));
        row_clicked(&mut s, 2, MenuPart::Value);
        assert_eq!((s.menu.edit, s.opts[2].wanted), (None, Some(0)));
        // A click on another row leaves an unconfirmed choice unsaved.
        row_clicked(&mut s, 2, MenuPart::Value);
        row_clicked(&mut s, 2, MenuPart::Next);
        row_clicked(&mut s, 0, MenuPart::Next);
        assert_eq!((s.opts[2].wanted, s.opts[0].wanted), (Some(0), Some(0)));
        // Below the last option there is nothing.
        row_clicked(&mut s, 3, MenuPart::Next);
        assert_eq!(s.menu.cursor[1], 0);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn the_wheel_scrolls_and_a_right_click_goes_back() {
        use crate::menumouse::Mouse;
        let (mut s, path) = menu_of("mouse-wheel", usize::MAX);
        let count = entry_count(&s, 1);
        assert!(count > VISIBLE + 3, "{count}");
        assert!(!pointer(&mut s, Mouse::default()));
        assert!(pointer(&mut s, Mouse { wheel: -1, ..Mouse::default() }));
        assert_eq!((s.menu.top[1], s.menu.cursor[1]), (3, 3));
        act_on(&mut s, CONFIRM);
        assert!(pointer(&mut s, Mouse { wheel: 1, ..Mouse::default() }));
        assert_eq!((s.menu.top[1], s.menu.edit), (3, Some(1)), "a value being chosen steps instead");
        pointer(&mut s, Mouse { right: true, ..Mouse::default() });
        assert!(s.menu.edit.is_none() && s.menu.open);
        pointer(&mut s, Mouse { right: true, ..Mouse::default() });
        assert!(!s.menu.open);
        assert!(!path.exists(), "nothing was saved");
    }

    /// The screen effects' help texts carry their warnings: each is shown whole in the
    /// panel's rows for it, and each label fits before the value's column.
    #[test]
    fn the_screen_effects_help_fits_the_panel() {
        for key in ["depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"] {
            let def = larp_game::settings::SETTINGS.iter().find(|s| s.key == key).expect(key);
            let about = wrap(def.about, (COLUMNS - 2) as usize);
            assert!(about.len() <= ABOUT_ROWS, "{key}: {about:?}");
            assert!(def.about.starts_with("Experimental"), "{key}");
            assert!(def.label.chars().count() < usize::from(VALUE_AT - LABEL_AT), "{key}");
        }
    }
}
