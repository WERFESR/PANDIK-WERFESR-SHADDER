//! The small panes over the running game, on the menus' glass: the figures (F9), the progress of the shaders, the alerts, and what is said for a few
//! seconds. What they say comes from Tequila's own readings (`tequila-overlay`), which also says where each stands; how they look is in [`figures`], a
//! file of the port's.
use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::{Arc, Mutex, PoisonError};

use tequila_overlay::overlay::advisor::{Cause, Diagnosis};
use tequila_overlay::overlay::{self, Figures, Foreign, Painter};

use super::cam::{Scene, Tone};
use super::figures::{self, HudView, Notice, Painted, Progress, say, turkish};

/// Something else than a pane of the overlay's has this place: what is said near the lower edge.
pub(in super::super) const BELOW: usize = 4;
pub(super) const PLACES: usize = BELOW + 1;

/// A small pane as it lies over the picture.
#[derive(Clone)]
pub(in super::super) struct Small {
    pub(super) scene: Arc<Scene>,
    /// The scene's upper left corner, which may be outside of the picture: around the pane is room for its shadow.
    pub(super) corner: [i32; 2],
    pub(super) place: usize,
    /// Another number each time one comes where none was.
    pub(super) opening: u64,
}

static SHOWN: Mutex<Vec<Small>> = Mutex::new(Vec::new());
static ANY: AtomicBool = AtomicBool::new(false);

/// The panes there are from now on.
pub(in super::super) fn show(all: Vec<Small>) {
    let any = !all.is_empty();
    *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) = all;
    ANY.store(any, Release);
}

pub(super) fn shown() -> Vec<Small> {
    if ANY.load(Acquire) { SHOWN.lock().unwrap_or_else(PoisonError::into_inner).clone() } else { Vec::new() }
}

/// Keeps count of what has come where.
#[derive(Default)]
pub(in super::super) struct Openings {
    there: [bool; PLACES],
    numbers: [u64; PLACES],
}

impl Openings {
    /// `of`: a pane's place, where its upper left corner is, and what was painted.
    pub(in super::super) fn of<'a>(&mut self, of: impl Iterator<Item = (usize, [u32; 2], &'a Arc<dyn Any + Send + Sync>)>) -> Vec<Small> {
        let mut there = [false; PLACES];
        let all = of
            .filter_map(|(place, at, painted)| {
                let Kept { scene, margin } = painted.downcast_ref::<Kept>()?;
                there[place] = true;
                self.numbers[place] += u64::from(!self.there[place]);
                Some(Small { scene: scene.clone(), corner: at.map(|n| n as i32 - *margin as i32), place, opening: self.numbers[place] })
            })
            .collect();
        self.there = there;
        all
    }
}

/// What a [`Foreign`] of ours holds.
struct Kept {
    scene: Arc<Scene>,
    margin: u32,
}

/// The same as texels, for where no glass can be drawn: its size, and as `Pane` has them.
pub(in super::super) fn flat(painted: &Arc<dyn Any + Send + Sync>) -> Option<(u32, [u32; 2], Vec<u32>)> {
    let Kept { scene, margin } = painted.downcast_ref::<Kept>()?;
    Some((*margin, scene.size, scene.flat().iter().map(|&[r, g, b, a]| u32::from_le_bytes([b, g, r, a])).collect()))
}

fn foreign(painted: Painted) -> Foreign {
    Foreign { size: painted.size(), of: Arc::new(Kept { margin: painted.margin, scene: Arc::new(painted.scene) }) }
}

/// The overlay's panes are painted here from now on.
pub(super) fn begins() {
    figures::speak_turkish(larp_game::panel::tongue() == larp_game::panel::Tongue::Turkish);
    overlay::painted_by(Some(Painter {
        figures: |of, scale, dark| foreign(figures::render_hud(&hud(of), scale, dark)),
        progress: |made, of, scale| foreign(figures::render_progress(&Progress { made, of, seconds: None }, scale)),
        alert: |says, scale, most| foreign(figures::render_notice(&alert(says), scale, most.min(560.0))),
    }));
}

