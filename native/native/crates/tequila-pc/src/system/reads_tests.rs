use super::super::files::tests::{Folder, bytes, stream, threads};
use super::*;

fn read_from(from: Source, stored: usize, packing: Packing, out: &mut [u8]) -> Read {
    Read { from, stored: stored as u32, packing, to: out.as_mut_ptr() as usize, bytes: out.len() as u32 }
}

/// What is urgent goes first, and nothing waits for ever.
#[test]
fn every_kind_gets_its_share() {
    let mut lanes = Lanes::default();
    let mut there = [0; 64];
    let left = Arc::new(Left::default());
    let mut add = |lanes: &mut Lanes, lane: usize, n: usize| {
        let read = read_from(Source::Memory(lane + 1), 64, Packing::None, &mut there);
        lanes.add(lane, (0..n).map(|_| Underway::new(read, left.clone())));
    };
    for lane in [SOMETIME, SOON, URGENT] {
        add(&mut lanes, lane, 100);
    }
    let next = |lanes: &mut Lanes| match lanes.next()?.read.from {
        Source::Memory(at) => Some(at - 1),
        Source::File(..) => None,
    };
    assert_eq!(next(&mut lanes), Some(URGENT));
    let mut taken = [1, 0, 0];
    for _ in 1..42 {
        taken[next(&mut lanes).unwrap()] += 1;
    }
    assert!((30..=33).contains(&taken[URGENT]) && (7..=9).contains(&taken[SOON]) && (2..=3).contains(&taken[SOMETIME]), "{taken:?}");
    // Whoever comes back after a while has not saved up for it.
    while next(&mut lanes).is_some() {}
    add(&mut lanes, SOMETIME, 50);
    for _ in 0..40 {
        next(&mut lanes);
    }
    add(&mut lanes, URGENT, 50);
    let first: Vec<_> = (0..12).filter_map(|_| next(&mut lanes)).collect();
    assert!(first.iter().filter(|&&lane| lane == URGENT).count() >= 10 && first.contains(&SOMETIME) || first.iter().all(|&lane| lane == URGENT), "{first:?}");
}

/// The world gets two thirds of what the threads do, as long as both wait, and all of it when it is alone. What it had alone is not held against it.
#[test]
fn the_world_goes_before_finer_textures() {
    let mut there = [0; 64];
    let left = Arc::new(Left::default());
    let mut add = |lanes: &mut Lanes, lane: usize, n: usize| {
        let read = read_from(Source::Memory(lane + 1), 64, Packing::None, &mut there);
        lanes.add(lane, (0..n).map(|_| Underway::new(read, left.clone())));
    };
    let share = |lanes: &mut Lanes, n: usize| (0..n).filter(|_| lanes.next().unwrap().lane == SOMETIME).count();
    let mut lanes = Lanes::default().world_first();
    [URGENT, SOMETIME].iter().for_each(|&lane| add(&mut lanes, lane, 300));
    assert!((198..=202).contains(&share(&mut lanes, 300)));
    // A while of nothing but world, then nothing at all, then textures and the world once more.
    let alone = |lanes: &mut Lanes, add: &mut dyn FnMut(&mut Lanes, usize, usize)| {
        while lanes.next().is_some() {}
        add(lanes, SOMETIME, 100);
        while lanes.next().is_some() {}
        add(lanes, URGENT, 2000);
        add(lanes, SOMETIME, 100);
        (0..).take_while(|_| lanes.next().unwrap().lane == URGENT).count()
    };
    assert!(alone(&mut lanes, &mut add) <= 2);
    assert!(alone(&mut Lanes::default(), &mut add) > 1000, "as it was: sixteen for each it had alone");
    // Nor have textures saved anything up.
    while lanes.next().is_some() {}
    add(&mut lanes, URGENT, 100);
    while lanes.next().is_some() {}
    add(&mut lanes, SOMETIME, 300);
    add(&mut lanes, URGENT, 300);
    assert!((58..=62).contains(&share(&mut lanes, 90)));
}

