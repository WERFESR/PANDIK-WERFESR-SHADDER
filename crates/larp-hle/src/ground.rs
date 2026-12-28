//! The ground: its tiles are drawn again once their textures are there, and stay sharp for longer.
//!
//! The engine does not draw the ground from its textures. It draws square tiles of it into a cache of its own first and shows those. A tile is drawn
//! when it gets its place, and once more whenever the engine finds that a texture in it has more levels than before (`+0x13bd300`, which marks the
//! tiles at `+0x552f903`). On the console a level the engine counts is in memory, so that is enough. Here it goes to the card first, and finer levels
//! are spread over the frames so that none takes too long: at the moment the engine marks the tile, the card has the coarse levels still. The tile is
//! drawn anew with those, the engine never asks again, and the ground stays blurred although the sharp texture is there a few frames later: patches
//! that look like 240p, above all after a fast drive.
//!
//! So a tile is drawn again a few times after each time the engine had it drawn ([`AFTER`]), only where textures came to the card since, only while it
//! is looked at, and only with places in the frame that no other tile wants. The engine's own mark does it: a tile with it is drawn into the place it
//! has.
//!
//! The cache is small too (16 x 16 tiles by itself), and from half full on the engine draws all ground more than a level coarser, so that it does not
//! overflow. The setting `ground_cache` is its size; with the largest one, 32 x 32, there is room, and [`EASED`] lets it blur later and less.
//!
//! All of it with `LARP_FAST_TEXTURES=1` alone (`larp_gpu::fast_textures`); then `LARP_GROUND_AGAIN=0` leaves that to the engine and
//! `LARP_GROUND_BLUR=1` keeps the engine's own blurring. The native version does the same by itself (`native/crates/tequila-pc/src/engine/ground.rs`),
//! where the places in the engine are explained too.
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

use larp_game::hooks::Function;

/// The one build of the game these places are of (how its `blake3` begins).
const BUILD: &str = "b99f876b74d4a77f";

/// Queues the tiles that carry the mark. (Once a frame, after those that were asked for got their places and before 25 at most are taken to draw.)
const QUEUES: Function = Function {
    rva: 0x054E_1B40,
    entry: &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20],
    rip_relative: &[],
};
/// The cache: where its columns are, how many, how many tiles each has.
const COLUMNS: usize = 0x087A_1150;
const ACROSS: usize = 0x087A_1158;
const DOWN: usize = 0x087A_115C;
/// How many tiles wait to be drawn.
const QUEUED: usize = 0x087B_09B4;
/// How much coarser the ground is drawn: with an empty cache, with a full one, and by how much it counts as fuller than it is; and what is in force.
const BLUR: [usize; 3] = [0x087B_3308, 0x087B_330C, 0x087B_3310];
const BLURRED: usize = 0x087B_6614;

/// A tile: its place in the world, its level (nought: the finest), for how many frames nobody looked at it, and the mark.
const TILE: usize = 0x38;
const X: usize = 0x08;
const Y: usize = 0x0C;
const LEVEL: usize = 0x10;
const UNSEEN: usize = 0x24;
const MARK: usize = 0x34;
const NONE: u32 = u32::MAX;

/// The most tiles the engine has room to speak of, and how many it draws in a frame.
const MOST: usize = 1024;
const DRAWN: usize = 25;
/// Of these so many at most are drawn again.
const AGAIN: usize = 10;
/// A tile counts as looked at for so many frames after it was. (Not every tile in the picture is reported in every frame.)
const LOOKED_AT: u32 = 20;
/// How long after a tile was drawn it is drawn the next time (ms); then the engine has to mark it anew. (Levels that are held for a later frame are
/// there within a second as a rule, those of a crowded moment within a few.)
const AFTER: [u32; 5] = [250, 600, 1_200, 3_000, 8_000];

/// The engine's numbers for its two larger caches, and what stands there instead with the largest: it was made for half as many tiles.
const OWN: [f32; 3] = [0.1, 1.8, 2.0];
const EASED: [f32; 3] = [0.1, 1.2, 1.0];

/// How often the log hears of it (ms).
const EVERY: u64 = 60_000;

static BASE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static BOOK: Mutex<Book> = Mutex::new(Book { tiles: Vec::new(), found: Vec::new(), first: 0, again: 0, most: 0, told: 0 });

/// What the engine says of one place of the cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tile {
    x: u32,
    y: u32,
    level: u8,
    unseen: u32,
    marked: bool,
}

