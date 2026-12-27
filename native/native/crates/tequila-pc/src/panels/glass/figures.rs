//! What stands over the game while it is played: the figures at the corner (F9), the progress at the top while shaders are made, and what is said
//! for a few seconds or as long as it holds ([`Notice`]). Each is one small pane of the menus' glass (`super::cam`, drawn by `super::cam_gpu`).
//!
//! Like `cam`, this file knows nothing of the engine it is built into: who has the figures hands them over in words.

use std::sync::atomic::{AtomicBool, Ordering};

use super::cam::paint::{self, Area, Canvas, Face, Side, width};
use super::cam::{Layout, Scene, Shape, Tone};

/// What the figures at the corner (F9) are made of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HudView {
    pub compact: bool,
    pub fps_text: String,
    pub fg_fps_text: Option<String>,
    pub ms_text: String,
    pub render_text: Option<String>,
    /// How the picture is made, a word or two each: the console, the upscaler, what else is on.
    pub setup: Vec<String>,
    /// Histogram bars: `(height_0_255, is_hitch)`.
    pub bars: Vec<(u8, bool)>,
    pub low_1: (String, String),
    pub low_01: (String, String),
    pub longest: (String, String),
    pub gpu_pct: Option<(String, String)>,
    pub cpu_pct: Option<(String, String)>,
    pub busiest_thread: Option<(String, bool)>,
    pub ram_text: Option<String>,
    pub vram_text: Option<(String, bool)>,
    pub dxgi_budget_text: Option<String>,
    /// Stacked VRAM bar segments `(fraction_0_1, rgb)` and budget marker `0..1`.
    pub vram_bar: Vec<(f32, [u8; 3])>,
    pub vram_mark: Option<f32>,
    /// Memory pool rows `(name, size_text, color_rgb)`.
    pub pools: Vec<(String, String, [u8; 3])>,
    pub shared_text: Option<String>,
    pub pipelines_text: Option<String>,
    pub compiling_text: Option<String>,
    /// Something is wrong: what, and what helps.
    pub problem: Option<(String, String)>,
}

/// How far the shaders being made are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    pub made: u64,
    pub of: u64,
    /// Since it began; `None`: nobody counts.
    pub seconds: Option<u64>,
}

/// Something said to the player.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notice {
    /// As `cam::Tab::icon`.
    pub icon: Option<char>,
    pub tone: Tone,
    pub title: String,
    pub text: String,
    /// In small letters under it.
    pub hint: String,
}

static TURKISH: AtomicBool = AtomicBool::new(false);

/// The language of the panels made here.
pub fn speak_turkish(on: bool) {
    TURKISH.store(on, Ordering::Relaxed);
}

pub fn turkish() -> bool {
    TURKISH.load(Ordering::Relaxed)
}

pub fn say<'a>(turkish: &'a str, english: &'a str) -> &'a str {
    if self::turkish() { turkish } else { english }
}

/// A pane as it is drawn: the panel and, around it, room for its shadow.
pub struct Painted {
    pub scene: Scene,
    /// How wide that room is on each side.
    pub margin: u32,
}

impl Painted {
    /// The pane's own size.
    pub fn size(&self) -> [u32; 2] {
        self.scene.size.map(|n| n - 2 * self.margin)
    }
}

/// How dark a pane is unless the player says otherwise (0 to 1).
pub const USUAL: f32 = 0.8;

const WHITE: [u8; 3] = [255; 3];
const ACCENT: [u8; 3] = [255, 122, 47];
const GOOD: [u8; 3] = [126, 217, 150];
const SOON: [u8; 3] = [255, 196, 107];
const DANGER: [u8; 3] = [255, 128, 118];
const STRONG: f32 = 0.97;
const MIDDLE: f32 = 0.76;
const WEAK: f32 = 0.56;
const PAD: f32 = 16.0;
const ROW: f32 = 20.0;
/// Around a pane, for its shadow.
const AROUND: f32 = 34.0;

fn colour(tone: Tone) -> [u8; 3] {
    match tone {
        Tone::Plain => ACCENT,
        Tone::Good => GOOD,
        Tone::Soon | Tone::Warn => SOON,
        Tone::Danger => DANGER,
    }
}

/// Paints rows from the top down. Without a canvas it only measures.
struct Rows {
    c: Option<Canvas>,
    s: f32,
    wide: f32,
    y: f32,
    /// Texels around the pane.
    margin: f32,
}

