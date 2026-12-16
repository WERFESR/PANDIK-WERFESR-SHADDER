//! The mouse in the WERFESR MENU HUB (F4): the wheel and the buttons (raw input, `gameinput::mnk`), and the row and
//! column of the panel under the cursor (`larp_gpu::overlay::hit`). A menu reads it once a poll while it
//! is open; with mouse and keyboard on the cursor is let go while a menu is open (`gameinput::mnk::tick`).

use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId};

/// What the mouse did since the menu last asked.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Mouse {
    /// Wheel notches, away from the user positive.
    pub wheel: i32,
    /// The left button went down over this row and column of the panel.
    pub click: Option<(usize, u16)>,
    /// The right button went down (anywhere on the window).
    pub right: bool,
    /// The row and column under the cursor now.
    pub over: Option<(usize, u16)>,
}

/// The cursor over the title's window, as parts of its client area (0 to 1 from the top left).
fn cursor() -> Option<(f32, f32)> {
    // SAFETY: plain queries on a window of this process.
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut process = 0;
        GetWindowThreadProcessId(hwnd, &mut process);
        if hwnd.is_null() || process != GetCurrentProcessId() {
            return None;
        }
        let mut p = POINT { x: 0, y: 0 };
        let mut r = RECT::default();
        if GetCursorPos(&mut p) == 0 || ScreenToClient(hwnd, &mut p) == 0 || GetClientRect(hwnd, &mut r) == 0 {
            return None;
        }
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        (w > 0 && h > 0).then(|| (p.x as f32 / w as f32, p.y as f32 / h as f32))
    }
}

/// What the mouse did since the last call. On this engine the WERFESR MENU HUB is driven by the keyboard
/// and the pad only (the engine's own mouse layer, `gameinput::mnk`, keeps the mouse), so nothing is reported yet.
pub fn take() -> Mouse {
    let _ = cursor;
    Mouse::default()
}

/// Forgets what happened before a menu opened: a turn or a press made while it was shut.
pub fn reset() {
    let _ = take();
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
    use super::arrow;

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
}
