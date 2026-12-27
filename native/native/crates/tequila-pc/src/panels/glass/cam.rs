//! Liquid glass panels ("cam"): what F10 and F4 show, as data ([`View`]), and how it is laid out and painted.
//!
//! The words, switches and icons are painted here on the processor, once per change ([`render`]), as texels that lie
//! over the picture. The glass itself (the blurred and bent picture behind, the light on its edges) is not in them:
//! [`Scene::shapes`] says where glass is, and `cam_gpu` draws it from the frame at every present, so that it moves
//! with the game and the selection can glide. Where that pass cannot run, [`Scene::flat`] lays plain dark plates under
//! the texels instead.
//!
//! This file knows nothing of the engine: the port's own engine and the native one build it from the same source.

// (Named by its place, so that it is found from wherever this file is built in.)
#[path = "cam/paint.rs"]
pub mod paint;

pub use paint::Texel;
use paint::{Area, Canvas, Face, Side};

/// What a colour says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Plain,
    /// In effect at once.
    Good,
    /// In effect at the next start.
    Soon,
    Warn,
    Danger,
}

/// An entry of the rail on the left.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab {
    /// Its sign in Windows' own icon font (Segoe Fluent Icons, or Segoe MDL2 Assets).
    pub icon: char,
    pub label: String,
}

/// What stands at the right of a line.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Control {
    #[default]
    None,
    /// The line is the heading of those below it, and cannot be chosen.
    Heading,
    /// Leads to another page; with a word beside the arrow.
    Link(String),
    Switch(bool),
    /// One of several values, stepped with the arrows.
    Choice(String),
    Slider { text: String, at: f32 },
    /// A key that is bound.
    Key(String),
    /// Something to read.
    Value(String),
    /// Something is done, once: what the word says, seen while the cursor is on it.
    Do(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub label: String,
    pub control: Control,
    /// Cannot be used now.
    pub off: bool,
    /// Differs from what the game would do by itself: a dot before the value.
    pub changed: bool,
    pub tone: Tone,
}

/// The ready-made levels above the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Levels {
    pub names: Vec<String>,
    pub at: usize,
    /// The cursor is on them.
    pub focus: bool,
    /// The one the cursor is on, if not the one that is set.
    pub aim: usize,
    pub about: String,
}

/// The card at the right: what the chosen line does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail {
    pub title: String,
    pub about: String,
    /// All values of the line, and which one is set.
    pub values: Vec<String>,
    pub value: Option<usize>,
    /// When it takes effect.
    pub when: Option<(String, Tone)>,
    /// Why it cannot be used, or what came of it.
    pub status: Option<(String, Tone)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Button {
    pub key: String,
    pub label: String,
    pub tone: Tone,
}

/// A question over the panel: until it is answered nothing else of the panel can be used.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    /// As [`Tab::icon`].
    pub icon: char,
    pub title: String,
    pub text: String,
    /// What comes of it, line by line.
    pub points: Vec<(String, Tone)>,
    /// To leave it, and to do it.
    pub answers: [String; 2],
    /// The answer the cursor is on.
    pub on: usize,
}

/// A panel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// What the panel is, above the rail.
    pub name: String,
    /// Below it, smaller.
    pub by: String,
    pub tabs: Vec<Tab>,
    pub tab: usize,
    pub title: String,
    pub about: String,
    /// The page was entered from another one: an arrow leads back.
    pub back: bool,
    pub levels: Option<Levels>,
    /// The lines shown, of `total`, from `top` on.
    pub lines: Vec<Line>,
    /// Which of the lines shown the cursor is on.
    pub chosen: Option<usize>,
    pub top: usize,
    pub total: usize,
    /// A value is being chosen.
    pub editing: bool,
    pub detail: Detail,
    /// What came of the last thing done.
    pub note: Option<(String, Tone)>,
    /// Keys, and what they do.
    pub hints: Vec<(String, String)>,
    pub buttons: Vec<Button>,
    pub ask: Option<Ask>,
}

/// So many lines have room, without and with the levels above them.
pub const LINES: usize = 15;
pub const LINES_UNDER_LEVELS: usize = 12;

/// A part of a line, for the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Label,
    Less,
    Value,
    More,
    Track,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Tab(usize),
    Back,
    Close,
    Button(usize),
    Level(usize),
    /// A line of those shown.
    Line(usize, Part),
    /// The scroll bar.
    Bar,
    /// One of the values listed at the right.
    Pick(usize),
    /// An answer to the question over the panel.
    Answer(usize),
    /// Beside the question.
    Veil,
    /// On the panel, beside all of them.
    Panel,
}

/// A piece of glass, in the texels' place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Left, top, width, height.
    pub at: [f32; 4],
    pub round: f32,
    /// What is laid over the picture seen through it, and how much of it.
    pub tint: [f32; 4],
    /// How far from its edge it bends the picture; 0: it lies on other glass and only catches light.
    pub bends: f32,
    /// How bright its edge is.
    pub rim: f32,
    /// It throws a shadow.
    pub lifts: bool,
    /// Its place glides to where it is next: the same number is the same thing.
    pub glides: u8,
}

