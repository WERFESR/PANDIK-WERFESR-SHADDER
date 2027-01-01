// SPDX-License-Identifier: GPL-3.0-or-later

use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree};

use super::super::BUILD;
use super::*;

/// As much of an image as the title's tables are spread over, of which only what is written to takes memory.
struct Title {
    base: usize,
    kept: Vec<Box<[u64]>>,
}

const ALL: usize = 0xAC0_0000;

impl Title {
    fn new() -> Title {
        // SAFETY: a stretch of addresses of our own.
        let base = unsafe { VirtualAlloc(std::ptr::null(), ALL, MEM_RESERVE, PAGE_READWRITE) } as usize;
        assert_ne!(base, 0);
        let mut title = Title { base, kept: Vec::new() };
        for rva in [NODES, SLOTS, FIRSTS, FIRSTS + 8 * 255, FILES, FILES + 8 * 255, CLASSES, CLASSES + 56 * 0xFFF, jobs::LINES, around::OBJECTS, around::VIEW, TABLES[0]] {
            title.put(rva, [0u8; 56]);
        }
        title
    }

    fn put<T>(&mut self, rva: usize, value: T) {
        assert!(rva + size_of::<T>() <= ALL);
        let at = self.base + rva;
        // SAFETY: inside the stretch; what is there already stays there.
        unsafe {
            assert!(!VirtualAlloc(at as *const _, size_of::<T>(), MEM_COMMIT, PAGE_READWRITE).is_null());
            (at as *mut T).write_unaligned(value);
        }
    }

    /// Memory of the title's outside the image, all nought.
    fn heap(&mut self, bytes: usize) -> usize {
        self.kept.push(vec![0u64; bytes.div_ceil(8)].into_boxed_slice());
        self.kept.last().unwrap().as_ptr() as usize
    }

    fn pool(&mut self, first: usize, pool: usize, size: usize, all: u32) -> usize {
        let elements = self.heap(size * all as usize);
        let head = self.heap(0x40);
        set(head, elements);
        set(head + 8, size as u32);
        set(head + 0xC, all);
        self.put(pool, head);
        self.put(first, elements);
        elements
    }

    fn image(&self) -> Image {
        Image(self.base)
    }
}

impl Drop for Title {
    fn drop(&mut self) {
        // SAFETY: what [`Title::new`] took.
        unsafe { VirtualFree(self.base as *mut _, 0, MEM_RELEASE) };
    }
}

fn set<T>(at: usize, value: T) {
    // SAFETY: memory of [`Title::heap`].
    unsafe { (at as *mut T).write_unaligned(value) }
}

/// File 7 with 40 textures of four steps, of which the first `there` have a slot; one number with three trees; and a job with its ring.
struct Scene {
    title: Title,
    pieces: usize,
    firsts: usize,
    slots: usize,
    job: usize,
    ring: usize,
}

const FILE: u8 = 7;
const NODE: u32 = 3;

fn scene() -> Scene {
    let mut title = Title::new();
    let nodes = title.pool(NODES, POOL_OF_NODES, 16, 10);
    let trees = title.pool(TREES, POOL_OF_TREES, 0x30, 0x2_0010);
    let pieces = title.pool(PIECES, POOL_OF_PIECES, 16, 100);
    let firsts = title.heap(8 * 40);
    title.put(FIRSTS + 8 * usize::from(FILE), firsts);
    let file = title.heap(64);
    set(file, firsts);
    set(file + 36, 0xABCD_1234_u32);
    title.put(FILES + 8 * usize::from(FILE), file);
    title.put(CLASSES + 56 * 5, [0x1000_0005_u32, 0x0200_0003]);
    let slots = title.heap(16 * 50);
    title.put(SLOTS, slots);
    for n in 0..40u32 {
        set(firsts + 8 * n as usize, 0x7700_0005_u32);
        set(firsts + 8 * n as usize + 4, FILE);
        set(firsts + 8 * n as usize + 6, n as u16 + 1);
        set(pieces + 16 * n as usize + 4, n | u32::from(FILE) << 15 | 4 << 23 | 4 << 26 | 5 << 29);
    }
    // The trees 0x20002 (4 of them), left of it 1 (4), right of it 0x1FFFF (2).
    let tree = |number: u32, left: u32, right: u32, of: &[u16]| {
        let at = trees + 0x30 * (number as usize - 1);
        set(at + 0x20, [left as u16, right as u16]);
        set(at + 0x24, [(left >> 16 | right >> 16 << 2) as u8 | 0xF0, of.len() as u8 - 1]);
        for (n, piece) in of.iter().enumerate() {
            set(at + 0x26 + 2 * n, *piece);
        }
    };
    tree(0x2_0002, 1, 0x1_FFFF, &[5, 6, 7, 8]);
    tree(1, 0, 0, &[1, 2, 3, 4]);
    tree(0x1_FFFF, 0, 0, &[9, 10]);
    set(nodes + 16 * (NODE as usize - 1) + 8, 0x2_0002_u32 | 10 << 18);
    let (job, ring, entries) = (title.heap(0x98), title.heap(0x18), title.heap(16 * 8));
    set(ring, entries);
    set(ring + 0x10, 8u32);
    set(job + 0x60, ring);
    Scene { title, pieces, firsts, slots, job, ring }
}

