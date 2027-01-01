// SPDX-License-Identifier: GPL-3.0-or-later

//! The films of the title's own functions are of LarpSandwich Native by MochaMishu, read in Tequila v1.0.0 (`fade_in_tests.rs`), GPL-3.0-or-later.

use super::*;
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE, PAGE_NOACCESS, VirtualAlloc, VirtualFree};

/// Memory laid out as the title's image: only the pages that are written exist.
pub(super) struct Image {
    pub base: usize,
}

const SIZE: usize = 0xB00_0000;

impl Image {
    pub fn new() -> Image {
        // SAFETY: addresses kept for this test alone.
        let base = unsafe { VirtualAlloc(std::ptr::null(), SIZE, MEM_RESERVE, PAGE_NOACCESS) } as usize;
        assert_ne!(base, 0);
        Image { base }
    }

    pub fn write(&self, at: usize, bytes: &[u8]) {
        assert!(at + bytes.len() <= SIZE);
        // SAFETY: inside the addresses kept above; the pages of these bytes are made first (again changes nothing).
        unsafe {
            assert!(!VirtualAlloc((self.base + at) as *const _, bytes.len(), MEM_COMMIT, PAGE_EXECUTE_READWRITE).is_null());
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), (self.base + at) as *mut u8, bytes.len());
        }
    }

    /// Bytes that were written before.
    pub fn read(&self, at: usize, len: usize) -> Vec<u8> {
        // SAFETY: made in `write`.
        unsafe { std::slice::from_raw_parts((self.base + at) as *const u8, len) }.to_vec()
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        // SAFETY: made in `new`, and nothing runs in it any more.
        unsafe { VirtualFree(self.base as *mut _, 0, MEM_RELEASE) };
    }
}

/// The retail program, laid out in memory as Windows would, for good. Nothing of it runs but what a test calls.
pub(super) fn lay_out() -> usize {
    let file = std::fs::read(std::env::var("LARP_TEST_SCARLETT_EXE").expect("set LARP_TEST_SCARLETT_EXE")).expect("read the PE image");
    assert_eq!(blake3::hash(&file).to_hex().as_str(), BUILD);
    let info = larp_pe::ImageInfo::parse(&file).expect("parse the PE image");
    // SAFETY: memory of the test's own, as large as the program says; each section lies in it, and so do the headers in front of them.
    let base = unsafe { VirtualAlloc(std::ptr::null(), info.size_of_image as usize, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE) } as usize;
    assert_ne!(base, 0);
    let put = |at: usize, bytes: &[u8]| unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), (base + at) as *mut u8, bytes.len()) };
    put(0, &file[..0x400]);
    for section in &info.sections {
        put(section.rva as usize, &file[section.file_offset as usize..][..section.file_size.min(section.virtual_size) as usize]);
    }
    // Its own addresses, for where it lies now.
    const PREFERRED: u64 = 0x1_4000_0000;
    let table = info.sections.iter().find(|s| s.name.starts_with(".reloc")).expect("it can be moved");
    let blocks = &file[table.file_offset as usize..][..table.file_size.min(table.virtual_size) as usize];
    let u32_at = |at: usize| u32::from_le_bytes(blocks[at..at + 4].try_into().unwrap());
    let mut at = 0;
    while at + 8 <= blocks.len() && u32_at(at + 4) >= 8 {
        let (page, bytes) = (u32_at(at) as usize, u32_at(at + 4) as usize);
        for entry in blocks[at + 8..at + bytes].chunks_exact(2).map(|e| u16::from_le_bytes([e[0], e[1]])).filter(|e| e >> 12 == 10) {
            let place = (base + page + usize::from(entry & 0xFFF)) as *mut u64;
            // SAFETY: the table names places in the program.
            unsafe { place.write_unaligned(place.read_unaligned().wrapping_sub(PREFERRED).wrapping_add(base as u64)) };
        }
        at += bytes;
    }
    base
}

