//! The mouse in the settings menu (F10) and the WERFESR MENU HUB (F4): the wheel and the buttons as the
//! window gets them ([`message`]), and where the cursor is over the window. A menu takes both once a
//! poll while it is open ([`take`]) and asks the overlay what is there (`larp_gpu::overlay`, `menu_hit` and
//! `grid_hit`). While a menu is open the look lets the cursor go and it shows (`gameinput::mnk`).

use std::sync::{Mutex, MutexGuard};

use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

/// One notch, as `WM_MOUSEWHEEL` counts.
const NOTCH: i32 = 120;
/// Rows a notch scrolls a list.
const ROWS_A_NOTCH: i32 = 3;

/// What the mouse did since the menu last asked. Points are parts of the client area, 0 to 1 from the top left.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Mouse {
    /// Wheel notches, away from the user positive.
    pub wheel: i32,
    /// The left button went down here.
    pub click: Option<[f32; 2]>,
    /// The left button is still down.
    pub down: bool,
    /// The right button went down.
    pub right: bool,
    /// The cursor, if over the window.
    pub at: Option<[f32; 2]>,
    /// It moved since the last call: a cursor lying still does not take the selection from the keys.
    pub moved: bool,
}

struct Heard {
    /// Wheel delta short of a notch.
    rest: i32,
    mouse: Mouse,
}

static HEARD: Mutex<Heard> = Mutex::new(Heard {
    rest: 0,
    mouse: Mouse { wheel: 0, click: None, down: false, right: false, at: None, moved: false },
});

fn heard() -> MutexGuard<'static, Heard> {
    HEARD.lock().unwrap_or_else(|e| e.into_inner())
}

impl Heard {
    fn turn(&mut self, delta: i32) {
        if (delta < 0) != (self.rest < 0) {
            self.rest = 0;
        }
        self.rest += delta;
        self.mouse.wheel += self.rest / NOTCH;
        self.rest %= NOTCH;
    }

    /// What was heard, with the cursor now `at`, whose left button is `held`.
    fn take(&mut self, at: Option<[f32; 2]>, held: bool) -> Mouse {
        let was = self.mouse.at;
        self.mouse.down &= held;
        let out = Mouse { at, moved: at.is_some() && was.is_some() && at != was, ..self.mouse };
        self.mouse = Mouse { at, down: out.down, ..Mouse::default() };
        out
    }
}

fn part(x: i32, y: i32, r: &RECT) -> Option<[f32; 2]> {
    (r.right > 0 && r.bottom > 0 && (0..r.right).contains(&x) && (0..r.bottom).contains(&y))
        .then(|| [x as f32 / r.right as f32, y as f32 / r.bottom as f32])
}

/// The cursor over the title's window.
fn cursor() -> Option<[f32; 2]> {
    // SAFETY: plain queries on a window of this process.
    unsafe {
        let hwnd = wm::GetForegroundWindow();
        let mut process = 0;
        wm::GetWindowThreadProcessId(hwnd, &mut process);
        if hwnd.is_null() || process != GetCurrentProcessId() {
            return None;
        }
        let mut p = POINT { x: 0, y: 0 };
        let mut r = RECT::default();
        if wm::GetCursorPos(&mut p) == 0 || ScreenToClient(hwnd, &mut p) == 0 || wm::GetClientRect(hwnd, &mut r) == 0 {
            return None;
        }
        part(p.x, p.y, &r)
    }
}

/// A message of the window while a menu is open. True if the menu keeps it from the title: a press or a
/// turn of the wheel. A release goes on, for what was held before the menu opened.
pub(crate) fn message(hwnd: *mut std::ffi::c_void, message: u32, wparam: usize, lparam: isize) -> bool {
    match message {
        wm::WM_MOUSEWHEEL => heard().turn(i32::from((wparam >> 16) as u16 as i16)),
        wm::WM_RBUTTONDOWN => heard().mouse.right = true,
        wm::WM_LBUTTONDOWN => {
            let mut r = RECT::default();
            // SAFETY: a plain query on the window the message is for.
            if unsafe { wm::GetClientRect(hwnd, &mut r) } != 0 {
                let (x, y) = (i32::from(lparam as u16 as i16), i32::from((lparam >> 16) as u16 as i16));
                let mut heard = heard();
                heard.mouse.click = part(x, y, &r);
                heard.mouse.down = true;
            }
        }
        wm::WM_LBUTTONUP => {
            heard().mouse.down = false;
            return false;
        }
        _ => return false,
    }
    true
}

