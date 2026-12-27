//! The controls page of the settings menu: the mouse, driving and every key (`bindings.ini`).

use larp_game::panel::{self, Tongue, say};

use super::super::engine::{AutoCenterMode, MORE, auto_center_hook_active, cam, menumouse, mnk};
use super::{Entry, Note, State};
use cam::{Control, Line, Tone};

const AIM_STEPS: &[f32] =
    &[0.0004, 0.0006, 0.0008, 0.0010, 0.0012, 0.0015, 0.0018, 0.0022, 0.0026, 0.0030, 0.0040, 0.0050, 0.0060];

const STICK_STEPS: &[f32] = &[0.045, 0.075, 0.100, 0.135, 0.175, 0.220, 0.280, 0.350];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ControlRow {
    AimSensitivity,
    StickSensitivity,
    InvertY,
    SprintMode,
    KeyboardDriving,
    VehicleAutoCenter,
    NativeActions,
    WheelWeaponSwitch,
    PromptStyle,
    /// One that only this engine has (`MORE`).
    More(usize),
    Bind(usize),
    ResetDefaults,
}

use ControlRow::*;

pub(super) fn entries() -> Vec<Entry> {
    let mut out = vec![Entry::Heading("Fare", "Mouse")];
    out.extend([AimSensitivity, StickSensitivity, InvertY, WheelWeaponSwitch].map(Entry::Control));
    out.push(Entry::Heading("Hareket ve sürüş", "Moving and driving"));
    out.extend([SprintMode, KeyboardDriving, VehicleAutoCenter, NativeActions].map(Entry::Control));
    out.push(Entry::Heading("Ekrandaki simgeler", "Icons on screen"));
    out.push(Entry::Control(PromptStyle));
    if !MORE.is_empty() {
        out.push(Entry::Heading("Oyun kolu", "Controller"));
        out.extend((0..MORE.len()).map(|i| Entry::Control(More(i))));
    }
    out.push(Entry::Heading("Tuşlar", "Keys"));
    out.extend((0..mnk::CONTROLS.len()).map(|i| Entry::Control(Bind(i))));
    out.push(Entry::Heading("Sıfırlama", "Reset"));
    out.push(Entry::Control(ResetDefaults));
    out
}

fn nearest(steps: &[f32], to: f32) -> usize {
    steps.iter().enumerate().min_by(|a, b| (a.1 - to).abs().total_cmp(&(b.1 - to).abs())).map_or(0, |(i, _)| i)
}