impl Tile {
    fn empty(&self) -> bool {
        (self.x & self.y) == NONE || self.unseen == NONE
    }

    fn name(&self) -> (u32, u32, u8) {
        (self.x, self.y, self.level)
    }
}

/// What is known of the tile in a place: which it is, how often it was drawn again since the engine asked, when it is due next (ms), and what had come
/// when it was drawn.
#[derive(Clone, Copy, Default)]
struct Known {
    name: Option<(u32, u32, u8)>,
    times: u8,
    due: u64,
    came: u64,
}

#[derive(Default)]
struct Book {
    tiles: Vec<Known>,
    /// The places found due in this frame.
    found: Vec<(u8, u64, usize)>,
    /// Tiles the engine had drawn, those drawn again after that, and the most that were looked at at once.
    first: u64,
    again: u64,
    most: usize,
    /// When the log was told of them last (ms).
    told: u64,
}

impl Book {
    /// The places whose tiles are to be drawn again, with `queued` tiles waiting from before, at `now` (ms), when `came` textures had come.
    fn turn(&mut self, tiles: &[Tile], queued: usize, now: u64, came: u64) -> &[(u8, u64, usize)] {
        if self.tiles.len() != tiles.len() {
            // (Another cache.)
            self.tiles.clear();
            self.tiles.resize(tiles.len(), Known::default());
        }
        self.found.clear();
        let (mut new, mut looked_at) = (0, 0);
        for (place, (tile, known)) in tiles.iter().zip(&mut self.tiles).enumerate() {
            if tile.empty() {
                known.name = None;
                continue;
            }
            looked_at += usize::from(tile.unseen <= LOOKED_AT);
            if tile.marked || known.name != Some(tile.name()) {
                new += usize::from(tile.marked);
                *known = Known { name: Some(tile.name()), times: 0, due: now + u64::from(AFTER[0]), came };
            } else if known.due <= now && known.came != came && tile.unseen <= LOOKED_AT {
                self.found.push((known.times, known.due, place));
            }
        }
        self.first += new as u64;
        self.most = self.most.max(looked_at);
        let room = DRAWN.saturating_sub(queued + new).min(AGAIN);
        if self.found.len() > room {
            // (Those that waited least often first: they are the ones that may be blurred still.)
            self.found.sort_unstable();
            self.found.truncate(room);
        }
        for &(times, _, place) in &self.found {
            let known = &mut self.tiles[place];
            known.times = times.saturating_add(1);
            known.due = AFTER.get(usize::from(known.times)).map_or(u64::MAX, |&ms| now + u64::from(ms));
            known.came = came;
        }
        self.again += self.found.len() as u64;
        &self.found
    }
}

fn off(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| ["0", "off", "false", "no"].contains(&v.trim().to_ascii_lowercase().as_str()))
}

fn draws_again() -> bool {
    static YES: OnceLock<bool> = OnceLock::new();
    *YES.get_or_init(|| !off("LARP_GROUND_AGAIN"))
}

fn eases() -> bool {
    static YES: OnceLock<bool> = OnceLock::new();
    *YES.get_or_init(|| !std::env::var("LARP_GROUND_BLUR").is_ok_and(|v| v.trim() == "1"))
}

/// The engine's three numbers `now`, in a cache of `places` tiles: what to put there instead.
fn eased(now: [f32; 3], places: usize) -> Option<[f32; 3]> {
    (places == MOST && now == OWN).then_some(EASED)
}

/// # Safety
/// `at` is readable for `T`.
unsafe fn get<T: Copy>(at: usize) -> T {
    // SAFETY: by contract.
    unsafe { (at as *const T).read_unaligned() }
}