impl Scene {
    fn piece(&self, number: u16) -> Piece {
        // SAFETY: the tables of [`scene`].
        unsafe { self.title.image().piece(number) }.expect("there")
    }
    fn wants(&self, number: u16, step: u32) {
        let at = self.pieces + 16 * (usize::from(number) - 1) + 4;
        // SAFETY: as above.
        let word: u32 = unsafe { read(at) };
        set(at, word & !(7 << 23) | step << 23);
    }
    fn shows(&self, number: u16, [asked, coming, there]: [u8; 3]) {
        set(self.slots + 16 * usize::from(number) + 0xC, [asked, coming, there]);
    }
    fn fine(&self, number: u16) -> Fine {
        // SAFETY: as above.
        unsafe { self.title.image().fine(self.piece(number).texture) }
    }
    /// The job's entries, from the seventh of eight on.
    fn takes(&self, of: &[(u16, u8, u8)]) {
        // SAFETY: as above.
        let entries: usize = unsafe { read(self.ring) };
        for (n, &(number, had, to)) in of.iter().enumerate() {
            set(entries + 16 * ((6 + n) % 8), (self.firsts + 8 * (usize::from(number) - 1)) as u64 | u64::from(had) | u64::from(to) << 61);
        }
        set(self.job + 0x68, [6, (6 + of.len() as u32) % 8]);
    }
    fn is_in(&mut self, to_begin: bool, reading: bool) {
        let job = self.job;
        self.title.put(jobs::TO_BEGIN, if to_begin { job } else { 0 });
        self.title.put(jobs::READING, if reading { job } else { 0 });
    }
}

fn state_with() -> (State, Receiver<String>) {
    let (rows, theirs) = channel();
    (State::new(rows), theirs)
}

const HERE: On = On { object: 77, kind: 4, model: 9, place: [1.0, -2.0, 3.0], away: 20.0, size: 5.0, view: 103 };

#[test]
fn an_object_s_textures_are_found_through_its_trees() {
    let scene = scene();
    let (image, mut found) = (scene.title.image(), Vec::new());
    // SAFETY: the tables of [`scene`].
    unsafe {
        image.pieces(NODE | 3 << 29, &mut found);
        let mut numbers: Vec<_> = found.iter().map(|piece| piece.number).collect();
        numbers.sort_unstable();
        assert_eq!(numbers, (1..=10).collect::<Vec<_>>());
        assert!(found.iter().all(|piece| piece.texture == Texture { file: FILE, index: piece.number - 1 } && (piece.wanted, piece.given, piece.line) == (4, 4, 5)));
        for nobody in [0, 4, 11, 0x1FFF_FFFF] {
            image.pieces(nobody, &mut found);
            assert!(found.is_empty(), "{nobody}");
        }
        assert_eq!((image.piece(0), image.piece(101)), (None, None));
        assert_eq!((image.path(FILE), image.path(8)), (0xABCD_1234, 0));
        assert_eq!(image.texture(scene.firsts + 8 * 11), Some(Texture { file: FILE, index: 11 }));
        assert_eq!(image.texture(0), None);
    }
}

#[test]
fn how_fine_a_texture_is() {
    let scene = scene();
    assert_eq!(scene.fine(4), Fine { all: 4, shown: 0, coming: 0 });
    scene.shows(4, [3, 3, 1]);
    assert_eq!(scene.fine(4), Fine { all: 4, shown: 1, coming: 3 });
    scene.shows(4, [2, 3, 4]);
    assert_eq!(scene.fine(4), Fine { all: 4, shown: 2, coming: 3 });
    // One without a slot, and one of a file that is not there.
    set(scene.firsts + 8 * 3 + 6, 0u16);
    assert_eq!(scene.fine(4), Fine { all: 4, shown: 0, coming: 0 });
    // SAFETY: the tables of [`scene`].
    assert_eq!(unsafe { scene.title.image().fine(Texture { file: 8, index: 0 }) }, Fine::default());
    assert_eq!([0, 1, 2, 3, 4, 7].map(|step| (levels(step, 4), levels(step, 2), levels(step, 0))), [(1, 1, 0), (2, 2, 0), (3, 2, 0), (4, 2, 0), (0, 0, 0), (0, 0, 0)]);
}

