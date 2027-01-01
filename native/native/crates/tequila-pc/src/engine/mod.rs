//! What is changed in the engine itself, apart from the functions that reached for the console (those are [`crate::render`]'s, [`crate::system`]'s
//! and the sound's): mistakes of its own that a PC brings out, sizes it has for one screen only, and what the player's settings ask of it.
//!
//! All of it is of one build of the game. Every change compares the bytes it replaces first; one that does not fit stops the start, for then the
//! program is not the one these tables are of.
use std::sync::atomic::AtomicUsize;

use larp_game::hooks::{Function, Hooks};

pub mod budget;
mod crashguard;
pub mod crowds;
pub mod cutscene_bars;
pub mod draw_distance;
pub mod effects;
pub mod first_person;
mod futex;
pub(crate) mod ground;
mod guards;
mod hair;
mod hand_over;
mod hotspots;
mod image;
mod jobpool;
mod joinwake;
mod lock_retry;
mod node_lock;
mod node_wait;
pub(crate) mod jobs;
pub(crate) mod order;
pub mod placement;
mod poolfull;
#[cfg(test)]
pub(crate) mod program_tests;
pub mod rain;
mod rain_range;
mod ranges;
mod raw_reflections;
mod record32;
mod record_guard;
mod record_room;
mod repairguard;
pub mod shapes;
mod small;
mod spins;
mod split;
mod tables;
mod texture_room;
mod textures;
pub mod threads;
mod title_code;
mod tree_keys;
mod tree_quality;
pub(crate) mod ultra;
mod vehfree;
mod vehlock;
pub mod view_angle;
mod view_guard;
mod view_watch;
mod watchdog_table;
mod weather;
mod weathers;
pub mod wide;

pub use small::leave_out_levels;

/// Where the engine has its functions and data.
pub fn places() -> Result<&'static Hooks, String> {
    larp_game::hooks::hooks(crate::title::BUILD).ok_or_else(|| "the engine: no table for this build of the game".into())
}

/// What a table must have for this build.
fn known<T>(entry: Option<T>, what: &str) -> Result<T, String> {
    entry.ok_or_else(|| format!("the engine: {what} is not in the table for this build"))
}

/// Puts `ours` before a function of the engine's, which can be called through `original` from then on.
///
/// # Safety
/// `f` is of the program mapped at `base`, of which nothing runs yet, and `ours` has the function's signature.
unsafe fn before(base: usize, f: &Function, ours: usize, original: &AtomicUsize, what: &str) -> Result<(), String> {
    // SAFETY: by contract; the bytes are compared.
    unsafe { larp_loader::detour(base + f.rva, f.entry, f.rip_relative, ours, original) }.map_err(|e| format!("the engine: {what} at +{:#x}: {e}", f.rva))
}

/// Changes some bytes of the engine's code.
///
/// # Safety
/// `rva` is in the program mapped at `base`, and nobody runs that code now.
unsafe fn change(base: usize, rva: usize, old: &[u8], new: &[u8], what: &str) -> Result<(), String> {
    // SAFETY: by contract; the bytes are compared.
    unsafe { larp_loader::patch(base + rva, old, new) }.map_err(|e| format!("the engine: {what} at +{rva:#x}: {e}"))
}

/// The calling thread's block of the program's thread-local data (nought: it has none).
pub(crate) fn thread_block() -> usize {
    let array: usize;
    // SAFETY: the thread's own pointer to its array of blocks.
    unsafe { std::arch::asm!("mov {}, gs:[0x58]", out(reg) array, options(nostack, readonly, preserves_flags)) };
    match larp_loader::title_tls_index() {
        // SAFETY: the array has a place for every module with such data.
        Some(slot) if array != 0 => unsafe { ((array + slot as usize * 8) as *const usize).read() },
        _ => 0,
    }
}

/// What has to come last of all, because others compare the places it changes: right before the program runs.
///
/// # Safety
/// As [`install`], and nothing else is put in after it.
pub unsafe fn finish(base: usize, info: &larp_pe::ImageInfo) {
    spins::install(base);
    hotspots::install(base, info);
    // (The thread this runs on is the one the program begins on.)
    placement::first();
}

