// SPDX-License-Identifier: GPL-3.0-or-later

//! What stands around the camera whose model is not there yet: asked for before the camera is near enough for the title to want it.
//!
//! An object without its model is not drawn, or as its coarse stand-in: it springs up once the model is there. Its textures cannot be asked for either
//! before that ([`super::NEEDS`] has nothing for it). The title brings the models of a place in one go before it puts the player there: for each object of
//! that place, `request(cell, number of the model's file, 2)` (`title+0x266A930`), and the cell holds the file until another one, or none, is asked for in it.
//!
//! So it is done here, with the same function and the same test of who needs it, for what the search of [`super`] finds: around the camera, and along the
//! way of a drive. The nearest first, and no more than [`AT_ONCE`] on their way, so that nothing else waits for them. A cell gives its model back when
//! nothing with that model stands around any more ([`GONE`]), and all do at once where there is no room, or no search.
//!
//! The place is that of the textures ([`super::APART`]): two calls later in the same function the title asks for files with this very function
//! (`title+0x2203440`), so that it holds nothing there that this could wait for.
//!
//! `LARP_MODELS_AROUND=1`: the above, with `LARP_TEXTURES_AROUND`; unset or 0: as the title has it.

use std::collections::HashMap;
use std::sync::atomic::AtomicU32;

use super::read;

pub(in super::super) const SWITCH: &str = "LARP_MODELS_AROUND";

/// `(model, where to)`: the number of a model's file.
const FILE_OF: usize = 0x4F4_3730;
const FILE_OF_BYTES: [u8; 17] = [0x89, 0xC8, 0xF7, 0xD0, 0xA9, 0xFF, 0xFF, 0x3F, 0x00, 0x74, 0x1C, 0x41, 0x89, 0xC8, 0x8B, 0x05, 0xE4];
/// `(cell, number of a file or none, who asks)`: gives back what the cell held, and asks for the file.
const REQUEST: usize = 0x4FE_FC40;
const REQUEST_BYTES: [u8; 21] = [0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x89, 0xD6, 0xBA, 0x00, 0x00, 0x00, 0x80, 0xF0, 0x0F, 0xC1, 0x11];

pub(super) const KNOWN: [(usize, &[u8]); 2] = [(FILE_OF, &FILE_OF_BYTES), (REQUEST, &REQUEST_BYTES)];

/// No file, as a cell has it, and no model.
const NO_FILE: u32 = 0x0FFF_FFFF;
const NO_MODEL: u32 = 0x3F_FFFF;
/// Who asks for the objects of a place.
const OWNER: u16 = 2;

/// So many models at the most are held.
const CELLS_ALL: usize = 512;
/// So many at the most are on their way.
const AT_ONCE: usize = 48;
/// So many searches without it: nothing with that model stands around any more. On a drive it is behind the car for good: at 170 km/h all [`CELLS_ALL`]
/// were full of what had been passed, and none was left for what lay ahead (2026-12-30).
const GONE: u32 = 8;
const GONE_ON_A_DRIVE: u32 = 3;
/// So many searches after it was asked for, one that has not come counts no more as on its way: it must not keep the others waiting.
const LATE: u32 = 20;
/// So many cells at the most change in one frame.
const A_FRAME: usize = 24;

static CELLS: [AtomicU32; CELLS_ALL] = [const { AtomicU32::new(NO_FILE) }; CELLS_ALL];

/// The model of an object, and whether it is there. Nothing: it has none that comes and goes.
///
/// # Safety
/// `object` is one of the title's.
pub(in super::super) unsafe fn model_of(object: usize) -> Option<(u32, bool)> {
    // SAFETY: by contract; what an object is made after outlives it.
    unsafe {
        let made_after: usize = read(object + 0x20);
        if made_after == 0 {
            return None;
        }
        let (model, marks): (u32, u8) = (read(made_after + 0x5C), read(made_after + 0x84));
        // (As the title asks whether a place is there, title+0x5406E70: what kind of file, whether it is there, and whether it is another's.)
        (model & NO_MODEL != NO_MODEL && marks & 0x40 == 0 && marks & 3 != 0).then_some((model, marks & 8 != 0))
    }
}

/// A model we hold.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    cell: usize,
    /// The last search that found something with it, and whether it was there.
    seen: u32,
    there: bool,
    /// The search it was asked for after.
    asked: u32,
}

/// What is to happen to a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Order {
    cell: usize,
    model: Option<u32>,
}

pub(super) struct Models {
    held: HashMap<u32, Held>,
    free: Vec<usize>,
    /// Those the last search missed, the nearest at the end.
    missing: Vec<u32>,
    searches: u32,
    drives: bool,
    told: Told,
}

/// What happened since the last line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Told {
    /// Models that were not there, in one search at the most.
    missing: usize,
    asked: u32,
    came: u32,
    held: usize,
    gone: u32,
}