/// Pieces that lie one behind the other are taken together, up to so many bytes; not what lies elsewhere, waits for something else, or may be in the store.
#[test]
fn neighbours_in_a_file_are_taken_together() {
    let folder = Folder::new("runs");
    let [one, other] = ["a.bin", "b.bin"].map(|name| folder.file(name, &bytes(100, 1)).file());
    let mut there = vec![0; 100];
    let left = Arc::new(Left::default());
    let mut lanes = Lanes::default();
    let mut add = |lanes: &mut Lanes, lane: usize, file, at: u64, stored: usize, packing| {
        lanes.add(lane, [Underway::new(read_from(Source::File(file, at), stored, packing, &mut there), left.clone())].into_iter());
    };
    let of = |lanes: &mut Lanes, most: u64| -> Vec<u64> {
        lanes.run(most).iter().map(|next| if let Source::File(_, at) = next.read.from { at } else { 0 }).collect()
    };
    let (plain, stream) = (Packing::None, Packing::Stream);
    // (Between two there may be a little; what comes before is not behind.)
    let fill = |lanes: &mut Lanes, add: &mut dyn FnMut(&mut Lanes, usize, &'static File, u64, usize, Packing)| {
        [(one, 0, 1000, stream), (one, 1008, 1000, stream), (one, 2008, 1000, plain), (one, 7105, 1000, plain), (one, 7000, 1000, plain), (other, 8000, 1000, plain)]
            .into_iter()
            .for_each(|(file, at, stored, packing)| add(lanes, URGENT, file, at, stored, packing));
        [(9000, Packing::Blocks(1)), (10_000, Packing::Blocks(1)), (11_000, stream)].into_iter().for_each(|(at, packing)| add(lanes, URGENT, other, at, 1000, packing));
    };
    fill(&mut lanes, &mut add);
    let runs: Vec<_> = (0..8).map(|_| of(&mut lanes, 1 << 20)).collect();
    assert_eq!(runs, [vec![0, 1008, 2008], vec![7105], vec![7000], vec![8000], vec![9000], vec![10_000], vec![11_000], vec![]]);
    // All of them are paid for, as they would be one by one.
    let mut single = Lanes::default();
    fill(&mut single, &mut add);
    assert!((0..9).all(|_| single.next().is_some()) && single.next().is_none());
    assert_eq!(single.paid, lanes.paid);
    // No more than so much, from the first one's beginning to the last one's end.
    fill(&mut lanes, &mut add);
    assert_eq!([of(&mut lanes, 2008), of(&mut lanes, 2007), of(&mut lanes, 0)], [vec![0, 1008], vec![2008], vec![7105]]);
    while !of(&mut lanes, 0).is_empty() {}
    // Another kind does not join in.
    add(&mut lanes, URGENT, one, 0, 1000, plain);
    add(&mut lanes, SOMETIME, one, 1000, 1000, plain);
    assert_eq!((of(&mut lanes, 1 << 20), of(&mut lanes, 1 << 20)), (vec![0], vec![1000]));
    assert_eq!([None, Some("1"), Some("0"), Some(" Off ")].map(together), [512 << 10, 512 << 10, 0, 0]);
}