/// Glides of [`Shape::glides`].
pub const GLIDES_LINE: u8 = 1;
pub const GLIDES_TAB: u8 = 2;
pub const GLIDES_LEVEL: u8 = 3;

/// A panel, painted.
pub struct Scene {
    pub size: [u32; 2],
    /// Row by row, the colours multiplied by how much they cover.
    pub texels: Vec<Texel>,
    pub shapes: Vec<Shape>,
    pub layout: Layout,
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    size: [u32; 2],
    areas: Vec<(Area, Hit)>,
    tracks: Vec<(usize, f32, f32)>,
    bar: Area,
}

impl Layout {
    /// What is at a point of the panel; `None`: outside of it.
    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.areas.iter().rev().find(|(a, _)| a.holds(x, y)).map(|&(_, hit)| hit)
    }

    /// Where along line `n`'s track a point is, from 0 to 1.
    pub fn along(&self, n: usize, x: f32) -> Option<f32> {
        let &(_, from, to) = self.tracks.iter().find(|t| t.0 == n)?;
        Some(((x - from) / (to - from).max(1.0)).clamp(0.0, 1.0))
    }

    /// Where along the scroll bar a point is, from 0 to 1.
    pub fn scrolled(&self, y: f32) -> f32 {
        ((y - self.bar.y) / self.bar.h.max(1.0)).clamp(0.0, 1.0)
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }
}

// Sizes, for a picture 1080 high.
const MARGIN: f32 = 40.0;
const RAIL: f32 = 212.0;
const GAP: f32 = 12.0;
const MAIN: f32 = 960.0;
const HIGH: f32 = 720.0;
const FOOT: f32 = 44.0;
const WIDE: f32 = MARGIN * 2.0 + RAIL + GAP + MAIN;
const TALL: f32 = MARGIN * 2.0 + HIGH + GAP + FOOT;
const HEAD: f32 = 82.0;
const LINE: f32 = 40.0;
const LEVELS: f32 = 104.0;
const CARD: f32 = 286.0;
const PAD: f32 = 24.0;

const WHITE: [u8; 3] = [255, 255, 255];
/// The one colour the panels have of their own: the launcher's.
const ACCENT: [u8; 3] = [255, 122, 47];
const GOOD: [u8; 3] = [126, 217, 150];
const SOON: [u8; 3] = [255, 196, 107];
const DANGER: [u8; 3] = [255, 128, 118];

/// How strong the words are.
const STRONG: f32 = 0.97;
const MIDDLE: f32 = 0.70;
const WEAK: f32 = 0.50;

fn colour(tone: Tone) -> [u8; 3] {
    match tone {
        Tone::Plain => WHITE,
        Tone::Good => GOOD,
        Tone::Soon | Tone::Warn => SOON,
        Tone::Danger => DANGER,
    }
}

/// The panel's scale in a picture of this size.
fn scale(out: [u32; 2]) -> f32 {
    let [w, h] = out.map(|n| n as f32);
    (h / 1080.0).min(w * 0.98 / (WIDE - MARGIN)).min(h * 0.99 / (TALL - MARGIN)).clamp(0.4, 3.0)
}

struct Painter<'a> {
    c: Canvas,
    s: f32,
    view: &'a View,
    shapes: Vec<Shape>,
    areas: Vec<(Area, Hit)>,
    tracks: Vec<(usize, f32, f32)>,
    bar: Area,
}

/// The panel for a picture of this size.
pub fn render(view: &View, out: [u32; 2]) -> Scene {
    let s = scale(out);
    let size = [WIDE, TALL].map(|n| (n * s).round() as u32);
    let mut p = Painter { c: Canvas::new(size), s, view, shapes: Vec::new(), areas: Vec::new(), tracks: Vec::new(), bar: Area::default() };
    let rail = Area::new(MARGIN, MARGIN, RAIL, HIGH);
    let main = Area::new(MARGIN + RAIL + GAP, MARGIN, MAIN, HIGH);
    let foot = Area::new(MARGIN, MARGIN + HIGH + GAP, RAIL + GAP + MAIN, FOOT);
    p.plate(rail, 26.0);
    p.plate(main, 26.0);
    p.plate(foot, FOOT / 2.0);
    p.rail(rail);
    p.main(main);
    p.foot(foot);
    if let Some(ask) = &view.ask {
        p.ask(ask, [rail, main, foot]);
    }
    let Painter { c, shapes, areas, tracks, bar, .. } = p;
    Scene { size, texels: c.texels(), shapes, layout: Layout { size, areas, tracks, bar } }
}

