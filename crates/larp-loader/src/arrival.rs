// SPDX-License-Identifier: GPL-3.0-or-later

//! What finishes loading in view comes in softly, and not all at once.
//!
//! The title fades one level of a house, a wall or a prop into the next, but not what it has only just read: that is there from one picture to the next.
//! It has a mask for it (a bit for each level: a thing of that level begins with nothing of it to be seen), and clears that every frame. And it goes by
//! pictures: a fifth of the whole in each, which is 83 ms on the console and in a drive on a PC two or three pictures.
//!
//! With this the mask has the bits of what stands near and of props, and the step goes by the clock: 300 ms from nothing to all of it, however many
//! pictures that is. The levels between stay out of the mask, or the coarse roads and walls would stand in their successors' way. Trees have a way of
//! their own ([`trees`]): the picture that stands for one far away stays behind it until it is all there.
//!
//! Whose work this is: the two places, the mask and why the levels between are not in it are of LarpSandwich Native by MochaMishu, read in Tequila v1.0.0
//! (`engine/fade_in.rs`), both GPL-3.0-or-later. They go by 15 pictures; the clock is ours.
//!
//! `LARP_FADE_IN=1`: the above; `LARP_TREE_CHANGE=1`: the same for trees; unset or 0: as the title has it.

pub mod trees;

use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::Instant;

/// The image these places were read in.
pub(super) const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const SWITCH: &str = "LARP_FADE_IN";

/// What stands near, and props: the bits of their levels.
const NEAR: u8 = 1 << 0;
const PROPS: u8 = 1 << 5;
/// `mov dword ptr [title+0x9DF7330], 0`: the mask, once a frame.
const MASK: usize = 0x3E5_7175;
const MASK_BYTES: [u8; 10] = [0xC7, 0x05, 0xB1, 0x01, 0xFA, 0x05, 0, 0, 0, 0];
const MASK_OURS: [u8; 10] = [0xC7, 0x05, 0xB1, 0x01, 0xFA, 0x05, NEAR | PROPS, 0, 0, 0];
/// `add ecx, 51; cmp ecx, edx; cmovb edx, ecx`: what is seen of a thing goes up by a fifth, but not beyond what is to be seen of it.
const STEP: usize = 0x262_865B;
const STEP_BYTES: [u8; 8] = [0x83, 0xC1, 0x33, 0x39, 0xD1, 0x0F, 0x42, 0xD1];

/// All of a thing, in the title's count, and what it adds in a picture.
const ALL: u32 = 255;
const TITLES: u32 = 51;
/// From nothing to all of it, in microseconds.
const LASTS: u32 = 300_000;
/// A tree takes so long, in microseconds, and so many pictures at the least and at the most (what stands behind it goes by them).
const TREE_LASTS: u32 = 200_000;
const TREE_STEPS: [u32; 2] = [4, 12];

/// What is added in this picture. The title's code reads it.
static ADDED: AtomicI32 = AtomicI32::new(TITLES as i32);
static OF_A_TREE: AtomicU32 = AtomicU32::new(TREE_STEPS[1]);

/// What to add in a picture that lasts so many microseconds: never more than the title does.
fn step(micros: u32) -> u32 {
    ALL.div_ceil((LASTS / micros.max(1)).clamp(ALL / TITLES, ALL))
}

/// How many pictures a tree takes.
fn steps_of_a_tree(micros: u32) -> u32 {
    TREE_LASTS.div_ceil(micros.max(1)).clamp(TREE_STEPS[0], TREE_STEPS[1])
}

/// How long a picture lasts lately: an eighth of the way to the last one each time, so that a single long one does not count for much.
fn lately(before: u32, micros: u32) -> u32 {
    if before == 0 { micros } else { (before * 7 + micros.min(200_000)) / 8 }
}

