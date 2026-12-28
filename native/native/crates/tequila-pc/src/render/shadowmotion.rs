//! Frame generation's movement where a shadow moves over still ground. Opt-in: `LARP_FG_SHADOW_MOTION=1`.
//!
//! The engine says of each point how the surface there moved: a car's shadow on the road carries the road's movement, not the car's. A generator moves
//! each point by it, so between two frames the shadow goes away with the road while the car stays: drawn double, or as a dark trail behind it, the
//! longer the fewer frames there are. Here such places get the movement of what casts the shadow, in the copy that the generators are given; the
//! engine's own, which the upscaler and Ray Reconstruction read, is never touched.
//!
//! What moves is told from the light alone: each place of the ground is followed by its own movement, and its light now is divided by its light in the
//! last frame. The ground's pattern falls out, and what is left are the strips a shadow came to or left, each as long as its step over the ground. Of the
//! bodies around such a strip the one is looked for whose step is as long. The strip under a car, which was behind the car in the last frame and has no
//! light to compare, is told by its end, which goes with the car. `shaders/shadow_motion.hlsl` has the four passes: the light (as a logarithm, and
//! smoothed), what changed, the picks (twice: each place alone, then the strip agrees), and those that stand into the movements.
//!
//! Whose work this is: the passes are Suspect 3.0.1's (`crates/suspect-gpu/src/shadowmotion.rs`, GPL-3.0-or-later), which began as `fg_shadow_motion` of
//! LarpCity in the form Amelo32's larp gave it. Suspect measured it with AMD's generator alone and leaves the others out. `shadowmotion_tests.rs` has the
//! same drawn scenes, whose true picture is known, for NVIDIA's too, and says the same: AMD's is off by a half to a sixth of what it was, while NVIDIA's
//! finds the shadows by itself (4 to 5 of 255 off) and gets worse where a car is followed over slabs (4.1 to 7.2). So it is for AMD's alone; `all` has it
//! for each of them, for whoever wants to look.
//!
//! Left as the engine says it: a shadow that goes by less than 1.4 % of the picture's height in a frame, light that changes on what is not flat, and
//! frames without one before them. Not with DLSS 5's work on the finished picture, which reads the same copy.
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::{Mutex, Once, OnceLock};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::dlss::{GONE, held};
use super::generate::{Generator, Said, View};
use super::passes::{Is, Pass, Seen, plain, texture, turn};

/// Whose movements are corrected.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Asked {
    Nobodys,
    /// AMD's: the one it was measured to help.
    Amds,
    All,
}

impl Asked {
    fn of(word: &str) -> Asked {
        match word.trim().to_ascii_lowercase().as_str() {
            "1" | "on" | "true" | "yes" => Asked::Amds,
            "all" => Asked::All,
            _ => Asked::Nobodys,
        }
    }

    fn corrects(self, who: Generator) -> bool {
        match self {
            Asked::Nobodys => false,
            Asked::Amds => who == Generator::Fsr,
            Asked::All => true,
        }
    }

    fn now() -> Asked {
        static ASKED: OnceLock<Asked> = OnceLock::new();
        *ASKED.get_or_init(|| {
            let asked = Asked::of(&std::env::var("LARP_FG_SHADOW_MOTION").unwrap_or_default());
            if asked != Asked::Nobodys {
                tracing::info!("frame generation: moving shadows get the movement of what casts them (LARP_FG_SHADOW_MOTION, {asked:?})");
            }
            asked
        })
    }
}

static GAVE_UP: AtomicBool = AtomicBool::new(false);

/// Whether the movements for this generator are to be corrected.
pub(super) fn wanted(who: Generator) -> bool {
    Asked::now().corrects(who) && !GAVE_UP.load(Relaxed)
}

/// What the copy of the movements needs besides, so that they can be corrected in it.
pub(super) fn flags(format: DXGI_FORMAT) -> D3D12_RESOURCE_FLAGS {
    if Asked::now() != Asked::Nobodys && writable(format).is_some() { D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS } else { D3D12_RESOURCE_FLAG_NONE }
}

fn give_up(why: &str) {
    if !GAVE_UP.swap(true, Relaxed) {
        tracing::warn!("frame generation: moving shadows keep the ground's movement until the next start: {why}");
    }
}

/// The format movements are written in: two numbers, which the program writes.
fn writable(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    Some(plain(format)).filter(|f| matches!(*f, DXGI_FORMAT_R16G16_FLOAT | DXGI_FORMAT_R32G32_FLOAT))
}

/// Whether light can be read of a texture of this format.
fn is_light(format: DXGI_FORMAT) -> bool {
    matches!(
        plain(format),
        DXGI_FORMAT_R32G32B32A32_FLOAT | DXGI_FORMAT_R16G16B16A16_FLOAT | DXGI_FORMAT_R11G11B10_FLOAT | DXGI_FORMAT_R9G9B9E5_SHAREDEXP | DXGI_FORMAT_R10G10B10A2_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM
    )
}