impl Painter<'_> {
    fn px(&self, a: Area) -> Area {
        Area::new(a.x * self.s, a.y * self.s, a.w * self.s, a.h * self.s)
    }

    /// A pane of its own.
    fn plate(&mut self, at: Area, round: f32) {
        let a = self.px(at);
        self.shapes.push(Shape {
            at: [a.x, a.y, a.w, a.h],
            round: round * self.s,
            tint: [0.045, 0.048, 0.060, 0.50],
            bends: 26.0 * self.s,
            rim: 1.0,
            lifts: true,
            glides: 0,
        });
        self.areas.push((a, Hit::Panel));
    }

    /// Glass on glass.
    fn lens(&mut self, at: Area, round: f32, tint: [f32; 4], rim: f32, glides: u8) {
        let a = self.px(at);
        self.shapes.push(Shape { at: [a.x, a.y, a.w, a.h], round: round * self.s, tint, bends: 0.0, rim, lifts: false, glides });
    }

    fn area(&mut self, at: Area, hit: Hit) {
        let a = self.px(at);
        self.areas.push((a, hit));
    }

    fn fill(&mut self, at: Area, round: f32, rgb: [u8; 3], covers: f32) {
        let a = self.px(at);
        self.c.fill(a, round * self.s, rgb, covers);
    }

    /// One line of words in the middle of `at`'s height, cut where it ends. How wide it came out.
    #[allow(clippy::too_many_arguments)]
    fn words(&mut self, at: Area, text: &str, face: Face, size: f32, side: Side, rgb: [u8; 3], covers: f32) -> f32 {
        let a = self.px(at);
        self.c.words(a, text, face, size * self.s, side, rgb, covers) / self.s
    }

    fn width(&self, text: &str, face: Face, size: f32) -> f32 {
        paint::width(text, face, size * self.s) / self.s
    }

    /// Words over as many lines as `at` has room for. How high they came out.
    fn text(&mut self, at: Area, text: &str, size: f32, rgb: [u8; 3], covers: f32) -> f32 {
        let step = (size * 1.42).round();
        let lines = paint::wrap(text, Face::Text, size * self.s, at.w * self.s);
        let room = (at.h / step).floor().max(1.0) as usize;
        for (i, line) in lines.iter().take(room).enumerate() {
            let last = i + 1 == room && lines.len() > room;
            let line = if last { format!("{line} …") } else { line.clone() };
            self.words(Area::new(at.x, at.y + i as f32 * step, at.w, step), &line, Face::Text, size, Side::Left, rgb, covers);
        }
        lines.len().min(room) as f32 * step
    }

    fn rail(&mut self, at: Area) {
        let view = self.view;
        self.words(Area::new(at.x + 22.0, at.y + 20.0, at.w - 40.0, 28.0), &view.name, Face::Title, 20.0, Side::Left, WHITE, STRONG);
        self.words(Area::new(at.x + 22.0, at.y + 46.0, at.w - 40.0, 18.0), &view.by, Face::Text, 12.0, Side::Left, WHITE, WEAK);
        let step = if view.tabs.len() > 12 { 42.0 } else { 46.0 };
        for (i, tab) in view.tabs.iter().enumerate() {
            let row = Area::new(at.x + 10.0, at.y + HEAD + i as f32 * step, at.w - 20.0, step - 4.0);
            let on = i == view.tab;
            if on {
                self.lens(row, 14.0, [1.0, 1.0, 1.0, 0.15], 0.75, GLIDES_TAB);
            }
            self.words(Area::new(row.x + 13.0, row.y, 22.0, row.h), &tab.icon.to_string(), Face::Icon, 17.0, Side::Middle, if on { ACCENT } else { WHITE }, if on { 1.0 } else { MIDDLE });
            self.words(
                Area::new(row.x + 46.0, row.y, row.w - 56.0, row.h),
                &tab.label,
                if on { Face::Strong } else { Face::Text },
                14.5,
                Side::Left,
                WHITE,
                if on { STRONG } else { 0.80 },
            );
            self.area(row, Hit::Tab(i));
        }
    }

    fn main(&mut self, at: Area) {
        let view = self.view;
        // What page this is, and the buttons.
        let mut x = at.x + PAD;
        if view.back {
            let b = Area::new(at.x + 18.0, at.y + 23.0, 36.0, 36.0);
            self.lens(b, 18.0, [1.0, 1.0, 1.0, 0.11], 0.6, 0);
            self.words(b, "\u{E72B}", Face::Icon, 14.0, Side::Middle, WHITE, STRONG);
            self.area(b, Hit::Back);
            x += 44.0;
        }
        let mut right = at.x + at.w - 18.0;
        let close = Area::new(right - 36.0, at.y + 23.0, 36.0, 36.0);
        self.lens(close, 18.0, [1.0, 1.0, 1.0, 0.11], 0.6, 0);
        self.words(close, "\u{E711}", Face::Icon, 12.5, Side::Middle, WHITE, STRONG);
        self.area(close, Hit::Close);
        right -= 46.0;
        for (i, button) in view.buttons.iter().enumerate().rev() {
            let label = self.width(&button.label, Face::Strong, 13.0);
            let key = self.width(&button.key, Face::Text, 12.0);
            let b = Area::new(right - (label + key + 40.0), at.y + 23.0, label + key + 40.0, 36.0);
            self.lens(b, 18.0, [1.0, 1.0, 1.0, 0.11], 0.6, 0);
            self.words(Area::new(b.x + 16.0, b.y, label + 4.0, b.h), &button.label, Face::Strong, 13.0, Side::Left, colour(button.tone), 0.94);
            self.words(Area::new(b.x + 24.0 + label, b.y, key + 4.0, b.h), &button.key, Face::Text, 12.0, Side::Left, WHITE, WEAK);
            self.area(b, Hit::Button(i));
            right = b.x - 8.0;
        }
        self.words(Area::new(x, at.y + 18.0, right - x - 12.0, 28.0), &view.title, Face::Title, 21.0, Side::Left, WHITE, STRONG);
        self.words(Area::new(x, at.y + 45.0, right - x - 12.0, 20.0), &view.about, Face::Text, 13.0, Side::Left, WHITE, 0.62);

        let mut y = at.y + HEAD;
        if let Some(levels) = &view.levels {
            self.levels(Area::new(at.x + 18.0, y, at.w - 36.0, 46.0), levels);
            y += LEVELS;
        }
        let list = Area::new(at.x + 14.0, y, at.w - CARD - 14.0 - 42.0, at.y + at.h - 18.0 - y);
        self.list(list);
        self.card(Area::new(at.x + at.w - CARD - 18.0, y, CARD, at.y + at.h - 18.0 - y));
    }

    fn levels(&mut self, at: Area, levels: &Levels) {
        self.lens(at, at.h / 2.0, [0.0, 0.0, 0.0, 0.26], 0.35, 0);
        let each = (at.w - 8.0) / levels.names.len().max(1) as f32;
        let place = |i: usize| Area::new(at.x + 4.0 + i as f32 * each, at.y + 4.0, each, at.h - 8.0);
        if levels.at < levels.names.len() {
            let a = place(levels.at);
            self.lens(a, a.h / 2.0, [1.0, 1.0, 1.0, 0.24], 1.0, GLIDES_LEVEL);
        }
        if levels.focus && levels.aim < levels.names.len() {
            let a = self.px(place(levels.aim));
            self.c.line(a.inset(1.0 * self.s), a.h / 2.0, 1.6 * self.s, ACCENT, 0.95);
        }
        for (i, name) in levels.names.iter().enumerate() {
            let on = i == levels.at;
            self.words(place(i), name, if on { Face::Strong } else { Face::Text }, 14.0, Side::Middle, WHITE, if on { 1.0 } else { 0.78 });
            self.area(place(i), Hit::Level(i));
        }
        self.text(Area::new(at.x + 6.0, at.y + at.h + 10.0, at.w - 12.0, 40.0), &levels.about, 13.0, WHITE, 0.66);
    }

    fn list(&mut self, at: Area) {
        let view = self.view;
        let room = if view.levels.is_some() { LINES_UNDER_LEVELS } else { LINES };
        for (i, line) in view.lines.iter().take(room).enumerate() {
            let row = Area::new(at.x, at.y + i as f32 * LINE, at.w, LINE);
            if line.control == Control::Heading {
                self.words(Area::new(row.x + 14.0, row.y + 9.0, row.w - 28.0, row.h - 8.0), &line.label, Face::Strong, 13.0, Side::Left, WHITE, 0.58);
                continue;
            }
            let on = view.chosen == Some(i);
            if on {
                self.lens(Area::new(row.x, row.y + 1.0, row.w, row.h - 2.0), 13.0, [1.0, 1.0, 1.0, 0.15], 0.75, GLIDES_LINE);
            }
            self.area(row, Hit::Line(i, Part::Label));
            self.line(row, line, i, on);
        }
        if view.total > room {
            let track = Area::new(at.x + at.w + 9.0, at.y + 6.0, 4.0, room as f32 * LINE - 12.0);
            self.fill(track, 2.0, WHITE, 0.10);
            let long = (track.h * room as f32 / view.total as f32).max(34.0);
            let most = (view.total - room) as f32;
            let down = (track.h - long) * (view.top as f32 / most).clamp(0.0, 1.0);
            self.fill(Area::new(track.x, track.y + down, track.w, long), 2.0, WHITE, 0.52);
            self.bar = self.px(track);
            self.area(Area::new(track.x - 7.0, track.y, 18.0, track.h), Hit::Bar);
        }
    }

    fn line(&mut self, row: Area, line: &Line, n: usize, on: bool) {
        const VALUES: f32 = 236.0;
        let covers = if line.off { 0.38 } else if on { STRONG } else { 0.88 };
        let tone = if line.off { WHITE } else { colour(line.tone) };
        let right = row.x + row.w - 14.0;
        let room = match &line.control {
            Control::None | Control::Heading => 0.0,
            Control::Link(word) | Control::Value(word) => self.width(word, Face::Text, 13.5) + 30.0,
            Control::Switch(_) => 58.0,
            Control::Do(word) => if on { self.width(word, Face::Strong, 13.0) + 40.0 } else { 0.0 },
            Control::Key(key) => self.width(key, Face::Strong, 12.5) + 40.0,
            Control::Choice(_) | Control::Slider { .. } => VALUES,
        };
        self.words(Area::new(row.x + 14.0, row.y, row.w - 28.0 - room, row.h), &line.label, if on { Face::Strong } else { Face::Text }, 14.5, Side::Left, tone, covers);
        let middle = row.y + row.h / 2.0;
        if line.changed && matches!(line.control, Control::Choice(_) | Control::Slider { .. } | Control::Key(_)) {
            let x = right - room + 2.0;
            self.fill(Area::new(x, middle - 2.5, 5.0, 5.0), 2.5, ACCENT, 0.95);
        }
        match &line.control {
            Control::None | Control::Heading => {}
            Control::Value(word) => {
                self.words(Area::new(right - room, row.y, room, row.h), word, Face::Text, 13.5, Side::Right, WHITE, if line.off { 0.34 } else { MIDDLE });
            }
            Control::Link(word) => {
                self.words(Area::new(right - 16.0, row.y, 16.0, row.h), "\u{E76C}", Face::Icon, 11.0, Side::Right, WHITE, if on { STRONG } else { WEAK });
                self.words(Area::new(right - room, row.y, room - 24.0, row.h), word, Face::Text, 13.5, Side::Right, WHITE, 0.60);
            }
            Control::Do(word) => {
                if on {
                    let wide = self.width(word, Face::Strong, 13.0) + 24.0;
                    let a = Area::new(right - wide, middle - 13.0, wide, 26.0);
                    self.fill(a, 13.0, if line.off { WHITE } else { ACCENT }, if line.off { 0.12 } else { 0.95 });
                    self.words(a, word, Face::Strong, 13.0, Side::Middle, WHITE, if line.off { 0.45 } else { 1.0 });
                }
            }
            Control::Switch(set) => {
                let a = Area::new(right - 42.0, middle - 12.0, 42.0, 24.0);
                let (rgb, much) = if *set { (ACCENT, 1.0) } else { (WHITE, 0.20) };
                self.fill(a, 12.0, rgb, if line.off { much * 0.4 } else { much });
                let x = if *set { a.x + 20.0 } else { a.x + 2.0 };
                self.fill(Area::new(x, a.y + 2.5, 20.0, 20.0), 10.0, [0, 0, 0], 0.22);
                self.fill(Area::new(x, a.y + 2.0, 20.0, 20.0), 10.0, WHITE, if line.off { 0.5 } else { 1.0 });
                self.area(Area::new(a.x - 8.0, row.y, 58.0, row.h), Hit::Line(n, Part::Value));
            }
            Control::Key(key) => {
                let wide = self.width(key, Face::Strong, 12.5) + 20.0;
                let a = Area::new(right - wide, middle - 13.0, wide, 26.0);
                self.fill(a, 7.0, WHITE, if on { 0.22 } else { 0.13 });
                self.words(a, key, Face::Strong, 12.5, Side::Middle, WHITE, covers);
                self.area(Area::new(a.x - 4.0, row.y, a.w + 8.0, row.h), Hit::Line(n, Part::Value));
            }
            Control::Choice(value) => {
                let a = Area::new(right - VALUES + 14.0, row.y, VALUES - 14.0, row.h);
                let picked = on && self.view.editing;
                if on {
                    let strong = if picked { ACCENT } else { WHITE };
                    self.words(Area::new(a.x, a.y, 20.0, a.h), "\u{E76B}", Face::Icon, 11.0, Side::Middle, strong, 0.9);
                    self.words(Area::new(a.x + a.w - 20.0, a.y, 20.0, a.h), "\u{E76C}", Face::Icon, 11.0, Side::Middle, strong, 0.9);
                    self.words(Area::new(a.x + 22.0, a.y, a.w - 44.0, a.h), value, Face::Strong, 14.0, Side::Middle, strong, if line.off { 0.4 } else { 1.0 });
                } else {
                    self.words(Area::new(a.x + 22.0, a.y, a.w - 22.0, a.h), value, Face::Text, 14.0, Side::Right, WHITE, if line.off { 0.34 } else { 0.72 });
                }
                self.area(a, Hit::Line(n, Part::Value));
                self.area(Area::new(a.x - 6.0, a.y, 34.0, a.h), Hit::Line(n, Part::Less));
                self.area(Area::new(a.x + a.w - 28.0, a.y, 42.0, a.h), Hit::Line(n, Part::More));
            }
            Control::Slider { text, at } => {
                let track = Area::new(right - VALUES + 22.0, middle - 2.5, VALUES - 84.0, 5.0);
                self.fill(track, 2.5, WHITE, 0.20);
                let along = track.w * at.clamp(0.0, 1.0);
                self.fill(Area::new(track.x, track.y, along.max(5.0), track.h), 2.5, ACCENT, 1.0);
                let knob = Area::new(track.x + along - 9.0, middle - 9.0, 18.0, 18.0);
                self.fill(Area::new(knob.x, knob.y + 1.0, knob.w, knob.h), 9.0, [0, 0, 0], 0.25);
                self.fill(knob, 9.0, WHITE, 1.0);
                self.words(Area::new(right - 54.0, row.y, 54.0, row.h), text, Face::Text, 13.5, Side::Right, WHITE, covers);
                let t = self.px(track);
                self.tracks.push((n, t.x, t.x + t.w));
                self.area(Area::new(track.x - 10.0, row.y, track.w + 20.0, row.h), Hit::Line(n, Part::Track));
            }
        }
    }

    /// What the chosen line does.
    fn card(&mut self, at: Area) {
        let detail = &self.view.detail;
        if detail.title.is_empty() {
            return;
        }
        self.lens(at, 18.0, [0.0, 0.0, 0.0, 0.22], 0.35, 0);
        let inner = Area::new(at.x + 18.0, at.y + 16.0, at.w - 36.0, at.h - 32.0);
        let end = inner.y + inner.h;
        let mut y = inner.y;
        let title = paint::wrap(&detail.title, Face::Strong, 16.0 * self.s, inner.w * self.s);
        for line in title.iter().take(2) {
            self.words(Area::new(inner.x, y, inner.w, 23.0), line, Face::Strong, 16.0, Side::Left, WHITE, STRONG);
            y += 23.0;
        }
        y += 6.0;
        // (The lines at the foot are measured first: what is above gives way to them.)
        let foot: Vec<(&(String, Tone), f32)> = [&detail.when, &detail.status]
            .into_iter()
            .flatten()
            .map(|said| (said, paint::wrap(&said.0, Face::Text, 12.5 * self.s, (inner.w - 16.0) * self.s).len().min(5) as f32 * 18.0 + 8.0))
            .collect();
        let below = end - foot.iter().map(|f| f.1).sum::<f32>();
        let values = detail.values.len();
        // (Of many those around the one that is set.)
        const LISTED: usize = 6;
        let listed = if values >= 2 { values.min(LISTED) as f32 * 28.0 + 8.0 } else { 0.0 };
        let from = detail.value.unwrap_or(0).saturating_sub(LISTED / 2).min(values.saturating_sub(LISTED));
        let room = (below - y - listed - 10.0).max(36.0);
        y += self.text(Area::new(inner.x, y, inner.w, room), &detail.about, 13.0, WHITE, 0.74) + 12.0;
        if listed > 0.0 && y + listed <= below + 4.0 {
            for (i, value) in detail.values.iter().enumerate().skip(from).take(LISTED) {
                let on = detail.value == Some(i);
                let row = Area::new(inner.x - 6.0, y, inner.w + 12.0, 28.0);
                if on {
                    self.words(Area::new(row.x + 6.0, row.y, 18.0, row.h), "\u{E73E}", Face::Icon, 12.0, Side::Middle, ACCENT, 1.0);
                }
                self.words(Area::new(row.x + 32.0, row.y, row.w - 36.0, row.h), value, if on { Face::Strong } else { Face::Text }, 13.5, Side::Left, WHITE, if on { STRONG } else { 0.70 });
                self.area(row, Hit::Pick(i));
                y += 28.0;
            }
        }
        let mut y = below;
        for ((said, tone), high) in foot {
            self.fill(Area::new(inner.x, y + 11.0, 6.0, 6.0), 3.0, colour(*tone), 1.0);
            self.text(Area::new(inner.x + 16.0, y + 4.0, inner.w - 16.0, high), said, 12.5, colour(*tone), if *tone == Tone::Plain { 0.72 } else { 0.95 });
            y += high;
        }
    }

    /// The question, in the middle of what is behind it, which steps back.
    fn ask(&mut self, ask: &Ask, behind: [Area; 3]) {
        const W: f32 = 484.0;
        const INNER: f32 = W - 56.0;
        const POINT: f32 = 24.0;
        let step = (13.5f32 * 1.42).round();
        let lines = |p: &Self, text: &str, size: f32, wide: f32| paint::wrap(text, Face::Text, size * p.s, wide * p.s).len().max(1) as f32;
        let text = lines(self, &ask.text, 13.5, INNER).min(4.0) * step;
        let points: Vec<f32> = ask.points.iter().map(|(said, _)| (lines(self, said, 13.0, INNER - 18.0).min(3.0) * 18.0 + 6.0).max(POINT)).collect();
        let high = 24.0 + 34.0 + 12.0 + text + 14.0 + points.iter().sum::<f32>() + 16.0 + 40.0 + 22.0;
        let at = Area::new((WIDE - W) / 2.0, (TALL - high) / 2.0, W, high);

        self.c.fade(0.34);
        for (pane, round) in behind.into_iter().zip([26.0, 26.0, FOOT / 2.0]) {
            self.lens(pane, round, [0.0, 0.0, 0.0, 0.34], 0.0, 0);
        }
        let a = self.px(at);
        self.c.clear(a, 24.0 * self.s);
        self.plate(at, 24.0);
        if let Some(pane) = self.shapes.last_mut() {
            pane.tint = [0.060, 0.062, 0.076, 0.62];
        }
        self.areas.clear();
        self.area(Area::new(0.0, 0.0, WIDE, TALL), Hit::Veil);

        let x = at.x + 28.0;
        let mut y = at.y + 24.0;
        let sign = Area::new(x, y, 34.0, 34.0);
        self.fill(sign, 17.0, ACCENT, 0.95);
        self.words(sign, &ask.icon.to_string(), Face::Icon, 15.0, Side::Middle, WHITE, 1.0);
        self.words(Area::new(x + 48.0, y, INNER - 48.0, 34.0), &ask.title, Face::Title, 19.0, Side::Left, WHITE, STRONG);
        y += 34.0 + 12.0;
        self.text(Area::new(x, y, INNER, text), &ask.text, 13.5, WHITE, 0.78);
        y += text + 14.0;
        for ((said, tone), high) in ask.points.iter().zip(points) {
            self.fill(Area::new(x, y + 9.0, 6.0, 6.0), 3.0, colour(*tone), if *tone == Tone::Plain { 0.55 } else { 1.0 });
            self.text(Area::new(x + 18.0, y + 3.0, INNER - 18.0, high - 3.0), said, 13.0, colour(*tone), 0.92);
            y += high;
        }
        y += 16.0;
        let each = (INNER - 12.0) / 2.0;
        for (i, word) in ask.answers.iter().enumerate() {
            let b = Area::new(x + i as f32 * (each + 12.0), y, each, 40.0);
            let on = ask.on == i;
            if i == 1 {
                self.fill(b, 20.0, ACCENT, if on { 1.0 } else { 0.62 });
            } else {
                self.lens(b, 20.0, [1.0, 1.0, 1.0, if on { 0.24 } else { 0.12 }], 0.7, 0);
            }
            if on {
                let a = self.px(b);
                self.c.line(a.inset(-3.0 * self.s), a.h / 2.0 + 3.0 * self.s, 1.6 * self.s, WHITE, 0.85);
            }
            self.words(b, word, Face::Strong, 14.0, Side::Middle, WHITE, if on { 1.0 } else { 0.86 });
            self.area(b, Hit::Answer(i));
        }
    }

    fn foot(&mut self, at: Area) {
        let view = self.view;
        let mut x = at.x + at.w - 16.0;
        for (key, does) in view.hints.iter().rev() {
            let does_wide = self.width(does, Face::Text, 13.0);
            let key_wide = (self.width(key, Face::Strong, 12.0) + 16.0).max(26.0);
            x -= does_wide;
            self.words(Area::new(x, at.y, does_wide + 4.0, at.h), does, Face::Text, 13.0, Side::Left, WHITE, MIDDLE);
            x -= key_wide + 8.0;
            let cap = Area::new(x, at.y + 10.0, key_wide, at.h - 20.0);
            self.fill(cap, 7.0, WHITE, 0.15);
            self.words(cap, key, Face::Strong, 12.0, Side::Middle, WHITE, 0.92);
            x -= 20.0;
        }
        if let Some((note, tone)) = &view.note {
            let room = x - at.x - 40.0;
            self.fill(Area::new(at.x + 20.0, at.y + at.h / 2.0 - 3.0, 6.0, 6.0), 3.0, if *tone == Tone::Plain { ACCENT } else { colour(*tone) }, 1.0);
            self.words(Area::new(at.x + 36.0, at.y, room, at.h), note, Face::Text, 13.5, Side::Left, colour(*tone), 0.95);
        }
    }
}

