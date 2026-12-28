//! The glass menus of the PANDİK port: the settings (F10) and the trainer (F4), in the place of Tequila's own F10.
//!
//! `cam`, `cam_gpu`, `cam_stage`, `menumouse`, `menu` and what is in their folders are the port's own files, copied as they are (`esitle.sh` in the
//! folder above this workspace copies and compares them): a change of them is made there. What differs here is in [`engine`]; the trainer's page is
//! this engine's own, as its trainer is ([`trainer_menu`]). `LARP_GLASS_MENU=0` brings Tequila's menu back.
#[allow(dead_code, clippy::all)]
pub(crate) mod cam;
#[allow(dead_code, clippy::all)]
pub(crate) mod cam_gpu;
#[allow(dead_code, clippy::all)]
pub(crate) mod cam_stage;
mod engine;
#[allow(dead_code, clippy::all)]
pub(crate) mod figures;
#[allow(dead_code, clippy::all)]
mod menu;
#[allow(dead_code, clippy::all)]
pub(super) mod menumouse;
pub(super) mod small;
mod trainer_menu;
mod pandik_words;
mod trainer_words;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

use larp_game::settings::{Setting, When};
use windows::Win32::Graphics::Direct3D12::{ID3D12Device, ID3D12GraphicsCommandList, ID3D12Resource};
use windows::core::PCSTR;

use super::f1;

/// An option's value: one of its choices, or none: the game's own, or ours.
type Pick = Option<usize>;

/// An option as the menu has it.
struct Opt {
    def: &'static Setting,
    wanted: Pick,
    running: Pick,
    /// The game's own value, once it is known.
    title: Option<f64>,
    /// What an environment variable says, which nobody changes here.
    env: Option<(String, f64)>,
}

impl Opt {
    fn when(&self, _: bool) -> When {
        crate::settings::when_of(self.def)
    }

    fn number(&self, v: f64) -> String {
        crate::settings::written(self.def, v)
    }
}