#[test]
fn a_thing_comes_in_the_same_time_however_many_pictures_that_is() {
    // The console's 60, and 30, 17 and 12 pictures a second.
    for (fps, most) in [(120, 0.31), (60, 0.31), (30, 0.31), (17, 0.31), (12, 0.42)] {
        let micros = 1_000_000 / fps;
        let pictures = ALL.div_ceil(step(micros));
        let took = f64::from(pictures * micros) / 1e6;
        assert!((0.25..most).contains(&took), "{fps}: {pictures} pictures, {took:.3} s");
    }
    // Never faster than the title, and never not at all.
    assert_eq!([0, 1, 16_667, 59_000, 200_000, u32::MAX].map(step), [1, 1, 15, 51, 51, 51]);
    assert_eq!([0, 4_000, 16_667, 33_333, 59_000, 200_000].map(steps_of_a_tree), [12, 12, 12, 7, 4, 4]);
}

#[test]
fn one_long_picture_does_not_count_for_much() {
    let mut lasts = lately(0, 16_000);
    assert_eq!(lasts, 16_000);
    lasts = lately(lasts, 900_000);
    assert_eq!(lasts, (16_000 * 7 + 200_000) / 8);
    for _ in 0..40 {
        lasts = lately(lasts, 16_000);
    }
    assert!((16_000..16_300).contains(&lasts), "{lasts}");
}

#[test]
fn only_what_stands_near_and_props_begin_with_nothing() {
    assert_eq!((&MASK_OURS[..6], &MASK_OURS[6..]), (&MASK_BYTES[..6], &[0b10_0001, 0, 0, 0][..]));
    assert_eq!(MASK + MASK_BYTES.len() + u32::from_le_bytes(MASK_BYTES[2..6].try_into().unwrap()) as usize, 0x9DF_7330);
}

#[test]
fn it_is_put_in_as_a_whole_or_not_at_all() {
    let image = Image::new();
    let places = [(MASK, &MASK_BYTES[..]), (STEP, &STEP_BYTES)];
    places.iter().for_each(|&(at, bytes)| image.write(at, bytes));
    for (at, bytes) in places {
        for n in [0, bytes.len() - 1] {
            image.write(at + n, &[bytes[n] ^ 1]);
            // SAFETY: the test's own image, of which nothing runs.
            assert!(unsafe { place(image.base) }.is_err());
            image.write(at, bytes);
            places.iter().for_each(|&(at, bytes)| assert_eq!(image.read(at, bytes.len()), bytes));
        }
    }
    // SAFETY: as above.
    unsafe { place(image.base) }.unwrap();
    assert_eq!(image.read(MASK, 10), MASK_OURS);
    assert_eq!((image.read(STEP, 8)[0], &image.read(STEP, 8)[5..]), (0xE8, &[0x90; 3][..]));
}

/// The changed place itself, with the program's `add`, `cmp` and `cmovb` of our own around it: what comes out, and that no register but the two changes.
#[test]
fn the_step_is_what_this_picture_has() {
    // mov eax, 7; <the place>; add eax, edx; ret (of ecx and edx, as the first two arguments are)
    let image = Image::new();
    image.write(STEP - 5, &[0xB8, 7, 0, 0, 0]);
    image.write(STEP, &STEP_BYTES);
    image.write(STEP + 8, &[0x01, 0xD0, 0xC3]);
    image.write(MASK, &MASK_BYTES);
    // SAFETY: the few instructions above.
    let run: extern "system" fn(u32, u32) -> u32 = unsafe { std::mem::transmute(image.base + STEP - 5) };
    assert_eq!([run(0, 255), run(204, 255), run(250, 255), run(0, 40)], [7 + 51, 7 + 255, 7 + 255, 7 + 40]);
    // SAFETY: the test's own image; nobody runs it just now.
    unsafe { place(image.base) }.unwrap();
    let was = ADDED.swap(15, Relaxed);
    assert_eq!([run(0, 255), run(204, 255), run(250, 255), run(0, 10)], [7 + 15, 7 + 219, 7 + 255, 7 + 10]);
    ADDED.store(was, Relaxed);
}

