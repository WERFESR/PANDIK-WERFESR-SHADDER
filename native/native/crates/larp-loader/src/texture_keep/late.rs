// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes down every texture that was late, how late, and what it waited for.
//!
//! What a player sees as a blurred wall may have waited in the title's line ([`super::jobs`]), for a job to begin, for the disk, or it is as fine as the
//! title wants it. The numbers in the log say how much there was of all, and none of them which it was for the wall. So this follows single textures: from
//! the request for the object they are on, which says whether it is in view or only around, to the frame they are shown in.
//!
//! - The title asks for the textures of all it has in view once in each frame: every view has lists of requests, which it goes through at [`VIEWS`]. A few
//!   things apart, and what we ask for, go through [`super::around::ASK`]. Those textures that are not as fine as that yet are looked at from then on, with
//!   what they are on, how far away and how large. An object that was looked up a moment ago is passed over ([`State::is_new`]).
//! - One is in a job: it has left the line. The job is read: it has begun, for a job waits until what gets coarser with it is no more in use, two frames
//!   later. The job is over: the texture is shown.
//! - Nobody wants it any more: it was gone before it came.
//!
//! Every row of the file is a JSON object, `k` says of what kind: `late` (a texture in view that took [`WORTH`] or more), `gone`, `sec` (a second of play),
//! `see` and `in` (the moment the player pressed the key for a screenshot: the camera, and all that is in view and not as fine as it could be). The file is
//! written by a thread of its own.
//!
//! `LARP_TEXTURE_RECORD=<file>`: the above; unset: nothing of it. It changes nothing the title does.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{
    AtomicBool, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::around::{self, object, place_of, read};
use super::{BASE, IS_AHEAD, Now, TABLES, jobs};

pub(super) const RECORD: &str = "LARP_TEXTURE_RECORD";

/// What [`around::ASK`] and [`VIEWS`] begin with: three whole instructions.
const BEGINS: [u8; 6] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55];
/// Where the title goes through one view's requests for textures by their numbers, with the view's number and that list: every view has been searched by
/// then, and the list is empty afterwards.
const VIEWS: usize = 0xF4_9CF0;
/// The lists of a view (how many, and where their addresses are, at [`around::TEXTURES`] and 8): that one, and ten for sets of textures.
const OF_NUMBERS: usize = 0x230;
const OF_SETS: usize = 0x50;
const A_LIST: usize = 0x30;
/// Of what kind a view is, a byte. (The player's own is 3, and the title makes others from it: what each of them is for is written down with it.)
const KIND: usize = 0x4C;
/// A view belongs to the player's if its camera is no farther from that one, in metres.
const AS_ONE: f32 = 2.0;

// ---- The title's textures --------------------------------------------------------------------------------------------------------------------

/// What an object has of textures, the trees they stand in, and each of them once: where the first is, and the pools they are of.
const NODES: usize = 0x98C_C2C8;
const PIECES: usize = 0x98C_C2D0;
const TREES: usize = 0x98C_C2D8;
const POOL_OF_NODES: usize = 0x98C_C208;
const POOL_OF_TREES: usize = 0x98C_C210;
const POOL_OF_PIECES: usize = 0x98D_26A0;
/// The first texture of each file, and what is known of the file.
const FIRSTS: usize = 0x98D_4B40;
const FILES: usize = 0x929_CF20;
/// The kinds of textures, and what there is of each.
const CLASSES: usize = 0x9C3_E1D0;
const SLOTS: usize = 0x9C3_E108;

/// A number without the step in its last bits.
const NUMBER: u32 = 0x1FFF_FFFF;
/// Where a texture is in a job's entry.
const TEXTURE: u64 = 0x1FFF_FFFF_FFFF_FFF8;
/// Nobody wants it, as a step.
const NOBODY: u8 = 4;

/// A texture of a file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Texture {
    file: u8,
    index: u16,
}

/// One of those that are read as they are needed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    number: u16,
    texture: Texture,
    /// The step somebody wants, and the one it is on its way to.
    wanted: u8,
    given: u8,
    /// Which line it stands in; 5: none.
    line: u8,
}

/// How fine a texture is, in levels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fine {
    /// All it has, as far as steps go; those that are shown, and those that are on their way.
    all: u8,
    shown: u8,
    coming: u8,
}

/// The levels of a step.
fn levels(step: u8, all: u8) -> u8 {
    if step >= NOBODY || all == 0 { 0 } else { step.min(all - 1) + 1 }
}

/// The title's image, mapped here.
#[derive(Clone, Copy)]
struct Image(usize);

impl Image {
    /// # Safety
    /// This and all below: it is the image of the build. Its tables stay where they are once they are made; what stands in them is looked up on a thread
    /// that changes them, or is only read once and checked against their size.
    unsafe fn get<T>(self, rva: usize) -> T {
        // SAFETY: by contract.
        unsafe { read(self.0 + rva) }
    }

    /// The first of a table's, if there are so many.
    unsafe fn of(self, table: usize, pool: usize, number: u32, size: usize) -> Option<usize> {
        // SAFETY: by contract.
        unsafe {
            let (first, pool): (usize, usize) = (self.get(table), self.get(pool));
            if first == 0 || pool == 0 || number == 0 || number > read::<u32>(pool + 0xC) {
                return None;
            }
            Some(first + size * (number as usize - 1))
        }
    }

    unsafe fn piece(self, number: u16) -> Option<Piece> {
        // SAFETY: by contract.
        unsafe {
            let word: u32 = read(self.of(PIECES, POOL_OF_PIECES, number.into(), 16)? + 4);
            let bits = |from: u32| (word >> from & 7) as u8;
            Some(Piece { number, texture: Texture { file: (word >> 15) as u8, index: (word & 0x7FFF) as u16 }, wanted: bits(23), given: bits(26), line: bits(29) })
        }
    }

    /// The textures of a number, [`MOST_OF_ONE`] at the most.
    unsafe fn pieces(self, node: u32, into: &mut Vec<Piece>) {
        into.clear();
        // SAFETY: by contract.
        unsafe {
            let Some(node) = self.of(NODES, POOL_OF_NODES, node & NUMBER, 16) else { return };
            let mut ways = vec![read::<u32>(node + 8) & 0x3_FFFF];
            let mut trees = 0;
            while let Some(tree) = ways.pop() {
                let Some(tree) = self.of(TREES, POOL_OF_TREES, tree, 0x30) else { continue };
                let [left, right]: [u16; 2] = read(tree + 0x20);
                let [more, last]: [u8; 2] = read(tree + 0x24);
                ways.extend([u32::from(left) | u32::from(more & 3) << 16, u32::from(right) | u32::from(more >> 2 & 3) << 16].into_iter().filter(|&way| way != 0));
                for n in 0..usize::from(last.min(3)) + 1 {
                    into.extend(self.piece(read(tree + 0x26 + 2 * n)));
                }
                trees += 1;
                if trees > MOST_OF_ONE / 4 || into.len() >= MOST_OF_ONE {
                    return;
                }
            }
        }
    }