struct State {
    path: PathBuf,
    opts: Vec<Opt>,
    menu: menu::Menu,
    live: bool,
    /// What is only seen while the player goes through the choices, and what was chosen before.
    tried: Option<(&'static str, Pick)>,
    renewed: Option<Instant>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The choice of `of` that has this text.
fn parse(of: &Setting, value: &str) -> Option<Pick> {
    crate::settings::choice(of, value)
}

/// (Tequila's own menu is what its tests are about.)
#[cfg(test)]
pub(super) static IN_A_TEST: AtomicBool = AtomicBool::new(false);

/// Whether these menus are there.
pub(super) fn on() -> bool {
    #[cfg(test)]
    if !IN_A_TEST.load(Relaxed) {
        return false;
    }
    static ON: OnceLock<bool> = OnceLock::new();
    let on = *ON.get_or_init(|| {
        let on = !super::tequila::others() && !std::env::var("LARP_GLASS_MENU").is_ok_and(|v| matches!(v.trim(), "0" | "off"));
        if on {
            small::begins();
        }
        on
    });
    on && !FAILED.load(Relaxed)
}

/// The card draws no glass here: Tequila's own panels are there instead.
static FAILED: AtomicBool = AtomicBool::new(false);

/// Whether the small panes are to be drawn as glass.
pub(super) fn draws() -> bool {
    !FAILED.load(Relaxed)
}

const F4: u8 = 0x73;

/// What the settings menu is asked, in its own words.
fn asked(held: u32) -> u32 {
    let of = [
        (f1::UP, menu::UP),
        (f1::DOWN, menu::DOWN),
        (f1::LEFT, menu::LEFT),
        (f1::RIGHT, menu::RIGHT),
        (f1::CONFIRM, menu::CONFIRM),
        (f1::BACK, menu::BACK),
        (f1::PREV_PAGE, menu::PREV_PAGE),
        (f1::NEXT_PAGE, menu::NEXT_PAGE),
        (f1::TOGGLE, menu::TOGGLE),
    ];
    of.iter().filter(|(bit, _)| held & bit != 0).fold(0, |all, (_, what)| all | what)
}

/// A poll of the keys (`keys`: those that are down) and pads (`held`: what both ask, `pads`: what pads alone do). Whether a menu has the input, not
/// the game.
pub(super) fn input(held: u32, pads: u32, keys: &[u8]) -> bool {
    {
        let mut guard = state();
        if guard.is_none()
            && let Some(home) = crate::settings::home()
        {
            *guard = Some(State { path: home.join("settings.ini"), opts: Vec::new(), menu: menu::Menu::default(), live: true, tried: None, renewed: None });
        }
    }
    static F4_HELD: AtomicBool = AtomicBool::new(false);
    let alt = keys.iter().any(|k| matches!(k, 0x12 | 0xA4 | 0xA5));
    let f4 = keys.contains(&F4) && !alt;
    let f4 = !F4_HELD.swap(f4, Relaxed) && f4;
    let mut held = asked(held);
    let trainer = trainer_menu::is_open();
    if f4 && !trainer && cam_stage::shown() {
        // (One takes the other's place.)
        menu::input(menu::TOGGLE, true);
        menu::input(0, false);
    }
    if trainer && held & menu::TOGGLE != 0 {
        trainer_menu::close();
    } else if trainer_menu::input(f4, asked(pads), keys) {
        return true;
    }
    if keys.is_empty() && held == 0 {
        held = 0;
    }
    menu::input_with_keys(held, !keys.is_empty() || held != 0, keys)
}

/// What the renderer has to draw a panel with.
#[derive(Default)]
pub(crate) struct Drawn {
    menu: Option<cam_gpu::Glass>,
    small: [Option<cam_gpu::Glass>; small::PLACES],
}

impl Drawn {
    /// Draws the small panes and the menu that show, if there are any, over the frame; what must live until the list has run.
    ///
    /// # Safety
    /// As [`cam_gpu::Glass::draw`].
    pub(crate) unsafe fn over(&mut self, device: &ID3D12Device, list: &ID3D12GraphicsCommandList, onto: &cam_gpu::Onto, copies: &dyn Fn(bool)) -> Vec<ID3D12Resource> {
        let (panes, menu) = (small::shown(), cam_stage::shown());
        if FAILED.load(Relaxed) || panes.is_empty() && !menu {
            return Vec::new();
        }
        // (They are compiled beside: until then nothing shows.)
        let Some(programs) = cam_gpu::programs(compile) else { return Vec::new() };
        let mut kept = Vec::new();
        let mut draws = |on: &mut Option<cam_gpu::Glass>, scene: &std::sync::Arc<cam::Scene>, opening: u64, corner: [i32; 2]| {
            let glass = match on {
                Some(glass) => glass,
                none => none.insert(cam_gpu::Glass::new(device, programs.clone()?)?),
            };
            // SAFETY: the caller's.
            kept.extend(unsafe { glass.draw(list, onto, (scene, opening), corner, copies) }?);
            windows::core::Result::Ok(())
        };
        let done = (|| {
            for pane in &panes {
                draws(&mut self.small[pane.place], &pane.scene, pane.opening, pane.corner)?;
            }
            // (Over them: what a menu covers shows through its glass.)
            if let Some((scene, opening)) = Some(onto.size).filter(|_| menu).and_then(cam_stage::scene) {
                draws(&mut self.menu, &scene, opening, cam_stage::corner(onto.size, scene.size))?;
            }
            windows::core::Result::Ok(())
        })();
        if let Err(e) = done {
            tracing::warn!("panels: this card draws no glass, Tequila's own panels are there instead: {e}");
            FAILED.store(true, Relaxed);
            tequila_overlay::overlay::painted_by(None);
            cam_stage::hide();
            super::changed();
        }
        kept
    }
}

/// Compiles a program with Windows' own compiler.
fn compile(source: &str, entry: PCSTR, target: PCSTR) -> windows::core::Result<Vec<u8>> {
    use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
    let (mut code, mut errors) = (None, None);
    // SAFETY: the source and the names live through the call; the places for the answers are ours.
    let done = unsafe { D3DCompile(source.as_ptr().cast(), source.len(), windows::core::s!("glass"), None, None, entry, target, 0, 0, &mut code, Some(&mut errors)) };
    // SAFETY: a blob's own bytes.
    let bytes = |blob: &windows::Win32::Graphics::Direct3D::ID3DBlob| unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()).to_vec() };
    if let Err(e) = done {
        let said = errors.as_ref().map(|e| String::from_utf8_lossy(&bytes(e)).into_owned()).unwrap_or_default();
        tracing::warn!("panels: a program of the menus did not compile: {said}");
        return Err(e);
    }
    code.as_ref().map(bytes).ok_or_else(windows::core::Error::empty)
}
