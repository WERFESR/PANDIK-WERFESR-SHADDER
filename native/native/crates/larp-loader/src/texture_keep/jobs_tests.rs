// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_job_takes_as_many_a_second_whatever_the_frame_rate() {
    const PLACES: u32 = 40_000;
    // The console's frame, a slow PC's and a fast one's, with reads that keep up.
    assert_eq!(limits(0.0, CONSOLES, 0.0, PLACES), [512, 2048, 1024]);
    assert_eq!([50.0, 25.0, 16.7].map(|frame| limits(20.0, frame, 0.0, PLACES)[0]), [640, 384, 256]);
    // With reads that do not: the console's.
    assert_eq!((limits(250.0, CONSOLES, 0.0, PLACES), limits(5000.0, 50.0, 0.0, PLACES)[0], limits(5000.0, 16.7, 0.0, PLACES)[0]), (TITLES, 192, 128));
    assert_eq!(limits(155.0, CONSOLES, 0.0, PLACES)[0], 320);
    // Never less than the title's, and no nonsense from a frame that stood still or was none.
    for frame in [0.0, 1.0, 5000.0, f32::NAN] {
        for behind in [0.0, 100.0, 1e9, f32::NAN] {
            let [new, all, bytes] = limits(behind, frame, 0.0, PLACES);
            assert!((128..=640).contains(&new) && all == 4 * new && bytes == 1024, "{behind} {frame}: {new}");
        }
    }
    // Where the making itself takes long, it is the console's pace again, too: before anybody sees it as a frame that stood still.
    assert_eq!([0.5, 2.0, 3.0, 4.0, 90.0].map(|cost| limits(0.0, CONSOLES, cost, PLACES)[0]), [512, 512, 320, 128, 128]);
    // Hardly a place left: as the title has it.
    assert_eq!([0, 500, 1200].map(|places| limits(0.0, CONSOLES, 0.0, places)[0]), [128, 128, 300]);
}

#[test]
fn a_job_that_took_long_to_make_is_remembered_for_a_while() {
    assert_eq!((costs(0.0, 6.0), costs(6.0, 1.0), costs(1.0, 1.0)), (6.0, 5.0, 1.0));
    let after = (0..12).fold(6.0, |so_far, _| costs(so_far, 1.0));
    assert!((1.0..1.5).contains(&after), "{after}");
}

#[test]
fn what_the_title_says_while_it_loads_stays() {
    let mut image = vec![0u32; LIMITS / 4 + 3];
    let base = image.as_mut_ptr() as usize;
    let mut is = |now: [u32; 3], from, to| {
        image[LIMITS / 4..].copy_from_slice(&now);
        // SAFETY: the three numbers are the last ones of this memory.
        unsafe { exchange(base, from, to) };
        [image[LIMITS / 4], image[LIMITS / 4 + 1], image[LIMITS / 4 + 2]]
    };
    let ours = [512, 2048, 1024];
    assert_eq!((is(TITLES, TITLES, ours), is(ours, ours, TITLES)), (ours, TITLES));
    let loads = [0x10_0000; 3];
    assert_eq!((is(loads, TITLES, ours), is(loads, ours, TITLES)), (loads, loads));
}

#[test]
fn the_line_is_long_when_a_full_job_leaves_somebody() {
    let mut told = Told::default();
    let allowed = [512, 2048, 1024];
    assert!(count(&mut told, allowed, Some([512, 700, 90]), true));
    assert!(!count(&mut told, allowed, Some([512, 700, 90]), false));
    // Somebody whose last change is not over waits as well: that is not the line's length.
    assert!(!count(&mut told, allowed, Some([30, 700, 90]), true));
    assert!(count(&mut told, allowed, Some([30, 700, 1025]), true));
    assert!(!count(&mut told, allowed, None, true) && !count(&mut told, allowed, None, false));
    assert_eq!(told, Told { calls: 6, jobs: 4, taken: [1084, 2800, 1295], full: [2, 0, 1], left: 2, none: 1, allowed: 512, ..Told::default() });
    told.cost = [1200, 700];
    let line = said(&told);
    assert!(line.contains("4 jobs in 6 calls, each with 271 new textures of 700 and 20.2 MiB; full of new ones 2 times (up to 512 were allowed)") && line.ends_with("; 200 us to make one, 700 at the most"), "{line}");
}

#[test]
fn the_jobs_list_goes_round() {
    let mut list = [0u32; 6];
    let mut job = [0u64; 0x98 / 8];
    let mut used = |end: u32, at: u32| {
        list[2..5].copy_from_slice(&[end, at, 100]);
        job[0x60 / 8] = list.as_ptr() as u64;
        // SAFETY: the two above, as far as they are read.
        unsafe { in_use(job.as_ptr() as usize) }
    };
    assert_eq!([(0, 0), (10, 90), (90, 10)].map(|(end, at)| used(end, at)), [[0, 100], [80, 100], [20, 100]]);
    // SAFETY: as above.
    assert_eq!(unsafe { in_use([0u64; 0x98 / 8].as_ptr() as usize) }, [0; 2]);
}