const GIB: f64 = (1u64 << 30) as f64;

fn gb(bytes: u64) -> f64 {
    bytes as f64 / GIB
}

/// A number with `places` after the point, as the player writes it.
fn number(n: f64, places: usize) -> String {
    let text = format!("{n:.places$}");
    if turkish() { text.replace('.', ",") } else { text }
}

fn percent(share: f32) -> String {
    if turkish() { format!("%{share:.0}") } else { format!("{share:.0}%") }
}

/// What the overlay calls a kind of memory, in words, and its colour (the port's).
fn pool(name: &str) -> (&'static str, [u8; 3]) {
    match name {
        "Streamed" => (say("Akan dokular", "Streamed textures"), [255, 122, 47]),
        "Textures" => (say("Diğer dokular", "Other textures"), [232, 178, 120]),
        "Geometry" => (say("Modeller", "Geometry"), [165, 150, 205]),
        "RayTracing" => (say("Işın izleme", "Ray tracing"), [205, 130, 125]),
        "Heap Free" => (say("Ayrılmış boş yer", "Free space of heaps"), [86, 90, 102]),
        "NoPool" => (say("Sürücü ve diğerleri", "Driver and others"), [130, 138, 160]),
        _ => (say("Küçükler", "The smaller ones"), [150, 150, 154]),
    }
}

/// The frame times' bars: of 255 for the longest, but a calm game's stay low; and whether one stands out.
fn bars(times: &[f32]) -> Vec<(u8, bool)> {
    let mut sorted = times.to_vec();
    sorted.sort_by(f32::total_cmp);
    let (median, longest) = (sorted.get(sorted.len() / 2).copied().unwrap_or(0.0), sorted.last().copied().unwrap_or(0.0));
    let top = longest.max(1000.0 / 30.0);
    times.iter().map(|&ms| ((ms / top * 255.0).clamp(0.0, 255.0) as u8, ms > 1.5 * median)).collect()
}

/// What F9 shows.
fn hud(of: &Figures) -> HudView {
    let rate = |ms: Option<f32>| match ms.filter(|ms| *ms > 0.0) {
        Some(ms) => (format!("{:.0} FPS", 1000.0 / ms), format!("{} ms", number(ms.into(), usize::from(ms < 99.95)))),
        None => ("-".into(), "-".into()),
    };
    let [low_1, low_01, longest] = of.lows_ms.map(rate);
    let sizes = of.drawn.zip(of.output).map(|([w, h], [ow, oh])| if [w, h] == [ow, oh] { format!("{w} × {h}") } else { format!("{w} × {h} → {ow} × {oh}") });
    let few = HudView {
        compact: true,
        fps_text: of.fps.map_or("-".into(), |fps| format!("{fps:.0}")),
        fg_fps_text: of.shown_fps.map(|fps| format!("({fps:.0})")),
        ms_text: of.frame_ms.map_or("- ms".into(), |ms| format!("{} ms", number(ms.into(), 1))),
        render_text: sizes,
        setup: setup(of),
        low_1,
        low_01,
        longest,
        problem: of.problem.as_ref().map(problem),
        ..HudView::default()
    };
    if !of.all {
        return few;
    }
    let card = of.card.as_ref().filter(|c| c.budget > 0);
    let [there, making, waiting] = of.pipelines;
    HudView {
        compact: false,
        bars: bars(&of.times_ms),
        gpu_pct: of.gpu_busy.map(|busy| (String::new(), percent(busy))),
        cpu_pct: of.cpu[0].map(|own| (percent(own), of.cpu[1].map(|pc| format!("PC {}", percent(pc))).unwrap_or_default())),
        busiest_thread: of.cpu[2].map(|busy| (percent(busy), busy >= 90.0)),
        ram_text: of.ram[0].map(|own| match of.ram[1] {
            Some(free) => format!("{} GB, {} {}", number(own.into(), 1), number(free.into(), 1), say("boş", "free")),
            None => format!("{} GB", number(own.into(), 1)),
        }),
        vram_text: card.map(|c| (format!("{} / {} GB", number(gb(c.used), 1), number(gb(c.target.unwrap_or(c.budget)), 1)), c.used > c.budget)),
        dxgi_budget_text: card.filter(|c| c.target.is_some_and(|t| t != c.budget)).map(|c| format!("{} GB", number(gb(c.budget), 1))),
        vram_bar: card.map(|c| c.parts.iter().map(|&(part, name)| (part, pool(name.unwrap_or("NoPool")).1)).collect()).unwrap_or_default(),
        vram_mark: card.map(|c| (c.budget as f64 / c.budget.max(c.used) as f64) as f32),
        pools: card
            .map(|c| {
                let size = |bytes: u64| if bytes >= 1 << 30 { format!("{} GB", number(gb(bytes), 1)) } else { format!("{} MB", bytes >> 20) };
                c.pools.iter().map(|&(name, bytes)| (pool(name).0.to_owned(), size(bytes), pool(name).1)).collect()
            })
            .unwrap_or_default(),
        shared_text: card.filter(|c| c.shared[0] >= 1 << 29).map(|c| format!("{} / {} GB", number(gb(c.shared[0]), 1), number(gb(c.shared[1]), 1))),
        pipelines_text: (there > 0).then(|| there.to_string()),
        compiling_text: (waiting > 0).then(|| format!("{making}, {} {}", say("sırada", "queued"), waiting.saturating_sub(making))),
        ..few
    }
}