    unsafe fn at(self, texture: Texture) -> Option<usize> {
        // SAFETY: by contract.
        let first: usize = unsafe { self.get(FIRSTS + 8 * usize::from(texture.file)) };
        (first != 0).then(|| first + 8 * usize::from(texture.index))
    }

    /// The texture at an address of a job's entry.
    unsafe fn texture(self, at: usize) -> Option<Texture> {
        // SAFETY: by contract.
        unsafe {
            if at == 0 {
                return None;
            }
            let file: u8 = read(at + 4);
            let first: usize = self.get(FIRSTS + 8 * usize::from(file));
            let index = at.checked_sub(first).filter(|_| first != 0)? / 8;
            Some(Texture { file, index: u16::try_from(index).ok().filter(|&index| index < 0x8000)? })
        }
    }

    unsafe fn fine(self, texture: Texture) -> Fine {
        // SAFETY: by contract.
        unsafe {
            let Some(at) = self.at(texture) else { return Fine::default() };
            let (kind, slot): (u32, u16) = (read(at), read(at + 6));
            let class: [u32; 2] = self.get(CLASSES + 56 * (kind & 0xFFF) as usize);
            let all = (class[1] & 7) as u8 + u8::from(class[0] >= 0x1000_0000);
            let slots: usize = self.get(SLOTS);
            if slot == 0 || slots == 0 {
                return Fine { all, shown: 0, coming: 0 };
            }
            let [asked, coming, there]: [u8; 3] = read(slots + 16 * usize::from(slot) + 0xC);
            Fine { all, shown: asked.min(there), coming }
        }
    }

    /// The same of one that was followed, as long as anybody wants it. (Nobody does: its file may be gone.)
    unsafe fn still(self, piece: u16, texture: Texture) -> Option<(Piece, Fine)> {
        // SAFETY: by contract.
        unsafe {
            let piece = self.piece(piece).filter(|piece| piece.texture == texture && piece.wanted < NOBODY)?;
            Some((piece, self.fine(texture)))
        }
    }

    /// What names a texture's file, whatever the run: the title's number for its path.
    unsafe fn path(self, file: u8) -> u32 {
        // SAFETY: by contract.
        unsafe {
            let file: usize = self.get(FILES + 8 * usize::from(file));
            if file == 0 { 0 } else { read(file + 36) }
        }
    }

    /// The record of a request with this key, in the table of requests of one object: its number.
    unsafe fn request(self, table: usize, key: u64) -> Option<u32> {
        // SAFETY: by contract.
        unsafe {
            let (groups, first): (u32, usize) = (self.get(table), self.get(table + 8));
            if first == 0 || !groups.is_power_of_two() {
                return None;
            }
            let mut hash = key;
            for by in [0xFF51_AFD7_ED55_8CCD_u64, 0xC4CE_B9FE_1A85_EC53] {
                hash = (hash ^ hash >> 33).wrapping_mul(by);
            }
            let hash = (hash ^ hash >> 33) as u32;
            let (mark, mut group) = ((hash & 0x7F) as u8, hash >> 7);
            for _ in 0..groups.min(64) {
                let at = first + GROUP * (group & (groups - 1)) as usize;
                let marks: [u8; 16] = read(at);
                for n in (0..16).filter(|&n| marks[n] == mark) {
                    let record = at + 0x10 + 0x18 * n;
                    if read::<u64>(record) == key {
                        return Some(read(record + 8));
                    }
                }
                if marks.contains(&0x80) {
                    return None;
                }
                group = group.wrapping_add(1);
            }
            None
        }
    }

    /// How many stand in a line, [`MOST_IN_LINE`] at the most.
    unsafe fn line(self, line: usize) -> u32 {
        // SAFETY: by contract, under the lines' lock.
        unsafe {
            let mut next: u16 = self.get(jobs::LINES + 4 * line);
            let mut many = 0;
            while next != 0 && many < MOST_IN_LINE {
                many += 1;
                let Some(piece) = self.of(PIECES, POOL_OF_PIECES, next.into(), 16) else { break };
                next = read(piece + 2);
            }
            many
        }
    }

    /// The jobs of a list.
    unsafe fn jobs(self, list: usize) -> Vec<usize> {
        // SAFETY: by contract, under the jobs' lock.
        unsafe {
            let mut all = Vec::new();
            let mut job: usize = self.get(list);
            while job != 0 && all.len() < JOBS {
                all.push(job);
                job = read(job);
            }
            all
        }
    }

    /// What a job reads: textures, and the levels they are to have.
    unsafe fn entries(self, job: usize) -> Vec<(Texture, u8)> {
        // SAFETY: by contract, under the jobs' lock.
        unsafe {
            let (ring, [mut at, end]): (usize, [u32; 2]) = (read(job + 0x60), read(job + 0x68));
            if ring == 0 {
                return Vec::new();
            }
            let (entries, all): (usize, u32) = (read(ring), read(ring + 0x10));
            let mut found = Vec::new();
            while at != end && at < all && found.len() < all as usize {
                let entry: u64 = read(entries + 16 * at as usize);
                found.extend(self.texture((entry & TEXTURE) as usize).map(|texture| (texture, (entry >> 61) as u8)));
                at = if at + 1 == all { 0 } else { at + 1 };
            }
            found
        }
    }
}

const GROUP: usize = 0x190;
const JOBS: usize = 64;
const MOST_OF_ONE: usize = 512;
const MOST_IN_LINE: u32 = 2000;

// ---- What is followed ------------------------------------------------------------------------------------------------------------------------

/// A row for whatever took so many milliseconds.
const WORTH: u32 = 150;
/// So many textures are followed at the most, and so many of them looked at in one frame.
const MOST: usize = 8192;
const A_FRAME: usize = 256;
/// Microseconds in one frame for finding what is new in view, and for looking its textures up.
const TO_FIND: u128 = 300;
const TO_LOOK_UP: u128 = 500;
/// So many requests wait to be looked up at the most.
const REQUESTS: usize = 8192;
/// What was looked up is looked up again after so many milliseconds, or up to a second more, and so many are remembered.
const AGAIN: u32 = 8000;
const KNOWN: usize = 1 << 15;
/// So long after it was wanted a texture's step is what the title has made of it.
const SETTLED: u32 = 250;
/// Those that took up to so many milliseconds, by how long.
const LATE: [u32; 6] = [50, 100, 250, 500, 1000, 2000];