const BYTES: usize = 0x200;
type First = extern "system" fn(*mut u8, *const u64, u64, u64, u8, u8, u8);
type Second = extern "system" fn(*mut u8, *const u64, u64, u32, u8);

/// A thing with what the title's two functions read.
struct Thing([u128; BYTES / 16]);

impl Thing {
    fn at(&mut self) -> *mut u8 {
        self.0.as_mut_ptr().cast()
    }

    fn put<T: Copy>(&mut self, at: usize, value: T) {
        assert!(at + size_of::<T>() <= BYTES);
        // SAFETY: within the thing.
        unsafe { self.at().add(at).cast::<T>().write_unaligned(value) };
    }

    fn seen(&mut self) -> u8 {
        // SAFETY: as above.
        unsafe { self.at().add(0x90).read() }
    }
}

/// What is seen of a house and of its coarse model, picture by picture, from the one on in which the house is there.
fn film(base: usize) -> Vec<(u8, u8)> {
    let drawing = Box::new([0u128; 0x20]);
    let mut pair = [Thing([0; BYTES / 16]), Thing([0; BYTES / 16])];
    let far = pair[1].at() as usize;
    for thing in &mut pair {
        thing.put(0x30, 1u8);
        thing.put(0x92, 0xFFFFu16);
        thing.put(0x28, drawing.as_ptr() as usize);
    }
    pair[0].put(0x80, far);
    pair[0].put(0x94, 0x40u8);
    [(0x8C, 1u16), (0x8E, 1), (0x96, 1)].into_iter().for_each(|(at, value)| pair[1].put(at, value));
    // SAFETY: a copy of the program.
    let (one, two): (First, Second) = unsafe { (std::mem::transmute(base + 0x262_8250), std::mem::transmute(base + 0x4E6_9E70)) };
    // All there by distance, and in sight, in the picture before too.
    let seen = [255u64 | 1 << 8, 4];
    (0..24)
        .map(|_| {
            // SAFETY: the program's word for this picture, as the code that is changed writes it.
            unsafe { ((base + 0x9DF_7330) as *mut u32).write(((base + MASK + 6) as *const u32).read_unaligned()) };
            for thing in pair.iter_mut().rev() {
                one(thing.at(), seen.as_ptr(), 1, 0, 0, 1, 0);
            }
            for thing in &mut pair {
                two(thing.at(), seen.as_ptr(), 0, 0, 0);
            }
            (pair[0].seen(), pair[1].seen())
        })
        .collect()
}

/// With the title's own functions, as they are and with the two places changed.
#[test]
#[ignore = "requires LARP_TEST_SCARLETT_EXE pointing to the retail Scarlett PE binary"]
fn a_house_comes_in_over_its_coarse_model_and_nothing_is_missing_meanwhile() {
    let base = lay_out();
    // SAFETY: the camera has not jumped, says this byte of the copy.
    unsafe { ((base + 0x9DF_7334) as *mut u8).write(1) };
    assert_eq!(film(base)[0].0, 255, "the title by itself: at once");
    // SAFETY: the copy, of which nothing runs.
    unsafe { place(base) }.unwrap();
    for added in [51, 17] {
        let was = ADDED.swap(added, Relaxed);
        let ours = film(base);
        ADDED.store(was, Relaxed);
        let pictures = 255 / added as usize;
        assert!((0..pictures).all(|i| usize::from(ours[i].0) == (i + 1) * added as usize), "{added}: {ours:?}");
        assert!(ours[pictures..].iter().all(|f| f.0 == 255), "{ours:?}");
        assert!(ours[..pictures - 1].iter().all(|f| f.1 == 255 || f.0.saturating_add(f.1) == 255), "nothing is missing while it comes: {ours:?}");
        assert_eq!(ours[23], (255, 0), "then the house alone");
    }
}