/// Puts all of them in place.
///
/// # Safety
/// The program of this build ([`crate::title::BUILD`]) is mapped at `base` and nothing of it runs yet; the settings are loaded.
pub unsafe fn install(base: usize) -> Result<(), String> {
    let hooks = places()?;
    // SAFETY: by contract.
    unsafe {
        // (It compares the row of finished lists before the order of the jobs changes who waits there: `LARP_PC_HAND_OVER`, off unless asked for.)
        hand_over::install(base);
        ranges::install(base, hooks)?;
        tables::install(base, hooks)?;
        textures::install(base)?;
        ground::install(base)?;
        small::install(base, hooks)?;
        // (It compares the places the next one changes.)
        joinwake::install(crate::title::BUILD, base);
        jobs::install(base)?;
        draw_distance::install(base, hooks)?;
        view_watch::install(base);
        // (The lighting in parts comes with an order of its own.)
        if !split::active() {
            order::install(base, hooks)?;
        }
        effects::install(base)?;
        first_person::install(base, hooks)?;
        view_angle::install(base)?;
        crowds::install(base, hooks)?;
        rain_range::install(base, hooks)?;
        weathers::install(base)?;
    }
    cutscene_bars::install(base);
    ultra::install(base);
    hair::install(base, image::BYTES);
    // SAFETY: by contract.
    unsafe { tree_quality::install(crate::title::BUILD, base) }?;
    // (Two ends of the game Darner's players met, kept from happening.)
    record_guard::install(crate::title::BUILD, base);
    record_room::install(crate::title::BUILD, base);
    // (And those Tequila's met: pools that run empty, lists that run in a circle, an object that is gone, a repair asked for without end.)
    guards::install(base);
    // SAFETY: by contract.
    unsafe {
        record32::install(base)?;
        crashguard::install(crate::title::BUILD, base);
        repairguard::install(crate::title::BUILD, base);
    }
    jobpool::install(crate::title::BUILD, base);
    poolfull::install(crate::title::BUILD, base);
    vehfree::install(crate::title::BUILD, base, image::BYTES);
    vehlock::install();
    node_lock::install(crate::title::BUILD, base);
    node_wait::install(crate::title::BUILD, base);
    lock_retry::install(crate::title::BUILD, base);
    watchdog_table::install(crate::title::BUILD, base);
    // SAFETY: by contract.
    unsafe { view_guard::install(crate::title::BUILD, base) };
    // (Those Suspect's players met: `LARP_TITLE_GUARDS=0` leaves them out. A script's calls on a gone object have a guard already, `start.rs`.)
    larp_loader::title_guards::install(crate::title::BUILD, base, false);
    // (Two more of the Port's: a pack's entry without a type, and "is it loaded" asked about no model.)
    if larp_loader::title_guards::wanted("LARP_ENTRY_TYPE_GUARD") {
        larp_loader::entry_type::install(crate::title::BUILD, base);
    }
    if larp_loader::title_guards::wanted("LARP_MODEL_NONE_GUARD") {
        larp_loader::model_check::install(crate::title::BUILD, base);
    }
    // (What came late into view: `LARP_TEXTURE_KEEP`, `LARP_FAST_DRIVE_TEXTURES`, `LARP_FINER_TEXTURES`, `LARP_WORLD_LOADER`. All off unless asked for.)
    larp_loader::texture_keep::install(crate::title::BUILD, base);
    larp_loader::world_loader::install(crate::title::BUILD, base);
    larp_loader::near_detail::install(crate::title::BUILD, base);
    // (What finishes loading in view comes in softly, not from one picture to the next: `LARP_FADE_IN`, `LARP_TREE_CHANGE`, off unless asked for.)
    larp_loader::arrival::install(crate::title::BUILD, base);
    // (The light from everywhere, for a picture an upscaler makes large: `LARP_LIGHT_PROBES`, off unless asked for.)
    larp_loader::light_probes::install(crate::title::BUILD, base);
    // (On unless `LARP_WEATHER_FIX=0`, `LARP_RAIN_FIX=0`.)
    weather::install(base);
    rain::install(base, image::BYTES, weather::installed());
    tracing::info!("the engine: every change is in place");
    Ok(())
}