/// Read together they are the same bytes as each alone: packed or not, with a damaged one among them, over the end of the file, and with some that are there
/// already.
#[test]
fn what_is_read_together_ends_up_in_its_places() {
    let folder = Folder::new("together");
    let (mut all, mut pieces) = (Vec::new(), Vec::new());
    for i in 0..60u32 {
        let says = bytes(9000 + 37 * i as usize, i);
        let packed = if i % 3 == 0 { says.clone() } else { stream(&says) };
        pieces.push((all.len() as u64, packed.len(), i % 3 != 0, says));
        all.extend(&packed);
        all.resize(all.len().next_multiple_of(16), 0xEE);
    }
    let damaged = 31;
    let (at, n, packed, _) = &pieces[damaged];
    assert!(*packed);
    all[*at as usize + n / 2] ^= 0x55;
    let file = folder.file("a.bin", &all).file();
    let run = |most: u64, past: bool| {
        let reads: &'static Reads = Box::leak(Box::new(Reads { most, ..Reads::new(None) }));
        let mut out: Vec<Vec<u8>> = pieces.iter().map(|(.., says)| vec![0xA5; says.len()]).collect();
        let left = Arc::new(Left::default());
        let mut asked: Vec<_> = pieces.iter().zip(&mut out).map(|((at, n, packed, _), out)| {
            Underway::new(read_from(Source::File(file, *at), *n, if *packed { Packing::Stream } else { Packing::None }, out), left.clone())
        }).collect();
        let mut beyond = vec![0xA5; 5000];
        if past {
            asked.push(Underway::new(read_from(Source::File(file, all.len() as u64), 5000, Packing::None, &mut beyond), left.clone()));
        }
        left.add(asked.len());
        reads.start(URGENT, asked);
        std::thread::spawn(|| reads.work(0, false));
        left.wait();
        let counts = [&reads.counts.reads, &reads.counts.failed, &reads.counts.runs[0], &reads.counts.runs[1]].map(|n| n.load(Relaxed));
        assert!(!past || beyond.iter().all(|&byte| byte == 0));
        for (i, ((.., says), out)) in pieces.iter().zip(&out).enumerate() {
            assert!(if i == damaged { out.iter().all(|&byte| byte == 0) } else { out == says }, "piece {i} with {most} at once");
        }
        counts
    };
    assert_eq!(run(0, false), [60, 1, 0, 0]);
    let [reads, failed, runs, together] = run(128 << 10, false);
    assert!((reads, failed, together) == (60, 1, 60) && (2..=8).contains(&runs), "{runs} reads for {together}");
    let [reads, failed, ..] = run(4 << 20, true);
    assert_eq!((reads, failed), (61, 2));
}

/// How fast a disk gives pieces that lie one behind the other: `LARP_TEST_FILE=<a large file on it>`, with `LARP_DSTORAGE_DIRECT=1` past Windows' cache.
#[test]
#[ignore = "a measurement"]
fn pieces_a_second() {
    let Ok(path) = std::env::var("LARP_TEST_FILE") else { return };
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let file: &'static File = Box::leak(Box::new(File::open(&wide, "measured").unwrap()));
    let (piece, together, runs) = (36 << 10, 13, 250);
    for round in 0..4u64 {
        for most in [0, 512 << 10] {
            let reads: &'static Reads = Box::leak(Box::new(Reads { most, ..Reads::new(None) }));
            // (Written once: a page that is there for the first time takes longer than the disk.)
            let mut out = vec![1u8; piece * together * runs];
            let left = Arc::new(Left::default());
            left.add(together * runs);
            let mut dice = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(round * 2 + u64::from(most != 0) + 1);
            for run in out.chunks_mut(piece * together) {
                dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                let at = (dice >> 16) % (file.bytes - (piece * together) as u64) & !0xFFF;
                let read = |(i, out)| Underway::new(read_from(Source::File(file, at + (i * piece) as u64), piece, Packing::None, out), left.clone());
                reads.start(URGENT, run.chunks_mut(piece).enumerate().map(read).collect());
            }
            let began = Instant::now();
            for reader in 0..5 {
                std::thread::spawn(move || reads.work(reader, false));
            }
            left.wait();
            let seconds = began.elapsed().as_secs_f64();
            println!(
                "{} KB at once at the most: {:.0} pieces a second, {:.0} MB; {} together in {} reads, {:.1} ms each",
                most >> 10,
                (together * runs) as f64 / seconds,
                out.len() as f64 / seconds / 1e6,
                reads.counts.runs[1].load(Relaxed),
                reads.counts.runs[0].load(Relaxed),
                reads.counts.reading.load(Relaxed) as f64 / 1000.0 / (reads.counts.runs[0].load(Relaxed).max(1)) as f64
            );
        }
    }
}