/// What a texture is on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct On {
    object: u32,
    kind: u8,
    model: u32,
    place: [f32; 3],
    away: f32,
    size: f32,
    /// The kind of the view it is in, with 100 more in the player's own; [`APART`]: none.
    view: u8,
}

const APART: u8 = 200;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Late {
    /// This one, and no other of the same texture ([`State::turns`]).
    id: u32,
    piece: u16,
    path: u32,
    all: u8,
    had: u8,
    levels: u8,
    /// When it was asked for, by whomever, and by the title for something in view.
    asked: u32,
    seen: Option<(u32, On)>,
    /// When a job took it, and when that one began to be read.
    taken: Option<u32>,
    begun: Option<u32>,
    /// It is to be finer still, since then.
    then: Option<(u8, u32)>,
}

/// A request that was seen, until its textures are looked up.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wanted {
    step: u8,
    /// Ours, for what is not in view.
    ahead: bool,
    at: u32,
    on: On,
}

/// What the player wants to be written down, before its textures are looked up.
struct Picture {
    name: String,
    camera: [f32; 3],
    view: String,
    records: u32,
    /// Numbers with their steps, and what they are on.
    wanted: Vec<(u32, On)>,
    us: u128,
}

/// Where the time went, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Took {
    all: u32,
    line: u32,
    begin: u32,
    read: u32,
}

impl Late {
    /// For whoever has seen it since then, if anybody has. Nothing is known of one that no job was seen to take: that is only `all`.
    fn took(&self, now: u32) -> Option<Took> {
        let (seen, _) = self.seen?;
        let all = now.saturating_sub(seen);
        let Some(taken) = self.taken else { return Some(Took { all, ..Took::default() }) };
        let (taken, begun) = (taken.max(seen), self.begun.unwrap_or(now).max(taken).max(seen));
        Some(Took { all, line: taken - seen, begin: begun - taken, read: now.saturating_sub(begun) })
    }
}

/// One the title has made.
struct Job {
    at: usize,
    textures: Vec<Texture>,
    made: u32,
    begun: Option<u32>,
}

/// What happened since the last line of the log, and in the last second.
#[derive(Clone, Debug, Default, PartialEq)]
struct Told {
    /// Of what is in view: textures that were asked for, and those that were as fine already.
    asked: u32,
    there: u32,
    /// Those that came, by [`LATE`] and more: nothing was there, and something coarser was.
    came: [[u32; 7]; 2],
    /// Where the time of those over the second of [`LATE`] went.
    took: [u64; 4],
    longest: u32,
    gone: u32,
    /// Those that were there before anything in view wanted them.
    before: u32,
    /// Not looked up: there were too many, or a set got no number.
    missed: u32,
    /// Requests in view that were passed, and frames that had no time for all of them.
    looked: u32,
    cut: u32,
    /// Of them those that asked for something: by numbers, and for sets. (Never any of one kind: its lists are empty when they are looked at.)
    full: [u32; 2],
    /// Microseconds this took.
    spent: f64,
    frames: u32,
}

impl Told {
    fn count(&mut self, had: u8, took: Took) {
        let n = LATE.iter().position(|&most| took.all <= most).unwrap_or(LATE.len());
        self.came[usize::from(had != 0)][n] += 1;
        if took.all > LATE[1] {
            for (sum, part) in self.took.iter_mut().zip([took.line, took.begin, took.read, took.all.saturating_sub(took.line + took.begin + took.read)]) {
                *sum += u64::from(part);
            }
        }
        self.longest = self.longest.max(took.all);
    }

    fn all(&self, had: usize) -> u32 {
        self.came[had].iter().sum()
    }
}

/// A second of play.
#[derive(Clone, Copy, Debug, Default)]
struct Second {
    since: u32,
    frames: u32,
    last: u32,
    longest: u32,
    jobs: u32,
    taken: u32,
}

struct State {
    begun: Instant,
    waiting: HashMap<Texture, Late>,
    turns: VecDeque<(Texture, u32)>,
    ids: u32,
    jobs: Vec<Job>,
    /// Those whose job is over and that are not shown yet.
    landing: Vec<Texture>,
    /// Requests by the title's numbers, and by the keys of its sets.
    asks: VecDeque<(u32, Wanted)>,
    sets: Vec<(u64, Wanted)>,
    /// What was looked up, and when.
    known: Vec<(u32, u32)>,
    picture: Option<Picture>,
    /// The views that are written down.
    views: HashSet<u32>,
    /// The object of each number, and one more (0: nobody knows).
    whose: Vec<u32>,
    told: Told,
    second: Second,
    of_the_second: Told,
    /// The room there is, as a part of a row.
    room: String,
    /// Microseconds of this frame, and those of them that went for finding what is new, in all views together.
    spent: f32,
    finding: u128,
    rows: Sender<String>,
}

