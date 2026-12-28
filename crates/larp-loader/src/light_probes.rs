// SPDX-License-Identifier: GPL-3.0-or-later

//! As much light is measured for a picture that an upscaler makes large as for one that is drawn whole.
//!
//! The light that comes from everywhere (the sky, the walls, the road) is measured by the title at places of the picture, one to a square
//! of 32 by 32 pixels that it draws. Between them each pixel takes what lies round it, moved by chance up to half a square from frame to
//! frame, and leaves it to its own filter to even that out. When an upscaler has only half of the width drawn, the squares are twice as
//! wide in the world and there are a quarter of them: next to something that keeps the light away, a car on the road above all, the shade
//! is spread wider, and a pixel changes from frame to frame about twice as much (worked out for a car seen from behind at 2560x1440: 4.3 %
//! drawn whole, 8.9 % at half the width). DLSS keeps that as if it were there to be seen, and the shade under the car swarms.
//!
//! The title knows squares of 16 too: then it leaves out the step that joins four places of 16 to one of 32. With this it takes them as
//! soon as it makes the textures for a picture that is small enough beside the one that is shown, and for no other ([`side`]). There are
//! never more of them than it makes itself for 3840x2160. The card has as much to do for them as for a picture drawn whole, or nearly
//! twice that at two thirds of the width.
//!
//! `LARP_LIGHT_PROBES=1`: the above; unset or 0: as the title has it.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Acquire, Ordering::Relaxed};

/// The image these places were read in.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const SWITCH: &str = "LARP_LIGHT_PROBES";

/// Makes the textures and buffers for this light, for the settings it is given. The title calls it whenever the sizes of its picture change.
const MAKE: usize = 0x1EE_7BC0;
const MAKE_BYTES: [u8; 6] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55];
/// The sizes by the settings: what is shown, what is drawn, and a third pair; the width before the height.
const SIZES: usize = 0x7B_4E10;
const SIZES_BYTES: [u8; 12] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53];
/// In the settings: how good this light is to be, 0 to 3.
const QUALITY: usize = 0x58;
/// What each of the four means: 256 bytes, the side of a square first and how many places it may have next.
const LEVELS: usize = 0x6B4_D760;
const LEVEL: usize = 0x100;
/// The side of another set of squares: the title makes it the smaller of what it was and the above, and never larger again (once the best of
/// the four had been chosen, with squares of 8, that one stayed at 8 for all the others). Here it begins at the above each time.
const OTHER: usize = 0x6B4_DC88;
/// What [`MAKE`] leaves: how many squares stand beside and above each other, and their side.
const SQUARES: usize = 0x876_A150;
const SIDE: usize = 0x6B4_DC84;

const TITLES: u32 = 32;
const OURS: u32 = 16;
/// No more squares than the title makes for a picture of 3840x2160.
const MOST: u64 = 120 * 68;
/// Nor more than so many times those of the picture that is shown, drawn whole.
const TIMES: f64 = 1.8;

type Make = unsafe extern "system" fn(*const u8);
type Sizes = unsafe extern "system" fn(*const u8, *mut i32, *mut i32, *mut i32, *mut i32, *mut i32, *mut i32);

static BASE: AtomicUsize = AtomicUsize::new(0);
static TITLES_MAKE: AtomicUsize = AtomicUsize::new(0);
/// The side in use while it is ours, else 0.
static NOW: AtomicU32 = AtomicU32::new(0);
/// What was said last, so that it is said once.
static SAID: AtomicU32 = AtomicU32::new(0);

fn squares([width, height]: [u32; 2], side: u32) -> u64 {
    u64::from(width.div_ceil(side)) * u64::from(height.div_ceil(side))
}

/// The side of a square for a picture `drawn` so large and `shown` so large, where the title takes `titles`.
fn side(titles: u32, drawn: [u32; 2], shown: [u32; 2]) -> u32 {
    let sound = |size: [u32; 2]| size.iter().all(|n| (64..=16_384).contains(n));
    if titles != TITLES || !sound(drawn) || !sound(shown) || drawn[0] >= shown[0] || drawn[1] >= shown[1] {
        return titles;
    }
    let area = |[w, h]: [u32; 2], side: u32| f64::from(w) * f64::from(h) / f64::from(side * side);
    let fits = area(drawn, OURS) <= TIMES * area(shown, TITLES) && squares(drawn, OURS) <= MOST;
    if fits { OURS } else { titles }
}