/// # Safety
/// The program lies at `base`, and this is the thread it keeps the cache on, in the middle of that.
unsafe fn frame(base: usize) {
    // SAFETY: by contract; the engine goes through the same columns right after this.
    unsafe {
        let columns: usize = get(base + COLUMNS);
        let (across, down) = (get::<u32>(base + ACROSS) as usize, get::<u32>(base + DOWN) as usize);
        let places = across.saturating_mul(down);
        if columns == 0 || places == 0 || places > MOST {
            return;
        }
        if eases() && let Some(new) = eased(BLUR.map(|at| get::<f32>(base + at)), places) {
            for (at, v) in BLUR.into_iter().zip(new) {
                ((base + at) as *mut f32).write_unaligned(v);
            }
            tracing::info!("the engine: the ground's cache has {across} x {down} tiles; it blurs the ground by {} levels at the most, not {}", new[1], OWN[1]);
        }
        if !draws_again() {
            return;
        }
        let at = |place: usize| get::<usize>(columns + 8 * (place / down)) + TILE * (place % down);
        let mut tiles = [Tile { x: NONE, y: NONE, level: 0, unseen: NONE, marked: false }; MOST];
        for (place, tile) in tiles[..places].iter_mut().enumerate() {
            let at = at(place);
            *tile = Tile { x: get(at + X), y: get(at + Y), level: get(at + LEVEL), unseen: get(at + UNSEEN), marked: get::<u8>(at + MARK) == 1 };
        }
        static BEGAN: OnceLock<Instant> = OnceLock::new();
        let now = BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u64;
        let queued = get::<u32>(base + QUEUED) as usize;
        let mut book = BOOK.lock().unwrap_or_else(PoisonError::into_inner);
        for &(.., place) in book.turn(&tiles[..places], queued, now, larp_gpu::textures_came()) {
            ((at(place) + MARK) as *mut u8).write(1);
        }
        if now - book.told >= EVERY {
            let (first, again, most) = (std::mem::take(&mut book.first), std::mem::take(&mut book.again), std::mem::take(&mut book.most));
            book.told = now;
            let blurred: f32 = get(base + BLURRED);
            tracing::info!(
                "the ground: {first} tiles drawn, {again} drawn again for textures that came later; {most} of {places} looked at at the most; \
                 blurred by {blurred:.2} levels now"
            );
        }
    }
}

extern "C" fn queues() {
    let base = BASE.load(Relaxed);
    // SAFETY: the engine calls this where it called its own function, with which it goes on.
    unsafe {
        frame(base);
        let original: extern "C" fn() = std::mem::transmute(ORIGINAL.load(Acquire));
        original();
    }
}