#[test]
fn a_request_is_found_by_its_key() {
    let mut title = Title::new();
    let groups = title.heap(4 * GROUP);
    for n in 0..4 {
        set(groups + GROUP * n, [0x80u8; 16]);
    }
    title.put(TABLES[1], 4u32);
    title.put(TABLES[1] + 8, groups);
    // (The title's own steps, one by one: title+0x62BDB7.)
    let place = |key: u64| {
        let r8 = (key ^ key >> 0x21).wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        let r10 = (r8 ^ r8 >> 0x21).wrapping_mul(0xC4CE_B9FE_1A85_EC53);
        let r9 = (r10 ^ r10 >> 0x21) as u32;
        ((r9 >> 7) as usize & 3, r9 as u8 & 0x7F)
    };
    let put = |key: u64, group: usize, n: usize, value: u32| {
        set(groups + GROUP * group + n, place(key).1);
        set(groups + GROUP * group + 0x10 + 0x18 * n, key);
        set(groups + GROUP * group + 0x18 + 0x18 * n, value);
    };
    let (first, second) = (0x1234_5678_9ABC_DEF0_u64, 0x0FED_CBA9_8765_4321_u64);
    put(first, place(first).0, 5, 41);
    // One that found its group full stands in the next.
    set(groups + GROUP * place(second).0, [0xFFu8; 16]);
    put(second, (place(second).0 + 1) & 3, 0, 42);
    if place(first).0 == place(second).0 {
        put(first, place(first).0, 5, 41);
    }
    // SAFETY: the table above.
    unsafe {
        let image = title.image();
        assert_eq!([first, second, 99].map(|key| image.request(TABLES[1], key)), [Some(41), Some(42), None]);
        assert_eq!(image.request(TABLES[0], first), None);
    }
}

/// The whole way of three textures: one in view that nothing is there of, one we asked for before it was in view, and one nobody waits for.
#[test]
fn the_time_goes_where_it_went() {
    let mut scene = scene();
    let (mut state, rows) = state_with();
    let image = scene.title.image();
    for number in [1, 2, 3] {
        scene.wants(number, 2);
    }
    state.ask(scene.piece(1), 0xAB, scene.fine(1), 3, Some(HERE), 1000);
    state.ask(scene.piece(2), 0xAB, scene.fine(2), 3, None, 1000);
    state.ask(scene.piece(3), 0xAB, scene.fine(3), 3, None, 1000);
    state.ask(scene.piece(2), 0xAB, scene.fine(2), 3, Some(HERE), 1150);
    // Somebody is as fine as that already, and is not followed.
    scene.shows(9, [4, 4, 4]);
    state.ask(scene.piece(9), 0xAB, scene.fine(9), 3, Some(HERE), 1000);
    assert_eq!((state.waiting.len(), state.told.asked, state.told.there), (3, 3, 1));

    // SAFETY: the tables of [`scene`], and nobody else has them.
    unsafe {
        scene.takes(&[(1, 0, 3), (2, 0, 3), (3, 0, 3), (12, 0, 1)]);
        assert_eq!(image.entries(scene.job).iter().map(|(texture, to)| (texture.index, *to)).collect::<Vec<_>>(), [(0, 3), (1, 3), (2, 3), (11, 1)]);
        scene.is_in(true, false);
        state.follow_jobs(image, 1200);
        state.made(scene.job, &image.entries(scene.job), 1200);
        state.follow_jobs(image, 1250);
        scene.is_in(false, true);
        state.follow_jobs(image, 1300);
        state.look_after(image, 1300);
        assert_eq!((state.waiting.len(), state.jobs.len()), (3, 1));
        // The job is over, and its textures are shown a frame later.
        for number in [1, 2, 3] {
            scene.shows(number, [0, 3, 0]);
        }
        scene.is_in(false, false);
        state.follow_jobs(image, 1560);
        assert_eq!((state.waiting.len(), state.jobs.len(), state.landing.len()), (3, 0, 3));
        for number in [1, 2, 3] {
            scene.shows(number, [3, 3, 3]);
        }
        state.follow_jobs(image, 1600);
    }
    assert!(state.waiting.is_empty() && state.jobs.is_empty());
    // The first: 200 ms in the line, 100 for the job, 300 for the reads. The second only from when it was in view.
    let rows: Vec<_> = rows.try_iter().collect();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0], "{\"k\":\"late\",\"t\":1600,\"f\":\"000000ab\",\"i\":0,\"had\":0,\"to\":3,\"all\":4,\"ms\":600,\"line\":200,\"begin\":100,\"read\":300,\"known\":true,\"ours\":0,\"o\":77,\"kind\":4,\"model\":9,\"at\":[1.0,-2.0,3.0],\"d\":20.0,\"size\":5.0,\"v\":103}");
    assert!(rows[1].contains("\"i\":1,\"had\":0,\"to\":3,\"all\":4,\"ms\":450,\"line\":50,\"begin\":100,\"read\":300,\"known\":true,\"ours\":150,"), "{}", rows[1]);
    assert_eq!((state.told.before, state.told.came[0], state.told.took, state.told.longest), (1, [0, 0, 0, 1, 1, 0, 0], [250, 200, 600, 0], 600));
}