/// # Safety
/// `base` is the image, or memory of a test laid out as it; nobody else writes these words while the title makes its textures.
unsafe fn make(base: usize, settings: *const u8, sizes: Sizes, titles_make: Make) -> Option<(u32, [u32; 2], [u32; 2])> {
    let word = |rva: usize| (base + rva) as *mut u32;
    let mut size = [0i32; 6];
    let [a, b, c, d, e, f] = size.each_mut().map(std::ptr::from_mut);
    // SAFETY: by contract; the settings are the ones the title is about to read itself, and `sizes` writes its six answers.
    unsafe {
        let quality = settings.add(QUALITY).cast::<i32>().read_unaligned().clamp(0, 3) as usize;
        sizes(settings, a, b, c, d, e, f);
        let [shown, drawn] = [[size[0], size[1]], [size[2], size[3]]].map(|s| s.map(|n| u32::try_from(n).unwrap_or(0)));
        let level = word(LEVELS + quality * LEVEL);
        let titles = level.read_volatile();
        let ours = side(titles, drawn, shown);
        if titles == TITLES && word(OTHER).read_volatile() < titles {
            word(OTHER).write_volatile(titles);
        }
        NOW.store(if ours == titles { 0 } else { ours }, Relaxed);
        if ours == titles {
            titles_make(settings);
            return None;
        }
        level.write_volatile(ours);
        titles_make(settings);
        level.write_volatile(titles);
        Some((ours, drawn, shown))
    }
}

unsafe extern "system" fn made(settings: *const u8) {
    let base = BASE.load(Relaxed);
    // SAFETY: the two functions of the title whose code [`place`] compared; its own caller's settings, on its caller's thread.
    let done = unsafe {
        let titles_make = std::mem::transmute::<usize, Make>(TITLES_MAKE.load(Acquire));
        if settings.is_null() {
            return titles_make(settings);
        }
        make(base, settings, std::mem::transmute::<usize, Sizes>(base + SIZES), titles_make)
    };
    // SAFETY: words of the image the title has just written.
    let [across, down, side] = unsafe { [SQUARES, SQUARES + 4, SIDE].map(|rva| ((base + rva) as *const u32).read_volatile()) };
    let is = across << 18 ^ down << 6 ^ side;
    if SAID.swap(is, Relaxed) == is {
        return;
    }
    match done {
        Some((_, drawn, shown)) if side == OURS => tracing::info!(
            "light: measured at {across}x{down} squares of {side} pixels, as {}x{} is drawn for {}x{}; the title would take {} ({SWITCH})",
            drawn[0],
            drawn[1],
            shown[0],
            shown[1],
            squares(drawn, TITLES)
        ),
        Some(_) => tracing::warn!("light: {across}x{down} squares of {side} pixels, not of {OURS} as asked"),
        None => tracing::info!("light: measured at {across}x{down} squares of {side} pixels, as the title has it"),
    }
}

/// # Safety
/// `base` is a mapped image that has these places, and nothing of it runs yet.
unsafe fn place(base: usize) -> Result<(), String> {
    // SAFETY: inside the image, by contract.
    if unsafe { std::slice::from_raw_parts((base + SIZES) as *const u8, SIZES_BYTES.len()) } != SIZES_BYTES {
        return Err(format!("title+{SIZES:#x} is not the code this was written for"));
    }
    // SAFETY: as above.
    let sides: [u32; 3] = std::array::from_fn(|q| unsafe { ((base + LEVELS + q * LEVEL) as *const u32).read_volatile() });
    if sides != [TITLES; 3] {
        return Err(format!("title+{LEVELS:#x} has squares of {sides:?} pixels, not those this was written for"));
    }
    BASE.store(base, Relaxed);
    // SAFETY: by contract; the bytes are compared, ours takes what theirs takes.
    unsafe { crate::detour(base + MAKE, &MAKE_BYTES, &[], made as *const () as usize, &TITLES_MAKE) }.map(drop).map_err(|e| format!("title+{MAKE:#x}: {e}"))
}

fn on(value: Option<&str>) -> bool {
    matches!(value.map(str::trim).map(str::to_ascii_lowercase).as_deref(), Some("1" | "on" | "true" | "yes"))
}

/// The side of a square while it is ours, for who compares it with the title's table.
pub fn ours() -> Option<u32> {
    Some(NOW.load(Relaxed)).filter(|&side| side != 0)
}

/// Puts this in the image at `base`, if it is asked for and it is the build it was written for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    if !on(std::env::var(SWITCH).ok().as_deref()) {
        return;
    }
    if !blake3_hex.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("light: not known for this build: as the title has it ({SWITCH})");
        return;
    }
    // SAFETY: the mapped image of the build, before any title thread runs.
    match unsafe { place(base) } {
        Ok(()) => tracing::info!("light: measured as closely for a picture an upscaler makes large as for one drawn whole ({SWITCH})"),
        Err(why) => tracing::warn!("light: as the title has it: {why}"),
    }
}

#[cfg(test)]
#[path = "light_probes_tests.rs"]
mod tests;