impl Scene {
    /// The texels with plain dark plates in place of the glass.
    pub fn flat(&self) -> Vec<Texel> {
        let mut under = Canvas::new(self.size);
        for shape in &self.shapes {
            let [x, y, w, h] = shape.at;
            let [r, g, b, a] = shape.tint;
            let covers = if shape.bends > 0.0 { 0.90 } else { a };
            under.fill(Area::new(x, y, w, h), shape.round, [r, g, b].map(|c| (c * 255.0).round() as u8), covers);
        }
        let mut texels = under.texels();
        for (to, &from) in texels.iter_mut().zip(&self.texels) {
            *to = paint::over(*to, from);
        }
        texels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        let line = |label: &str, control| Line { label: label.into(), control, ..Line::default() };
        View {
            name: "Ayarlar".into(),
            tabs: vec![Tab { icon: '\u{E7F4}', label: "Grafik".into() }, Tab { icon: '\u{E7FC}', label: "Kontroller".into() }],
            title: "Grafik".into(),
            levels: Some(Levels { names: ["a", "b", "c"].map(String::from).into(), at: 1, ..Levels::default() }),
            lines: vec![line("Ekran", Control::Heading), line("Kare hızı", Control::Choice("30".into())), line("Görüş", Control::Slider { text: "80".into(), at: 0.5 }), line("HDR", Control::Switch(true))],
            chosen: Some(1),
            total: 40,
            buttons: vec![Button { key: "F5".into(), label: "Yeniden başlat".into(), tone: Tone::Plain }],
            ..View::default()
        }
    }