#[test]
fn one_that_is_to_be_finer_still_is_followed_on() {
    let scene = scene();
    let (mut state, rows) = state_with();
    let image = scene.title.image();
    scene.wants(1, 3);
    state.ask(scene.piece(1), 0, scene.fine(1), 1, Some(HERE), 0);
    state.ask(scene.piece(1), 0, scene.fine(1), 3, Some(HERE), 40);
    state.ask(scene.piece(1), 0, scene.fine(1), 4, Some(HERE), 80);
    scene.shows(1, [1, 1, 1]);
    state.look_after(image, 90);
    let late = state.waiting[&Texture { file: FILE, index: 0 }];
    assert_eq!((late.had, late.levels, late.asked, late.seen, late.taken), (1, 4, 40, Some((40, HERE)), None));
    // One that was on its way when it was first asked for was in a job by then, and one whose file has gone is left alone.
    scene.shows(2, [3, 3, 0]);
    scene.wants(2, 2);
    state.ask(scene.piece(2), 0, scene.fine(2), 3, Some(HERE), 90);
    assert_eq!(state.waiting.remove(&Texture { file: FILE, index: 1 }).map(|late| (late.taken, late.begun)), Some((Some(90), Some(90))));
    // It came some other way than through a job we saw: nobody knows where the time went.
    scene.shows(1, [4, 4, 4]);
    state.look_after(image, 1040);
    assert!(state.waiting.is_empty());
    assert_eq!((state.told.came, state.told.took), ([[0, 1, 0, 0, 0, 0, 0], [0, 0, 0, 0, 1, 0, 0]], [0, 0, 0, 1000]));
    let rows: Vec<_> = rows.try_iter().collect();
    assert!(rows.len() == 1 && rows[0].contains("\"ms\":1000,\"line\":0,\"begin\":0,\"read\":0,\"known\":false"), "{rows:?}");
}

#[test]
fn one_nobody_wants_any_more_is_gone() {
    let scene = scene();
    let (mut state, rows) = state_with();
    let image = scene.title.image();
    let ask = |state: &mut State, number, at| state.ask(scene.piece(number), 0, scene.fine(number), 3, Some(HERE), at);
    for number in [1, 2, 3, 4] {
        ask(&mut state, number, 0);
    }
    // In the frame it is asked for the title has not told the texture yet.
    state.look_after(image, 10);
    assert_eq!(state.waiting.len(), 4);
    // The first is wanted, the second by nobody, the third less fine than it was asked for, and the fourth is another texture by now.
    scene.wants(1, 2);
    scene.wants(3, 0);
    set(scene.pieces + 16 * 3 + 4, 20u32 | 7 << 15 | 2 << 23);
    state.look_after(image, 400);
    assert_eq!((state.waiting.len(), state.told.gone), (2, 2));
    assert_eq!([0, 2].map(|index| state.waiting[&Texture { file: FILE, index }].levels), [3, 1]);
    assert!(rows.try_iter().all(|row| row.starts_with("{\"k\":\"gone\",\"t\":400,") && row.contains("\"ms\":400")));
    // As fine as the title wants it now.
    scene.shows(3, [1, 1, 1]);
    state.look_after(image, 420);
    assert_eq!((state.waiting.len(), state.told.came[0][3]), (1, 1));
}

#[test]
fn no_more_are_followed_than_there_is_time_for() {
    let scene = scene();
    let (mut state, _rows) = state_with();
    let piece = scene.piece(1);
    for index in 0..MOST as u32 + 5 {
        state.ask(Piece { texture: Texture { file: (index >> 15) as u8, index: index as u16 }, ..piece }, 0, Fine { all: 4, shown: 0, coming: 0 }, 1, None, 0);
    }
    assert_eq!((state.waiting.len(), state.turns.len(), state.told.missed), (MOST, MOST, 5));
    state.look_after(scene.title.image(), 1);
    assert_eq!(state.turns.len(), MOST);
}

#[test]
fn a_line_is_counted_to_its_end() {
    let mut scene = scene();
    for (number, next) in [(1usize, 5u16), (5, 9), (9, 0)] {
        set(scene.pieces + 16 * (number - 1) + 2, next);
    }
    scene.title.put(jobs::LINES + 4, [1u16, 9]);
    // SAFETY: the tables of [`scene`].
    unsafe {
        let image = scene.title.image();
        assert_eq!([0, 1, 2, 3].map(|line| image.line(line)), [0, 3, 0, 0]);
        // (One that leads to itself.)
        set(scene.pieces + 16 * 8 + 2, 1u16);
        assert_eq!(image.line(1), MOST_IN_LINE);
    }
}