#[test]
fn how_many_helpers() {
    let of = |asked, threads, moves: bool| helpers(asked, threads, || moves);
    assert_eq!([None, Some(""), Some("0"), Some("no"), Some("2"), Some(" 9 "), Some("99")].map(|asked| of(asked, 3, false)), [0, 0, 0, 0, 2, 9, 16]);
    assert_eq!([(3, false), (6, false), (3, true), (20, false)].map(|(threads, moves): (usize, bool)| of(Some("Auto"), threads, moves)), [9, 6, 2, 0]);
}

/// However many threads come, so many are through at once, and all of them get through.
#[test]
fn a_gate_lets_so_many_through_at_once() {
    let (gate, inside, most, all) = (Gate::new(3), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..12 {
            scope.spawn(|| {
                for _ in 0..50 {
                    let _through = gate.enter();
                    most.fetch_max(inside.fetch_add(1, SeqCst) + 1, SeqCst);
                    std::thread::yield_now();
                    all.fetch_add(1, SeqCst);
                    inside.fetch_sub(1, SeqCst);
                }
            });
        }
    });
    assert_eq!((all.load(SeqCst), *lock(&gate.free)), (600, 3));
    assert!((1..=3).contains(&most.load(SeqCst)));
}

/// What the engine waits for goes before the oldest, but not for ever; without that, all of it goes in the order it came in.
#[test]
fn what_is_waited_for_goes_first() {
    let mut there = [0; 64];
    let read = read_from(Source::Memory(1), 64, Packing::None, &mut there);
    let lefts: Vec<_> = (0..4).map(|_| Arc::new(Left::default())).collect();
    let fill = |lanes: &mut Lanes| {
        for (n, left) in lefts.iter().enumerate() {
            left.add(3);
            lanes.add(URGENT, (0..3).map(|k| Underway { number: (10 * n + k) as u64, ..Underway::new(read, left.clone()) }));
        }
    };
    let next = |lanes: &mut Lanes| {
        let next = lanes.next()?;
        next.left.one_less(true);
        Some(next.number)
    };
    let mut lanes = Lanes::default();
    fill(&mut lanes);
    assert_eq!(next(&mut lanes), Some(0));
    // (The oldest is asked for as well: that is no reason.)
    [3, 0, 1].iter().for_each(|&n| lefts[n].ask());
    let order: Vec<_> = std::iter::from_fn(|| next(&mut lanes)).collect();
    assert_eq!(order, [30, 31, 32, 1, 10, 11, 12, 2, 20, 21, 22]);
    assert!(lefts.iter().all(|left| left.none() && left.asked.load(SeqCst) == 0));
    // Who asks when all of it is there does not wait.
    lefts[0].ask();
    assert_eq!(lefts[0].asked.load(SeqCst), 0);
    let mut lanes = Lanes { before: ordered(Some(" OFF ")), ..Default::default() };
    fill(&mut lanes);
    lefts[3].ask();
    assert!((0..12).all(|n| next(&mut lanes) == Some(n / 3 * 10 + n % 3)));
    assert!(ordered(None) == Some(0) && ordered(Some("1")) == Some(0));
}

#[test]
fn it_knows_what_is_being_read_into() {
    let mut places = Places::default();
    places.add(0x10_0000, 1, 0x1000);
    places.add(0x10_0000, 2, 0x100);
    places.add(0x100_0000, 3, 5 << 20);
    let any = |places: &Places, at: usize, bytes: usize| places.any_in(at, bytes);
    assert!(any(&places, 0x10_0FFF, 1) && any(&places, 0xF_FFFF, 2) && any(&places, 0, 0x200_0000));
    assert!(!any(&places, 0x10_1000, 0x1000) && !any(&places, 0xF_0000, 0x1_0000));
    assert!(any(&places, 0x14F_FFFF, 1) && !any(&places, 0x150_0000, 0x1000));
    places.remove(0x10_0000, 1);
    assert!(any(&places, 0x10_00FF, 1) && !any(&places, 0x10_0100, 0xF00));
    places.remove(0x10_0000, 2);
    places.remove(0x100_0000, 3);
    assert!(!any(&places, 0, usize::MAX));
}