/// How the picture is made, a word or two each.
fn setup(of: &Figures) -> Vec<String> {
    let mut all = vec![if of.series_s { "Series S" } else { "Series X" }.to_owned()];
    all.extend(of.upscaler.as_ref().map(|name| match &of.preset {
        Some(preset) => format!("{name} · {preset}"),
        None => name.clone(),
    }));
    all.extend(of.generator.as_ref().map(|(name, times)| format!("{name} ×{times:.0}")));
    let also = [(of.ray_reconstruction, "Ray Reconstruction"), (of.neural_rendering, "DLSS 5"), (of.warps, "Frame Warp"), (of.hdr, "HDR")];
    all.extend(also.iter().filter(|(on, _)| *on).map(|(_, name)| (*name).to_owned()));
    all.extend(of.latency.clone());
    all
}

/// What is wrong, and what helps.
fn problem(of: &Diagnosis) -> (String, String) {
    match *of {
        Diagnosis::VramFull { usage: u, .. } => (
            format!("{}: {} / {} GB", say("Kart belleği dolu", "Card memory is full"), number(gb(u.used), 1), number(gb(u.budget), 1)),
            say("F10'dan doku kalitesini ya da DLSS modunu bir düşür.", "Lower the texture quality or the DLSS mode in F10.").into(),
        ),
        Diagnosis::LowMemory { left, shared } => (
            format!("{}: {} GB", if shared { say("Ortak bellekte kalan", "Shared memory left") } else { say("Sanal bellekte kalan", "Virtual memory left") }, number(gb(left), 1)),
            say("F10'dan doku kalitesini düşürmek yer açar.", "A lower texture quality in F10 makes room.").into(),
        ),
        Diagnosis::CompilingShaders { left } => (
            format!("{left} {}", say("shader hazırlanıyor", "shaders are being made")),
            say("Bitince kendiliğinden geçer.", "This goes by itself.").into(),
        ),
        Diagnosis::FrameCap { cap } => (format!("{}: {cap} FPS", say("Kare hızı sınırı", "Frame-rate cap")), say("Sınır F10'da değişir.", "F10 has the cap.").into()),
        Diagnosis::GpuBound { busy, .. } => (
            format!("{} {}", say("Hızı ekran kartı belirliyor:", "The graphics card sets the pace:"), percent(busy)),
            say("DLSS modu ya da görüntü seviyesi düşerse FPS artar.", "A lower DLSS mode or graphics level gives more FPS.").into(),
        ),
        Diagnosis::CpuBound { .. } => (
            say("Hızı işlemci belirliyor", "The processor sets the pace").into(),
            say("Görüntü ayarını düşürmek burada pek yardım etmez.", "Lower graphics settings help little here.").into(),
        ),
        Diagnosis::Fine { .. } => (say("Bir sorun yok", "Nothing is wrong").into(), String::new()),
        Diagnosis::Measuring => (say("Ölçülüyor", "Measuring").into(), String::new()),
    }
}

