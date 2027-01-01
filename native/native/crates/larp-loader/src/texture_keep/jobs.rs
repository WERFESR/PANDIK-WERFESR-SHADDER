// SPDX-License-Identifier: GPL-3.0-or-later

//! The line textures stand in before anything of them is read, and how many leave it at once.
//!
//! A texture that is wanted finer than it is stands in one of four lines of the title's (`title+0x98D26A8`): nobody wants it any more, it gets coarser,
//! nothing of it is there yet, it gets finer. Once a frame the title fills one job from them, in this order and first come, first served, and only what is
//! in a job is read. A job takes 128 textures that begin anew, 512 of all and 64 MiB. That is 3,840 new ones a second for the console's 30 frames, and
//! 2,560 for a PC's 20.
//!
//! In a drive through town 111 of the 128 left the line in every frame of the last quarter of a minute, half of them without any read, for they were still
//! on the card (2026-12-31). The reads were 2 to 72 ms behind meanwhile: no number of ours showed that textures were late, and what the player looked at
//! stood in line behind what we had asked for around him.
//!
//! So a job may take more: as many a second as the console's four times over while the reads keep up, whatever the frame rate, and as many as the console's
//! where they do not, or where making the job itself takes long ([`costs`]). The bytes of a job stay the title's. It shows nothing before its last read is in, and more would only make it later. While the title
//! loads, its limits are far beyond these, and nothing is changed then.
//!
//! `LARP_TEXTURE_LINE=1`: the above; unset or 0: the title's limits.

use std::sync::Mutex;
use std::time::Instant;
use std::sync::atomic::{
    AtomicBool, AtomicU32, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use super::around::read;
use super::{BASE, fade, late};

pub(super) const LINE: &str = "LARP_TEXTURE_LINE";

/// `(everything at once)`: fills one job, under the locks of the lines and of the jobs.
pub(super) const START: usize = 0x1B_2BC0;
const START_BYTES: [u8; 6] = [0x56, 0x53, 0x48, 0x83, 0xEC, 0x38];
/// What a job may take: textures that begin anew, all, and units of 64 KiB (the last by one more).
pub(super) const LIMITS: usize = 0x9C3_E1C0;
const TITLES: [u32; 3] = [128, 512, 1024];
/// The first of each line and its last, two bytes each: nothing there, finer, coarser, nobody.
pub(super) const LINES: usize = 0x98D_26A8;
/// The jobs that are to begin, the first and the last of them, and those that are read.
pub(super) const TO_BEGIN: usize = 0x9C3_D808;
pub(super) const THEIR_LAST: usize = 0x9C3_D810;
pub(super) const READING: usize = 0x9C3_D818;
/// Those nobody uses.
const FREE: usize = 0x9C3_E110;
/// Textures of which something is there, and how many of them there can be.
pub(super) const SLOTS: [usize; 2] = [0x9C3_E118, 0x9C3_E11C];
/// In a job: how much of each limit it has taken.
const TAKEN: [usize; 3] = [0x90, 0x70, 0x74];

/// The console's frame, in milliseconds, and the most new ones there ever are in one.
const CONSOLES: f32 = 1000.0 / 30.0;
const MOST: f32 = 640.0;

/// What a job may take in a frame of so many milliseconds, with the reads so far behind, where making one takes `cost` milliseconds, and with so many
/// places left for new textures. (The title gives a
/// job back that has more of them than there are places, with all that is in it, and what would make room is in it as well.)
fn limits(behind: f32, frame: f32, cost: f32, places: u32) -> [u32; 3] {
    let often = 1.0 + 3.0 * fade(behind, 250.0, 60.0) * fade(cost, 4.0, 2.0);
    let new = ((TITLES[0] as f32 * often * frame / CONSOLES).min(MOST) as u32).min(places / 4).max(TITLES[0]);
    [new, new * TITLES[1] / TITLES[0], TITLES[2]]
}

/// What happened since the last line of the log.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Told {
    calls: u32,
    jobs: u32,
    /// Of all jobs, by [`TAKEN`].
    taken: [u64; 3],
    /// Jobs that ended at each limit, and those after which somebody still stood in line.
    full: [u32; 3],
    left: u32,
    /// Somebody stood in line, and there was no job, or it could not begin.
    none: u32,
    /// The most new ones a job was allowed.
    allowed: u32,
    /// All jobs write what they take into one list: how much of it was in use at the most, and how long it is. (A job ends where it is full.)
    list: [u32; 2],
    /// Microseconds the title took to make them: in all, and the most of one.
    cost: [u64; 2],
}

