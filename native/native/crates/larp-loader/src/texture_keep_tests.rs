// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

/// Room for everything.
fn roomy() -> Now {
    Now { pool: 3000 * MIB, saves: false, records: 9000, full: [0.4, 0.3], look: 150.0, behind: [0.0; 2], took: 0.05, room: Room { card: Some(1400 << 20), seen: Some(2200 << 20), memory: Some(5 << 30), things: Some(5 << 30), waits: 0, world: 0, drawn: 0.5 } }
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
    assert_eq!(with(|n| n.look = 1500.0), (0.5, Why::Look));
    // (In the console's frame, and in one that stood still.)
    assert_eq!([(1.0 / 30.0, 1000.0), (0.01, 1000.0), (0.25, 2000.0)].map(|(took, look)| share(&Now { took, look, ..roomy() })), [(0.5, Why::Look); 3]);
    assert_eq!(with(|n| n.room.card = Some(640 << 20)), (0.5, Why::Card));
    assert_eq!(with(|n| n.room.card = Some(-(900 << 20))), (0.0, Why::Card));
    assert_eq!(with(|n| n.room.memory = Some(1 << 30)), (0.5, Why::Memory));
    // The least of them, and nothing is made of what nobody knows.
    assert_eq!(with(|n| (n.look, n.room.card) = (1500.0, Some(300 << 20))).1, Why::Card);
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
    let never = || -> u8 { panic!("the title's rule is not asked") };
    assert_eq!([1, 2, 3, 5].map(|wanted| step(Drive::All, wanted, 0, never)), [1, 2, 3, 5]);
    assert_eq!([1, 2, 3, 5].map(|wanted| step(Drive::Second, wanted, 0, never)), [1, 2, 2, 2]);
    // What is finer already is not made coarser by it.
    assert_eq!(step(Drive::Second, 5, 3, never), 3);
    assert_eq!((step(Drive::Title, 3, 2, || titles_step(3, true, false)), step(Drive::Title, 3, 0, || titles_step(3, true, false))), (2, 0));
    assert_eq!(step(Drive::Title, 3, 0, || titles_step(3, false, false)), 2);
    // (wanted, small, less): the title's four ways out.
    assert_eq!([(5, true, false), (5, true, true), (5, false, true), (5, false, false), (1, false, false)].map(|(w, s, l)| titles_step(w, s, l)), [0, 0, 1, 2, 1]);
}

#[test]
fn what_is_in_view_stays_fine_until_there_is_next_to_nothing_left() {
    use Drive::{All, Second, Title};
    let with = |was: Drive, change: fn(&mut Now)| {
        let mut now = roomy();
        change(&mut now);
        was.next(&now)
    };
    // (What keeps it, and what it takes to get it back.)
    for (all, change) in [
        ([All, Second, Second], (|n| n.room.seen = Some(600 << 20)) as fn(&mut Now)),
        ([All, Second, Second], |n| n.pool = 450 * MIB),
        ([All, Second, Second], |n| n.room.memory = Some(600 << 20)),
        ([All, Second, Second], |n| n.full = [0.2, 0.83]),
        ([All, Second, Second], |n| n.behind = [500.0, 0.0]),
        ([Second, Second, Second], |n| n.room.seen = Some(400 << 20)),
        ([Second, Second, Title], |n| n.room.seen = Some(100 << 20)),
        ([Title, Title, Title], |n| n.room.seen = Some(-(1 << 20))),
        ([Title, Title, Title], |n| n.saves = true),
        // However far behind the reads are: the second step.
        ([Second, Second, Second], |n| n.behind = [9000.0, 0.0]),
        ([Second, Second, Second], |n| n.behind = [0.0, 700.0]),
        // Nothing of this is its business.
        ([All, All, All], |n| (n.room.card, n.look, n.records, n.room.waits) = (Some(0), 9000.0, 70_000, 5000)),
        ([All, All, All], |n| (n.room.card, n.room.seen, n.room.memory) = (None, None, None)),
    ] {
        assert_eq!([All, Second, Title].map(|was| with(was, change)), all);
    }
    // What is not in view yet gives way before.
    let ahead = |was: Drive, seen: Drive, change: fn(&mut Now)| {
        let mut now = roomy();
        change(&mut now);
        was.next_ahead(seen, &now)
    };
    assert_eq!([All, Second].map(|was| ahead(was, All, |_| ())), [All, All]);
    assert_eq!([All, Second].map(|was| ahead(was, All, |n| n.behind[0] = 200.0)), [All, Second]);
    assert_eq!(ahead(All, All, |n| n.behind[0] = 400.0), Second);
    assert_eq!(ahead(All, All, |n| n.room.seen = Some(700 << 20)), Second);
    assert_eq!([ahead(All, Second, |_| ()), ahead(All, Title, |_| ()), ahead(All, Title, |n| n.behind[0] = 400.0)], [Second, Title, Title]);
}