    #[test]
    fn what_is_painted_is_what_the_mouse_finds() {
        for out in [[1280, 720], [1920, 1080], [2560, 1440], [3840, 2160], [3440, 1440], [1280, 800]] {
            let scene = render(&view(), out);
            assert!(scene.size[0] <= out[0] + (MARGIN * scale(out)) as u32 && scene.size[1] <= out[1] + (MARGIN * scale(out)) as u32, "{out:?} {:?}", scene.size);
            assert_eq!(scene.texels.len(), (scene.size[0] * scene.size[1]) as usize);
            let s = scale(out);
            let list = [MARGIN + RAIL + GAP + 14.0, MARGIN + HEAD + LEVELS];
            let at = |x: f32, y: f32| scene.layout.hit((list[0] + x) * s, (list[1] + y) * s);
            assert_eq!(at(20.0, 10.0), Some(Hit::Panel), "a heading is not chosen");
            assert_eq!(at(20.0, LINE + 10.0), Some(Hit::Line(1, Part::Label)));
            assert_eq!(at(20.0, 3.0 * LINE + 10.0), Some(Hit::Line(3, Part::Label)));
            let width = MAIN - CARD - 56.0;
            assert_eq!(at(width - 20.0, LINE + 10.0), Some(Hit::Line(1, Part::More)));
            assert_eq!(at(width - 225.0, LINE + 10.0), Some(Hit::Line(1, Part::Less)));
            assert_eq!(at(width - 120.0, 2.0 * LINE + 10.0), Some(Hit::Line(2, Part::Track)));
            assert_eq!(at(width + 11.0, 60.0), Some(Hit::Bar));
            assert_eq!(scene.layout.hit(1.0, 1.0), None);
            assert_eq!(scene.layout.hit((MARGIN + 40.0) * s, (MARGIN + HEAD + 50.0) * s), Some(Hit::Tab(1)));
            let level = |i: f32| scene.layout.hit((MARGIN + RAIL + GAP + 18.0 + 4.0 + (MAIN - 44.0) / 3.0 * (i + 0.5)) * s, (MARGIN + HEAD + 20.0) * s);
            assert_eq!([level(0.0), level(2.0)], [Some(Hit::Level(0)), Some(Hit::Level(2))]);
        }
    }