/// Bytes come from files and from memory, packed or not, and what is behind the end of a stream is nought.
#[test]
fn reads_end_up_in_their_places() {
    threads();
    let folder = Folder::new("reads");
    let says = bytes(50_000, 11);
    let mut all = bytes(333, 12);
    all.extend(stream(&says));
    let n = all.len() - 333;
    let file = folder.file("a.bin", &all).file();
    let (mut a, mut b, mut c, mut d) = (vec![1; 50_000], vec![1; 60_000], vec![1; 50_000], vec![1; 333]);
    let packed = stream(&says);
    let good = now(vec![
        read_from(Source::File(file, 333), n, Packing::Stream, &mut a),
        read_from(Source::File(file, 333), n, Packing::Stream, &mut b),
        read_from(Source::Memory(packed.as_ptr() as usize), packed.len(), Packing::Stream, &mut c),
        read_from(Source::File(file, 0), 333, Packing::None, &mut d),
    ]);
    assert!(good && a == says && c == says && d == all[..333]);
    assert!(b[..50_000] == says && b[50_000..].iter().all(|&byte| byte == 0));
    // One or two are read by whoever asks.
    a.fill(0);
    assert!(now(vec![read_from(Source::File(file, 333), n, Packing::Stream, &mut a)]) && a == says);
}

/// What cannot be read is nought, whoever waits goes on, and it is counted.
#[test]
fn a_read_that_fails_ends_too() {
    threads();
    let folder = Folder::new("fails");
    let mut all = stream(&bytes(5000, 13));
    all[2000] ^= 0x40;
    let file = folder.file("a.bin", &all).file();
    for ask in [1, 5] {
        let mut out = vec![vec![1; 5000]; ask];
        assert!(!now(out.iter_mut().map(|out| read_from(Source::File(file, 0), all.len(), Packing::Stream, out)).collect()));
        assert!(out.iter().flatten().all(|&byte| byte == 0));
    }
    let mut out = vec![1; 100];
    assert!(!now(vec![read_from(Source::File(file, all.len() as u64 - 50), 100, Packing::None, &mut out)]));
    assert!(out.iter().all(|&byte| byte == 0));
}

/// What cannot be read for a moment is read a moment later.
#[test]
fn a_file_that_is_out_of_reach_for_a_moment_is_read_all_the_same() {
    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::Storage::FileSystem::{LOCKFILE_EXCLUSIVE_LOCK, LockFileEx, UnlockFile};
    threads();
    let folder = Folder::new("moment");
    let all = bytes(20_000, 14);
    let file = folder.file("a.bin", &all).file();
    // Another one's lock on some of it: reads of that fail, others do not.
    let other = std::fs::File::open(folder.0.join("a.bin")).unwrap();
    let locked = std::thread::scope(|s| {
        // SAFETY: a file that is open, and a structure of numbers.
        unsafe {
            let mut place = std::mem::zeroed();
            assert!(LockFileEx(other.as_raw_handle(), LOCKFILE_EXCLUSIVE_LOCK, 0, 10_000, 0, &mut place) != 0);
        }
        let before = crate::system::files::AGAIN.load(Relaxed);
        let mut out = vec![1; 1000];
        assert!(now(vec![read_from(Source::File(file, 15_000), 1000, Packing::None, &mut out)]) && out == all[15_000..16_000]);
        let (tells, begins) = std::sync::mpsc::channel();
        let reader = s.spawn(move || {
            let began = Instant::now();
            tells.send(()).unwrap();
            let mut out = vec![1; 20_000];
            let ok = now(vec![read_from(Source::File(file, 0), 20_000, Packing::None, &mut out)]);
            (ok, out, began.elapsed())
        });
        begins.recv().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(60));
        // SAFETY: as above.
        assert!(unsafe { UnlockFile(other.as_raw_handle(), 0, 0, 10_000, 0) } != 0);
        let (ok, out, took) = reader.join().unwrap();
        assert!(ok && out == all, "it was given up");
        assert!(crate::system::files::AGAIN.load(Relaxed) >= before + 2);
        took
    });
    assert!(locked >= std::time::Duration::from_millis(60), "{locked:?}");
}