fn number(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn place(at: [f32; 3]) -> String {
    let [x, y, z] = at.map(number);
    format!("[{x:.1},{y:.1},{z:.1}]")
}

impl On {
    fn row(&self) -> String {
        format!("\"o\":{},\"kind\":{},\"model\":{},\"at\":{},\"d\":{:.1},\"size\":{:.1},\"v\":{}", self.object, self.kind, self.model, place(self.place), number(self.away), number(self.size), self.view)
    }

    /// How large it is in the picture, as far as it matters who is larger.
    fn large(&self) -> f32 {
        number(self.size / self.away.max(1.0))
    }
}

impl State {
    fn new(rows: Sender<String>) -> State {
        State {
            begun: Instant::now(),
            waiting: HashMap::new(),
            turns: VecDeque::new(),
            ids: 0,
            jobs: Vec::new(),
            landing: Vec::new(),
            asks: VecDeque::new(),
            sets: Vec::new(),
            known: vec![(0, 0); KNOWN],
            picture: None,
            views: HashSet::new(),
            whose: vec![0; 1 << 16],
            told: Told::default(),
            second: Second::default(),
            of_the_second: Told::default(),
            room: String::new(),
            spent: 0.0,
            finding: 0,
            rows,
        }
    }

    fn clock(&self) -> u32 {
        self.begun.elapsed().as_millis() as u32
    }

    fn row(&self, row: String) {
        let _ = self.rows.send(row);
    }

    fn both(&mut self, tell: impl Fn(&mut Told)) {
        tell(&mut self.told);
        tell(&mut self.of_the_second);
    }

    /// Whether nobody has looked this request up a moment ago.
    fn is_new(&mut self, what: u64, now: u32) -> bool {
        let (known, mark) = (&mut self.known[what as usize % KNOWN], (what >> 32) as u32 | 1);
        if known.0 == mark && now.saturating_sub(known.1) < AGAIN + (mark >> 1) % 1024 {
            return false;
        }
        *known = (mark, now);
        true
    }

    /// One of the requests in the list of a view: for textures by their numbers, or for sets of them.
    ///
    /// # Safety
    /// The title is about to read it, and its objects are at rest.
    unsafe fn finds(&mut self, image: Image, item: usize, sets: bool, (camera, view): ([f32; 3], u8), now: u32) {
        // SAFETY: by contract: how many, and where.
        unsafe {
            let (many, first): (u32, usize) = if sets { (read(item + around::SETS), read(item + 0x20)) } else { (read(item + around::TEXTURES), read(item + 8)) };
            let (number, step): (u32, u8) = (read(item + 0x70), read(item + 0x7A));
            let all = 0..if first == 0 { 0 } else { many.min(256) as usize };
            if all.is_empty() {
                return;
            }
            self.both(|told| told.full[usize::from(sets)] += 1);
            let of = |n: usize| -> (u64, u8) { if sets { (read(first + 0x40 * n + 0x30), read(first + 0x40 * n + 0x3C)) } else { ((read::<u32>(first + 4 * n) & NUMBER).into(), step) } };
            if !self.is_new(all.clone().map(of).fold(number.into(), mixed), now) {
                return;
            }
            let Some(object) = object(image.0 + around::OBJECTS, number) else { return };
            let on = On { view, ..on_from(object, number, camera) };
            for (what, step) in all.map(of) {
                let wanted = Wanted { step, ahead: false, at: now, on };
                if sets { self.sets.push((what, wanted)) } else { self.asks.push_back((what as u32, wanted)) }
            }
        }
    }

    /// The sets that have their numbers by now.
    ///
    /// # Safety
    /// The title's requests are at rest.
    unsafe fn number_sets(&mut self, image: Image, now: u32) {
        let mut missed = 0;
        for (key, wanted) in std::mem::take(&mut self.sets) {
            // SAFETY: by contract.
            match unsafe { image.request(TABLES[1], key) }.map(|number| number & NUMBER) {
                Some(number) if number != 0 => self.asks.push_back((number, wanted)),
                _ if now.saturating_sub(wanted.at) < SETTLED => self.sets.push((key, wanted)),
                _ => missed += 1,
            }
        }
        self.both(|told| told.missed += missed);
    }

    /// Looks up the textures of what was asked for.
    ///
    /// # Safety
    /// The lines' lock is held.
    unsafe fn look_up(&mut self, image: Image) {
        let (began, now, mut pieces, mut later) = (Instant::now(), self.clock(), Vec::new(), Vec::new());
        for n in 1.. {
            let Some((node, wanted)) = self.asks.pop_front() else { break };
            if wanted.step >= NOBODY {
                continue;
            }
            if let Some(whose) = self.whose.get_mut(node as usize) {
                *whose = wanted.on.object.wrapping_add(1);
            }
            // SAFETY: by contract.
            unsafe {
                image.pieces(node, &mut pieces);
                // (Only what somebody wants has a file for certain, and the title tells the textures a little after the request.)
                pieces.retain(|piece| piece.wanted < NOBODY);
                if pieces.is_empty() && now.saturating_sub(wanted.at) < SETTLED {
                    later.push((node, wanted));
                }
                for &piece in &pieces {
                    let fine = image.fine(piece.texture);
                    self.ask(piece, image.path(piece.texture.file), fine, levels(wanted.step, fine.all), (!wanted.ahead).then_some(wanted.on), wanted.at);
                }
            }
            if n % 16 == 0 && began.elapsed().as_micros() > TO_LOOK_UP {
                break;
            }
        }
        self.asks.extend(later);
    }

    fn follow(&mut self, texture: Texture, late: Late) {
        if self.waiting.len() >= MOST {
            return self.both(|told| told.missed += 1);
        }
        self.ids = self.ids.wrapping_add(1);
        self.turns.push_back((texture, self.ids));
        self.waiting.insert(texture, Late { id: self.ids, ..late });
    }

    /// Somebody asks for a texture with so many levels: something in view (`on`), or we for what is around.
    fn ask(&mut self, piece: Piece, path: u32, fine: Fine, levels: u8, on: Option<On>, now: u32) {
        let seen = on.map(|on| (now, on));
        if on.is_some() {
            self.both(|told| {
                told.asked += 1;
                told.there += u32::from(fine.shown >= levels);
            });
        }
        if let Some(late) = self.waiting.get_mut(&piece.texture) {
            if late.seen.is_none() && seen.is_some() && levels > fine.shown {
                (late.seen, late.had) = (seen, fine.shown);
            }
            if levels > late.levels && late.then.is_none_or(|(most, _)| levels > most) {
                late.then = Some((levels, late.then.map_or(now, |(_, since)| since)));
            }
        } else if levels > fine.shown {
            // (One that is on its way already was in a job before anybody looked.)
            let on_its_way = (fine.coming >= levels).then_some(now);
            self.follow(piece.texture, Late { id: 0, piece: piece.number, path, all: fine.all, had: fine.shown, levels, asked: now, seen, taken: on_its_way, begun: on_its_way, then: None });
        }
    }

    /// A texture's job is over, or it is as fine as it was to be.
    fn comes(&mut self, texture: Texture, fine: Fine, now: u32) {
        let Some(late) = self.waiting.get_mut(&texture) else { return };
        let shown = fine.shown;
        if shown < late.levels {
            if fine.coming >= late.levels {
                // (It is all read, and shown in one of the next frames.)
                self.landing.push(texture);
            } else {
                // (A part of it: another job brings the rest.)
                (late.taken, late.begun) = (None, None);
            }
            return;
        }
        let late = *late;
        self.waiting.remove(&texture);
        match late.took(now) {
            Some(took) => {
                self.both(|told| told.count(late.had, took));
                if took.all >= WORTH {
                    self.row(said_of("late", texture, &late, took, now));
                }
            }
            None => self.both(|told| told.before += 1),
        }
        if let Some((levels, since)) = late.then.filter(|(levels, _)| *levels > shown) {
            let seen = late.seen.map(|(_, on)| (since, on));
            self.follow(texture, Late { had: shown, levels, asked: since, seen, taken: None, begun: None, then: None, ..late });
        }
    }

    /// Nobody wants it any more.
    fn goes(&mut self, texture: Texture, now: u32) {
        let Some(late) = self.waiting.remove(&texture) else { return };
        let Some(took) = late.took(now) else { return };
        if took.all >= WORTH {
            self.both(|told| told.gone += 1);
            self.row(said_of("gone", texture, &late, took, now));
        }
    }

    /// Looks at a few of those that are followed: whether they came some other way, or nobody wants them.
    fn look_after(&mut self, image: Image, now: u32) {
        for _ in 0..self.turns.len().min(A_FRAME) {
            let Some((texture, id)) = self.turns.pop_front() else { return };
            let Some(late) = self.waiting.get(&texture).copied().filter(|late| late.id == id) else { continue };
            let settled = now.saturating_sub(late.asked) >= SETTLED;
            // SAFETY: the title's image ([`install`]).
            let Some((piece, fine)) = (unsafe { image.still(late.piece, texture) }) else {
                // (What was asked for in this frame is wanted in the next one.)
                if settled { self.goes(texture, now) } else { self.turns.push_back((texture, id)) }
                continue;
            };
            let wanted = levels(piece.wanted, fine.all);
            if fine.shown >= late.levels {
                self.comes(texture, fine, now);
            } else if settled && wanted <= fine.shown {
                self.goes(texture, now);
            } else {
                if settled && wanted < late.levels {
                    // (The title's rule for a fast drive, or for a full pool: it will not come any finer.)
                    if let Some(late) = self.waiting.get_mut(&texture) {
                        (late.levels, late.then) = (wanted, None);
                    }
                }
                self.turns.push_back((texture, id));
            }
        }
    }

    /// Where the jobs are now.
    ///
    /// # Safety
    /// The jobs' lock is held.
    unsafe fn follow_jobs(&mut self, image: Image, now: u32) {
        // SAFETY: by contract.
        let [to_begin, reading] = [jobs::TO_BEGIN, jobs::READING].map(|list| unsafe { image.jobs(list) });
        let mut over = std::mem::take(&mut self.landing);
        let waiting = &mut self.waiting;
        self.jobs.retain_mut(|job| {
            if to_begin.contains(&job.at) {
                return true;
            }
            if job.begun.is_none() {
                job.begun = Some(now);
                for texture in &job.textures {
                    if let Some(late) = waiting.get_mut(texture).filter(|late| late.taken == Some(job.made)) {
                        late.begun = Some(now);
                    }
                }
            }
            if reading.contains(&job.at) {
                return true;
            }
            over.append(&mut job.textures);
            false
        });
        for texture in over {
            let Some(late) = self.waiting.get(&texture) else { continue };
            // SAFETY: as above.
            match unsafe { image.still(late.piece, texture) } {
                Some((_, fine)) => self.comes(texture, fine, now),
                None => self.goes(texture, now),
            }
        }
    }

    /// The title has made a job.
    fn made(&mut self, job: usize, entries: &[(Texture, u8)], now: u32) {
        // (One that is made again is over, whether or not we saw it.)
        self.jobs.retain(|old| old.at != job);
        let mut textures = Vec::new();
        for &(texture, to) in entries {
            if let Some(late) = self.waiting.get_mut(&texture).filter(|late| late.taken.is_none() && to > late.had) {
                late.taken = Some(now);
                textures.push(texture);
            }
        }
        self.second.jobs += 1;
        self.second.taken += entries.len() as u32;
        self.jobs.push(Job { at: job, textures, made: now, begun: None });
    }

    /// A frame is over, and now and then a second.
    ///
    /// # Safety
    /// The lines' lock is held.
    unsafe fn passes(&mut self, image: Image, now: u32) {
        self.told.spent += f64::from(std::mem::take(&mut self.spent));
        self.finding = 0;
        self.told.frames += 1;
        let second = &mut self.second;
        second.frames += 1;
        second.longest = second.longest.max(now.saturating_sub(second.last));
        second.last = now;
        if now.saturating_sub(second.since) < 1000 {
            return;
        }
        let second = std::mem::replace(second, Second { since: now, last: now, ..Second::default() });
        let told = std::mem::take(&mut self.of_the_second);
        let seen = self.waiting.values().filter(|late| late.seen.is_some()).count();
        // SAFETY: by contract, and two numbers of the title's.
        let (lines, [used, all]) = unsafe { ([0, 1, 2, 3].map(|line| image.line(line)), jobs::SLOTS.map(|at| image.get::<u32>(at))) };
        self.row(format!(
            "{{\"k\":\"sec\",\"t\":{now},\"ms\":{},\"frames\":{},\"longest\":{},\"asked\":{},\"there\":{},\"came\":{:?},\"took\":{:?},\"gone\":{},\"before\":{},\"missed\":{},\"looked\":{},\"full\":{:?},\"cut\":{},\"queue\":{},\"open\":{seen},\"ours\":{},\"jobs\":{},\"taken\":{},\"open_jobs\":{},\"lines\":{lines:?},\"places\":[{used},{all}]{}}}",
            now.saturating_sub(second.since),
            second.frames,
            second.longest,
            told.asked,
            told.there,
            told.came,
            told.took,
            told.gone,
            told.before,
            told.missed,
            told.looked,
            told.full,
            told.cut,
            self.asks.len() + self.sets.len(),
            self.waiting.len() - seen,
            second.jobs,
            second.taken,
            self.jobs.len(),
            self.room,
        ));
    }
}

// ---- In the title ----------------------------------------------------------------------------------------------------------------------------

static ON: AtomicBool = AtomicBool::new(false);
static TITLES_ASK: AtomicUsize = AtomicUsize::new(0);
static TITLES_VIEWS: AtomicUsize = AtomicUsize::new(0);
static STATE: Mutex<Option<State>> = Mutex::new(None);
/// The picture of what the player wants to be written down.
static SEE: Mutex<Option<String>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a request is for, before the title takes it.
struct Request {
    numbers: Vec<u32>,
}

/// # Safety
/// `item` is one of the title's, between its two functions.
unsafe fn numbers_of(item: usize) -> Request {
    // SAFETY: by contract: how many, and where.
    unsafe {
        let (many, list): (u32, usize) = (read(item + around::TEXTURES), read(item + 8));
        Request { numbers: if list == 0 { Vec::new() } else { (0..many.min(256) as usize).map(|n| read::<u32>(list + 4 * n) & NUMBER).collect() } }
    }
}

/// The numbers and steps the title has made of a request.
///
/// # Safety
/// As [`numbers_of`], after the title's function.
unsafe fn steps_of(image: Image, item: usize, request: Request) -> Vec<(u32, u8)> {
    // SAFETY: by contract: the sets stand there until whoever began the item gives it back.
    unsafe {
        let step: u8 = read(item + 0x7A);
        let mut all: Vec<_> = request.numbers.into_iter().map(|number| (number, step)).collect();
        let (many, sets): (u32, usize) = (read(item + around::SETS), read(item + 0x20));
        if sets != 0 {
            for set in (0..many.min(256) as usize).map(|n| sets + 0x40 * n) {
                all.extend(image.request(TABLES[1], read(set + 0x30)).map(|number| (number & NUMBER, read::<u8>(set + 0x3C))));
            }
        }
        all
    }
}

/// What a request is on, and how far that is from the view's camera.
///
/// # Safety
/// As [`numbers_of`], and `view` is one of the title's.
unsafe fn on(image: Image, number: u32, view: usize) -> Option<On> {
    // SAFETY: by contract.
    unsafe { Some(on_from(object(image.0 + around::OBJECTS, number)?, number, read(view + around::CAMERA))) }
}

/// # Safety
/// `object` is one of the title's.
unsafe fn on_from(object: usize, number: u32, camera: [f32; 3]) -> On {
    // SAFETY: by contract.
    unsafe {
        let place = place_of(object);
        let model = around::models::model_of(object).map_or(0, |(model, _)| model);
        On { object: number, kind: read(object + 0x30), model, place, away: around::apart(place, camera), size: read(object + super::SIZE), view: APART }
    }
}

extern "system" fn ask(item: usize, view: usize) {
    // SAFETY: the function this stands before ([`install`]), with its caller's arguments, on its caller's thread.
    unsafe {
        let titles: extern "system" fn(usize, usize) = std::mem::transmute(TITLES_ASK.load(Acquire));
        let began = Instant::now();
        let request = numbers_of(item);
        let before = began.elapsed();
        titles(item, view);
        let began = Instant::now();
        asked(Image(BASE.load(Relaxed)), item, view, request, IS_AHEAD.load(Relaxed));
        if let Some(state) = state().as_mut() {
            state.spent += (before + began.elapsed()).as_nanos() as f32 / 1e3;
        }
    }
}

/// # Safety
/// As [`steps_of`] and [`on`].
unsafe fn asked(image: Image, item: usize, view: usize, request: Request, ahead: bool) {
    let mut state = state();
    let Some(state) = state.as_mut() else { return };
    if state.asks.len() >= REQUESTS {
        return state.both(|told| told.missed += 1);
    }
    // SAFETY: by contract.
    unsafe {
        let (number, now): (u32, u32) = (read(item + 0x70), state.clock());
        let steps = steps_of(image, item, request);
        if !state.is_new(steps.iter().map(|&(node, step)| (node.into(), step)).fold(u64::from(number) | u64::from(ahead) << 32, mixed), now) {
            return;
        }
        let Some(on) = on(image, number, view) else { return };
        state.asks.extend(steps.into_iter().map(|(node, step)| (node, Wanted { step, ahead, at: now, on })));
    }
}

/// One number for a request, with one more of what it asks for.
fn mixed(so_far: u64, (what, step): (u64, u8)) -> u64 {
    let mixed = (so_far.rotate_left(23) ^ what ^ u64::from(step) << 56).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    mixed ^ mixed >> 29
}

extern "system" fn views(number: u32, list: usize) {
    // SAFETY: the function this stands before ([`install`]), with its caller's arguments, on its caller's thread.
    unsafe {
        in_view(Image(BASE.load(Relaxed)), number, list);
        let titles: extern "system" fn(u32, usize) = std::mem::transmute(TITLES_VIEWS.load(Acquire));
        titles(number, list);
    }
}

/// Finds what is new in one of the player's views, or has another step.
///
/// # Safety
/// `list` is that of a view's requests by numbers, and the title is about to go through it: whatever searched for the view's objects has filled its other
/// lists, too, and all of them lead to the same requests.
unsafe fn in_view(image: Image, number: u32, list: usize) {
    // SAFETY: by contract; the player's view is there as long as its address stands there.
    unsafe {
        let (players, view): (usize, usize) = (image.get(around::VIEW), list - OF_NUMBERS);
        if players == 0 {
            return;
        }
        let camera: [f32; 3] = read(players + around::CAMERA);
        let away = around::apart(read(view + around::CAMERA), camera);
        let kind = read::<u8>(view + KIND) % 100 + if view == players { 100 } else { 0 };
        let mut state = state();
        let Some(state) = state.as_mut() else { return };
        if state.views.len() < 256 && state.views.insert(number) {
            let (what, more): ([u8; 0x18], [u32; 4]) = (read(view + 0x38), read(view + 0xC40));
            state.row(format!("{{\"k\":\"view\",\"t\":{},\"number\":{number},\"v\":{kind},\"away\":{:.1},\"what\":{what:?},\"more\":{more:?}}}", state.clock(), self::number(away)));
        }
        if view != players && !(away <= AS_ONE) {
            return;
        }
        if state.finding > TO_FIND {
            return state.both(|told| told.cut += 1);
        }
        let (began, now) = (Instant::now(), state.clock());
        let (before, mut looked) = (state.finding, 0);
        'all: for (list, sets) in std::iter::once((list, false)).chain((0..10).map(|n| (view + OF_SETS + A_LIST * n, true))) {
            let (many, items): (u32, usize) = (read(list + around::TEXTURES), read(list + 8));
            for n in 0..if items == 0 { 0 } else { many as usize } {
                let item: usize = read(items + 8 * n);
                if item != 0 {
                    state.finds(image, item, sets, (camera, kind), now);
                }
                looked += 1;
                // (What is left stands in the next frame's lists, and this frame's is passed over there.)
                if looked % 64 == 0 && (before + began.elapsed().as_micros() > TO_FIND || state.asks.len() + state.sets.len() >= REQUESTS) {
                    state.both(|told| told.cut += 1);
                    break 'all;
                }
            }
        }
        state.both(|told| told.looked += looked);
        state.finding += began.elapsed().as_micros();
        state.spent += began.elapsed().as_nanos() as f32 / 1e3;
    }
}