impl ControlRow {
    fn key(self) -> &'static str {
        match self {
            AimSensitivity => "AimSensitivity",
            StickSensitivity => "StickSensitivity",
            InvertY => "InvertY",
            SprintMode => "SprintMode",
            KeyboardDriving => "KeyboardDriving",
            VehicleAutoCenter => "VehicleAutoCenter",
            NativeActions => "NativeActions",
            WheelWeaponSwitch => "WheelWeaponSwitch",
            PromptStyle => "PromptStyle",
            More(i) => MORE[i].key,
            Bind(i) => mnk::CONTROLS[i].key,
            ResetDefaults => "ResetDefaults",
        }
    }

    fn english(self) -> (&'static str, &'static str) {
        match self {
            AimSensitivity => ("Aim sensitivity", "How fast the mouse turns the camera. The keys [ and ] change it while playing."),
            StickSensitivity => ("Stick sensitivity", "How fast the mouse moves the right stick, on the weapon wheel and in mini games."),
            InvertY => ("Invert Y", "Pushing the mouse forward looks down."),
            SprintMode => ("Sprint mode", "What the sprint key does: tap A, hold A, or click or hold the left stick."),
            KeyboardDriving => ("Keyboard driving", "W and S for gas and brake, Space for the handbrake; for planes and boats too. F5 switches it."),
            VehicleAutoCenter => ("Vehicle camera centring", "Whether the camera turns back behind the car. Auto: once the mouse rests for 1.5 seconds. F8 changes it."),
            NativeActions => ("PC shortcuts", "Weapons on the wheel, H headlights, G quick throw, X shoulder, Ctrl dive, right button aims in cars."),
            WheelWeaponSwitch => ("Weapons on the wheel", "The mouse wheel changes weapons on foot, and items inside the weapon wheel."),
            PromptStyle => ("Button icons", "The icons the game shows: keys, Xbox or PlayStation."),
            More(i) => MORE[i].english,
            Bind(i) => (mnk::CONTROLS[i].label, mnk::CONTROLS[i].about),
            ResetDefaults => ("Reset all controls", "The mouse, the keyboard and every key as they were at first."),
        }
    }

    /// Its name and what it does.
    pub(super) fn words(self, tongue: Tongue) -> (&'static str, &'static str) {
        match tongue {
            Tongue::Turkish => panel::turkish_control(self.key()).unwrap_or_else(|| self.english()),
            Tongue::English => self.english(),
        }
    }

    pub(super) fn count(self) -> usize {
        match self {
            AimSensitivity => AIM_STEPS.len(),
            StickSensitivity => STICK_STEPS.len(),
            InvertY | KeyboardDriving | NativeActions | WheelWeaponSwitch => 2,
            SprintMode => mnk::SprintMode::ALL.len(),
            VehicleAutoCenter => 3,
            PromptStyle => mnk::PromptMode::ALL.len(),
            More(i) => (MORE[i].names)(Tongue::English).len(),
            Bind(_) | ResetDefaults => 0,
        }
    }

    pub(super) fn switch(self) -> bool {
        matches!(self, InvertY | KeyboardDriving | NativeActions | WheelWeaponSwitch) || matches!(self, More(i) if MORE[i].switch)
    }

    /// Whether it can be changed: all of `bindings.ini` waits for the mouse and the keyboard to be on.
    pub(super) fn heard(self) -> bool {
        mnk::enabled() || matches!(self, More(i) if !MORE[i].kept)
    }

    pub(super) fn at(self) -> usize {
        match self {
            AimSensitivity => nearest(AIM_STEPS, mnk::aim_sensitivity()),
            StickSensitivity => nearest(STICK_STEPS, mnk::stick_sensitivity()),
            InvertY => usize::from(mnk::invert_y()),
            SprintMode => mnk::SprintMode::ALL.iter().position(|&m| m == mnk::sprint_mode()).unwrap_or(0),
            KeyboardDriving => usize::from(mnk::keyboard_driving_setting()),
            VehicleAutoCenter => match mnk::vehicle_auto_center_mode() {
                AutoCenterMode::Off => 0,
                AutoCenterMode::Auto => 1,
                AutoCenterMode::On => 2,
            },
            NativeActions => usize::from(mnk::native_actions_enabled()),
            WheelWeaponSwitch => usize::from(mnk::wheel_weapon_switch_enabled()),
            PromptStyle => mnk::PromptMode::ALL.iter().position(|&m| m == mnk::prompt_mode()).unwrap_or(0),
            More(i) => (MORE[i].at)(),
            Bind(_) | ResetDefaults => 0,
        }
    }

    pub(super) fn text(self, i: usize, tongue: Tongue) -> String {
        let of = |steps: &[f32]| steps[i.min(steps.len() - 1)];
        match self {
            AimSensitivity => decimal(of(AIM_STEPS) / 0.0015, tongue),
            StickSensitivity => decimal(of(STICK_STEPS) / 0.135, tongue),
            InvertY | KeyboardDriving | NativeActions | WheelWeaponSwitch => panel::value(tongue, self.key(), if i != 0 { "on" } else { "off" }),
            SprintMode => match mnk::SprintMode::ALL.get(i).copied().unwrap_or_default().as_str() {
                "click" => say(tongue, "Sol çubuğa bas", "Click left stick"),
                "hold" => say(tongue, "Sol çubuğu basılı tut", "Hold left stick"),
                "tap" => say(tongue, "A'ya art arda bas", "Tap A"),
                _ => say(tongue, "A'yı basılı tut", "Hold A"),
            }
            .to_owned(),
            VehicleAutoCenter => [say(tongue, "Kapalı", "Off"), say(tongue, "Otomatik", "Auto"), say(tongue, "Hep", "Always")][i.min(2)].to_owned(),
            PromptStyle => match mnk::PromptMode::ALL.get(i).copied().unwrap_or_default().as_str() {
                "keys" => say(tongue, "Klavye", "Keyboard"),
                "xbox" => "Xbox",
                "playstation" => "PlayStation",
                _ => say(tongue, "Otomatik", "Auto"),
            }
            .to_owned(),
            More(n) => (MORE[n].names)(tongue).get(i).cloned().unwrap_or_default(),
            Bind(_) | ResetDefaults => String::new(),
        }
    }

    pub(super) fn values(self, tongue: Tongue) -> Vec<String> {
        (0..self.count()).map(|i| self.text(i, tongue)).collect()
    }

    /// When a change takes effect.
    pub(super) fn when(self, tongue: Tongue) -> Note {
        let later = match self {
            PromptStyle => true,
            VehicleAutoCenter => !auto_center_hook_active(),
            _ => false,
        };
        if matches!(self, More(i) if !MORE[i].kept) {
            (say(tongue, "Oyun kapanana kadar geçerli, kalıcısı launcher'da", "Until the game ends; the launcher keeps it").into(), Tone::Good)
        } else if later {
            (say(tongue, "Oyunu yeniden başlatınca geçerli", "Takes effect at the next start").into(), Tone::Soon)
        } else {
            (say(tongue, "Hemen geçerli", "Takes effect at once").into(), Tone::Good)
        }
    }

    pub(super) fn line(self, edit: Option<usize>, listening: bool, tongue: Tongue) -> Line {
        let control = match self {
            Bind(i) => Control::Key(if listening {
                say(tongue, "Bir tuşa bas…", "Press a key…").into()
            } else {
                let keys = mnk::format_binding(mnk::CONTROLS[i].key);
                if keys.eq_ignore_ascii_case("none") { say(tongue, "Yok", "None").into() } else { keys }
            }),
            ResetDefaults => Control::Do(say(tongue, "Sıfırla", "Reset").into()),
            row if row.switch() => Control::Switch(row.at() != 0),
            AimSensitivity | StickSensitivity => {
                let i = edit.unwrap_or_else(|| self.at());
                Control::Slider { text: self.text(i, tongue), at: i as f32 / (self.count() - 1) as f32 }
            }
            row => Control::Choice(row.text(edit.unwrap_or_else(|| row.at()), tongue)),
        };
        let changed = matches!(self, Bind(i) if !mnk::format_binding(mnk::CONTROLS[i].key).eq_ignore_ascii_case(mnk::CONTROLS[i].default_text));
        Line { label: self.words(tongue).0.into(), control, off: !self.heard(), changed, tone: Tone::Plain }
    }

    /// Value `i` is taken and saved.
    pub(super) fn take(self, i: usize) -> Result<(), String> {
        let saved = match self {
            AimSensitivity => mnk::set_aim_sensitivity(AIM_STEPS[i.min(AIM_STEPS.len() - 1)]),
            StickSensitivity => mnk::set_stick_sensitivity(STICK_STEPS[i.min(STICK_STEPS.len() - 1)]),
            InvertY => mnk::set_invert_y(i != 0),
            SprintMode => mnk::set_sprint_mode(mnk::SprintMode::ALL.get(i).copied().unwrap_or_default()),
            KeyboardDriving => mnk::set_keyboard_driving(i != 0),
            VehicleAutoCenter => mnk::set_vehicle_auto_center_mode(match i {
                0 => AutoCenterMode::Off,
                1 => AutoCenterMode::Auto,
                _ => AutoCenterMode::On,
            }),
            NativeActions => mnk::set_native_actions_enabled(i != 0),
            WheelWeaponSwitch => mnk::set_wheel_weapon_switch_enabled(i != 0),
            PromptStyle => mnk::set_prompt_mode(mnk::PromptMode::ALL.get(i).copied().unwrap_or_default()),
            More(n) => return (MORE[n].take)(i),
            Bind(_) | ResetDefaults => return Ok(()),
        };
        saved.map(|_| ())
    }
}