impl Rows {
    fn measures(s: f32, wide: f32, y: f32) -> Rows {
        Rows { c: None, s, wide, y, margin: 0.0 }
    }

    fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Area {
        Area::new(self.margin + x * self.s, self.margin + y * self.s, w * self.s, h * self.s)
    }

    /// Words in a row `high` high at `self.y`, between `from` and `to`.
    #[allow(clippy::too_many_arguments)]
    fn words(&mut self, from: f32, to: f32, high: f32, text: &str, face: Face, size: f32, side: Side, rgb: [u8; 3], covers: f32) {
        let a = self.area(from, self.y, to - from, high);
        let size = size * self.s;
        if let Some(c) = &mut self.c {
            c.words(a, text, face, size, side, rgb, covers);
        }
    }

    fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, round: f32, rgb: [u8; 3], covers: f32) {
        let a = self.area(x, y, w, h);
        let round = round * self.s;
        if let Some(c) = &mut self.c {
            c.fill(a, round, rgb, covers);
        }
    }

    /// How wide words are.
    fn width(&self, text: &str, face: Face, size: f32) -> f32 {
        width(text, face, size * self.s) / self.s
    }

    /// Words in as many lines as they need, each `high`; no more than `most`.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, from: f32, to: f32, high: f32, most: usize, text: &str, size: f32, rgb: [u8; 3], covers: f32) {
        for line in paint::wrap(text, Face::Text, size * self.s, (to - from) * self.s).into_iter().take(most) {
            self.words(from, to, high, &line, Face::Text, size, Side::Left, rgb, covers);
            self.y += high;
        }
    }

    /// A name at the left, one or two values at the right.
    fn row(&mut self, name: &str, values: [&str; 2], tone: ([u8; 3], f32)) {
        let end = self.wide - PAD;
        let [first, second] = values;
        self.words(PAD, end - if first.is_empty() { self.width(second, Face::Strong, 12.5) + 8.0 } else { 122.0 }, ROW, name, Face::Text, 12.5, Side::Left, WHITE, MIDDLE);
        if first.is_empty() {
            self.words(PAD + 60.0, end, ROW, second, Face::Strong, 12.5, Side::Right, tone.0, tone.1);
        } else {
            self.words(end - 130.0, end - 68.0, ROW, first, Face::Strong, 12.5, Side::Right, tone.0, tone.1);
            self.words(end - 66.0, end, ROW, second, Face::Text, 12.5, Side::Right, WHITE, MIDDLE);
        }
        self.y += ROW;
    }

    fn divider(&mut self) {
        self.y += 7.0;
        self.fill(PAD, self.y, self.wide - 2.0 * PAD, 1.0, 0.0, WHITE, 0.13);
        self.y += 8.0;
    }

    /// Words, each on a small plate of its own, in as many rows as they need.
    fn chips(&mut self, all: &[String]) {
        const HIGH: f32 = 20.0;
        let (from, to) = (PAD - 2.0, self.wide - PAD + 2.0);
        let mut x = from;
        for word in all {
            let wide = self.width(word, Face::Strong, 11.0) + 16.0;
            if x > from && x + wide > to {
                x = from;
                self.y += HIGH + 5.0;
            }
            let shown = wide.min(to - x);
            self.fill(x, self.y, shown, HIGH, HIGH / 2.0, WHITE, 0.13);
            self.words(x + 6.0, x + shown - 6.0, HIGH, word, Face::Strong, 11.0, Side::Middle, WHITE, 0.90);
            x += wide + 5.0;
        }
        self.y += HIGH;
    }
}

/// A pane `wide` and `high` with what `paints` puts on it; `dark`: 0 to 1.
fn pane(wide: f32, high: f32, s: f32, round: f32, dark: f32, y: f32, paints: impl FnOnce(&mut Rows)) -> Painted {
    let margin = (AROUND * s).ceil() as u32;
    let own = [wide, high].map(|n| (n * s).round().max(1.0) as u32);
    let size = own.map(|n| n + 2 * margin);
    let mut r = Rows { c: Some(Canvas::new(size)), s, wide, y, margin: margin as f32 };
    paints(&mut r);
    let shape = Shape {
        at: [margin as f32, margin as f32, own[0] as f32, own[1] as f32],
        round: round * s,
        tint: [0.040, 0.043, 0.054, 0.72 * dark.clamp(0.0, 1.0)],
        bends: 20.0 * s,
        rim: 1.0,
        lifts: true,
        glides: 0,
    };
    let texels = r.c.map(Canvas::texels).unwrap_or_default();
    Painted { scene: Scene { size, texels, shapes: vec![shape], layout: Layout::default() }, margin }
}