/// An object of the scene, 10 metres from the camera of a view: its number, and the view.
fn with_an_object(scene: &mut Scene) -> (u32, usize, usize) {
    let marks = scene.title.heap(64);
    let (objects, pool) = (scene.title.heap(0x200 * 4), scene.title.heap(0x40));
    set(pool, objects);
    set(pool + 8, [0x200u32, 4]);
    set(pool + 0x28, marks);
    set(pool + 0x30, 0x8000_0000_u32);
    scene.title.put(around::OBJECTS + 8 * 4, pool);
    set(marks + 4 * 2, 0x8000_0000_u32 | 6 << 17);
    let number = 2 | 4 << 17 | 6 << 22;
    let object = objects + 0x200 * 2;
    set(object + 0x30, 4u8);
    set(object + 0x70, [1.0f32, 2.0, 3.0]);
    set(object + 0x7C, [2i16, -1]);
    set(object + 0xC8, 12.5f32);
    let view = a_view(scene, 3, [65.0, -30.0, 13.0]);
    scene.title.put(around::VIEW, view);
    (number, view, marks)
}

fn a_view(scene: &mut Scene, kind: u8, camera: [f32; 3]) -> usize {
    let view = scene.title.heap(0xC50);
    set(view + KIND, kind);
    set(view + around::CAMERA, camera);
    view
}

/// The mark a key has in a group of the title's table, tried out.
fn put_key(image: Image, group: usize, n: usize, key: u64, value: u32) {
    for mark in 0..=0x7Fu8 {
        set(group + n, mark);
        set(group + 0x10 + 0x18 * n, key);
        set(group + 0x18 + 0x18 * n, value);
        // SAFETY: a table of ours.
        if unsafe { image.request(TABLES[1], key) }.is_some() {
            return;
        }
    }
    panic!("no mark");
}

/// What the title does with a request, between ours: its object, a number that was there already, and a set it has just made a number for.
#[test]
fn a_request_is_read_before_and_after_the_title() {
    let mut scene = scene();
    let (number, view, marks) = with_an_object(&mut scene);
    let (list, sets, groups) = (scene.title.heap(16), scene.title.heap(0x80), scene.title.heap(GROUP));
    set(list, [NODE | 1 << 29, 5]);
    let key = 0x55AA_u64;
    set(sets + 0x40 + 0x30, key);
    set(groups, [0x80u8; 16]);
    scene.title.put(TABLES[1], 1u32);
    scene.title.put(TABLES[1] + 8, groups);
    let item = scene.title.heap(0x80);
    set(item + 4, 2u32);
    set(item + 8, list);
    set(item + 0x1C, 2u32);
    set(item + 0x20, sets);
    set(item + 0x70, number);
    // SAFETY: a request as the title makes them.
    unsafe {
        let image = scene.title.image();
        let request = numbers_of(item);
        assert_eq!(request.numbers, [NODE, 5]);
        // (The title: the list is empty, the step is another, and the set has its record.)
        set(item + 4, 0u32);
        set(item + 0x7A, 2u8);
        set(sets + 0x40 + 0x3C, 1u8);
        put_key(image, groups, 3, key, 8 | 1 << 29);
        assert_eq!(steps_of(image, item, request), [(NODE, 2), (5, 2), (8, 1)]);
        let on = on(image, number, view).expect("there");
        assert_eq!((on.object, on.kind, on.place, on.size), (number, 4, [65.0, -30.0, 3.0], 12.5));
        assert_eq!(on.away, 10.0);
        set(marks + 4 * 2, 0u32);
        assert!(super::on(image, number, view).is_none());
        // Nothing of any of it.
        assert!(steps_of(image, scene.title.heap(0x80), numbers_of(scene.title.heap(0x80))).is_empty());
    }
}

