// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::RefCell;

use super::super::Room;
use super::*;

/// Room for everything.
fn roomy() -> Now {
    Now { pool: 3000 * MIB, saves: false, records: 9000, full: [0.4, 0.3], look: 150.0, room: Room { card: Some(1400 << 20), memory: Some(5 << 30), waits: 0, drawn: 0.5 } }
}

#[test]
fn how_far_can_be_asked_for() {
    for (value, far) in [(None, 0), (Some(""), 0), (Some("0"), 0), (Some("off"), 0), (Some(" 120 "), 120), (Some("20"), 20), (Some("250"), 250)] {
        assert_eq!(metres(value), Some(far), "{value:?}");
    }
    for wrong in ["-1", "10", "251", "far", "12.5"] {
        assert_eq!(metres(Some(wrong)), None, "{wrong}");
    }
}

#[test]
fn whatever_narrows_first_makes_it_nearer() {
    assert_eq!(room(&roomy()), 1.0);
    let with = |change: fn(&mut Now)| {
        let mut now = roomy();
        change(&mut now);
        room(&now)
    };
    assert_eq!(with(|n| n.saves = true), 0.0);
    assert_eq!(with(|n| n.pool = 896 * MIB), 0.5);
    assert_eq!(with(|n| n.pool = 300 * MIB), 0.0);
    assert_eq!(with(|n| n.records = 46_000), 0.5);
    assert_eq!(with(|n| n.full = [0.2, 0.9]), 0.0);
    assert_eq!(with(|n| n.look = 2500.0), 0.0);
    assert_eq!(with(|n| n.room.card = Some(288 << 20)), 0.5);
    assert_eq!(with(|n| n.room.card = Some(-(1 << 30))), 0.0);
    assert_eq!(with(|n| n.room.memory = Some(704 << 20)), 0.5);
    // Reads that wait: what is in view goes first.
    assert_eq!(with(|n| n.room.waits = 950), 0.5);
    assert_eq!(with(|n| n.room.waits = 2447), 0.0);
    // Nothing is made of what nobody knows.
    assert_eq!(with(|n| n.room = Room::default()), 1.0);
}

#[test]
fn the_distance_comes_slowly_and_goes_faster() {
    assert_eq!((follow(0.0, 1.0), follow(0.995, 1.0), follow(0.5, 0.5)), (0.01, 1.0, 0.5));
    assert_eq!((follow(1.0, 0.5), follow(0.52, 0.5)), (0.95, 0.5));
    assert_eq!((follow(1.0, 0.0), follow(0.1, 0.0)), (0.8, 0.0));
}

#[test]
fn the_trees_number_goes_back_to_what_the_title_had() {
    let mut titles = None;
    assert_eq!(trees_number(1.0, &mut titles, true), Some(0.0));
    assert_eq!(trees_number(0.0, &mut titles, true), None);
    // (The title has written its settings again.)
    assert_eq!(trees_number(1.0, &mut titles, true), Some(0.0));
    assert_eq!(trees_number(0.0, &mut titles, false), Some(1.0));
    assert_eq!(trees_number(1.0, &mut titles, false), None);
    // At its highest quality it is nought anyway, and stays.
    assert_eq!((trees_number(0.0, &mut titles, true), trees_number(0.0, &mut titles, false)), (None, None));
    // Written again while we are not at it: not ours to change.
    let mut titles = Some(1.0);
    assert_eq!((trees_number(0.5, &mut titles, false), titles), (None, None));
}

#[test]
fn an_object_is_asked_for_again_in_time_or_from_nearer() {
    let here = [100.0, 200.0, 30.0];
    let asked = Asked { at: 5000, from: here };
    assert!(is_due(None, 5000, here, 50.0));
    assert!(!is_due(Some(&asked), 6000, here, 50.0));
    assert!(is_due(Some(&asked), 6500, here, 50.0));
    // Four metres on: what is near may need more, what is far does not.
    let on = [104.0, 200.0, 30.0];
    assert!(is_due(Some(&asked), 5100, on, 5.0));
    assert!(!is_due(Some(&asked), 5100, on, 50.0));
    // Well before a request ends: a search, and a second of those before it.
    assert!(LASTS + SEARCH_EVERY + 500 < u32::from(LIFE));
}