/// What an alert says, or the bar that always shows.
fn alert(says: &Result<Cause, Diagnosis>) -> Notice {
    let hint = say("F11: kapat. Uyarıları F10 › Oyun sayfasından tamamen kapatabilirsin.", "F11: dismiss. F10 has a switch for all alerts.");
    let of = match *says {
        Ok(Cause::Vram { usage, fix }) => Diagnosis::VramFull { usage, fix },
        Ok(Cause::LowCommit { left }) => Diagnosis::LowMemory { left, shared: false },
        Ok(Cause::SharedFull { usage }) => Diagnosis::LowMemory { left: usage.budget.saturating_sub(usage.used), shared: true },
        Ok(Cause::Shaders { left }) => Diagnosis::CompilingShaders { left },
        Err(now) => now,
    };
    let (title, helps) = problem(&of);
    let (icon, tone, follows) = match of {
        Diagnosis::VramFull { .. } => ('\u{E7BA}', Tone::Danger, say("Takılma ve geç gelen dokular olabilir. ", "There may be stutter and late textures. ")),
        Diagnosis::LowMemory { .. } => ('\u{E7BA}', Tone::Danger, say("Oyun takılabilir ya da kapanabilir. ", "The game may stutter or close. ")),
        Diagnosis::CompilingShaders { .. } => ('\u{E895}', Tone::Soon, say("Kısa takılmalar olabilir. ", "There may be short stutters. ")),
        _ => ('\u{E946}', Tone::Plain, ""),
    };
    Notice { icon: Some(icon), tone, title, text: format!("{follows}{helps}"), hint: hint.into() }
}

/// What is said near the lower edge; without a head it is only a word or two. How far its upper left corner is from the picture's comes with it.
pub(in super::super) fn said(head: &str, text: &str, picture: [u32; 2]) -> ([u32; 2], Arc<dyn Any + Send + Sync>) {
    let scale = (picture[1] as f32 / 1080.0).clamp(0.6, 2.4);
    let notice = Notice { icon: (!head.is_empty()).then_some(icon(head)), tone: Tone::Plain, title: head.into(), text: text.into(), hint: String::new() };
    let painted = figures::render_notice(&notice, scale, 520.0f32.min(0.9 * picture[0] as f32 / scale));
    let [w, h] = painted.size();
    let at = [picture[0].saturating_sub(w) / 2, picture[1].saturating_sub(h + (56.0 * scale) as u32)];
    (at, foreign(painted).of)
}

