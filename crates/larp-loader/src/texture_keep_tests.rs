// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

/// Room for everything.
fn roomy() -> Now {
    Now { pool: 3000 * MIB, saves: false, records: 9000, full: [0.4, 0.3], look: 150.0, room: Room { card: Some(1400 << 20), memory: Some(5 << 30), waits: 0, drawn: 0.5 } }
}

#[test]
fn how_long_can_be_asked_for() {
    for (value, more) in [(None, 0), (Some(""), 0), (Some("0"), 0), (Some("off"), 0), (Some("0.5"), 0), (Some(" 15 "), 14_500), (Some("2.5"), 2000), (Some("60"), 59_500)] {
        assert_eq!(asked(value), Some(more), "{value:?}");
    }
    for wrong in ["-1", "61", "long", "nan"] {
        assert_eq!(asked(Some(wrong)), None, "{wrong}");
    }
}

#[test]
fn with_room_all_of_it_and_whatever_narrows_first_decides() {
    assert_eq!(share(&roomy()).0, 1.0);
    let with = |change: fn(&mut Now)| {
        let mut now = roomy();
        change(&mut now);
        share(&now)
    };
    assert_eq!(with(|n| n.pool = 1024 * MIB), (0.5, Why::Pool));
    assert_eq!(with(|n| n.pool = 400 * MIB), (0.0, Why::Pool));
    assert_eq!(with(|n| n.saves = true), (0.0, Why::Saves));
    assert_eq!(with(|n| n.records = 42_000), (0.5, Why::Records));
    assert_eq!(with(|n| n.records = 70_000), (0.0, Why::Records));
    assert_eq!(with(|n| n.full = [0.3, 0.95]), (0.0, Why::Counts));
    assert_eq!(with(|n| n.look = 1000.0), (0.5, Why::Look));
    assert_eq!(with(|n| n.room.card = Some(640 << 20)), (0.5, Why::Card));
    assert_eq!(with(|n| n.room.card = Some(-(900 << 20))), (0.0, Why::Card));
    assert_eq!(with(|n| n.room.memory = Some(1 << 30)), (0.5, Why::Memory));
    // The least of them, and nothing is made of what nobody knows.
    assert_eq!(with(|n| (n.look, n.room.card) = (1000.0, Some(300 << 20))).1, Why::Card);
    assert_eq!(with(|n| n.room = Room::default()).0, 1.0);
}

#[test]
fn the_life_changes_by_steps() {
    // Up slowly, down faster, and down at once where there is no room at all.
    assert_eq!((towards(0, 14_500, false), towards(14_450, 14_500, false), towards(14_500, 14_500, false)), (100, 14_500, 14_500));
    assert_eq!((towards(14_500, 0, false), towards(100, 0, false), towards(14_500, 14_400, false)), (14_250, 0, 14_400));
    assert_eq!((towards(14_500, 0, true), towards(2000, 0, true)), (12_000, 0));
    let mut now = 14_500;
    let frames = std::iter::repeat_with(|| {
        now = towards(now, 0, true);
        now
    });
    assert_eq!(frames.take_while(|&n| n > 0).count(), 5, "six frames for all of it");
}

#[test]
fn a_record_is_over_when_the_title_says_or_later() {
    assert_eq!((end(500, 0), end(500, 14_500), end(2000, 1000)), (500, 15_000, 3000));
    // The age ends at 65,535: nothing may live for good.
    assert_eq!(end(500, MOST), 60_500);
    assert_eq!(end(65_535, 500), 65_535);
    MORE.store(0, Relaxed);
    assert_eq!([499, 500, 501].map(|age| over(age, 500)), [false, true, true]);
    // What is asked for around the camera is over when it says, however long the others live.
    MORE.store(14_500, Relaxed);
    assert_eq!([over(500, 500), over(15_000, 500), over(around::LIFE - 1, around::LIFE), over(around::LIFE, around::LIFE)], [false, true, false, true]);
    MORE.store(0, Relaxed);
}

#[test]
fn a_fast_drive_takes_less_away_with_room_and_nothing_else_changes() {
    assert_eq!([(1.0, 0), (1.0, 249), (0.5, 100), (1.0, 250), (0.49, 0), (0.25, 900), (0.2, 0), (0.0, 0)].map(|(share, waits)| Drive::of(share, waits)), {
        use Drive::*;
        [All, All, All, Second, Second, Second, Title, Title]
    });
    let never = || -> u8 { panic!("the title's rule is not asked") };
    assert_eq!([1, 2, 3, 5].map(|wanted| step(Drive::All, wanted, 0, never)), [1, 2, 3, 5]);
    assert_eq!([1, 2, 3, 5].map(|wanted| step(Drive::Second, wanted, 0, never)), [1, 2, 2, 2]);
    // What is finer already is not made coarser by it.
    assert_eq!(step(Drive::Second, 5, 3, never), 3);
    assert_eq!(step(Drive::Title, 5, 3, || titles_step(5, false, false)), 2);
    // (wanted, small, less): the title's four ways out.
    assert_eq!([(5, true, false), (5, true, true), (5, false, true), (5, false, false), (1, false, false)].map(|(w, s, l)| titles_step(w, s, l)), [0, 0, 1, 2, 1]);
}

