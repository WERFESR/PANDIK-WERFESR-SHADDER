use std::sync::atomic::AtomicUsize;

use super::*;

#[test]
fn small_pictures_are_measured_as_closely_as_whole_ones() {
    let ours = |drawn, shown| side(TITLES, drawn, shown);
    // The modes of DLSS at 2560x1440 as the engine rounds them: performance, balanced, quality; then ultra quality and the whole picture.
    assert_eq!([[1280, 720], [1488, 832], [1712, 960], [1968, 1104], [2560, 1440]].map(|drawn| ours(drawn, [2560, 1440])), [16, 16, 16, 32, 32]);
    assert_eq!([[960, 540], [1120, 624], [1280, 720], [1920, 1080]].map(|drawn| ours(drawn, [1920, 1080])), [16, 16, 16, 32]);
    // At 3840x2160 half the width is as much as the title has there itself; more than that is left alone.
    assert_eq!([[1280, 720], [1920, 1080], [2224, 1248], [2560, 1440], [3840, 2160]].map(|drawn| ours(drawn, [3840, 2160])), [16, 16, 32, 32, 32]);
    assert_eq!(squares([1280, 720], OURS), squares([2560, 1440], TITLES));
    assert!(squares([1712, 960], OURS) < 2 * squares([2560, 1440], TITLES));
}

#[test]
fn what_is_not_the_titles_own_square_or_no_size_stays() {
    assert_eq!([8, 16, 0].map(|titles| side(titles, [1280, 720], [2560, 1440])), [8, 16, 0]);
    assert_eq!([[0, 0], [1280, 0], [u32::MAX, 720], [2560, 720]].map(|drawn| side(TITLES, drawn, [2560, 1440])), [32; 4]);
    assert_eq!(side(TITLES, [1280, 720], [0, 0]), 32);
}

static DRAWN: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
static MEMORY: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn sizes(_: *const u8, a: *mut i32, b: *mut i32, c: *mut i32, d: *mut i32, e: *mut i32, f: *mut i32) {
    // SAFETY: the six places the caller gives.
    unsafe {
        (*a, *b, *e, *f) = (2560, 1440, 2560, 1440);
        (*c, *d) = (DRAWN[0].load(Relaxed) as i32, DRAWN[1].load(Relaxed) as i32);
    }
}

/// What the title does with these words.
unsafe extern "system" fn titles_make(settings: *const u8) {
    let base = MEMORY.load(Relaxed);
    let word = |rva: usize| (base + rva) as *mut u32;
    // SAFETY: the memory of the test.
    unsafe {
        let quality = settings.add(QUALITY).cast::<i32>().read_unaligned().clamp(0, 3) as usize;
        let square = *word(LEVELS + quality * LEVEL);
        *word(SQUARES) = DRAWN[0].load(Relaxed).div_ceil(square);
        *word(SQUARES + 4) = DRAWN[1].load(Relaxed).div_ceil(square);
        *word(SIDE) = square;
        *word(OTHER) = (*word(OTHER)).min(square);
    }
}

#[test]
fn the_titles_table_is_as_it_was_behind_each_call() {
    let memory = vec![0u32; (SQUARES + 16) / 4];
    let base = memory.as_ptr() as usize;
    MEMORY.store(base, Relaxed);
    let word = |rva: usize| (base + rva) as *mut u32;
    let mut settings = [0u32; 32];
    settings[QUALITY / 4] = 1;
    // SAFETY: the memory of the test, larger than each place in it.
    unsafe {
        (0..4).for_each(|q| *word(LEVELS + q * LEVEL) = if q == 3 { 8 } else { TITLES });
        (*word(OTHER), *word(SIDE)) = (TITLES, TITLES);
        let mut go = |drawn: [u32; 2], quality: u32| {
            DRAWN.iter().zip(drawn).for_each(|(to, n)| to.store(n, Relaxed));
            settings[QUALITY / 4] = quality;
            let done = make(base, settings.as_ptr().cast(), sizes, titles_make).map(|d| d.0);
            assert_eq!((0..4).map(|q| *word(LEVELS + q * LEVEL)).collect::<Vec<_>>(), [32, 32, 32, 8]);
            assert_eq!(ours(), done);
            (done, *word(SIDE), [*word(SQUARES), *word(SQUARES + 4)], *word(OTHER))
        };
        assert_eq!(go([2560, 1440], 1), (None, 32, [80, 45], 32));
        assert_eq!(go([1280, 720], 1), (Some(16), 16, [80, 45], 16));
        assert_eq!(go([1488, 832], 2), (Some(16), 16, [93, 52], 16));
        // Back to the whole picture: the other squares are the title's again too.
        assert_eq!(go([2560, 1440], 1), (None, 32, [80, 45], 32));
        // (The best of its four is finer than ours, and its own.)
        assert_eq!(go([1280, 720], 3), (None, 8, [160, 90], 8));
        // Behind it nothing stays at 8, as it does without this.
        assert_eq!(go([2560, 1440], 1), (None, 32, [80, 45], 32));
    }
}

#[test]
fn only_a_clear_yes_turns_it_on() {
    assert_eq!([Some("1"), Some(" On "), Some("0"), Some(""), Some("2"), None].map(on), [true, true, false, false, false, false]);
}

/// The bytes and the table in the retail image itself, and that the title reads the squares' side where this says.
#[test]
#[ignore = "requires LARP_TEST_SCARLETT_EXE pointing to the retail Scarlett PE binary"]
fn the_places_are_those_of_the_retail_image() {
    let image = std::fs::read(std::env::var("LARP_TEST_SCARLETT_EXE").expect("set LARP_TEST_SCARLETT_EXE")).expect("read the PE image");
    assert_eq!(blake3::hash(&image).to_hex().as_str(), BUILD);
    let info = larp_pe::ImageInfo::parse(&image).expect("parse the PE image");
    let at = |rva: usize| info.rva_to_file_offset(rva as u32).expect("in the image") as usize;
    let word = |rva: usize| u32::from_le_bytes(image[at(rva)..][..4].try_into().unwrap());
    assert_eq!(image[at(MAKE)..][..MAKE_BYTES.len()], MAKE_BYTES);
    assert_eq!(image[at(SIZES)..][..SIZES_BYTES.len()], SIZES_BYTES);
    assert_eq!([0, 1, 2, 3].map(|q| word(LEVELS + q * LEVEL)), [32, 32, 32, 8]);
    assert_eq!([word(SIDE), word(OTHER)], [32, 32]);
    // `call` of the level's address, `mov esi, [rax]` behind it; the other side, `cmp`, `cmovae`; where the numbers go in the end.
    let far = |rva: usize, from: usize| (rva + from).wrapping_add_signed(word(rva + from - 4) as i32 as isize);
    assert_eq!((image[at(0x1EE_7FF9)], far(0x1EE_7FF9, 5)), (0xE8, 0x545_1E10));
    assert_eq!(image[at(0x1EE_8006)..][..2], [0x8B, 0x30]);
    assert_eq!((far(0x1EE_803F, 7), far(0x1EE_A8A0, 6), far(0x1EE_A8C7, 6), far(0x1EE_A854, 7)), (OTHER, SIDE, OTHER, SQUARES));
    // The title's own line between squares of one place of 16 and of more: `cmp [side], 17`, `jb`.
    assert_eq!((image[at(0x356_83B2)..][..2].to_vec(), image[at(0x356_83B8)], image[at(0x356_83B9)..][..2].to_vec()), (vec![0x83, 0x3D], 17, vec![0x0F, 0x82]));
}