/// The title is about to make a job.
///
/// # Safety
/// The title is mapped at `base`, and the locks of its lines and jobs are held. This and [`after_a_job`].
pub(super) unsafe fn before_a_job(base: usize) {
    if !ON.load(Relaxed) {
        return;
    }
    let mut state = state();
    let Some(state) = state.as_mut() else { return };
    let began = Instant::now();
    let now = state.clock();
    // SAFETY: by contract.
    unsafe {
        state.look_up(Image(base));
        state.follow_jobs(Image(base), now);
    }
    state.spent += began.elapsed().as_nanos() as f32 / 1e3;
}

/// # Safety
/// As [`before_a_job`].
pub(super) unsafe fn after_a_job(base: usize, new: Option<usize>) {
    if !ON.load(Relaxed) {
        return;
    }
    let mut state = state();
    let Some(state) = state.as_mut() else { return };
    let (image, began, now) = (Image(base), Instant::now(), state.clock());
    // SAFETY: by contract.
    unsafe {
        if let Some(job) = new {
            state.made(job, &image.entries(job), now);
        }
        state.look_after(image, now);
        if let Some(picture) = state.picture.take() {
            state.shows(image, picture);
        }
        state.spent += began.elapsed().as_nanos() as f32 / 1e3;
        state.passes(image, now);
    }
}