/// Many at once from many threads: all of them right, and nothing is left on the way.
#[test]
fn many_threads_ask_at_once() {
    threads();
    let folder = Folder::new("crowd");
    let says = bytes(1 << 20, 14);
    let file = folder.file("a.bin", &says).file();
    std::thread::scope(|scope| {
        for t in 0..6u32 {
            let says = &says;
            scope.spawn(move || {
                let mut out = vec![0u8; 64 * 3000];
                for round in 0..20u32 {
                    out.fill(0);
                    let from = |i: usize| (bytes(4, t * 1000 + round * 70 + i as u32)[1] as usize * 3989 + i * 7) % ((1 << 20) - 3000);
                    let left = Arc::new(Left::default());
                    let reads: Vec<_> = out.chunks_mut(3000).enumerate().map(|(i, out)| read_from(Source::File(file, from(i) as u64), 3000, Packing::None, out)).collect();
                    left.add(reads.len());
                    let first = reads[0].to;
                    start((t % 3) as usize, reads.into_iter().map(|read| Underway::new(read, left.clone())).collect());
                    left.wait();
                    assert!(!into(first, 64 * 3000), "round {round}");
                    for (i, out) in out.chunks(3000).enumerate() {
                        assert!(out == &says[from(i)..from(i) + 3000], "thread {t}, round {round}, read {i}");
                    }
                }
            });
        }
    });
}

/// More than any PC has: what can be done without goes, once, and the read fails; the game does not.
#[test]
fn a_buffer_there_is_no_memory_for_ends_nothing() {
    let (mut buffer, mut freed) = (vec![1u8; 100], 0);
    assert!(part(&mut buffer, usize::MAX / 2, || freed += 1).is_none());
    assert_eq!((buffer.len(), freed), (0, 1));
    assert_eq!(part(&mut buffer, 64, || freed += 1).map(|part| part.len()), Some(64));
    assert_eq!(part(&mut buffer, 10, || freed += 1).map(|part| part.len()), Some(10));
    assert_eq!((buffer.len(), freed), (64, 1));
}

/// Helpers do nothing for a few reads, and with a long queue all of it still lands, once each.
#[test]
fn helpers_come_only_while_many_wait() {
    assert_eq!([None, Some(""), Some("0"), Some(" 2 "), Some("9"), Some("-1"), Some("on")].map(|asked| helpers(asked, 3, || false)), [0, 0, 0, 2, 9, 0, 0]);
    let reads: &'static Reads = Box::leak(Box::new(Reads::new(None)));
    (reads.threads.store(1, Relaxed), reads.helpers.store(1, Relaxed));
    std::thread::spawn(|| reads.work(1, true));
    let from: Vec<u8> = (0..64).collect();
    let mut to = vec![0u8; 64 * 400];
    let mut ask = |from_read: usize, n: usize, left: &Arc<Left>| {
        left.add(n);
        let all = to.chunks_exact_mut(64).skip(from_read).take(n).map(|out| Underway::new(read_from(Source::Memory(from.as_ptr() as usize), 64, Packing::None, out), left.clone()));
        reads.start(URGENT, all.collect());
    };
    // One waits, and nobody but the helper is there: it stays asleep.
    let left = Arc::new(Left::default());
    ask(0, 1, &left);
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(!left.none() && reads.counts.helped.load(Relaxed) == 0);
    // Many: it does all but the last one, and the thread of its own that.
    ask(1, 399, &left);
    while lock(&reads.lanes).wait() > 1 {
        std::thread::yield_now();
    }
    std::thread::spawn(|| reads.work(0, false));
    left.wait();
    assert_eq!(reads.counts.reads.load(Relaxed), 400);
    assert!(reads.counts.helped.load(Relaxed) >= 390);
    assert!(to.chunks_exact(64).all(|out| out == from));
}