/// A view with two requests: one for three textures by a number, and one for a set that gets its number only later.
#[test]
fn what_is_in_view_is_found_in_the_lists_of_the_view() {
    let mut scene = scene();
    let (number, view, _) = with_an_object(&mut scene);
    let image = scene.title.image();
    let item = |scene: &mut Scene| {
        let item = scene.title.heap(0x80);
        set(item + 0x70, number);
        set(item + 0x7A, 2u8);
        item
    };
    let (first, second) = (item(&mut scene), item(&mut scene));
    let (numbers, sets, key) = (scene.title.heap(4), scene.title.heap(0x40), 0x77_u64);
    set(numbers, NODE | 1 << 29);
    set(first + 4, 1u32);
    set(first + 8, numbers);
    set(second + 0x1C, 1u32);
    set(second + 0x20, sets);
    set(sets + 0x30, key);
    set(sets + 0x3C, 1u8);
    let list = |scene: &mut Scene, at: usize, items: &[usize]| {
        let there = scene.title.heap(8 * items.len());
        for (n, item) in items.iter().enumerate() {
            set(there + 8 * n, *item);
        }
        set(at + 4, items.len() as u32);
        set(at + 8, there);
    };
    list(&mut scene, view + OF_NUMBERS, &[0, first]);
    list(&mut scene, view + OF_SETS + 9 * A_LIST, &[second]);
    let groups = scene.title.heap(GROUP);
    set(groups, [0x80u8; 16]);
    scene.title.put(TABLES[1], 1u32);
    scene.title.put(TABLES[1] + 8, groups);

    let (made, rows) = state_with();
    *state() = Some(made);
    // SAFETY: the lists above, and the tables of [`scene`].
    unsafe {
        // A mirror's view, somewhere else; the player's in two frames; and another one from the same place, with the same requests.
        let (mirror, second_one) = (a_view(&mut scene, 1, [90.0, -30.0, 13.0]), a_view(&mut scene, 5, [65.0, -30.0, 13.5]));
        list(&mut scene, mirror + OF_NUMBERS, &[first]);
        list(&mut scene, second_one + OF_NUMBERS, &[first]);
        in_view(image, 7, mirror + OF_NUMBERS);
        assert_eq!(state().as_ref().unwrap().told.looked, 0);
        in_view(image, 8, view + OF_NUMBERS);
        in_view(image, 8, view + OF_NUMBERS);
        in_view(image, 9, second_one + OF_NUMBERS);
        // All views have one time in a frame, not one each.
        state().as_mut().unwrap().finding = TO_FIND + 1;
        in_view(image, 9, second_one + OF_NUMBERS);
        let mut state = state().take().unwrap();
        assert_eq!(std::mem::take(&mut state.told.cut), 1);
        state.passes(image, state.clock());
        assert_eq!(state.finding, 0);
        assert_eq!((state.told.looked, state.told.cut, state.asks.len(), state.sets.len()), (7, 0, 1, 1));
        assert!(state.told.full[0] >= 2 && state.told.full[1] >= 1, "{:?}", state.told.full);
        let (node, wanted) = state.asks[0];
        assert_eq!((node, wanted.step, wanted.ahead, wanted.on.object, wanted.on.away, wanted.on.size, wanted.on.view), (NODE, 2, false, number, 10.0, 12.5, 103));
        assert_eq!((state.sets[0].0, state.sets[0].1.step), (key, 1));
        // The set has no number yet, then a record without one, and then it has.
        state.number_sets(image, wanted.at + 1);
        put_key(image, groups, 2, key, 0);
        state.number_sets(image, wanted.at + 2);
        assert_eq!((state.asks.len(), state.sets.len()), (1, 1));
        put_key(image, groups, 2, key, 4 | 1 << 29);
        state.number_sets(image, wanted.at + 3);
        assert_eq!((state.asks.len(), state.sets.len(), state.asks[1].0, state.told.missed), (2, 0, 4, 0));
        // One that never gets one is given up.
        state.sets.push((78, wanted));
        state.number_sets(image, wanted.at + SETTLED);
        assert_eq!((state.sets.len(), state.told.missed), (0, 1));
        // The title has not told the textures yet: they are looked at again.
        state.look_up(image);
        assert_eq!((state.asks.len(), state.waiting.len()), (2, 0));
        for piece in 1..=10 {
            scene.wants(piece, 2);
        }
        state.look_up(image);
        assert!(state.asks.iter().all(|ask| ask.0 == 4));
        state.asks.clear();
        assert_eq!((state.waiting.len(), state.told.asked, state.whose[NODE as usize]), (10, 10, number + 1));
        assert!(state.waiting.values().all(|late| late.levels == 3 && late.asked == wanted.at && late.seen == Some((wanted.at, wanted.on))));
        // The same is new again when it is to be finer, and after a while.
        let camera = ([65.0, -30.0, 13.0], 103);
        state.finds(image, first, false, camera, wanted.at + 500);
        assert!(state.asks.is_empty());
        set(first + 0x7A, 3u8);
        state.finds(image, first, false, camera, wanted.at + 500);
        assert_eq!((state.asks.len(), state.asks[0].1.step), (1, 3));
        state.finds(image, first, false, camera, wanted.at + 500 + AGAIN + 1024);
        assert_eq!(state.asks.len(), 2);
        // The title has emptied the item.
        set(first + 4, 0u32);
        state.finds(image, first, false, camera, wanted.at + 90_000);
        assert_eq!(state.asks.len(), 2);
    }
    // Each view once.
    let rows: Vec<_> = rows.try_iter().collect();
    assert_eq!(rows.len(), 3);
    assert!(rows[0].contains("\"number\":7,\"v\":1,\"away\":25.0,") && rows[1].contains("\"number\":8,\"v\":103,\"away\":0.0,") && rows[2].contains("\"v\":5,\"away\":0.5,"), "{rows:?}");
}

#[test]
fn hardly_two_requests_are_taken_for_the_same() {
    let (mut state, _rows) = state_with();
    // 6000 objects with two numbers each, of which the second frame asks for the same.
    let what = |object: u32, step: u8| [(u64::from(object % 700), step), (u64::from(object % 500) + 1000, step)].into_iter().fold(object.into(), mixed);
    let new = |state: &mut State, step, now| (0..6000).filter(|&object| state.is_new(what(object, step), now)).count();
    assert_eq!(new(&mut state, 1, 10), 6000);
    assert!(new(&mut state, 1, 60) < 1200);
    assert_eq!(new(&mut state, 2, 110), 6000);
}