fn scaled(scale: f32) -> f32 {
    scale.clamp(0.52, 3.0)
}

fn rows(r: &mut Rows, hud: &HudView) {
    let end = r.wide - PAD;
    // The frame rate, large.
    r.y = 12.0;
    let large = 34.0;
    let fps_wide = r.width(&hud.fps_text, Face::Title, large);
    r.words(PAD, end - 80.0, 38.0, &hud.fps_text, Face::Title, large, Side::Left, WHITE, STRONG);
    r.y += 5.0;
    r.words(PAD + fps_wide + 7.0, end - 60.0, 38.0, "FPS", Face::Strong, 12.5, Side::Left, WHITE, WEAK);
    if let Some(shown) = &hud.fg_fps_text {
        r.words(PAD + fps_wide + 38.0, end - 60.0, 38.0, shown, Face::Strong, 14.0, Side::Left, GOOD, STRONG);
    }
    r.words(end - 90.0, end, 38.0, &hud.ms_text, Face::Strong, 14.0, Side::Right, WHITE, MIDDLE);
    r.y += 39.0;
    if !hud.setup.is_empty() {
        r.y += 3.0;
        r.chips(&hud.setup);
        r.y += 7.0;
    }
    if let Some(sizes) = &hud.render_text {
        r.row(say("Çizim boyutu", "Render size"), ["", sizes], (WHITE, STRONG));
    }
    let low = say("%1 en düşük", "1% low");
    if hud.compact {
        r.row(low, [&hud.low_1.0, &hud.low_1.1], (WHITE, STRONG));
        problem(r, hud);
        r.y += 10.0;
        return;
    }
    // The last frames' times.
    if !hud.bars.is_empty() {
        const HIGH: f32 = 30.0;
        r.y += 6.0;
        let step = 3.0;
        let n = ((r.wide - 2.0 * PAD) / step) as usize;
        let shown = &hud.bars[hud.bars.len().saturating_sub(n)..];
        let from = end - shown.len() as f32 * step;
        for (i, &(tall, hitch)) in shown.iter().enumerate() {
            let h = (f32::from(tall) / 255.0 * HIGH).max(1.0);
            let (rgb, covers) = if hitch { (SOON, 0.95) } else { (WHITE, 0.42) };
            r.fill(from + i as f32 * step, r.y + HIGH - h, 2.0, h, 1.0, rgb, covers);
        }
        r.y += HIGH + 8.0;
    }
    r.row(low, [&hud.low_1.0, &hud.low_1.1], (WHITE, STRONG));
    r.row(say("%0,1 en düşük", "0.1% low"), [&hud.low_01.0, &hud.low_01.1], (WHITE, STRONG));
    r.row(say("En uzun kare", "Longest frame"), [&hud.longest.0, &hud.longest.1], (WHITE, MIDDLE));
    if hud.gpu_pct.is_some() || hud.cpu_pct.is_some() || hud.busiest_thread.is_some() {
        r.divider();
        if let Some((share, copied)) = &hud.gpu_pct {
            r.row(say("Ekran kartı", "GPU"), [share, copied], (WHITE, STRONG));
        }
        if let Some((own, pc)) = &hud.cpu_pct {
            r.row(say("İşlemci", "CPU"), [own, pc], (WHITE, STRONG));
        }
        if let Some((busy, hot)) = &hud.busiest_thread {
            r.row(say("En yoğun iş parçacığı", "Busiest thread"), ["", busy], (if *hot { SOON } else { WHITE }, STRONG));
        }
    }
    if hud.ram_text.is_some() || hud.vram_text.is_some() || hud.dxgi_budget_text.is_some() || !hud.vram_bar.is_empty() {
        r.divider();
        if let Some(ram) = &hud.ram_text {
            r.row("RAM", ["", ram], (WHITE, STRONG));
        }
        if let Some((vram, over)) = &hud.vram_text {
            r.row(say("Kart belleği", "VRAM"), ["", vram], (if *over { SOON } else { WHITE }, STRONG));
        }
        if let Some(budget) = &hud.dxgi_budget_text {
            r.row(say("Windows'un verdiği", "Windows' budget"), ["", budget], (WHITE, MIDDLE));
        }
        if !hud.vram_bar.is_empty() {
            let wide = r.wide - 2.0 * PAD;
            r.y += 4.0;
            r.fill(PAD, r.y, wide, 6.0, 3.0, WHITE, 0.10);
            let mut at = 0.0f32;
            for &(share, rgb) in &hud.vram_bar {
                let next = (at + share).min(1.0);
                r.fill(PAD + at * wide, r.y, ((next - at) * wide - 1.0).max(0.0), 6.0, 1.5, rgb, 0.95);
                at = next;
            }
            if let Some(mark) = hud.vram_mark {
                r.fill(PAD + mark.clamp(0.0, 1.0) * wide - 1.0, r.y - 2.0, 2.0, 10.0, 1.0, WHITE, STRONG);
            }
            r.y += 14.0;
        }
    }
    for (name, size, rgb) in &hud.pools {
        r.fill(PAD, r.y + 7.0, 7.0, 7.0, 3.5, *rgb, 0.95);
        r.words(PAD + 15.0, end - 66.0, ROW, name, Face::Text, 12.0, Side::Left, WHITE, MIDDLE);
        r.words(end - 70.0, end, ROW, size, Face::Text, 12.0, Side::Right, WHITE, STRONG);
        r.y += ROW - 1.0;
    }
    if let Some(shared) = &hud.shared_text {
        r.row(say("RAM'den ödünç", "Shared RAM"), ["", shared], (WHITE, MIDDLE));
    }
    if hud.pipelines_text.is_some() || hud.compiling_text.is_some() {
        r.divider();
        if let Some(ready) = &hud.pipelines_text {
            r.row(say("Hazır shader", "Pipelines ready"), ["", ready], (WHITE, STRONG));
        }
        if let Some(making) = &hud.compiling_text {
            r.row(say("Hazırlanan", "Being made"), ["", making], (SOON, STRONG));
        }
    }
    problem(r, hud);
    r.y += 10.0;
}