static OURS: AtomicBool = AtomicBool::new(false);
static TITLES_START: AtomicUsize = AtomicUsize::new(0);
/// What the frame said last ([`turn`]): the reads behind and its length, in milliseconds.
static BEHIND: AtomicU32 = AtomicU32::new(0);
static FRAME: AtomicU32 = AtomicU32::new(0);
/// What one takes to make lately ([`costs`]).
static COST: AtomicU32 = AtomicU32::new(0);
/// The last job left somebody in line.
static LONG: AtomicBool = AtomicBool::new(false);
static TOLD: Mutex<Told> = Mutex::new(Told { calls: 0, jobs: 0, taken: [0; 3], full: [0; 3], left: 0, none: 0, allowed: 0, list: [0; 2], cost: [0; 2] });

fn told() -> std::sync::MutexGuard<'static, Told> {
    TOLD.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn wanted() -> bool {
    OURS.load(Relaxed)
}

/// More want to be read than a job could take: nobody should be sent to the end of the line who is not in view.
pub(super) fn is_long() -> bool {
    OURS.load(Relaxed) && LONG.load(Relaxed)
}

/// A frame of the title's: how far behind the reads are, in milliseconds, and how many seconds it took.
pub(super) fn turn(behind: f32, took: f32) {
    BEHIND.store(behind.to_bits(), Relaxed);
    FRAME.store((took * 1000.0).to_bits(), Relaxed);
}

/// What a job takes to make, in milliseconds: a long one counts at once, and is forgotten within some ten.
fn costs(so_far: f32, last: f32) -> f32 {
    last.max(so_far + (last - so_far) * 0.2)
}

/// Puts `to` where `from` stands, and leaves whatever else does: the title says by itself when it loads, on another thread.
///
/// # Safety
/// The title is mapped at `base`.
unsafe fn exchange(base: usize, from: [u32; 3], to: [u32; 3]) {
    for (n, (from, to)) in from.into_iter().zip(to).enumerate() {
        // SAFETY: by contract: three whole numbers of the title's, one after another.
        let at = unsafe { &*((base + LIMITS + 4 * n) as *const AtomicU32) };
        let _ = at.compare_exchange(from, to, Relaxed, Relaxed);
    }
}

/// The last of the jobs that are to begin; nought: there is none.
///
/// # Safety
/// The title is mapped at `base`, and its jobs' lock is held.
unsafe fn last(base: usize) -> usize {
    // SAFETY: by contract.
    unsafe { if read::<usize>(base + TO_BEGIN) == 0 { 0 } else { read(base + THEIR_LAST) } }
}