#[test]
fn a_second_and_a_picture_are_rows_of_json() {
    let mut scene = scene();
    let (mut state, rows) = state_with();
    let view = scene.title.heap(around::OF_A_VIEW);
    scene.title.put(around::VIEW, view);
    scene.title.put(jobs::SLOTS[0], [321u32, 60_000]);
    let groups = scene.title.heap(GROUP);
    set(groups, [0x80u8; 16]);
    let record = |n: usize, number: u32, age: u16, life: u16| {
        set(groups + n, 1u8);
        set(groups + 0x10 + 0x18 * n + 8, number);
        set(groups + 0x10 + 0x18 * n + 0x14, [age, life]);
    };
    // In view; what we asked for; and what was in view a moment ago.
    record(0, NODE | 2 << 29, 16, 500);
    record(1, NODE | 3 << 29, 16, around::LIFE);
    record(2, NODE | 3 << 29, 900, 500);
    scene.title.put(TABLES[0], 1u32);
    scene.title.put(TABLES[0] + 8, groups);
    for number in 1..=10 {
        scene.wants(number, 3);
    }
    for (number, shown) in [(1, 4), (2, 3), (3, 1)] {
        scene.shows(number, [shown; 3]);
    }
    state.room = ",\"at\":[0.0,0.0,0.0],\"speed\":3.0".into();
    // SAFETY: the tables above.
    unsafe {
        let picture = state.sees(scene.title.image(), "Tequila \"x\".png").expect("a view");
        state.shows(scene.title.image(), picture);
        state.passes(scene.title.image(), 10);
        state.passes(scene.title.image(), 1010);
    }
    let rows: Vec<_> = rows.try_iter().collect();
    assert_eq!(rows.len(), 1 + 9 + 1);
    assert!(rows[0].contains("\"picture\":\"Tequila /x/.png\"") && rows[0].contains("\"records\":1,\"textures\":10,\"finest\":1,\"behind\":8,\"coarse\":1,\"from\":[0.0,0.0,0.0],\"speed\":3.0,"), "{}", &rows[0][..300]);
    assert!(rows[0].ends_with("00\"}") && rows[9].contains("\"i\":1,\"to\":3,\"shown\":3,\"coming\":3,\"all\":4,\"wanted\":3,"), "{}", rows[9]);
    assert!(rows[10].starts_with("{\"k\":\"sec\",\"t\":1010,\"ms\":1010,\"frames\":2,\"longest\":1000,"), "{}", rows[10]);
    assert!(rows[10].ends_with("\"lines\":[0, 0, 0, 0],\"places\":[321,60000],\"at\":[0.0,0.0,0.0],\"speed\":3.0}"), "{}", rows[10]);
    for row in rows {
        let depth = row.chars().fold((0i32, 0i32), |(braces, brackets), c| (braces + i32::from(c == '{') - i32::from(c == '}'), brackets + i32::from(c == '[') - i32::from(c == ']')));
        assert!(depth == (0, 0) && row.matches('"').count() % 2 == 0 && !row.contains("NaN") && !row.contains("inf"), "{row}");
    }
}