#[test]
fn every_object_has_a_key_of_its_own() {
    let mut keys: Vec<u64> = (0..200_000).map(key).chain([0, 0x7789_cbae_6b3b_c376]).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), 200_002);
    assert_eq!((key(0), key(u32::MAX)), (0x9E37_79B9_7F4A_7C15, 0x7F4A_7C15_0000_0000));
}

#[test]
fn a_search_that_finds_too_much_looks_nearer() {
    let mut state = State::new(120.0);
    state.fit(MOST_FOUND, 120.0);
    assert_eq!((state.fits, state.told.full), (102.0, 1));
    // From what it did look, not from what it might have.
    state.fit(MOST_FOUND, 60.0);
    assert_eq!(state.fits, 51.0);
    (0..20).for_each(|_| state.fit(MOST_FOUND, 0.0));
    assert_eq!(state.fits, NEAREST);
    // Nearly too much: as it is.
    state.fit(MOST_FOUND - 1, 30.0);
    assert_eq!(state.fits, NEAREST);
    (0..100).for_each(|_| state.fit(500, 30.0));
    assert_eq!(state.fits, 120.0);
}

#[test]
fn the_nearest_go_first_and_who_is_gone_is_forgotten() {
    let mut state = State::new(120.0);
    let camera = [0.0; 3];
    state.asked.insert(1, Asked { at: 900, from: camera });
    state.asked.insert(9, Asked { at: 900, from: camera });
    state.take([(40.0, 1), (70.0, 2), (3.0, 3), (20.0, 4)].into_iter(), 1000, camera);
    // One was asked for a moment ago; the last is taken first.
    assert_eq!(state.waiting.iter().map(|w| w.1).collect::<Vec<_>>(), [2, 4, 3]);
    assert_eq!(state.asked.keys().copied().collect::<Vec<_>>(), [1]);
    state.take([(40.0, 1)].into_iter(), 2400, camera);
    assert_eq!(state.waiting, [(40.0, 1)]);
}

/// A table of pools with one of kind 4: three objects of 0x100 bytes, the second gone.
struct World {
    objects: Box<[u64; 0x60]>,
    marks: Box<[u32; 3]>,
    pool: Box<[u64; 8]>,
    pools: Box<[u64; 32]>,
}

const THERE: u32 = 0x8000_0000;

impl World {
    fn new() -> World {
        let mut world = World { objects: Box::new([0; 0x60]), marks: Box::new([THERE | 5 << 17, 6 << 17, THERE | 0x3FF << 17]), pool: Box::new([0; 8]), pools: Box::new([0; 32]) };
        world.pool[0] = world.objects.as_ptr() as u64;
        world.pool[1] = 0x100 | 3 << 32;
        world.pool[5] = world.marks.as_ptr() as u64;
        world.pool[6] = u64::from(THERE);
        world.pools[4] = world.pool.as_ptr() as u64;
        for n in 0..3 {
            // SAFETY: the kind, in our own memory.
            unsafe { write(world.object(n) + 0x30, 4u8) };
        }
        world
    }

    fn object(&self, n: usize) -> usize {
        self.objects.as_ptr() as usize + n * 0x100
    }

    fn pools(&self) -> usize {
        self.pools.as_ptr() as usize
    }
}

#[test]
fn an_objects_number_finds_it_until_it_is_gone() {
    let mut world = World::new();
    // SAFETY: a table and objects made for this.
    unsafe {
        let first = number(world.pools(), world.object(0)).unwrap();
        assert_eq!(first, 4 << 17 | 5 << 22);
        assert_eq!(object(world.pools(), first), Some(world.object(0)));
        let last = number(world.pools(), world.object(2)).unwrap();
        assert_eq!(last, 2 | 4 << 17 | 0x3FF << 22);
        assert_eq!(object(world.pools(), last), Some(world.object(2)));
        // Gone, given out again, never there, another kind, and past the end.
        assert_eq!(object(world.pools(), 1 | 4 << 17 | 6 << 22), None);
        world.marks[0] = THERE | 6 << 17;
        assert_eq!(object(world.pools(), first), None);
        assert_eq!(object(world.pools(), 5 << 17 | 5 << 22), None);
        assert_eq!(object(world.pools(), 3 | 4 << 17), None);
        assert_eq!(object(world.pools(), 0x1_FFFF), None);
    }
}

#[test]
fn an_object_is_where_its_square_says() {
    let world = World::new();
    // SAFETY: an object made for this.
    unsafe {
        write(world.object(0) + 0x70, [1.5f32, -2.0, 30.0]);
        write(world.object(0) + 0x7C, [10i16, -3]);
        assert_eq!(place_of(world.object(0)), [321.5, -98.0, 30.0]);
    }
}