fn is_depth(format: DXGI_FORMAT) -> bool {
    matches!(plain(format), DXGI_FORMAT_R32_FLOAT | DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS | DXGI_FORMAT_R24_UNORM_X8_TYPELESS | DXGI_FORMAT_R16_UNORM)
}

// ---- The programs --------------------------------------------------------------------------------------------------------------------------

const LIGHT: usize = 0;
const CHANGES: usize = 1;
const PICKS: usize = 2;
const VECTORS: usize = 3;
const PROGRAMS: [&[u8]; 4] = [
    include_bytes!("../../shaders/shadow_motion_light.dxil"),
    include_bytes!("../../shaders/shadow_motion_changes.dxil"),
    include_bytes!("../../shaders/shadow_motion_picks.dxil"),
    include_bytes!("../../shaders/shadow_motion_vectors.dxil"),
];
/// Times the picks run: each place finds its movement, and then the strip agrees on one.
const ROUNDS: usize = 2;

/// How many words the programs have: the size used, a texel's, the movements' scale, the picture's offset, and marks.
const WORDS: usize = 9;
const DEPTH_GIVEN: u32 = 1;
const DEPTH_INVERTED: u32 = 2;

type Programs = [Pass; 4];

/// They are made beside: the largest takes the driver longer than a frame has.
fn programs(device: &ID3D12Device) -> Option<&'static Mutex<Programs>> {
    static MADE: OnceLock<Option<Mutex<Programs>>> = OnceLock::new();
    static BEGUN: Once = Once::new();
    let make = {
        let device = device.clone();
        move || {
            let one = |i: usize| Pass::new(&device, PROGRAMS[i], WORDS as u32, 4, 1);
            let all = || Ok::<_, String>([one(LIGHT)?, one(CHANGES)?, one(PICKS)?, one(VECTORS)?]);
            _ = MADE.set(all().inspect_err(|why| give_up(why)).ok().map(Mutex::new));
        }
    };
    BEGUN.call_once(|| {
        if cfg!(test) {
            make();
        } else if std::thread::Builder::new().name("shadow movement".into()).spawn(make).is_err() {
            give_up("no thread to make its programs");
        }
    });
    MADE.get()?.as_ref()
}

// ---- What is kept from frame to frame ------------------------------------------------------------------------------------------------------

/// Textures as large as the movements', of which a frame uses what it draws.
struct Kept {
    size: [u32; 2],
    /// The light of the last frame and of this, in turn.
    light: [ID3D12Resource; 2],
    /// What changed, and the picks, in turn.
    picks: [ID3D12Resource; 2],
    /// The one of `light` this frame writes.
    writes: usize,
    last: Option<Last>,
}

/// The frame whose light is kept.
#[derive(Clone, Copy)]
struct Last {
    render: [u32; 2],
    jitter: [f32; 2],
    view: Option<View>,
}

impl Last {
    /// Whether the light of the next frame can be compared with this one's.
    fn goes_before(&self, said: &Said, view: Option<&View>) -> bool {
        !said.reset && self.render == said.render && !self.view.as_ref().zip(view).is_some_and(|(before, now)| now.cut_from(before))
    }
}

#[derive(Default)]
struct State {
    kept: Option<Kept>,
    /// Those that lists on their way may still use.
    left: Vec<(Instant, Kept)>,
}

// SAFETY: D3D12's objects are free-threaded.
unsafe impl Send for State {}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static ANY: AtomicBool = AtomicBool::new(false);

const LIGHT_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16_FLOAT;
const PICKS_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16G16_FLOAT;

impl State {
    fn kept(&mut self, device: &ID3D12Device, size: [u32; 2]) -> Result<&mut Kept, String> {
        self.left.retain(|(since, _)| since.elapsed() < GONE);
        if self.kept.as_ref().is_none_or(|k| k.size != size) {
            let one = |format| texture(device, size, format);
            let made = Kept { size, light: [one(LIGHT_FORMAT)?, one(LIGHT_FORMAT)?], picks: [one(PICKS_FORMAT)?, one(PICKS_FORMAT)?], writes: 0, last: None };
            self.left.extend(self.kept.replace(made).map(|old| (Instant::now(), old)));
            tracing::info!("frame generation: {} MiB for the movement of shadows, {}x{}", (u64::from(size[0]) * u64::from(size[1]) * 12) >> 20, size[0], size[1]);
        }
        self.kept.as_mut().ok_or_else(|| "no textures".into())
    }
}

/// The next frame has none before it; nobody generates any more, or no such frame was made.
pub(super) fn rests() {
    if ANY.swap(false, AcqRel) {
        let mut state = held(&STATE);
        if let Some(state) = state.as_mut() {
            state.left.extend(state.kept.take().map(|old| (Instant::now(), old)));
        }
    }
}

/// How much further on the last frame's picture has a thing than its movement says, by the offsets of the two pictures. None where the engine gives
/// something else than parts of a pixel.
fn offset(last: f32, now: f32) -> f32 {
    let by = last - now;
    if by.abs() <= 2.0 { by } else { 0.0 }
}