impl Models {
    pub(super) fn new() -> Models {
        Models { held: HashMap::new(), free: (0..CELLS_ALL).rev().collect(), missing: Vec::new(), searches: 0, drives: false, told: Told::default() }
    }

    /// A search has found objects with these models, each with its turn. `drives`: it looked along the way of a drive.
    pub(super) fn take(&mut self, found: impl Iterator<Item = (f32, u32, bool)>, drives: bool) {
        self.drives = drives;
        self.searches = self.searches.wrapping_add(1);
        let mut missing: HashMap<u32, f32> = HashMap::new();
        for (turn, model, there) in found {
            if let Some(held) = self.held.get_mut(&model) {
                self.told.came += u32::from(there && !held.there);
                (held.seen, held.there) = (self.searches, there);
            }
            if !there {
                missing.entry(model).and_modify(|nearest| *nearest = nearest.min(turn)).or_insert(turn);
            }
        }
        self.told.missing = self.told.missing.max(missing.len());
        let mut missing: Vec<_> = missing.into_iter().filter(|(model, _)| !self.held.contains_key(model)).collect();
        missing.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(b.0.cmp(&a.0)));
        self.missing = missing.into_iter().map(|(model, _)| model).collect();
    }

    /// The cells to change in this frame. `room`: for more; `any`: for those there are.
    fn orders(&mut self, room: bool, any: bool) -> Vec<Order> {
        let mut orders = Vec::new();
        let gone = if self.drives { GONE_ON_A_DRIVE } else { GONE };
        let over = |held: &Held| !any || self.searches.wrapping_sub(held.seen) >= gone;
        let over: Vec<u32> = self.held.iter().filter(|(_, held)| over(held)).map(|(model, _)| *model).take(A_FRAME).collect();
        for model in over {
            if let Some(Held { cell, .. }) = self.held.remove(&model) {
                orders.push(Order { cell, model: None });
                self.free.push(cell);
                self.told.gone += 1;
            }
        }
        if !any {
            self.missing.clear();
        }
        if room && any {
            let mut coming = self.held.values().filter(|held| !held.there && self.searches.wrapping_sub(held.asked) < LATE).count();
            while coming < AT_ONCE && orders.len() < A_FRAME {
                let Some(model) = self.missing.pop() else { break };
                let Some(cell) = self.free.pop() else { break };
                self.held.insert(model, Held { cell, seen: self.searches, there: false, asked: self.searches });
                orders.push(Order { cell, model: Some(model) });
                self.told.asked += 1;
                coming += 1;
            }
        }
        self.told.held = self.told.held.max(self.held.len());
        orders
    }

    /// Gives back and asks for what is due in this frame.
    ///
    /// # Safety
    /// The title is mapped at `base`, its code is what was compared ([`KNOWN`]), and this is a thread and a place it asks for files at.
    pub(super) unsafe fn frame(&mut self, base: usize, room: bool, any: bool) {
        for Order { cell, model } in self.orders(room, any) {
            // SAFETY: by contract; the signatures are from their code, and the cell stays where it is for ever.
            unsafe {
                let file_of: unsafe extern "system" fn(u32, *mut u32) = std::mem::transmute(base + FILE_OF);
                let request: unsafe extern "system" fn(*const AtomicU32, u32, u16) = std::mem::transmute(base + REQUEST);
                let mut file = NO_FILE;
                if let Some(model) = model {
                    file_of(model, &mut file);
                }
                request(&CELLS[cell], file, OWNER);
            }
        }
    }

    /// How it went since the last line.
    pub(super) fn said(&mut self) -> String {
        let Told { missing, asked, came, held, gone } = std::mem::take(&mut self.told);
        format!("; models: {missing} of those around were not there at the most, {asked} asked for early, {came} of them came, {held} held at the most, {gone} given back")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there(models: &[u32]) -> impl Iterator<Item = (f32, u32, bool)> + '_ {
        models.iter().map(|&model| (0.0, model, true))
    }

    #[test]
    fn the_nearest_that_is_missing_goes_first_and_once() {
        let mut models = Models::new();
        models.take([(9.0, 1, false), (3.0, 2, false), (5.0, 3, true), (4.0, 1, false), (2.0, 1, false)].into_iter(), false);
        assert_eq!(models.orders(true, true), [Order { cell: 0, model: Some(1) }, Order { cell: 1, model: Some(2) }]);
        assert_eq!(models.orders(true, true), [], "each once");
        models.take([(9.0, 1, true), (3.0, 2, false)].into_iter(), false);
        assert_eq!(models.orders(true, true), [], "one is there, and the other is on its way");
        assert_eq!(models.told, Told { missing: 2, asked: 2, came: 1, held: 2, gone: 0 });
        assert_eq!(models.said(), "; models: 2 of those around were not there at the most, 2 asked for early, 1 of them came, 2 held at the most, 0 given back");
        assert_eq!(models.told, Told::default());
    }

    #[test]
    fn a_model_goes_back_when_nothing_of_it_stands_around() {
        let mut models = Models::new();
        models.take([(1.0, 7, false), (2.0, 8, false)].into_iter(), false);
        models.orders(true, true);
        for _ in 0..GONE - 1 {
            models.take(there(&[8]), false);
            assert_eq!(models.orders(true, true), []);
        }
        models.take(there(&[8]), false);
        assert_eq!(models.orders(true, true), [Order { cell: 0, model: None }]);
        // Its cell is the next one's.
        models.take([(1.0, 9, false)].into_iter(), false);
        assert_eq!(models.orders(true, true), [Order { cell: 0, model: Some(9) }]);
        // On a drive it is behind the car, and goes sooner.
        (0..GONE_ON_A_DRIVE - 1).for_each(|_| models.take(there(&[8]), true));
        assert_eq!(models.orders(true, true), []);
        models.take(there(&[8]), true);
        assert_eq!(models.orders(true, true), [Order { cell: 0, model: None }]);
    }

    #[test]
    fn without_room_nothing_more_and_without_any_all_go_back() {
        let mut models = Models::new();
        models.take([(1.0, 7, false)].into_iter(), false);
        assert_eq!(models.orders(false, true), [], "no room for more");
        assert_eq!(models.orders(true, true).len(), 1);
        models.take([(1.0, 7, false), (1.0, 8, false)].into_iter(), false);
        assert_eq!(models.orders(false, false), [Order { cell: 0, model: None }]);
        assert_eq!(models.orders(true, true), [], "and the next search says what is missing");
        assert_eq!((models.held.len(), models.free.len()), (0, CELLS_ALL));
    }

    #[test]
    fn only_so_many_are_on_their_way_and_only_so_many_are_held() {
        let mut models = Models::new();
        let all: Vec<u32> = (0..2 * CELLS_ALL as u32).collect();
        let mut had: Vec<u32> = Vec::new();
        for _ in 0..200 {
            models.take(all.iter().map(|model| (*model as f32, *model, had.contains(model))), false);
            let now: Vec<Order> = (0..10).flat_map(|_| models.orders(true, true)).collect();
            assert!(now.len() <= AT_ONCE);
            had = models.held.keys().copied().collect();
        }
        assert_eq!((models.held.len(), models.free.len()), (CELLS_ALL, 0));
        assert!((0..CELLS_ALL as u32).all(|near| models.held.contains_key(&near)), "the nearest");
        let mut cells: Vec<_> = models.held.values().map(|held| held.cell).collect();
        cells.sort_unstable();
        assert!(cells.into_iter().eq(0..CELLS_ALL), "each in a cell of its own");
        // And all go back, a few in each frame.
        let mut frames = 0;
        while !models.held.is_empty() {
            assert!(models.orders(true, false).len() <= A_FRAME);
            frames += 1;
        }
        assert_eq!((frames, models.free.len()), (CELLS_ALL.div_ceil(A_FRAME), CELLS_ALL));
    }

    #[test]
    fn those_that_never_come_do_not_keep_the_others_waiting() {
        let mut models = Models::new();
        let all: Vec<_> = (0..2 * AT_ONCE as u32).map(|model| (model as f32, model, false)).collect();
        let mut asked = Vec::new();
        for _ in 0..=LATE {
            models.take(all.iter().copied(), false);
            asked.push((0..4).map(|_| models.orders(true, true).len()).sum::<usize>());
        }
        assert_eq!((asked[0], asked[LATE as usize]), (AT_ONCE, AT_ONCE));
        assert_eq!(asked[1..LATE as usize].iter().sum::<usize>(), 0);
    }

    #[test]
    fn a_model_is_known_as_the_title_knows_it() {
        let made_after = [0u64; 0x20];
        let object = [0u64, 0, 0, 0, made_after.as_ptr() as u64, 0];
        let at = made_after.as_ptr() as usize;
        let with = |model: u32, marks: u8| {
            // SAFETY: our own memory, as large as these places.
            unsafe {
                super::super::write(at + 0x5C, model);
                super::super::write(at + 0x84, marks);
                model_of(object.as_ptr() as usize)
            }
        };
        assert_eq!(with(0x40_1234, 2), Some((0x40_1234, false)));
        assert_eq!(with(0x40_1234, 2 | 8), Some((0x40_1234, true)));
        assert_eq!(with(0x40_1234, 0), None, "it has no file");
        assert_eq!(with(0x40_1234, 2 | 0x40), None, "another's");
        assert_eq!(with(0x7F_FFFF, 2), None, "no model");
        // SAFETY: an object that is made after nothing.
        assert_eq!(unsafe { model_of([0u64; 6].as_ptr() as usize) }, None);
    }
}