#[test]
fn a_search_keeps_the_numbers_of_what_stands_still() {
    let world = World::new();
    let drawn = Box::new([0u64; 0x30]);
    // SAFETY: made for this; no other test sets the title's place, and none reads it.
    unsafe {
        BASE.store(world.pools().wrapping_sub(OBJECTS), Relaxed);
        write(world.object(2) + 0x28, drawn.as_ptr() as usize);
        write(drawn.as_ptr() as usize + 0x138, 0x15u8);
        let mut numbers: Vec<u32> = Vec::with_capacity(2);
        let into = (&raw mut numbers) as usize;
        assert!(found(world.object(0), into) && found(world.object(2), into));
        assert_eq!(numbers, [4 << 17 | 5 << 22], "a part of a vehicle is left to the title");
        // Never more than there is room for: the list may not move while the title searches.
        (0..5).for_each(|_| _ = found(world.object(0), into));
        assert_eq!(numbers.len(), numbers.capacity().min(6));
    }
}

#[test]
fn a_search_is_laid_out_as_the_title_reads_it() {
    let ball = Volume::ball([10.0, 20.0, 30.0], 5.0);
    assert_eq!(size_of::<Volume>(), 0x60);
    let at = |offset: usize| (&raw const ball) as usize + offset;
    // SAFETY: inside of it.
    unsafe {
        assert_eq!(read::<[f32; 4]>(at(0)), [5.0, 15.0, 25.0, 0.0]);
        assert_eq!(read::<[f32; 4]>(at(0x10)), [15.0, 25.0, 35.0, 0.0]);
        assert_eq!(read::<[f32; 4]>(at(0x20)), [10.0, 20.0, 30.0, 5.0]);
        assert_eq!((read::<u64>(at(0x50)), read::<u64>(at(0x58))), (0, 0x1_0000_0000));
    }
}