/// What of a frame it works on. All are at home before and after.
pub(super) struct Of<'a> {
    /// The picture as the upscaler read it.
    pub(super) color: Seen<'a>,
    /// Our copies.
    pub(super) depth: &'a ID3D12Resource,
    pub(super) vectors: &'a ID3D12Resource,
    pub(super) said: &'a Said,
    pub(super) view: Option<&'a View>,
}

/// Records the passes behind the copies in `list`, which is open. Whether the movements were corrected: not in a first frame, nor where something is
/// missing.
pub(super) fn record(device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, of: &Of) -> bool {
    match recorded(device, list, of) {
        Ok(corrected) => corrected,
        Err(why) => {
            give_up(&why);
            false
        }
    }
}

fn recorded(device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, of: &Of) -> Result<bool, String> {
    let said = of.said;
    // SAFETY: plain questions about live textures.
    let [color, depth, vectors] = [of.color.0, of.depth, of.vectors].map(|t| unsafe { t.GetDesc() });
    if !is_light(of.color.1) {
        return Err(format!("no light can be read of the picture (format {})", of.color.1.0));
    }
    let Some(vectors_format) = writable(vectors.Format).filter(|_| vectors.Flags.contains(D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)) else {
        return Err(format!("the movements cannot be written (format {})", vectors.Format.0));
    };
    let render = said.render;
    let holds = |d: &D3D12_RESOURCE_DESC| u64::from(render[0]) <= d.Width && render[1] <= d.Height;
    // (Movements as large as the picture that is shown have no light beside them.)
    if render.contains(&0) || said.vectors_size != render || ![&color, &depth, &vectors].iter().all(|d| holds(d)) || !is_depth(depth.Format) {
        rests();
        return Ok(false);
    }
    let Some(programs) = programs(device) else { return Ok(false) };
    let mut programs = held(programs);
    let mut state = held(&STATE);
    let kept = state.get_or_insert_default().kept(device, [vectors.Width as u32, vectors.Height])?;
    ANY.store(true, Release);
    // (Movements that have the offset in them need none.)
    let jitter = if said.vectors_jittered { [0.0; 2] } else { said.jitter };
    let before = kept.last.replace(Last { render, jitter, view: of.view.copied() }).filter(|last| last.goes_before(said, of.view));
    let by = before.map_or([0.0; 2], |last| [0, 1].map(|i| offset(last.jitter[i], jitter[i])));
    let texel = kept.size.map(|s| 1.0 / s as f32);
    let marks = DEPTH_GIVEN | if said.inverted { DEPTH_INVERTED } else { 0 };
    let words: [u32; WORDS] = [
        render[0],
        render[1],
        texel[0].to_bits(),
        texel[1].to_bits(),
        said.vectors_scale[0].to_bits(),
        said.vectors_scale[1].to_bits(),
        by[0].to_bits(),
        by[1].to_bits(),
        marks,
    ];
    let groups = render.map(|s| s.div_ceil(8));
    let (now, last) = (&kept.light[kept.writes], &kept.light[1 - kept.writes]);
    let mut run = |program: usize, reads: [Option<Seen>; 4], write: Seen| programs[program].run(device, list, &words, &reads, &[write], groups);
    turn(list, now, Is::Home, Is::Written);
    run(LIGHT, [Some(of.color), None, None, None], (now, LIGHT_FORMAT));
    turn(list, now, Is::Written, Is::Read);
    if before.is_some() {
        let light = [Some((now, LIGHT_FORMAT)), Some((last, LIGHT_FORMAT)), Some((of.vectors, vectors_format))];
        turn(list, last, Is::Home, Is::Read);
        turn(list, of.vectors, Is::Home, Is::Read);
        turn(list, &kept.picks[0], Is::Home, Is::Written);
        run(CHANGES, [light[0], light[1], light[2], Some((of.depth, plain(depth.Format)))], (&kept.picks[0], PICKS_FORMAT));
        for round in 0..ROUNDS {
            let (from, to) = (&kept.picks[round % 2], &kept.picks[1 - round % 2]);
            turn(list, from, Is::Written, Is::Read);
            turn(list, to, if round == 0 { Is::Home } else { Is::Read }, Is::Written);
            run(PICKS, [light[0], light[1], light[2], Some((from, PICKS_FORMAT))], (to, PICKS_FORMAT));
        }
        let (picked, other) = (&kept.picks[ROUNDS % 2], &kept.picks[1 - ROUNDS % 2]);
        turn(list, picked, Is::Written, Is::Read);
        turn(list, of.vectors, Is::Read, Is::Written);
        run(VECTORS, [Some((picked, PICKS_FORMAT)), None, None, None], (of.vectors, vectors_format));
        turn(list, of.vectors, Is::Written, Is::Home);
        [last, picked, other].into_iter().for_each(|t| turn(list, t, Is::Read, Is::Home));
    }
    turn(list, now, Is::Read, Is::Home);
    kept.writes = 1 - kept.writes;
    Ok(before.is_some())
}

#[cfg(test)]
#[path = "shadowmotion_tests.rs"]
mod tests;