/// Puts the change in place, if it is wanted and this is the build it is for.
///
/// # Safety
/// The title's image is mapped at `base` and none of its code runs yet; `build` is its hash.
pub unsafe fn install(build: &str, base: usize) {
    if !build.starts_with(BUILD) || !larp_gpu::fast_textures() || (!draws_again() && !eases()) {
        return;
    }
    BASE.store(base, Relaxed);
    // SAFETY: by contract; the bytes are compared, and the function takes nothing and gives nothing.
    match unsafe { larp_loader::detour(base + QUEUES.rva, QUEUES.entry, QUEUES.rip_relative, queues as *const () as usize, &ORIGINAL) } {
        Ok(()) => tracing::info!("hook: the queue of the ground's tiles at title+{:#x}: tiles are drawn again when their textures come later", QUEUES.rva),
        Err(e) => tracing::warn!("the ground's tiles stay as they were drawn first: title+{:#x}: {e}", QUEUES.rva),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMPTY: Tile = Tile { x: NONE, y: NONE, level: 0, unseen: NONE, marked: false };

    fn tile(x: u32, level: u8, marked: bool) -> Tile {
        Tile { x, y: 7, level, unseen: 0, marked }
    }

    fn places(found: &[(u8, u64, usize)]) -> Vec<usize> {
        found.iter().map(|f| f.2).collect()
    }

    #[test]
    fn a_tile_is_drawn_again_when_its_textures_came_later() {
        let mut book = Book::default();
        let (new, there) = ([EMPTY, tile(3, 0, true)], [EMPTY, tile(3, 0, false)]);
        assert!(book.turn(&new, 0, 1_000, 5).is_empty());
        // Too early; due, but nothing came; something came.
        assert!(book.turn(&there, 0, 1_200, 9).is_empty());
        assert!(book.turn(&there, 0, 1_250, 5).is_empty());
        assert_eq!(places(book.turn(&there, 0, 1_300, 6)), [1]);
        // The mark that was put there is not taken for the engine's: that takes it away in the same frame.
        assert!(book.turn(&there, 0, 1_400, 7).is_empty());
        assert_eq!(places(book.turn(&there, 0, 1_900, 7)), [1]);
        assert_eq!((book.first, book.again, book.most), (1, 2, 1));
    }

    #[test]
    fn a_tile_is_done_in_the_end_until_the_engine_marks_it_anew() {
        let mut book = Book::default();
        book.turn(&[tile(1, 0, true), tile(2, 3, true)], 0, 0, 0);
        let mut times = [0; 2];
        for n in 1..=2_000u64 {
            // (The engine marks the second one once more on the way: one of its textures has more levels.)
            for place in places(book.turn(&[tile(1, 0, false), tile(2, 3, n == 1_000)], 0, n * 100, n)) {
                times[place] += 1;
            }
        }
        assert_eq!(times, [AFTER.len(), 2 * AFTER.len()]);
    }

    #[test]
    fn new_tiles_come_first_and_what_nobody_looks_at_waits() {
        let mut all = vec![EMPTY; 64];
        for (i, t) in all.iter_mut().enumerate() {
            *t = tile(i as u32, 0, true);
        }
        let mut book = Book::default();
        book.turn(&all, 0, 0, 0);
        all.iter_mut().for_each(|t| t.marked = false);
        // All are due, with 20 waiting from before there is room for five, with 25 for none, and with none for as many as are allowed.
        assert_eq!(book.turn(&all, 20, 500, 1).len(), 5);
        assert!(book.turn(&all, 25, 500, 1).is_empty());
        assert!(book.turn(&all, 900, 500, 1).is_empty());
        assert_eq!(book.turn(&all, 0, 500, 1).len(), AGAIN);
        // Those of before are not due yet, so others come; then a new tile takes a place's part.
        let next = places(book.turn(&all, 0, 500, 1));
        assert!(next.len() == AGAIN && next.iter().all(|&p| p >= 5 + AGAIN), "{next:?}");
        all.iter_mut().for_each(|t| t.unseen = LOOKED_AT + 1);
        assert!(book.turn(&all, 0, 500, 1).is_empty());
    }

    #[test]
    fn another_tile_in_the_place_begins_anew() {
        let mut book = Book::default();
        book.turn(&[tile(1, 0, true)], 0, 0, 0);
        assert_eq!(book.turn(&[tile(1, 0, false)], 0, 250, 1).len(), 1);
        // (Its mark was not seen here, but it is another one; and an empty place is forgotten.)
        assert!(book.turn(&[tile(2, 0, false)], 0, 5_000, 2).is_empty());
        assert_eq!(book.turn(&[tile(2, 0, false)], 0, 5_250, 3).len(), 1);
        assert!(book.turn(&[EMPTY], 0, 9_000, 4).is_empty());
        assert!(book.turn(&[tile(2, 0, false)], 0, 9_000, 5).is_empty());
        // Another cache: nothing is known.
        assert!(book.turn(&[tile(2, 0, false), EMPTY], 0, 19_000, 6).is_empty());
    }

    #[test]
    fn only_the_largest_cache_blurs_later() {
        assert_eq!(eased(OWN, 32 * 32), Some(EASED));
        assert_eq!(eased(EASED, 32 * 32), None);
        assert_eq!(eased(OWN, 22 * 22), None);
        assert_eq!(eased([0.1, 1.2, 2.0], 32 * 32), None);
    }

    /// The engine's own columns, as [`frame`] goes through them.
    #[test]
    fn the_marks_go_where_the_tiles_are() {
        let image = vec![0u8; BLURRED + 4096].leak();
        let base = image.as_mut_ptr() as usize;
        let (across, down) = (2usize, 3usize);
        let columns: Vec<&'static mut [u8]> = (0..across).map(|_| vec![0xFFu8; down * TILE].leak()).collect();
        let list: Vec<usize> = columns.iter().map(|c| c.as_ptr() as usize).collect();
        // SAFETY: all of it is this test's.
        unsafe {
            ((base + COLUMNS) as *mut usize).write(list.as_ptr() as usize);
            ((base + ACROSS) as *mut u32).write(across as u32);
            ((base + DOWN) as *mut u32).write(down as u32);
            let at = list[1] + TILE * 2;
            for (field, v) in [(X, 11u32), (Y, 12), (UNSEEN, 0)] {
                ((at + field) as *mut u32).write_unaligned(v);
            }
            ((at + LEVEL) as *mut u8).write(0);
            ((at + MARK) as *mut u8).write(1);
            frame(base);
            ((at + MARK) as *mut u8).write(0);
            // (Nothing came: it stays as it is.)
            std::thread::sleep(std::time::Duration::from_millis(u64::from(AFTER[0]) + 20));
            frame(base);
            assert_eq!(get::<u8>(at + MARK), 0);
            BOOK.lock().unwrap().tiles[down + 2].came = u64::MAX;
            frame(base);
            assert_eq!(get::<u8>(at + MARK), 1);
            assert_eq!(get::<u8>(list[0] + MARK), 0xFF);
        }
    }
}