/// What the mouse did since the last call.
pub fn take() -> Mouse {
    // The release may have gone to another window. Either key: the buttons may be swapped.
    // SAFETY: plain queries.
    let held = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON)) < 0 || GetAsyncKeyState(i32::from(VK_RBUTTON)) < 0 };
    let at = cursor();
    heard().take(at, held)
}

/// Forgets what happened before a menu opened: a turn or a press made while it was shut.
pub fn reset() {
    let at = cursor();
    let mut heard = heard();
    heard.rest = 0;
    heard.mouse = Mouse { at, ..Mouse::default() };
}

/// The wheel over a list of `count` items, `visible` of them shown from `top`: the new `top` and selection.
/// A list shown whole has nothing to scroll, so there the selection steps.
pub fn scroll(wheel: i32, top: usize, cursor: usize, count: usize, visible: usize) -> (usize, usize) {
    let by = |at: usize, rows: i32, most: usize| (at as i64 - i64::from(rows)).clamp(0, most as i64) as usize;
    if count <= visible {
        return (0, by(cursor, wheel, count.saturating_sub(1)));
    }
    let top = by(top, wheel.saturating_mul(ROWS_A_NOTCH), count - visible);
    (top, cursor.clamp(top, top + visible - 1))
}

/// Which way a click on a value of the form `< value >` at `column` (the span's first) goes: -1 on its
/// left arrow, 1 on its right one, 0 elsewhere on it or for a value without arrows.
pub fn arrow(value: &str, column: u16, clicked: u16) -> i32 {
    let Some(at) = clicked.checked_sub(column).map(usize::from) else { return 0 };
    let chars: Vec<char> = value.chars().collect();
    let left = chars.iter().position(|&c| c == '<');
    let right = chars.iter().rposition(|&c| c == '>');
    match (left, right) {
        (Some(l), _) if at + 1 >= l && at <= l + 1 => -1,
        (_, Some(r)) if at + 1 >= r && at <= r + 1 => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_an_arrow_steps_the_value() {
        // "< 3 >" at column 36: '<' at 36, '>' at 40.
        assert_eq!(arrow("< 3 >  (su an 0)", 36, 36), -1);
        assert_eq!(arrow("< 3 >  (su an 0)", 36, 37), -1);
        assert_eq!(arrow("< 3 >  (su an 0)", 36, 40), 1);
        assert_eq!(arrow("< 3 >  (su an 0)", 36, 38), 0);
        assert_eq!(arrow("[x]", 36, 36), 0);
        assert_eq!(arrow("< 3 >", 36, 10), 0);
    }

    #[test]
    fn the_wheel_scrolls_a_long_list_and_steps_a_short_one() {
        assert_eq!(scroll(-1, 0, 0, 40, 14), (3, 3));
        assert_eq!(scroll(1, 3, 16, 40, 14), (0, 13));
        assert_eq!(scroll(-100, 0, 0, 40, 14), (26, 26));
        assert_eq!(scroll(100, 26, 39, 40, 14), (0, 13));
        assert_eq!(scroll(-2, 0, 0, 5, 14), (0, 2));
        assert_eq!(scroll(-9, 0, 0, 5, 14), (0, 4));
        assert_eq!(scroll(1, 0, 0, 0, 14), (0, 0));
    }

    #[test]
    fn small_turns_add_up_to_a_notch_and_a_turn_back_starts_over() {
        let mut h = Heard { rest: 0, mouse: Mouse::default() };
        (0..3).for_each(|_| h.turn(40));
        assert_eq!(h.mouse.wheel, 1);
        h.turn(100);
        h.turn(-120);
        assert_eq!(h.mouse.wheel, 0);
        h.turn(-360);
        assert_eq!(h.mouse.wheel, -3);
    }

    #[test]
    fn what_was_heard_is_given_once_and_a_still_cursor_has_not_moved() {
        let mut h = Heard { rest: 0, mouse: Mouse { click: Some([0.5; 2]), down: true, right: true, ..Mouse::default() } };
        let first = h.take(Some([0.5; 2]), true);
        assert!(first.right && first.down && first.click.is_some());
        assert!(!first.moved, "nothing to compare with yet");
        let second = h.take(Some([0.5; 2]), true);
        assert_eq!(second, Mouse { at: Some([0.5; 2]), down: true, ..Mouse::default() });
        let third = h.take(Some([0.6; 2]), false);
        assert!(third.moved && !third.down);
        assert!(!h.take(None, false).moved);
    }
}