fn problem(r: &mut Rows, hud: &HudView) {
    let Some((what, helps)) = &hud.problem else { return };
    r.divider();
    r.fill(PAD, r.y + 7.0, 7.0, 7.0, 3.5, DANGER, 1.0);
    let end = r.wide - PAD;
    r.words(PAD + 15.0, end, ROW, what, Face::Strong, 12.5, Side::Left, DANGER, 1.0);
    r.y += ROW;
    r.text(PAD + 15.0, end, 17.0, 3, helps, 12.0, WHITE, MIDDLE);
    r.y += 2.0;
}

/// The figures (F9), small or all of them, at `scale`; `dark`: how dark the pane is (0 to 1, [`USUAL`]).
pub fn render_hud(hud: &HudView, scale: f32, dark: f32) -> Painted {
    let s = scaled(scale);
    let wide = if hud.compact { 280.0 } else { 312.0 };
    let mut measured = Rows::measures(s, wide, 0.0);
    rows(&mut measured, hud);
    pane(wide, measured.y, s, 18.0, dark, 0.0, |r| rows(r, hud))
}

/// The progress of the shaders at the top.
pub fn render_progress(p: &Progress, scale: f32) -> Painted {
    let (wide, high) = (380.0, 76.0);
    let share = if p.of == 0 { 1.0 } else { (p.made as f32 / p.of as f32).min(1.0) };
    pane(wide, high, scaled(scale), 20.0, USUAL, 11.0, |r| {
        let end = wide - PAD - 2.0;
        r.words(PAD + 2.0, end - 50.0, ROW, say("Shader'lar hazırlanıyor", "Preparing shaders"), Face::Strong, 14.0, Side::Left, WHITE, STRONG);
        let percent = (share * 100.0).floor();
        r.words(end - 60.0, end, ROW, &if turkish() { format!("%{percent:.0}") } else { format!("{percent:.0}%") }, Face::Strong, 14.0, Side::Right, WHITE, STRONG);
        let full = end - PAD - 2.0;
        r.fill(PAD + 2.0, 37.0, full, 5.0, 2.5, WHITE, 0.18);
        r.fill(PAD + 2.0, 37.0, (full * share).max(5.0), 5.0, 2.5, ACCENT, 1.0);
        r.y = 47.0;
        r.words(PAD + 2.0, end, ROW, &format!("{} / {}", p.made, p.of), Face::Text, 12.5, Side::Left, WHITE, MIDDLE);
        if let Some(seconds) = p.seconds {
            r.words(PAD + 2.0, end, ROW, &format!("{:02}:{:02}", seconds / 60, seconds % 60), Face::Text, 12.5, Side::Right, WHITE, MIDDLE);
        }
    })
}