/// A frame of the title's, and the room there is in it. Its records are at rest.
///
/// # Safety
/// The title is mapped at `base`, and this is the thread its records belong to.
pub(super) unsafe fn turn(base: usize, now: &Now, share: f32, more: u32, speed: f32) {
    if !ON.load(Relaxed) {
        return;
    }
    let see = SEE.lock().unwrap_or_else(PoisonError::into_inner).take();
    let mut state = state();
    let Some(state) = state.as_mut() else { return };
    let mib = |bytes: Option<i64>| bytes.map_or(-1, |bytes| bytes >> 20);
    let image = Image(base);
    // SAFETY: by contract: the view is there as long as its address stands there.
    let camera = unsafe {
        let view: usize = image.get(around::VIEW);
        if view == 0 { [0.0; 3] } else { read(view + around::CAMERA) }
    };
    state.room = format!(
        ",\"at\":{},\"speed\":{:.1},\"pool\":{},\"records\":{},\"counts\":[{:.2},{:.2}],\"look\":{:.0},\"behind\":[{:.0},{:.0}],\"waits\":[{},{}],\"card\":{},\"seen\":{},\"memory\":{},\"drawn\":{:.2},\"share\":{share:.2},\"kept\":{more}",
        place(camera),
        number(speed),
        now.pool >> 20,
        now.records,
        now.full[0],
        now.full[1],
        now.look,
        now.behind[0],
        now.behind[1],
        now.room.waits,
        now.room.world,
        mib(now.room.card),
        mib(now.room.seen),
        mib(now.room.memory.map(|bytes| bytes.min(i64::MAX as u64) as i64)),
        now.room.drawn,
    );
    // SAFETY: by contract.
    unsafe {
        state.number_sets(image, state.clock());
        if let Some(picture) = see {
            state.picture = state.sees(image, &picture);
        }
    }
}