/// Listening for the key that a control is to have.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rebind {
    pub(super) control: usize,
    /// The press that began it is still down.
    pub(super) wait_release: bool,
}

const ESCAPE: u8 = 0x1B;
const DELETE: u8 = 0x2E;
const F10: u8 = 0x79;

/// A poll of the input while a control waits for its key. True if it was one of those.
pub(super) fn listen(s: &mut State, held: u32, raw_vks: &[u8], tongue: Tongue) -> bool {
    if let Some(mut rebind) = s.menu.rebind {
        // The wheel and the clicks are the rebind's here (`mnk::take_rebind_mouse_vk`).
        menumouse::reset();
        if rebind.wait_release {
            mnk::set_capturing_rebind(false);
            let _ = mnk::take_rebind_mouse_vk();
            if held & super::CONFIRM == 0 && raw_vks.is_empty() {
                rebind.wait_release = false;
                s.menu.rebind = Some(rebind);
                mnk::set_capturing_rebind(true);
            }
            return true;
        }
        let is_modifier = |vk: u8| matches!(vk, 0x10..=0x12 | 0xA0..=0xA5);
        let key = mnk::take_rebind_mouse_vk()
            .or_else(|| raw_vks.iter().copied().find(|&vk| vk != 0 && !is_modifier(vk)))
            .or_else(|| raw_vks.iter().copied().find(|&vk| vk != 0));
        let Some(vk) = key else { return true };
        mnk::set_capturing_rebind(false);
        if vk == F10 {
            super::close(s);
            return true;
        }
        s.menu.rebind = None;
        s.menu.rebind_swallow = true;
        let meta = mnk::CONTROLS[rebind.control];
        let name = Bind(rebind.control).words(tongue).0;
        let kept = |r: Result<(), String>, done: String| match r {
            Ok(_) => (done, Tone::Good),
            Err(e) => (format!("{} ({e})", say(tongue, "Kaydedilemedi: bindings.ini yazılamıyor", "Not saved: bindings.ini cannot be written")), Tone::Danger),
        };
        s.menu.note = Some(match vk {
            ESCAPE => (say(tongue, "Vazgeçildi, tuş aynı kaldı.", "Left as it was.").into(), Tone::Plain),
            DELETE => kept(mnk::set_binding(meta.key, None).map(drop), format!("{name}: {}", say(tongue, "tuş kaldırıldı.", "no key."))),
            vk => kept(mnk::set_binding(meta.key, Some(vk)).map(drop), format!("{name}: {}", mnk::vk_name(vk))),
        });
        super::show(s);
        return true;
    }
    if s.menu.rebind_swallow {
        let _ = mnk::take_rebind_mouse_vk();
        menumouse::reset();
        s.menu.rebind_swallow = !(raw_vks.is_empty() && held == 0);
        return true;
    }
    false
}

/// Where the keys are kept, or that they are not read at all.
pub(super) fn file_note(t: Tongue) -> Note {
    match mnk::bindings_path() {
        Some(p) => (format!("{} {}", say(t, "Dosya:", "File:"), p.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")), Tone::Plain),
        None => (say(t, "Klavye ve fare kapalı, bindings.ini okunamadı.", "Keyboard and mouse are off: bindings.ini was not read.").into(), Tone::Soon),
    }
}

/// (Turkish writes 0,5.)
fn decimal(n: f32, t: Tongue) -> String {
    let text = format!("{n:.2}");
    if t == Tongue::Turkish { text.replace('.', ",") } else { text }
}