/// Something said to the player, no wider than `most` (before scaling).
pub fn render_notice(n: &Notice, scale: f32, most: f32) -> Painted {
    const ICON: f32 = 34.0;
    let s = scaled(scale);
    let left = if n.icon.is_some() { PAD + ICON + 13.0 } else { PAD + 4.0 };
    let long = |text: &str, face, size: f32| width(text, face, size * s) / s;
    let longest = long(&n.title, Face::Strong, 14.0).max(long(&n.text, Face::Text, 13.0)).max(long(&n.hint, Face::Text, 11.5));
    let wide = (left + longest + PAD + 6.0).min(most).max(if n.icon.is_some() { 200.0 } else { 90.0 });
    let end = wide - PAD;
    let body = |r: &mut Rows, down: f32| {
        r.y = 13.0 + down;
        if !n.title.is_empty() {
            r.words(left, end, 20.0, &n.title, Face::Strong, 14.0, Side::Left, if n.tone == Tone::Plain { WHITE } else { colour(n.tone) }, 1.0);
            r.y += 20.0;
        }
        if !n.text.is_empty() {
            r.text(left, end, 19.0, 4, &n.text, 13.0, WHITE, if n.title.is_empty() { STRONG } else { 0.86 });
        }
        if !n.hint.is_empty() {
            r.y += 3.0;
            r.text(left, end, 17.0, 2, &n.hint, 11.5, WHITE, WEAK);
        }
        r.y += 13.0;
    };
    let mut measured = Rows::measures(s, wide, 0.0);
    body(&mut measured, 0.0);
    let high = measured.y.max(if n.icon.is_some() { ICON + 24.0 } else { 0.0 });
    let down = (high - measured.y) / 2.0;
    pane(wide, high, s, 20.0f32.min(high / 2.0), USUAL, 0.0, |r| {
        if let Some(icon) = n.icon {
            let y = (high - ICON) / 2.0;
            r.fill(PAD - 2.0, y, ICON, ICON, ICON / 2.0, colour(n.tone), 0.95);
            r.y = y;
            r.words(PAD - 2.0, PAD - 2.0 + ICON, ICON, &icon.to_string(), Face::Icon, 15.0, Side::Middle, if n.tone == Tone::Plain { WHITE } else { [24, 20, 18] }, 1.0);
        }
        // (Few words stand in the middle of the icon's height.)
        body(r, down);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> HudView {
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        HudView {
            compact: false,
            fps_text: "17".into(),
            fg_fps_text: Some("(34)".into()),
            ms_text: "58.8 ms".into(),
            render_text: Some("1920 × 1080 → 3840 × 2160".into()),
            setup: ["Series X", "DLSS · K", "Işın izleme", "Reflex"].map(String::from).into(),
            bars: (0..120).map(|i| (if i % 31 == 7 { 230 } else { 110 + (i * 37 % 40) as u8 }, i % 31 == 7)).collect(),
            low_1: pair("13 FPS", "76.9 ms"),
            low_01: pair("9 FPS", "111 ms"),
            longest: pair("4 FPS", "240 ms"),
            gpu_pct: Some(pair("97%", "12 MB/kare")),
            cpu_pct: Some(pair("34%", "PC 41%")),
            busiest_thread: Some(("92%".into(), true)),
            ram_text: Some("7.8 GB".into()),
            vram_text: Some(("9.4 / 10.2 GB".into(), false)),
            dxgi_budget_text: Some("11.2 GB".into()),
            vram_bar: vec![(0.42, [255, 122, 47]), (0.17, [232, 178, 120]), (0.11, [120, 160, 205]), (0.06, [165, 150, 205]), (0.05, [130, 138, 160])],
            vram_mark: Some(0.93),
            pools: vec![("Akan dokular".into(), "4.7 GB".into(), [255, 122, 47]), ("Doku nesneleri".into(), "1.9 GB".into(), [232, 178, 120]), ("Modeller".into(), "1.2 GB".into(), [120, 160, 205])],
            shared_text: Some("0.8 / 7.9 GB".into()),
            pipelines_text: Some("18422".into()),
            compiling_text: Some("3, sırada 12".into()),
            problem: None,
        }
    }

    fn warning() -> Notice {
        Notice {
            icon: Some('\u{E7BA}'),
            tone: Tone::Danger,
            title: "Kart belleği dolmak üzere".into(),
            text: "10,6 / 10,9 GB kullanılıyor: takılma ve geç gelen dokular olabilir. F10'dan doku ayrıntısını düşürmek yardımcı olur.".into(),
            hint: "F11: kapat".into(),
        }
    }

    #[test]
    fn a_pane_is_as_high_as_its_rows() {
        let small = HudView { compact: true, ..full() };
        for scale in [0.58, 1.0, 1.85] {
            let (all, few) = (render_hud(&full(), scale, USUAL), render_hud(&small, scale, USUAL));
            for p in [&all, &few] {
                let [w, h] = p.scene.size;
                assert_eq!(p.scene.texels.len(), (w * h) as usize);
                let [shape] = p.scene.shapes[..] else { panic!("one pane") };
                assert_eq!([shape.at[2], shape.at[3]].map(|n| n as u32), p.size());
                // Nothing is painted where the shadow goes.
                let inside = |x: u32, y: u32| [x, y].iter().zip(p.scene.size).all(|(&at, n)| at >= p.margin && at < n - p.margin);
                assert!((0..h).all(|y| (0..w).all(|x| inside(x, y) || p.scene.texels[(y * w + x) as usize][3] == 0)));
            }
            assert!(all.size()[1] > 2 * few.size()[1]);
            let bare = render_hud(&HudView { compact: true, render_text: None, setup: Vec::new(), ..full() }, scale, USUAL);
            assert!(bare.size()[1] < few.size()[1]);
            let worse = render_hud(&HudView { problem: Some(("Kart belleği dolu".into(), "Doku ayrıntısını düşür".into())), ..small.clone() }, scale, USUAL);
            assert!(worse.size()[1] > few.size()[1]);
        }
        assert_eq!(render_progress(&Progress { made: 3, of: 0, seconds: Some(61) }, 1.0).size(), [380, 76]);
    }

    #[test]
    fn a_notice_is_as_wide_as_its_words_up_to_the_most() {
        let size = |n: &Notice, most: f32| render_notice(n, 1.0, most).size();
        let word = Notice { text: "Birinci şahıs".into(), ..Notice::default() };
        assert!(size(&word, 560.0)[0] < 160 && size(&word, 560.0)[1] < 50);
        let [wide, high] = size(&warning(), 560.0);
        assert!(wide == 560 && high > 90, "{wide} {high}");
        assert!(size(&warning(), 330.0)[1] > high);
    }

    #[test]
    fn the_player_says_how_dark_it_is() {
        let tint = |dark| render_hud(&full(), 1.0, dark).scene.shapes[0].tint[3];
        assert!(tint(0.2) < tint(USUAL) && tint(USUAL) < tint(1.0) && tint(1.0) < 1.0);
    }

    /// Writes the panes to the folder `LARP_PANELS_TO`, for the pictures of them (`cam-lab`).
    #[test]
    #[ignore = "writes files"]
    fn figures_for_pictures() {
        let Some(to) = std::env::var_os("LARP_PANELS_TO").map(std::path::PathBuf::from) else { return };
        speak_turkish(true);
        let compact = HudView { compact: true, ..full() };
        let trouble = HudView { problem: Some(("Kart belleği dolu".into(), "F10'dan doku ayrıntısını ya da DLSS'i düşür.".into())), ..compact.clone() };
        let unlocked = Notice { icon: Some('\u{E734}'), title: "Başarım açıldı".into(), text: "King of Leonida".into(), ..Notice::default() };
        let all = [
            ("f9-hepsi", render_hud(&full(), 1.0, USUAL)),
            ("f9-kisa", render_hud(&compact, 1.0, USUAL)),
            ("f9-sorun", render_hud(&trouble, 1.0, USUAL)),
            ("shader", render_progress(&Progress { made: 1204, of: 2801, seconds: Some(12) }, 1.0)),
            ("uyari", render_notice(&warning(), 1.0, 560.0)),
            ("haber", render_notice(&unlocked, 1.0, 560.0)),
            ("kisa-haber", render_notice(&Notice { text: "Birinci şahıs".into(), ..Notice::default() }, 1.0, 560.0)),
        ];
        speak_turkish(false);
        for (name, p) in all {
            let shape = p.scene.shapes[0];
            let mut out: Vec<u8> = Vec::new();
            let numbers = [p.scene.size[0] as f32, p.scene.size[1] as f32, shape.round, shape.bends, shape.rim].into_iter().chain(shape.at).chain(shape.tint);
            numbers.for_each(|n| out.extend(n.to_le_bytes()));
            out.extend(p.scene.texels.iter().flatten());
            std::fs::write(to.join(format!("{name}.cam")), out).unwrap();
        }
    }
}