/// The row of one that is over.
fn said_of(kind: &str, texture: Texture, late: &Late, took: Took, now: u32) -> String {
    format!(
        "{{\"k\":\"{kind}\",\"t\":{now},\"f\":\"{:08x}\",\"i\":{},\"had\":{},\"to\":{},\"all\":{},\"ms\":{},\"line\":{},\"begin\":{},\"read\":{},\"known\":{},\"ours\":{},{}}}",
        late.path,
        texture.index,
        late.had,
        late.levels,
        late.all,
        took.all,
        took.line,
        took.begin,
        took.read,
        late.taken.is_some(),
        late.seen.map_or(0, |(seen, _)| seen.saturating_sub(late.asked)),
        late.seen.map(|(_, on)| on).unwrap_or_default().row(),
    )
}

/// So many rows of a picture at the most: textures that are not there yet, and those the title wants no finer.
const ROWS: [usize; 2] = [3000, 1500];
/// A record of something in view is no older than this, in milliseconds.
const IN_VIEW: u16 = 200;

impl State {
    /// Everything that is asked for in view, for a picture of it.
    ///
    /// # Safety
    /// As [`turn`].
    unsafe fn sees(&self, image: Image, name: &str) -> Option<Picture> {
        let began = Instant::now();
        // SAFETY: by contract.
        unsafe {
            let view: usize = image.get(around::VIEW);
            if view == 0 {
                return None;
            }
            let camera: [f32; 3] = read(view + around::CAMERA);
            let bytes: [u8; around::OF_A_VIEW] = read(view);
            let mut hex = String::with_capacity(2 * bytes.len());
            for byte in bytes {
                hex.push_str(&format!("{byte:02x}"));
            }
            let (mut records, mut numbers) = (0, HashSet::new());
            for table in TABLES {
                let (groups, first): (u32, usize) = (image.get(table), image.get(table + 8));
                for group in (0..if first == 0 { 0 } else { groups as usize }).map(|n| first + GROUP * n) {
                    let marks: [u8; 16] = read(group);
                    for record in (0..16).filter(|&n| marks[n] < 0x80).map(|n| group + 0x10 + 0x18 * n) {
                        let (number, [age, life]): (u32, [u16; 2]) = (read(record + 8), read(record + 0x14));
                        if age <= IN_VIEW && life != around::LIFE && (number >> 29) < NOBODY.into() {
                            records += 1;
                            numbers.insert(number);
                        }
                    }
                }
            }
            let on = |number: u32| {
                let whose = self.whose.get((number & NUMBER) as usize).copied().filter(|&whose| whose != 0)?.wrapping_sub(1);
                object(image.0 + around::OBJECTS, whose).map(|object| on_from(object, whose, camera))
            };
            let wanted = numbers.into_iter().map(|number| (number, on(number).unwrap_or_default())).collect();
            Some(Picture { name: name.replace(['\\', '"'], "/"), camera, view: hex, records, wanted, us: began.elapsed().as_micros() })
        }
    }