/// Once a frame of the world's.
pub fn frame() {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    static LAST: AtomicU64 = AtomicU64::new(0);
    static LASTED: AtomicU32 = AtomicU32::new(0);
    let now = BEGAN.get_or_init(Instant::now).elapsed().as_micros() as u64;
    let took = now.saturating_sub(LAST.swap(now, Relaxed)).min(200_000) as u32;
    let lasts = lately(LASTED.load(Relaxed), took);
    LASTED.store(lasts, Relaxed);
    ADDED.store(step(lasts) as i32, Relaxed);
    OF_A_TREE.store(steps_of_a_tree(lasts), Relaxed);
}

/// `push rax; mov rax, ADDED; add ecx, [rax]; pop rax; cmp ecx, edx; cmovb edx, ecx; ret`
fn stub() -> Vec<u8> {
    let at = (&raw const ADDED as usize as u64).to_le_bytes();
    [&[0x50, 0x48, 0xB8][..], &at, &[0x03, 0x08, 0x58, 0x39, 0xD1, 0x0F, 0x42, 0xD1, 0xC3]].concat()
}

/// Whether the program at `base` has these bytes there.
///
/// # Safety
/// `base` is a mapped image that reaches so far.
pub(super) unsafe fn is(base: usize, at: usize, bytes: &[u8]) -> bool {
    // SAFETY: by contract.
    unsafe { std::slice::from_raw_parts((base + at) as *const u8, bytes.len()) == bytes }
}

/// Gives a place back the bytes the program had there.
///
/// # Safety
/// As [`crate::patch`].
pub(super) unsafe fn undo(at: usize, was: &[u8]) -> Result<(), String> {
    // SAFETY: by contract.
    unsafe {
        let has = std::slice::from_raw_parts(at as *const u8, was.len()).to_vec();
        crate::patch(at, &has, was).map_err(|e| format!("{e}, and what was changed before could not be taken back"))
    }
}

/// # Safety
/// `base` is a mapped image that has these places, and nothing of it runs yet.
unsafe fn place(base: usize) -> Result<(), String> {
    // SAFETY: inside the image, by contract; whole instructions, just compared, that nothing jumps into (the step ends with a jump of its own).
    unsafe {
        for (at, bytes) in [(MASK, &MASK_BYTES[..]), (STEP, &STEP_BYTES)] {
            if !is(base, at, bytes) {
                return Err(format!("title+{at:#x} is not the code this was written for"));
            }
        }
        crate::call_stub(base + STEP, &STEP_BYTES, &stub()).map_err(|e| e.to_string())?;
        if let Err(why) = crate::patch(base + MASK, &MASK_BYTES, &MASK_OURS) {
            undo(base + STEP, &STEP_BYTES)?;
            return Err(why.to_string());
        }
    }
    Ok(())
}

fn on(switch: &str) -> bool {
    matches!(std::env::var(switch).unwrap_or_default().trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes")
}

/// Puts this in the image at `base`, if it is asked for and it is the build it was written for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    let ways: [(&str, unsafe fn(usize) -> Result<(), String>, &str); 2] = [
        (SWITCH, place, "houses, walls and props that finish loading in view come in within 300 ms"),
        (trees::SWITCH, trees::place, "the picture of a tree far away stays behind one that finishes loading in view until that is all there, and props fade one by one"),
    ];
    for (switch, place, what) in ways.into_iter().filter(|(switch, ..)| on(switch)) {
        if !blake3_hex.eq_ignore_ascii_case(BUILD) {
            tracing::warn!("arrival: not known for this build: as the title has it ({switch})");
            continue;
        }
        // SAFETY: the mapped image of the build, before any title thread runs.
        match unsafe { place(base) } {
            Ok(()) => tracing::info!("arrival: {what} ({switch})"),
            Err(why) => tracing::warn!("arrival: as the title has it ({switch}): {why}"),
        }
    }
}

#[cfg(test)]
#[path = "arrival_tests.rs"]
mod tests;