/// A drive at 176 km/h, by its log (2026-12-30), in MiB: the card's memory in use and to be had, what of it nobody showed, and the longest wait. What was
/// in view had all its steps at first, two in between, and in the end the title's in four frames of five.
#[test]
fn a_drive_that_went_grey_stays_fine() {
    let mut drive = Drive::All;
    for (used, budget, free, waits) in [(9302i64, 10_652, 871, 170), (9681, 10_784, 764, 195), (9566, 10_758, 938, 109), (9685, 10_758, 992, 560), (9557, 10_805, 714, 661)] {
        let left = |reserve: i64| Some((budget - reserve - (used - free)) << 20);
        let mut now = roomy();
        now.pool = 2200 * MIB;
        now.room = Room { card: left(budget / 7), seen: left(768), memory: Some(1650 << 20), waits, ..now.room };
        // Two seconds in which every read waits as long as the longest did.
        let mut behind = Behind::default();
        for _ in 0..34 {
            now.behind = behind.follow([waits, 0], 0.06);
        }
        drive = drive.next(&now);
        assert_eq!(drive, Drive::All, "{used} of {budget}");
    }
}

#[test]
fn a_disk_that_holds_its_breath_is_not_behind() {
    let mut behind = Behind::default();
    let mut most = 0.0f32;
    // 17 frames a second: 60 ms, 120, ... 600, and all is there. Once in three seconds.
    for _ in 0..5 {
        for waits in (1..=10).map(|n| n * 60).chain([20; 40]) {
            most = most.max(behind.follow([waits, 0], 0.06)[0]);
        }
    }
    assert!((100.0..220.0).contains(&most), "{most}");
    // One that is asked for more than it gives is, within a few seconds, and is not any more as soon.
    let seconds = |behind: &mut Behind, waits: u32, until: fn(f32) -> bool| (0..1000).take_while(|_| !until(behind.follow([waits, 0], 0.06)[0])).count() as f32 * 0.06;
    assert!((0.5..3.0).contains(&seconds(&mut behind, 1000, |ms| ms > 600.0)));
    assert!((0.5..3.0).contains(&seconds(&mut behind, 30, |ms| ms < 300.0)));
    // The same at 60 frames a second, and nothing in no time at all.
    let mut fast = Behind::default();
    (0..60).for_each(|_| _ = fast.follow([1000, 0], 1.0 / 60.0));
    let mut slow = Behind::default();
    (0..10).for_each(|_| _ = slow.follow([1000, 0], 0.1));
    assert!((fast.0[0] - slow.0[0]).abs() < 1.0);
    let was = slow;
    slow.follow([0, 9], 0.0);
    assert_eq!(slow, was);
}

#[test]
fn what_lies_behind_a_fast_car_goes_sooner() {
    // At 170 km/h, at 100, at 50, and where nothing drives.
    assert_eq!([47.2, 27.8, 13.9, 0.0].map(|speed| (passed(speed) + HALF_SECOND) / 100), [25, 43, 86, 605]);
    assert_eq!((passed(500.0), passed(f32::NAN), passed(-3.0)), (0, MOST, MOST));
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
    let mut told = Told { frames: 200, more: 200 * 14_500, records: 12_345, full: [0.61, 0.2], look: 210.0, longest: 640.0, fast: [0, 20, 80], fast_ahead: 60, behind: [200.0 * 45.0, 310.0], ..Told::NEW };
    let line = said(&told);
    assert!(line.starts_with("textures kept: 15.0 s after they were last in view, over 200 frames; nothing held them back; 12345 records at the most, looked through in 210 us a frame, 640 at the most"), "{line}");
    assert!(line.ends_with("61 and 20 % full at the most; frames of a fast drive: 80 with every step, 20 with two, 0 as the title has it, and 60 with every step for what was not in view yet; the reads 45 ms behind, 310 at the most; made for a picture 1.00 times as wide as drawn, of 1.00"), "{line}");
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
