//! Texels for the glass panels: rounded areas, lines around them, and words in Windows' own letters.
//!
//! Words are drawn by GDI several times larger than they are shown and averaged down, so that they keep their shape
//! (GDI's own small letters are bent to whole pixels). What was drawn is kept, as the same words come again and again.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::rc::Rc;

/// Red, green, blue, each multiplied by the last: how much it covers.
pub type Texel = [u8; 4];

/// Left, top, width, height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Area {
        Area { x, y, w, h }
    }

    pub fn holds(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    pub fn inset(&self, by: f32) -> Area {
        Area::new(self.x + by, self.y + by, self.w - 2.0 * by, self.h - 2.0 * by)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Text,
    Strong,
    Title,
    Icon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

/// `from` laid over `to`.
pub fn over(to: Texel, from: Texel) -> Texel {
    let rest = 255 - u32::from(from[3]);
    std::array::from_fn(|i| (u32::from(from[i]) + (u32::from(to[i]) * rest + 127) / 255).min(255) as u8)
}

fn texel(rgb: [u8; 3], covers: f32) -> Texel {
    let a = covers.clamp(0.0, 1.0);
    let [r, g, b] = rgb.map(|c| (f32::from(c) * a).round() as u8);
    [r, g, b, (a * 255.0).round() as u8]
}

/// How far a point is outside a rounded area (below nought: inside).
fn outside(px: f32, py: f32, a: Area, round: f32) -> f32 {
    let r = round.min(a.w / 2.0).min(a.h / 2.0).max(0.0);
    let dx = (px - (a.x + a.w / 2.0)).abs() - (a.w / 2.0 - r);
    let dy = (py - (a.y + a.h / 2.0)).abs() - (a.h / 2.0 - r);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}

pub struct Canvas {
    size: [u32; 2],
    texels: Vec<Texel>,
}

impl Canvas {
    pub fn new(size: [u32; 2]) -> Canvas {
        Canvas { size, texels: vec![[0; 4]; size[0] as usize * size[1] as usize] }
    }

    pub fn texels(self) -> Vec<Texel> {
        self.texels
    }

    /// Calls `f` for the texels of `a` with the middle of each, and lays what it gives over them.
    fn each(&mut self, a: Area, f: impl Fn(f32, f32) -> Texel) {
        let [w, h] = self.size;
        let (x0, x1) = ((a.x - 1.0).floor().max(0.0) as u32, ((a.x + a.w + 1.0).ceil().max(0.0) as u32).min(w));
        let (y0, y1) = ((a.y - 1.0).floor().max(0.0) as u32, ((a.y + a.h + 1.0).ceil().max(0.0) as u32).min(h));
        for y in y0..y1 {
            for x in x0..x1 {
                let t = f(x as f32 + 0.5, y as f32 + 0.5);
                if t[3] > 0 {
                    let to = &mut self.texels[(y * w + x) as usize];
                    *to = over(*to, t);
                }
            }
        }
    }

    /// What was painted so far covers only `by` of what it did.
    pub fn fade(&mut self, by: f32) {
        let by = (by.clamp(0.0, 1.0) * 256.0) as u32;
        for t in &mut self.texels {
            *t = t.map(|c| (u32::from(c) * by >> 8) as u8);
        }
    }

    /// Nothing of what was painted so far is left inside of a rounded area.
    pub fn clear(&mut self, a: Area, round: f32) {
        let [w, h] = self.size;
        for y in a.y.floor().max(0.0) as u32..((a.y + a.h).ceil().max(0.0) as u32).min(h) {
            for x in a.x.floor().max(0.0) as u32..((a.x + a.w).ceil().max(0.0) as u32).min(w) {
                let left = (0.5 + outside(x as f32 + 0.5, y as f32 + 0.5, a, round)).clamp(0.0, 1.0);
                let t = &mut self.texels[(y * w + x) as usize];
                *t = t.map(|c| (f32::from(c) * left) as u8);
            }
        }
    }

    pub fn fill(&mut self, a: Area, round: f32, rgb: [u8; 3], covers: f32) {
        self.each(a, |x, y| texel(rgb, covers * (0.5 - outside(x, y, a, round)).clamp(0.0, 1.0)));
    }

    /// A line along the edge, inside of it.
    pub fn line(&mut self, a: Area, round: f32, thick: f32, rgb: [u8; 3], covers: f32) {
        self.each(a, |x, y| {
            let d = outside(x, y, a, round);
            texel(rgb, covers * (0.5 - d).clamp(0.0, 1.0) * (d + thick + 0.5).clamp(0.0, 1.0))
        });
    }

    /// One line of words in the middle of the area's height, cut with an ellipsis where it has no room. How wide it is.
    #[allow(clippy::too_many_arguments)]
    pub fn words(&mut self, a: Area, text: &str, face: Face, size: f32, side: Side, rgb: [u8; 3], covers: f32) -> f32 {
        if text.is_empty() || a.w < 1.0 {
            return 0.0;
        }
        let mut ink = drawn(text, face, size);
        if ink.wide > a.w + 1.0 && face != Face::Icon {
            ink = drawn(&cut(text, face, size, a.w), face, size);
        }
        let x = match side {
            Side::Left => a.x,
            Side::Middle => a.x + (a.w - ink.wide) / 2.0,
            Side::Right => a.x + a.w - ink.wide,
        };
        let y = a.y + (a.h - ink.high) / 2.0;
        let (x, y) = (x.round() as i32 - ink.before as i32, y.round() as i32);
        let [w, h] = self.size.map(|n| n as i32);
        for row in 0..ink.size[1] as i32 {
            for column in 0..ink.size[0] as i32 {
                let c = ink.covers[(row * ink.size[0] as i32 + column) as usize];
                let (px, py) = (x + column, y + row);
                if c > 0 && (0..w).contains(&px) && (0..h).contains(&py) {
                    let to = &mut self.texels[(py * w + px) as usize];
                    *to = over(*to, texel(rgb, covers * f32::from(c) / 255.0));
                }
            }
        }
        ink.wide
    }
}

/// Words, drawn.
struct Ink {
    /// Of the texels.
    size: [u32; 2],
    covers: Vec<u8>,
    /// Texels before the first letter's place (some letters begin left of it).
    before: u32,
    wide: f32,
    high: f32,
}

pub fn width(text: &str, face: Face, size: f32) -> f32 {
    if text.is_empty() { 0.0 } else { drawn(text, face, size).wide }
}

fn cut(text: &str, face: Face, size: f32, room: f32) -> String {
    let letters: Vec<char> = text.chars().collect();
    let with = |n: usize| format!("{}…", letters[..n].iter().collect::<String>().trim_end());
    let (mut fits, mut not) = (0, letters.len());
    while fits + 1 < not {
        let n = (fits + not) / 2;
        if width(&with(n), face, size) <= room { fits = n } else { not = n }
    }
    with(fits)
}

/// The words in lines no wider than `room`.
pub fn wrap(text: &str, face: Face, size: f32, room: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for part in text.split('\n') {
        let mut line = String::new();
        for word in part.split_whitespace() {
            let longer = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if !line.is_empty() && width(&longer, face, size) > room {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = longer;
            }
        }
        lines.push(line);
    }
    lines
}

thread_local! {
    static KEPT: RefCell<HashMap<(Face, u32, String), Rc<Ink>>> = RefCell::default();
    static LETTERS: RefCell<Option<Letters>> = const { RefCell::new(None) };
}

fn drawn(text: &str, face: Face, size: f32) -> Rc<Ink> {
    // (Eighths of a texel are as fine as a size needs to be.)
    let eighths = (size * 8.0).round().max(8.0) as u32;
    let key = (face, eighths, text.to_owned());
    if let Some(ink) = KEPT.with_borrow(|kept| kept.get(&key).cloned()) {
        return ink;
    }
    let ink = LETTERS.with_borrow_mut(|letters| {
        if letters.is_none() {
            *letters = Letters::new();
        }
        letters.as_mut().and_then(|l| l.draw(text, face, eighths as f32 / 8.0))
    });
    // (Without letters there is room for them all the same.)
    let ink = Rc::new(ink.unwrap_or_else(|| Ink { size: [0, 0], covers: Vec::new(), before: 0, wide: size * 0.5 * text.chars().count() as f32, high: size }));
    KEPT.with_borrow_mut(|kept| {
        if kept.len() > 1500 {
            kept.clear();
        }
        kept.insert(key, ink.clone());
    });
    ink
}

#[repr(C)]
struct Head {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image: u32,
    per_metre: [i32; 2],
    colours: [u32; 2],
    table: u32,
}

#[allow(clashing_extern_declarations)] // (`modern` names the same structure its own way.)
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: *mut c_void) -> *mut c_void;
    fn DeleteDC(dc: *mut c_void) -> i32;
    fn CreateDIBSection(dc: *mut c_void, info: *const Head, usage: u32, bits: *mut *mut c_void, section: *mut c_void, offset: u32) -> *mut c_void;
    fn SelectObject(dc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    fn SetBkMode(dc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(dc: *mut c_void, colour: u32) -> u32;
    fn GdiFlush() -> i32;
    fn GetTextFaceW(dc: *mut c_void, room: i32, name: *mut u16) -> i32;
    fn GetTextExtentPoint32W(dc: *mut c_void, text: *const u16, len: i32, size: *mut [i32; 2]) -> i32;
    fn TextOutW(dc: *mut c_void, x: i32, y: i32, text: *const u16, len: i32) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateFontW(
        height: i32, width: i32, escapement: i32, orientation: i32, weight: i32, italic: u32, underline: u32, strike: u32,
        set: u32, precision: u32, clip: u32, quality: u32, pitch: u32, name: *const u16,
    ) -> *mut c_void;
}

/// Windows' letters, and a bitmap to draw them into.
struct Letters {
    dc: *mut c_void,
    /// What was chosen before our bitmap was.
    first: *mut c_void,
    bits: *mut u32,
    room: [i32; 2],
    fonts: HashMap<(Face, i32), *mut c_void>,
    names: [&'static str; 4],
}

impl Letters {
    fn new() -> Option<Letters> {
        // SAFETY: a plain creation.
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        if dc.is_null() {
            return None;
        }
        let mut l = Letters { dc, first: null_mut(), bits: null_mut(), room: [0, 0], fonts: HashMap::new(), names: [""; 4] };
        l.names = [
            l.there(&["Segoe UI Variable Text", "Segoe UI"]),
            l.there(&["Segoe UI Variable Text Semibold", "Segoe UI Semibold", "Segoe UI"]),
            l.there(&["Segoe UI Variable Display Semib", "Segoe UI Semibold", "Segoe UI"]),
            l.there(&["Segoe Fluent Icons", "Segoe MDL2 Assets"]),
        ];
        Some(l)
    }

    fn font(name: &str, height: i32, weight: i32) -> *mut c_void {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // (Any set of letters, the outlines, smoothed.)
        // SAFETY: a plain creation; the name ends with a nought.
        unsafe { CreateFontW(-height, 0, 0, 0, weight, 0, 0, 0, 1, 4, 0, 4, 0, wide.as_ptr()) }
    }

    /// The first of the names Windows has letters for.
    fn there(&self, names: &[&'static str]) -> &'static str {
        for name in names {
            let font = Self::font(name, 40, 400);
            if font.is_null() {
                continue;
            }
            let mut said = [0u16; 64];
            // SAFETY: our own canvas and font; as much room as is said.
            let n = unsafe {
                let before = SelectObject(self.dc, font);
                let n = GetTextFaceW(self.dc, 64, said.as_mut_ptr());
                SelectObject(self.dc, before);
                DeleteObject(font);
                n
            };
            let said = String::from_utf16_lossy(&said[..(n.max(1) - 1) as usize]);
            // (Longer names than 31 letters come back cut.)
            if !said.is_empty() && name.to_lowercase().starts_with(&said.to_lowercase()) {
                return name;
            }
        }
        names[names.len() - 1]
    }

    fn chosen(&mut self, face: Face, height: i32) -> *mut c_void {
        if self.fonts.len() > 60 {
            // SAFETY: none of them is chosen between two drawings.
            self.fonts.drain().for_each(|(_, font)| unsafe { _ = DeleteObject(font) });
        }
        let name = self.names[face as usize];
        *self.fonts.entry((face, height)).or_insert_with(|| {
            let weight = match face {
                Face::Text | Face::Icon => 400,
                Face::Strong | Face::Title => 600,
            };
            Self::font(name, height, weight)
        })
    }

    /// Makes the bitmap at least this large.
    fn grow(&mut self, w: i32, h: i32) -> bool {
        if w <= self.room[0] && h <= self.room[1] {
            return true;
        }
        let [w, h] = [w.max(self.room[0]).max(1024), h.max(self.room[1]).max(128)];
        // (Upside down for Windows: the first row is the top one.)
        let head = Head { size: 40, width: w, height: -h, planes: 1, bits: 32, compression: 0, image: 0, per_metre: [0; 2], colours: [0; 2], table: 0 };
        let mut bits = null_mut();
        // SAFETY: a description that lives for the call; the bitmap before goes once it is no longer chosen.
        unsafe {
            let bitmap = CreateDIBSection(self.dc, &head, 0, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                return false;
            }
            let before = SelectObject(self.dc, bitmap);
            if self.first.is_null() { self.first = before } else { _ = DeleteObject(before) }
        }
        (self.bits, self.room) = (bits.cast(), [w, h]);
        true
    }

    fn draw(&mut self, text: &str, face: Face, size: f32) -> Option<Ink> {
        let times = if size < 30.0 { 4 } else if size < 60.0 { 3 } else { 2 };
        let height = (size * times as f32).round().max(4.0) as i32;
        let font = self.chosen(face, height);
        if font.is_null() {
            return None;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut extent = [0i32; 2];
        // SAFETY: our own canvas and font; the text is as long as is said.
        unsafe {
            let before = SelectObject(self.dc, font);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut extent);
            SelectObject(self.dc, before);
        }
        let pad = height / 4 / times * times + times;
        let (w, h) = (extent[0] + 2 * pad, extent[1]);
        let [out_w, out_h] = [(w + times - 1) / times, (h + times - 1) / times];
        if !self.grow(out_w * times, out_h * times) {
            return None;
        }
        let stride = self.room[0] as usize;
        // SAFETY: as above; the rows used are within the bitmap.
        let texels = unsafe {
            GdiFlush();
            let texels = std::slice::from_raw_parts_mut(self.bits, stride * self.room[1] as usize);
            for row in texels.chunks_exact_mut(stride).take((out_h * times) as usize) {
                row[..(out_w * times) as usize].fill(0);
            }
            let before = SelectObject(self.dc, font);
            SetBkMode(self.dc, 1);
            SetTextColor(self.dc, 0x00FF_FFFF);
            TextOutW(self.dc, pad, 0, wide.as_ptr(), wide.len() as i32);
            SelectObject(self.dc, before);
            GdiFlush();
            texels
        };
        let mut covers = vec![0u8; (out_w * out_h) as usize];
        let n = times as usize;
        for (y, row) in covers.chunks_exact_mut(out_w as usize).enumerate() {
            for (x, to) in row.iter_mut().enumerate() {
                let mut sum = 0;
                for dy in 0..n {
                    let from = (y * n + dy) * stride + x * n;
                    sum += texels[from..from + n].iter().map(|t| t & 255).sum::<u32>();
                }
                // (Thin light letters on dark glass lose some of their weight; a little is given back.)
                let c = sum as f32 / (255 * n * n) as f32;
                *to = (c.powf(0.86) * 255.0).round() as u8;
            }
        }
        let t = times as f32;
        Some(Ink { size: [out_w as u32, out_h as u32], covers, before: (pad / times) as u32, wide: extent[0] as f32 / t, high: h as f32 / t })
    }
}

impl Drop for Letters {
    fn drop(&mut self) {
        // SAFETY: what it made, once; the canvas goes before what was chosen in it.
        unsafe {
            if !self.first.is_null() {
                let bitmap = SelectObject(self.dc, self.first);
                DeleteObject(bitmap);
            }
            DeleteDC(self.dc);
            self.fonts.values().for_each(|&font| _ = DeleteObject(font));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_as_wide_as_they_say_and_are_cut_to_their_room() {
        let long = "Yansıma kalitesi ve gölgelerin çözünürlüğü";
        let whole = width(long, Face::Text, 14.0);
        assert!(whole > 150.0 && whole < 400.0, "{whole}");
        let mut c = Canvas::new([400, 40]);
        let shown = c.words(Area::new(10.0, 0.0, 120.0, 40.0), long, Face::Text, 14.0, Side::Left, [255; 3], 1.0);
        assert!(shown <= 121.0 && shown > 90.0, "{shown}");
        let texels = c.texels();
        let ink = |from: usize, to: usize| texels.iter().enumerate().filter(|(i, t)| (from..to).contains(&(i % 400)) && t[3] > 40).count();
        assert!(ink(10, 130) > 200);
        assert_eq!(ink(136, 400), 0);
        assert!(wrap(long, Face::Text, 14.0, 130.0).iter().all(|l| width(l, Face::Text, 14.0) <= 130.0));
    }

    #[test]
    fn colours_lie_over_each_other() {
        assert_eq!(over([10, 20, 30, 255], [0; 4]), [10, 20, 30, 255]);
        assert_eq!(over([10, 20, 30, 255], texel([200, 100, 50], 1.0)), [200, 100, 50, 255]);
        assert_eq!(texel([200, 100, 50], 0.5), [100, 50, 25, 128]);
        let mut c = Canvas::new([40, 20]);
        c.fill(Area::new(0.0, 0.0, 40.0, 20.0), 10.0, [255; 3], 1.0);
        let t = c.texels();
        assert_eq!((t[0][3], t[20][3], t[10 * 40 + 20][3]), (0, 255, 255));
    }
}