/// By what it is about.
fn icon(head: &str) -> char {
    let head = head.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| head.contains(w));
    if has(&["ekran görüntüsü", "screenshot", "fotoğraf", "photo"]) {
        '\u{E722}'
    } else if has(&["başarım", "achievement"]) {
        '\u{E735}'
    } else if has(&["settings.ini", "kapandı", "is off", "sürücü", "driver", "bellek", "memory"]) {
        '\u{E7BA}'
    } else {
        '\u{E946}'
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tequila_overlay::overlay::Card;

    fn some() -> Figures {
        Figures {
            all: true,
            fps: Some(21.4),
            frame_ms: Some(46.7),
            times_ms: vec![46.0; 100],
            lows_ms: [Some(61.0), None, Some(180.0)],
            drawn: Some([1920, 1080]),
            output: Some([3840, 2160]),
            upscaler: Some("DLSS".into()),
            preset: Some("K".into()),
            gpu_busy: Some(98.0),
            cpu: [Some(41.0), Some(52.0), Some(93.0)],
            ram: [Some(7.25), Some(3.1)],
            card: Some(Card { used: 9 << 30, target: None, budget: 11 << 30, shared: [0; 2], pools: vec![("Streamed", 4 << 30), ("NoPool", 700 << 20)], parts: vec![(0.36, Some("Streamed")), (0.06, None)] }),
            pipelines: [116_271, 2, 9],
            problem: Some(Diagnosis::CompilingShaders { left: 9 }),
            ..Figures::default()
        }
    }

    #[test]
    fn the_figures_say_what_the_overlay_knows() {
        let all = hud(&some());
        assert_eq!((all.fps_text.as_str(), all.setup.join("|").as_str()), ("21", "Series X|DLSS · K"));
        assert_eq!(all.render_text.as_deref(), Some("1920 × 1080 → 3840 × 2160"));
        assert_eq!([&all.low_1.0, &all.low_01.0], ["16 FPS", "-"]);
        assert!(all.busiest_thread.unwrap().1 && all.pools.len() == 2 && all.dxgi_budget_text.is_none() && all.problem.is_some());
        assert_eq!(all.vram_bar[0].1, pool("Streamed").1);
        let few = hud(&Figures { all: false, ..some() });
        assert!(few.compact && few.bars.is_empty() && few.pools.is_empty() && few.problem.is_some());
        // Nothing known yet: nothing said, and nothing breaks.
        figures::render_hud(&hud(&Figures { all: true, ..Figures::default() }), 1.0, 0.8);
    }

    #[test]
    fn a_pane_opens_once_and_moves_afterwards() {
        let (_, painted) = said("", "Birinci şahıs", [1920, 1080]);
        let mut openings = Openings::default();
        let mut turn = |places: &[usize]| -> Vec<u64> { openings.of(places.iter().map(|&p| (p, [100, 100], &painted))).iter().map(|s| s.opening).collect() };
        assert_eq!([turn(&[1]), turn(&[1, BELOW]), turn(&[BELOW]), turn(&[1, BELOW])], [vec![1], vec![1, 1], vec![1], vec![2, 1]]);
        let small = &openings.of([(BELOW, [10, 10], &painted)].into_iter())[0];
        assert!(small.corner[0] < 10 && small.scene.size[0] as i32 > -small.corner[0]);
        let (margin, size, texels) = flat(&painted).unwrap();
        assert!(margin > 0 && texels.len() == (size[0] * size[1]) as usize && texels.iter().any(|&t| t != 0));
    }

    #[test]
    fn what_is_said_stays_inside_the_picture() {
        for picture in [[1280, 720], [1920, 1080], [3840, 2160], [5120, 1440]] {
            let (at, painted) = said("Ekran görüntüsü", &"uzun ".repeat(80), picture);
            let kept = painted.downcast_ref::<Kept>().unwrap();
            let own = kept.scene.size.map(|n| n - 2 * kept.margin);
            assert!([0, 1].iter().all(|&i| at[i] + own[i] <= picture[i]), "{picture:?}: {at:?} {own:?}");
        }
    }

    #[test]
    fn every_alert_has_a_title_and_a_way_out() {
        use tequila_overlay::overlay::advisor::{Usage, VramFix};
        let usage = Usage { used: 10 << 30, budget: 11 << 30 };
        for says in [Ok(Cause::Vram { usage, fix: VramFix::TextureDetail }), Ok(Cause::LowCommit { left: 1 << 30 }), Ok(Cause::SharedFull { usage }), Ok(Cause::Shaders { left: 80 }), Err(Diagnosis::Measuring)] {
            let notice = alert(&says);
            assert!(!notice.title.is_empty() && notice.hint.contains("F11") && notice.icon.is_some());
        }
    }
}