    #[test]
    fn a_track_and_the_bar_give_parts_of_their_length() {
        let scene = render(&view(), [1920, 1080]);
        let (_, from, to) = scene.layout.tracks[0];
        assert_eq!(scene.layout.along(2, from - 50.0), Some(0.0));
        assert_eq!(scene.layout.along(2, (from + to) / 2.0), Some(0.5));
        assert_eq!(scene.layout.along(1, from), None);
        assert_eq!((scene.layout.scrolled(0.0), scene.layout.scrolled(5000.0)), (0.0, 1.0));
    }

    #[test]
    fn what_glides_is_there_once() {
        let scene = render(&view(), [1920, 1080]);
        for glides in [GLIDES_LINE, GLIDES_TAB, GLIDES_LEVEL] {
            assert_eq!(scene.shapes.iter().filter(|s| s.glides == glides).count(), 1);
        }
        assert!(scene.shapes.iter().take(3).all(|s| s.bends > 0.0), "the panes come first");
        assert!(scene.shapes.len() <= 24);
    }

    #[test]
    fn a_question_takes_the_panel_until_it_is_answered() {
        let ask = Ask {
            icon: '\u{E7BA}',
            title: "Uygulansın mı?".into(),
            text: "Kırk ayar değişir. ".repeat(6),
            points: vec![("Hemen geçerli".into(), Tone::Good), ("Dört tanesi yeniden başlatınca".into(), Tone::Soon)],
            answers: ["Vazgeç".into(), "Uygula".into()],
            on: 0,
        };
        for out in [[1280, 720], [1920, 1080], [3840, 2160], [1280, 800]] {
            let scene = render(&View { ask: Some(ask.clone()), ..view() }, out);
            assert!(scene.shapes.len() <= 24, "{}", scene.shapes.len());
            assert_eq!(scene.shapes.iter().filter(|s| s.bends > 0.0).count(), 4, "it is a pane of its own");
            let hits: Vec<Hit> = scene.layout.areas.iter().map(|a| a.1).collect();
            assert_eq!(hits, [Hit::Veil, Hit::Answer(0), Hit::Answer(1)], "nothing behind it can be used");
            let s = scale(out);
            assert_eq!(scene.layout.hit((MARGIN + 40.0) * s, (MARGIN + HEAD + 10.0) * s), Some(Hit::Veil));
            let [yes, no] = [2, 1].map(|i| scene.layout.areas[i].0);
            assert!(yes.x >= no.x + no.w && (yes.y - no.y).abs() < 0.5 && yes.y + yes.h < (TALL - MARGIN) * s);
            // What is behind steps back.
            let plain = render(&view(), out);
            let sum = |t: &[Texel], rows: std::ops::Range<usize>| -> u64 { t[rows.start * scene.size[0] as usize..rows.end * scene.size[0] as usize].iter().map(|t| u64::from(t[3])).sum() };
            let head = (MARGIN * s) as usize..((MARGIN + 60.0) * s) as usize;
            assert!(sum(&scene.texels, head.clone()) * 2 < sum(&plain.texels, head));
        }
    }

    #[test]
    fn without_the_pass_the_words_lie_on_dark_plates() {
        let scene = render(&view(), [1920, 1080]);
        let flat = scene.flat();
        let at = |t: &[Texel], x: usize, y: usize| t[y * scene.size[0] as usize + x];
        assert_eq!(at(&scene.texels, 60, 700)[3], 0);
        assert!(at(&flat, 60, 700)[3] > 220);
        assert_eq!(at(&flat, 2, 2)[3], 0);
    }
}