extern "system" fn start(everything: u32) {
    let base = BASE.load(Relaxed);
    // SAFETY: the function this stands before ([`place`]), on its caller's thread and under its caller's locks.
    unsafe {
        let titles: extern "system" fn(u32) = std::mem::transmute(TITLES_START.load(Acquire));
        late::before_a_job(base);
        let ours = if OURS.load(Relaxed) {
            let [used, all] = SLOTS.map(|at| read::<u32>(base + at));
            limits(f32::from_bits(BEHIND.load(Relaxed)), f32::from_bits(FRAME.load(Relaxed)), f32::from_bits(COST.load(Relaxed)), all.saturating_sub(used))
        } else {
            TITLES
        };
        let free: usize = read(base + FREE);
        // (Only while it runs: nobody else reads them, and whatever the title writes meanwhile stays.)
        exchange(base, TITLES, ours);
        let allowed: [u32; 3] = read(base + LIMITS);
        let began = Instant::now();
        titles(everything);
        let took = began.elapsed().as_micros() as u64;
        exchange(base, ours, TITLES);

        // (It takes the first of the free ones, and puts it at the end of those that are to begin, or back.)
        let new = Some(last(base)).filter(|&job| job != 0 && job == free);
        let taken = new.map(|job| TAKEN.map(|at| read::<u32>(job + at)));
        // (Whoever wants nothing any more, or less, takes no reads.)
        let still = [0, 1].iter().any(|line| read::<u16>(base + LINES + 4 * line) != 0);
        {
            let mut told = told();
            LONG.store(count(&mut told, allowed, taken, still), Relaxed);
            told.cost = [told.cost[0] + took, told.cost[1].max(took)];
            if let Some(job) = new {
                let list = in_use(job);
                told.list = [told.list[0].max(list[0]), list[1]];
                // (While the title loads it takes eight times as many, and nobody waits for a frame.)
                if allowed == ours {
                    COST.store(costs(f32::from_bits(COST.load(Relaxed)), took as f32 / 1000.0).to_bits(), Relaxed);
                }
            }
        }
        late::after_a_job(base, new);
    }
}

/// How much of the jobs' list is in use, and how long it is.
///
/// # Safety
/// `job` is one of the title's, and its jobs' lock is held.
unsafe fn in_use(job: usize) -> [u32; 2] {
    // SAFETY: by contract.
    unsafe {
        let list: usize = read(job + 0x60);
        if list == 0 {
            return [0; 2];
        }
        let [end, at, all]: [u32; 3] = read(list + 8);
        [if at >= end { at - end } else { at + all - end }, all]
    }
}

/// Counts a call, and says whether the line was longer than the job.
fn count(told: &mut Told, allowed: [u32; 3], taken: Option<[u32; 3]>, still: bool) -> bool {
    told.calls += 1;
    told.allowed = told.allowed.max(allowed[0]);
    let Some(taken) = taken else {
        told.none += u32::from(still);
        return false;
    };
    told.jobs += 1;
    let full = [taken[0] >= allowed[0], taken[1] >= allowed[1], taken[2] > allowed[2]];
    for n in 0..3 {
        told.taken[n] += u64::from(taken[n]);
        told.full[n] += u32::from(full[n]);
    }
    let long = still && full.contains(&true);
    told.left += u32::from(long);
    long
}

/// Puts ours there. `ours`: with limits of ours; else only to look on.
///
/// # Safety
/// `base` is the image of the build, nothing of it runs yet, and [`BASE`] is set.
pub(super) unsafe fn place(base: usize, ours: bool) -> Result<(), String> {
    // SAFETY: whole instructions at the beginning of a function with one argument, compared there; nothing jumps back into them.
    unsafe { crate::detour(base + START, &START_BYTES, &[], start as *const () as usize, &TITLES_START) }.map_err(|e| format!("title+{START:#x}: {e}"))?;
    OURS.store(ours, Release);
    Ok(())
}

/// How it went since the last line, for the log.
pub(super) fn line() -> Option<String> {
    let told = std::mem::take(&mut *told());
    (told.calls > 0).then(|| said(&told))
}

fn said(told: &Told) -> String {
    let jobs = f64::from(told.jobs.max(1));
    format!(
        "textures' line: {} jobs in {} calls, each with {:.0} new textures of {:.0} and {:.1} MiB; full of new ones {} times (up to {} were allowed), of all {}, of bytes {}; \
         somebody still stood in line after {}, and {} times there was no job; {} of {} places in their list at the most; {:.0} us to make one, {} at the most",
        told.jobs,
        told.calls,
        told.taken[0] as f64 / jobs,
        told.taken[1] as f64 / jobs,
        told.taken[2] as f64 / 16.0 / jobs,
        told.full[0],
        told.allowed,
        told.full[1],
        told.full[2],
        told.left,
        told.none,
        told.list[0],
        told.list[1],
        told.cost[0] as f64 / f64::from(told.calls.max(1)),
        told.cost[1],
    )
}

#[cfg(test)]
#[path = "jobs_tests.rs"]
mod tests;
