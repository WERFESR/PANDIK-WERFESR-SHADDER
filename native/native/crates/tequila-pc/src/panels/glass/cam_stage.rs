//! The glass panel that shows ([`super::cam`]), between who has something to show and who draws it.
//!
//! A thread of its own paints the panel, so that neither the game's keys nor a present ever wait for letters. A present says how large its
//! picture is and gets the panel as it was painted last for that size; the mouse is told what is where in that same one.
//!
//! Like `cam`, this file knows nothing of the engine it is built into.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use super::cam::{self, Hit, Scene, View};

#[derive(Default)]
struct Asked {
    number: u64,
    view: Option<Arc<View>>,
}

struct Painted {
    #[cfg(test)]
    number: u64,
    out: [u32; 2],
    scene: Arc<Scene>,
}

static ASKED: Mutex<Asked> = Mutex::new(Asked { number: 0, view: None });
static WAKE: Condvar = Condvar::new();
static PAINTED: Mutex<Option<Painted>> = Mutex::new(None);
static SHOWN: AtomicBool = AtomicBool::new(false);
/// How often a panel was opened: another number is another opening.
static OPENED: AtomicU64 = AtomicU64::new(0);
/// The picture's size: width << 32 | height.
static OUT: AtomicU64 = AtomicU64::new(0);
static BEGUN: AtomicBool = AtomicBool::new(false);

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unpacked(out: u64) -> [u32; 2] {
    [(out >> 32) as u32, out as u32]
}

/// Shows `view` in the middle of the picture, in place of the one shown.
pub fn show(view: View) {
    let mut asked = lock(&ASKED);
    if !SHOWN.swap(true, AcqRel) {
        OPENED.fetch_add(1, AcqRel);
        *lock(&PAINTED) = None;
    } else if asked.view.as_deref() == Some(&view) {
        return;
    }
    asked.number += 1;
    asked.view = Some(Arc::new(view));
    drop(asked);
    if !BEGUN.swap(true, AcqRel) && std::thread::Builder::new().name("glass-painter".into()).spawn(paint).is_err() {
        BEGUN.store(false, Release);
    }
    WAKE.notify_all();
}

pub fn hide() {
    let mut asked = lock(&ASKED);
    asked.number += 1;
    asked.view = None;
    SHOWN.store(false, Release);
    *lock(&PAINTED) = None;
}

pub fn shown() -> bool {
    SHOWN.load(Acquire)
}

fn paint() {
    let mut done = (0, 0);
    loop {
        let (number, view, out) = {
            let mut asked = lock(&ASKED);
            loop {
                let out = OUT.load(Acquire);
                if let Some(view) = &asked.view
                    && out != 0
                    && done != (asked.number, out)
                {
                    break (asked.number, view.clone(), out);
                }
                asked = WAKE.wait(asked).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let scene = Arc::new(cam::render(&view, unpacked(out)));
        done = (number, out);
        // (One that was closed meanwhile is not brought back; one that changed meanwhile is painted next, and this one shows until then.)
        let asked = lock(&ASKED);
        if asked.view.is_some() {
            *lock(&PAINTED) = Some(Painted {
                #[cfg(test)]
                number,
                out: unpacked(out),
                scene,
            });
        }
    }
}

/// The panel to draw over a picture of this size, and the number of its opening; `None` while there is none, or it is not painted yet.
pub fn scene(out: [u32; 2]) -> Option<(Arc<Scene>, u64)> {
    if !shown() {
        return None;
    }
    let packed = u64::from(out[0]) << 32 | u64::from(out[1]);
    if OUT.swap(packed, AcqRel) != packed {
        // (Under the lock, so that the painter does not miss it between looking and waiting.)
        let _asked = lock(&ASKED);
        WAKE.notify_all();
    }
    let painted = lock(&PAINTED);
    painted.as_ref().filter(|p| p.out == out).map(|p| (p.scene.clone(), OPENED.load(Acquire)))
}

/// Where a panel's upper left corner is in the picture.
pub fn corner(out: [u32; 2], size: [u32; 2]) -> [i32; 2] {
    [0, 1].map(|i| (out[i] as i32 - size[i] as i32) / 2)
}

/// `cursor` (0 to 1 over the picture) on the panel as painted last.
fn on_panel<T>(cursor: [f32; 2], f: impl FnOnce(&Scene, f32, f32) -> T) -> Option<T> {
    let painted = lock(&PAINTED);
    let p = painted.as_ref()?;
    let corner = corner(p.out, p.scene.size);
    let [x, y] = [0, 1].map(|i| cursor[i] * p.out[i] as f32 - corner[i] as f32);
    Some(f(&p.scene, x, y))
}

/// What of the panel is under the cursor.
pub fn hit(cursor: [f32; 2]) -> Option<Hit> {
    on_panel(cursor, |scene, x, y| scene.layout.hit(x, y))?
}

/// Where along the track of a line shown the cursor is, also from beside it.
pub fn along(line: usize, cursor: [f32; 2]) -> Option<f32> {
    on_panel(cursor, |scene, x, _| scene.layout.along(line, x))?
}

/// Where along the scroll bar the cursor is, also from beside it.
pub fn scrolled(cursor: [f32; 2]) -> Option<f32> {
    on_panel(cursor, |scene, _, y| scene.layout.scrolled(y))
}

/// Whether the newest view was painted (for tests).
#[cfg(test)]
pub fn settled() -> bool {
    let asked = lock(&ASKED);
    lock(&PAINTED).as_ref().is_some_and(|p| p.number == asked.number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::cam::{Line, Tab};
    use std::time::{Duration, Instant};

    #[test]
    fn a_panel_is_painted_for_who_asks_and_gone_when_hidden() {
        let view = |label: &str| View { tabs: vec![Tab { icon: 'x', label: "a".into() }], lines: vec![Line { label: label.into(), ..Line::default() }], total: 1, ..View::default() };
        let out = [1920, 1080];
        assert!(scene(out).is_none());
        show(view("one"));
        let wait = || {
            let until = Instant::now() + Duration::from_secs(20);
            while !(scene(out).is_some() && settled()) {
                assert!(Instant::now() < until);
                std::thread::sleep(Duration::from_millis(2));
            }
            scene(out).unwrap()
        };
        let (first, opened) = wait();
        assert_eq!(hit([0.5, 0.5]), Some(Hit::Panel));
        assert_eq!(hit([0.01, 0.01]), None);
        show(view("one"));
        assert!(Arc::ptr_eq(&wait().0, &first), "the same is not painted again");
        show(view("two"));
        let (second, still) = wait();
        assert!(!Arc::ptr_eq(&second, &first) && still == opened);
        hide();
        assert!(scene(out).is_none() && hit([0.5, 0.5]).is_none());
        show(view("two"));
        assert!(wait().1 > opened);
        hide();
    }
}