#[test]
fn they_get_as_fine_as_the_screen_shows_them_while_there_is_ample_room() {
    let near = |drawn: f32, wide: f32| assert!((larger(drawn) - wide).abs() < 1e-4, "{drawn}");
    for (drawn, wide) in [(0.0, 1.0), (1.0, 1.0), (1.5, 1.0), (2.0 / 3.0, 1.5), (0.58, 1.724_14), (0.5, 2.0), (1.0 / 3.0, 2.0), (f32::NAN, 1.0)] {
        near(drawn, wide);
    }
    let with = |was: u32, change: fn(&mut Now)| {
        let mut now = roomy();
        change(&mut now);
        finer(was, &now)
    };
    assert_eq!((with(0, |_| ()), with(999, |_| ()), with(1000, |_| ())), (2, 1000, 1000));
    // Neither ample nor little: as it is. So it does not come and go.
    for middle in [|n: &mut Now| n.pool = 1000 * MIB, |n: &mut Now| n.room.card = Some(500 << 20), |n: &mut Now| n.room.waits = 900, |n: &mut Now| n.full = [0.8, 0.1]] {
        assert_eq!(with(400, middle), 400);
    }
    for little in [|n: &mut Now| n.pool = 700 * MIB, |n: &mut Now| n.room.card = Some(-5), |n: &mut Now| n.saves = true, |n: &mut Now| n.room.memory = Some(100 << 20)] {
        assert_eq!((with(400, little), with(4, little)), (390, 0));
    }
    // Nobody says what there is on the card or in the PC: the pool alone decides.
    assert_eq!(with(400, |n| (n.room.card, n.room.memory) = (None, None)), 402);
}

#[test]
fn the_line_says_what_held_them_back() {
    let mut told = Told { frames: 200, more: 200 * 14_500, records: 12_345, full: [0.61, 0.2], look: 210.0, longest: 640.0, fast: [0, 20, 80], ..Told::NEW };
    let line = said(&told);
    assert!(line.starts_with("textures kept: 15.0 s after they were last in view, over 200 frames; nothing held them back; 12345 records at the most, looked through in 210 us a frame, 640 at the most"), "{line}");
    assert!(line.ends_with("61 and 20 % full at the most; frames of a fast drive: 80 with every step, 20 with two, 0 as the title has it; made for a picture 1.00 times as wide as drawn, of 1.00"), "{line}");
    (told.held[Why::Card as usize], told.held[Why::Pool as usize]) = (7, 3);
    assert!(said(&told).contains("held back in so many frames by the title's pool 3, the card's memory 7;"));
    assert_eq!(WHYS.len(), told.held.len());
}

/// The bytes in the retail image itself, and what follows the two short functions that are replaced.
#[test]
#[ignore = "requires LARP_TEST_SCARLETT_EXE pointing to the retail Scarlett PE binary"]
fn the_bytes_are_those_of_the_retail_image() {
    let image = std::fs::read(std::env::var("LARP_TEST_SCARLETT_EXE").expect("set LARP_TEST_SCARLETT_EXE")).expect("read the PE image");
    assert_eq!(blake3::hash(&image).to_hex().as_str(), BUILD);
    let info = larp_pe::ImageInfo::parse(&image).expect("parse the PE image");
    for (rva, bytes) in [(LOOK, &LOOK_BYTES[..]), (OVER, &OVER_BYTES), (OVER + OVER_BYTES.len(), &[0xCC; 9]), (STEP, &STEP_BYTES), (ONE, &ONE_BYTES)] {
        let at = info.rva_to_file_offset(rva as u32).expect("in the image") as usize;
        assert_eq!(&image[at..at + bytes.len()], bytes, "title+{rva:#x}");
    }
    let step = info.rva_to_file_offset(STEP as u32).expect("in the image") as usize;
    // What the title compares there: its own car, and the size, the speed and the step it knows of.
    let car = i32::from_le_bytes(image[step + 9..step + 13].try_into().unwrap());
    assert_eq!((STEP + 14).wrapping_add_signed(car as isize), CAR);
}