#[test]
fn the_file_before_stays_beside_the_new_one() {
    let folder = std::env::temp_dir().join(format!("larp-late-{}", std::process::id()));
    let path = folder.join("kayit.jsonl");
    for run in ["first", "second", "third"] {
        let (rows, theirs) = channel();
        rows.send(format!("{{\"k\":\"{run}\"}}")).unwrap();
        drop(rows);
        write(&path, &theirs).unwrap();
    }
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    assert_eq!((read("kayit.jsonl"), read("kayit.onceki.jsonl")), ("{\"k\":\"third\"}\n".into(), "{\"k\":\"second\"}\n".into()));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_line_of_the_log_says_what_they_waited_for() {
    let mut told = Told { asked: 1000, there: 940, longest: 2400, gone: 3, before: 200, spent: 90_000.0, frames: 300, ..Told::default() };
    told.count(0, Took { all: 40, line: 40, ..Took::default() });
    told.count(0, Took { all: 400, line: 300, begin: 40, read: 60 });
    told.count(2, Took { all: 2400, line: 1500, begin: 60, read: 840 });
    let line = said(&told, 12);
    assert!(line.contains("of 1000 asked for by what is in view 940 were as fine already; of those that had nothing came 2 (50 % within 0.1 s, 50 % within 0.25, 100 % within 1, 0 after more than 2)"), "{line}");
    assert!(line.contains("of those that were coarser 1 (0 % within 0.1 s, 0 % within 0.25, 0 % within 1, 1 after more than 2)"), "{line}");
    assert!(line.contains("waited 64 % of it in the line, 4 % for their job to begin, 32 % for its reads, 0 % nobody knows where; 2400 ms at the most; 3 were gone before they came, 200 were there before they were in view, 12 on their way") && line.ends_with("300 us of this a frame"), "{line}");
}

/// What the two hooks stand before, in the retail image itself, and what the title reads there: its lines and their limits.
#[test]
#[ignore = "requires LARP_TEST_SCARLETT_EXE pointing to the retail Scarlett PE binary"]
fn the_places_are_those_of_the_retail_image() {
    let image = std::fs::read(std::env::var("LARP_TEST_SCARLETT_EXE").expect("set LARP_TEST_SCARLETT_EXE")).expect("read the PE image");
    assert_eq!(blake3::hash(&image).to_hex().as_str(), BUILD);
    let info = larp_pe::ImageInfo::parse(&image).expect("parse the PE image");
    let at = |rva: usize| info.rva_to_file_offset(rva as u32).expect("in the image") as usize;
    // An instruction's operand, as far from its end as its last four bytes, or those before `more` others, say.
    let operand = |rva: usize, bytes: &[u8], more: usize| {
        let from = at(rva);
        assert_eq!(&image[from..from + bytes.len()], bytes, "title+{rva:#x}");
        let far = i32::from_le_bytes(image[from + bytes.len()..from + bytes.len() + 4].try_into().unwrap());
        (rva + bytes.len() + 4 + more).wrapping_add_signed(far as isize)
    };
    assert_eq!([around::ASK, VIEWS].map(|rva| <[u8; 6]>::try_from(&image[at(rva)..at(rva) + 6]).unwrap()), [BEGINS; 2]);
    // The one place that calls the second, for each view, with the lists where they are taken to be, and what the title reads of a list.
    assert_eq!(operand(0xF4_9CD9, &[0xE8], 0), VIEWS);
    assert_eq!(image[at(0xF4_9CC9)..at(0xF4_9CC9) + 8], [0x49, 0x8D, 0x94, 0x08, 0x30, 0x02, 0x00, 0x00]);
    assert_eq!(image[at(VIEWS + 0x10)..at(VIEWS + 0x17)], [0x48, 0x8B, 0x7A, 0x08, 0x8B, 0x5A, 0x04]);
    // Ten lists of sets, one behind the other.
    assert_eq!(image[at(0x555_AD43)..at(0x555_AD43) + 5], [0x48, 0x8D, 0x44, 0x0A, 0x50]);
    assert_eq!(image[at(0x555_AF4C)..at(0x555_AF4C) + 4], [0x49, 0x83, 0xFC, 0x0A]);
    assert_eq!(image[at(jobs::START)..at(jobs::START) + 6], [0x56, 0x53, 0x48, 0x83, 0xEC, 0x38]);
    // The lines, the last of them first, and the title's own limits where a texture is let into a job.
    assert_eq!(operand(jobs::START + 6, &[0x66, 0x83, 0x3D], 1), jobs::LINES + 12);
    assert_eq!(operand(0xF_CF7C, &[0x44, 0x3B, 0x0D], 0), jobs::LIMITS);
    // The three tables, where the title makes them of their pools.
    assert_eq!([(0x5B1_3A18, [0x48, 0x8B, 0x05]), (0x5B1_3A1F, [0x4C, 0x8B, 0x05]), (0x5B1_3A26, [0x48, 0x8B, 0x15])].map(|(rva, bytes)| operand(rva, &bytes, 0)), [POOL_OF_NODES, POOL_OF_PIECES, POOL_OF_TREES]);
    assert_eq!([(0x5B1_3A30, [0x48, 0x89, 0x0D]), (0x5B1_3A3A, [0x48, 0x89, 0x0D]), (0x5B1_3A44, [0x48, 0x89, 0x0D])].map(|(rva, bytes)| operand(rva, &bytes, 0)), [NODES, PIECES, TREES]);
    // The jobs' lists, where it puts a new one at the end, and the places there are.
    assert_eq!((operand(0x43C_53E7, &[0x48, 0x8B, 0x05], 0), operand(0x43C_53F0, &[0x48, 0x8D, 0x05], 0), operand(0x12_1F96, &[0x48, 0x8B, 0x0D], 0)), (jobs::THEIR_LAST, jobs::TO_BEGIN, jobs::READING));
    assert_eq!((operand(0x43C_511F, &[0x03, 0x05], 0), operand(0x43C_5125, &[0x3B, 0x05], 0)), (jobs::SLOTS[0], jobs::SLOTS[1]));
    assert_eq!((operand(0x4DE_E8D2, &[0x48, 0x8B, 0x0D], 0), operand(0x4DE_E916, &[0x48, 0x8D, 0x15], 0), operand(0x50E_2134, &[0x48, 0x8D, 0x15], 0)), (SLOTS, FIRSTS, FILES));
}