    /// Writes down all of a picture that is not as fine as it could be.
    ///
    /// # Safety
    /// The lines' lock is held.
    unsafe fn shows(&mut self, image: Image, picture: Picture) {
        let (began, now) = (Instant::now(), self.clock());
        let (mut wanted, mut pieces): (HashMap<Texture, (Piece, u8, On)>, _) = (HashMap::new(), Vec::new());
        for (number, on) in picture.wanted {
            let step = (number >> 29) as u8;
            // SAFETY: by contract.
            unsafe { image.pieces(number & NUMBER, &mut pieces) };
            for &piece in pieces.iter().filter(|piece| piece.wanted < NOBODY) {
                let entry = wanted.entry(piece.texture).or_insert((piece, step, on));
                if step > entry.1 || step == entry.1 && on.large() > entry.2.large() {
                    *entry = (piece, step, on);
                }
            }
        }
        let mut found: [Vec<(f32, String)>; 2] = [Vec::new(), Vec::new()];
        let (all, mut fine_ones) = (wanted.len(), 0);
        for (texture, (piece, step, on)) in wanted {
            // SAFETY: by contract.
            let (fine, path) = unsafe { (image.fine(texture), image.path(texture.file)) };
            let to = levels(step, fine.all);
            if fine.shown >= fine.all {
                fine_ones += 1;
                continue;
            }
            let late = self.waiting.get(&texture);
            let row = format!(
                "{{\"k\":\"in\",\"t\":{now},\"f\":\"{path:08x}\",\"i\":{},\"to\":{to},\"shown\":{},\"coming\":{},\"all\":{},\"wanted\":{},\"given\":{},\"line\":{},\"since\":{},\"taken\":{},\"begun\":{},{}}}",
                texture.index,
                fine.shown,
                fine.coming,
                fine.all,
                piece.wanted,
                piece.given,
                piece.line,
                late.map_or(-1, |late| i64::from(now.saturating_sub(late.asked))),
                late.and_then(|late| late.taken).map_or(-1, |at| i64::from(now.saturating_sub(at))),
                late.and_then(|late| late.begun).map_or(-1, |at| i64::from(now.saturating_sub(at))),
                on.row(),
            );
            found[usize::from(fine.shown >= to)].push((on.large(), row));
        }
        let [behind, coarse] = [found[0].len(), found[1].len()];
        let us = picture.us + began.elapsed().as_micros();
        self.row(format!(
            "{{\"k\":\"see\",\"t\":{now},\"picture\":\"{}\",\"camera\":{},\"records\":{},\"textures\":{all},\"finest\":{fine_ones},\"behind\":{behind},\"coarse\":{coarse}{},\"us\":{us},\"view\":\"{}\"}}",
            picture.name,
            place(picture.camera),
            picture.records,
            self.room.replacen("\"at\"", "\"from\"", 1),
            picture.view,
        ));
        for (rows, most) in found.iter_mut().zip(ROWS) {
            rows.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            for (_, row) in rows.drain(..).take(most) {
                self.row(row);
            }
        }
        tracing::info!("textures late: written down for {}: {all} textures in view, {fine_ones} as fine as they get, {behind} behind what the title wants, {coarse} coarser than they could be by its rules, in {us} us", picture.name);
    }
}

/// What is in view now is to be written down, for the picture of this name. Whether anything will be.
pub fn see(picture: &str) -> bool {
    let on = ON.load(Relaxed);
    if on {
        *SEE.lock().unwrap_or_else(PoisonError::into_inner) = Some(picture.to_owned());
    }
    on
}

// ---- The file --------------------------------------------------------------------------------------------------------------------------------

/// The file gets no larger than this; what the player asks for is written all the same.
const LARGEST: u64 = 96 << 20;

/// The one before stays beside the new one.
fn make_room(path: &Path) {
    if path.exists() {
        let _ = std::fs::rename(path, path.with_extension("onceki.jsonl"));
    }
}

fn write(path: &Path, rows: &Receiver<String>) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    make_room(path);
    let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let (mut written, mut flushed) = (0, Instant::now());
    loop {
        match rows.recv_timeout(Duration::from_secs(1)) {
            Ok(row) => {
                if written < LARGEST || row.starts_with("{\"k\":\"see\"") || row.starts_with("{\"k\":\"in\"") {
                    written += row.len() as u64 + 1;
                    writeln!(file, "{row}")?;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return file.flush(),
        }
        if flushed.elapsed() >= Duration::from_secs(1) {
            file.flush()?;
            flushed = Instant::now();
        }
    }
}

/// The file that is asked for.
pub(super) fn file() -> Option<PathBuf> {
    std::env::var_os(RECORD).filter(|path| !path.is_empty()).map(PathBuf::from)
}

/// From now on everything is written to `path`.
///
/// # Safety
/// `base` is the image of the build, nothing of it runs yet, [`BASE`] is set, [`super::jobs`] and [`super::look`] are in place, and [`around`] has compared
/// what it calls.
pub(super) unsafe fn install(base: usize, path: PathBuf) -> Result<(), String> {
    // SAFETY: whole instructions at the beginning of a function with two arguments, compared there; nothing jumps back into them.
    for (rva, ours, titles) in [(around::ASK, ask as *const () as usize, &TITLES_ASK), (VIEWS, views as *const () as usize, &TITLES_VIEWS)] {
        unsafe { crate::detour(base + rva, &BEGINS, &[], ours, titles) }.map_err(|e| format!("title+{rva:#x}: {e}"))?;
    }
    let (rows, theirs) = channel();
    let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis());
    let _ = rows.send(format!("{{\"k\":\"begin\",\"version\":1,\"unix_ms\":{since},\"worth\":{WORTH},\"came\":{LATE:?}}}"));
    let work = move || {
        if let Err(why) = write(&path, &theirs) {
            tracing::warn!("textures late: {}: {why}", path.display());
            ON.store(false, Relaxed);
        }
    };
    std::thread::Builder::new().name("texture-record".into()).spawn(work).map_err(|e| e.to_string())?;
    *state() = Some(State::new(rows));
    ON.store(true, Release);
    Ok(())
}

/// How it went since the last line, for the log.
pub(super) fn line() -> Option<String> {
    if !ON.load(Relaxed) {
        return None;
    }
    let mut state = state();
    let state = state.as_mut()?;
    let told = std::mem::take(&mut state.told);
    (told.frames > 0).then(|| said(&told, state.waiting.len()))
}

fn said(told: &Told, open: usize) -> String {
    let came = |n: usize| {
        let all = told.all(n);
        let within = |most: usize| 100.0 * told.came[n][..=most].iter().sum::<u32>() as f64 / f64::from(all.max(1));
        format!("{all} ({:.0} % within 0.1 s, {:.0} % within 0.25, {:.0} % within 1, {} after more than 2)", within(1), within(2), within(4), told.came[n][6])
    };
    let sum = told.took.iter().sum::<u64>().max(1) as f64;
    let [line, begin, read, unknown] = told.took.map(|part| 100.0 * part as f64 / sum);
    format!(
        "textures late: of {} asked for by what is in view {} were as fine already; of those that had nothing came {}, of those that were coarser {}; \
         the late ones waited {line:.0} % of it in the line, {begin:.0} % for their job to begin, {read:.0} % for its reads, {unknown:.0} % nobody knows where; {} ms at the most; \
         {} were gone before they came, {} were there before they were in view, {open} on their way; {:.0} requests in view a frame ({} by number, {} for sets in all), {} frames had no time for all, {} were not looked up; {:.0} us of this a frame",
        told.asked,
        told.there,
        came(0),
        came(1),
        told.longest,
        told.gone,
        told.before,
        f64::from(told.looked) / f64::from(told.frames),
        told.full[0],
        told.full[1],
        told.cut,
        told.missed,
        told.spent / f64::from(told.frames),
    )
}

#[cfg(test)]
#[path = "late_tests.rs"]
mod tests;