thread_local! {
    static SAID: RefCell<Vec<(&'static str, usize)>> = const { RefCell::new(Vec::new()) };
}

fn say(what: &'static str, of: usize) {
    SAID.with_borrow_mut(|said| said.push((what, of)));
}

unsafe extern "system" fn begin(item: *mut Item, object: usize, life: u16, key: u64) {
    say("begin", object);
    assert_eq!((life, key), (LIFE, super::key(77)));
    let at = item as usize;
    // SAFETY: as the title begins one.
    unsafe {
        write(at, 2u64);
        write(at + 8, at + 0x10);
        write(at + 0x18, 1u64);
        write(at + 0x20, at + 0x28);
    }
}

unsafe extern "system" fn needs_one(item: *mut Item, view: usize) -> bool {
    say("needs", view);
    // SAFETY: as the title fills one: two textures and one texture's levels, all in the item.
    unsafe {
        let at = item as usize;
        write(at + 4, 2u32);
        write(at + 0x1C, 1u32);
        write(at + 0x28, 4u64 | 1 << 32);
        write(at + 0x30, at + 0x38);
    }
    true
}

unsafe extern "system" fn needs_many(item: *mut Item, view: usize) -> bool {
    say("needs", view);
    // SAFETY: as the title fills one that has more than room for: both lists elsewhere, and one texture's levels too.
    unsafe {
        let at = item as usize;
        write(at + 4, 3u32);
        write(at + 8, MANY.as_ptr() as usize);
        write(at + 0x1C, 2u32);
        let list = LISTS.with_borrow(|l| l.as_ptr() as usize);
        write(at + 0x20, list);
        write(list + 8, list + 0x10);
        write(list + 0x48, 0x7000usize);
    }
    false
}

static MANY: [u32; 3] = [7, 8, 9];
thread_local! {
    static LISTS: RefCell<Box<[u64; 16]>> = RefCell::new(Box::new([0; 16]));
}

/// The title has all of it already.
unsafe extern "system" fn needs_nothing_new(_: *mut Item, view: usize) -> bool {
    say("needs", view);
    true
}

unsafe extern "system" fn asks(_: *mut Item, view: usize) {
    say("ask", view);
}
unsafe extern "system" fn release(texture: usize) {
    // SAFETY: where a number stands.
    say("release", unsafe { read::<u32>(texture) } as usize);
}
unsafe extern "system" fn free(memory: usize) {
    say("free", memory);
}
unsafe extern "system" fn free_list(memory: usize) {
    say("free list", memory);
}

#[test]
fn everything_of_an_item_goes_back() {
    let title = Title { begin, needs: needs_one, ask: asks, release, free, free_list };
    // SAFETY: functions made for this, which look at nothing but the item.
    assert!(unsafe { ask(&title, 0x1000, 77, 0x2000) });
    assert_eq!(SAID.take(), [("begin", 0x1000), ("needs", 0x2000), ("ask", 0x2000), ("release", 0), ("release", 0)]);

    let title = Title { needs: needs_nothing_new, ..title };
    // SAFETY: as above.
    assert!(!unsafe { ask(&title, 0x1000, 77, 0x2000) });
    assert_eq!(SAID.take(), [("begin", 0x1000), ("needs", 0x2000)]);

    let title = Title { needs: needs_many, ..title };
    // SAFETY: as above.
    assert!(!unsafe { ask(&title, 0x1000, 77, 0x2000) });
    let list = LISTS.with_borrow(|l| l.as_ptr() as usize);
    let all = [("begin", 0x1000), ("needs", 0x2000), ("free", 0x7000), ("free list", list), ("release", 7), ("release", 8), ("release", 9), ("free", MANY.as_ptr() as usize)];
    assert_eq!(SAID.take(), all, "nothing was needed: not asked for, and given back all the same");
}

#[test]
fn the_line_says_how_it_went() {
    let told = Told { frames: 100, metres: 9000.0, searches: 10, found: 2400, plants: 300, full: 1, asked: 5000, needed: 1800, new: 420, searching: 4000.0, longest: 900.0, asking: 21_000.0, left: 1500, trees: 100 };
    assert_eq!(
        said(&told, 120),
        "textures around: 90 m of 120, over 100 frames; 10 searches, 2400 objects at the most (300 of plants), 1 times too many; looked at 5000, asked for something of 1800, 420 new requests; \
         1500 waited at the most; 400 us a search, 900 the longest, 210 us of asking a frame; the trees out of view as fine as in view in 100 frames"
    );
    assert!(said(&Told { frames: 1, ..Told::default() }, 120).contains("0 us a search"));
}

#[test]
fn another_build_is_left_alone() {
    let mut image = vec![0u8; FREE + 0x100];
    let base = image.as_mut_ptr() as usize;
    // SAFETY: an image of our own, as long as the last of these places.
    let refused = unsafe { place(base, 120, true) };
    assert_eq!(refused, Err("title+0x22004b0 is not the code this was written for".into()));
    assert!(!wanted());
}

#[test]
#[ignore = "requires LARP_TEST_SCARLETT_EXE pointing to the retail Scarlett PE binary"]
fn the_bytes_are_those_of_the_retail_image() {
    let image = std::fs::read(std::env::var("LARP_TEST_SCARLETT_EXE").expect("set LARP_TEST_SCARLETT_EXE")).expect("read the PE image");
    assert_eq!(blake3::hash(&image).to_hex().as_str(), super::super::BUILD);
    let info = larp_pe::ImageInfo::parse(&image).expect("parse the PE image");
    let at = |rva: usize| info.rva_to_file_offset(rva as u32).expect("in the image") as usize;
    for (rva, bytes) in KNOWN {
        assert_eq!(&image[at(rva)..at(rva) + bytes.len()], bytes, "title+{rva:#x}");
    }
    // What the title's own code reads from the places we read from: `(where the address stands, what follows it, what it means)`.
    let meant = |rva: usize, rest: usize| {
        let far = i32::from_le_bytes(image[at(rva)..at(rva) + 4].try_into().unwrap());
        (rva + 4 + rest).wrapping_add_signed(far as isize)
    };
    assert_eq!(meant(0x534_BAE4 + 3, 0), VIEW);
    assert_eq!(meant(0x65_39A4 + 2, 1), RUNS);
    assert_eq!(meant(NEEDS + 7 + 2, 1), STILL);
    assert_eq!(meant(BEGIN + 0x39 + 3, 0), OBJECTS);
    assert_eq!(meant(FRAME + 0x4F + 3, 0), NO_FILTER);
    assert_eq!(meant(0xEA_1C38 + 4, 0), UNSEEN);
    assert_eq!(meant(0x52F_4523 + 2, 0), REQUESTS);
    assert_eq!(image[at(UNSEEN)..at(UNSEEN) + 4], 1f32.to_le_bytes());
}
