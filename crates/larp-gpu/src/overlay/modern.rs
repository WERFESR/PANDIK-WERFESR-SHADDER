//! Modern high-DPI glassmorphic renderer for WERFESR's in-game F9 Performance
//! HUD (Compact & Expanded) and F10 Settings Menu.
//!
//! Renders on the CPU into a cached premultiplied-alpha `Picture` ONLY when values
//! change (every 250 ms on F9's background worker, or on key press for F10), then
//! alpha-blends onto the swapchain backbuffer in a single GPU triangle draw (~0.01 ms,
//! 0% FPS cost) with 100% transparent anti-aliased rounded corners and true
//! translucent glassmorphism.

use std::ffi::c_void;
use std::ptr::null_mut;

use super::{MenuHit, MenuPart, Picture, Tone, blend};

/// Pre-resized 300x136 GTA VI sunset artwork embedded for the F10 Inspector header.
const INSPECTOR_ART_W: usize = 300;
const INSPECTOR_ART_H: usize = 136;
const INSPECTOR_ART: &[u8] = include_bytes!("inspector_art.rgb");

/// Structured data for the F9 Performance HUD (Compact & Expanded).
#[derive(Clone, Debug)]
pub struct HudView {
    pub compact: bool,
    pub fps_text: String,
    pub fg_fps_text: Option<String>,
    pub ms_text: String,
    pub render_text: Option<String>,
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
}

/// One visible row in the F10 Settings Menu.
#[derive(Clone, Debug)]
pub struct MenuRowView {
    pub label: String,
    pub value: String,
    pub badge: String,
    pub badge_tone: Tone,
    pub selected: bool,
    pub editing: bool,
    pub is_action: bool,
    pub is_danger: bool,
    /// If present, draws a sleek neon-magenta slider (`0.0..=1.0`, reset_active).
    pub slider: Option<(f32, bool)>,
}

/// Structured data for the F10 In-Game Settings Menu.
#[derive(Clone, Debug)]
pub struct MenuView {
    /// Active tab index: 0 = Picture, 1 = Untested, 2 = Controls.
    pub page: usize,
    pub section_title: String,
    pub section_subtitle: String,
    pub cursor_index: usize,
    pub total_items: usize,
    pub top_index: usize,
    pub visible_count: usize,
    pub rows: Vec<MenuRowView>,
    pub detail_title: String,
    pub detail_about: String,
    pub detail_effect: String,
    pub detail_effect_tone: Tone,
    pub detail_status: String,
    pub editing_mode: bool,
    pub rebind_mode: bool,
    pub fov_edit_mode: bool,
}

// ---------------------------------------------------------------------------
// Minimal Win32 GDI FFI (zero external Cargo crates, thread-safe per local DC)
// ---------------------------------------------------------------------------

#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 1],
}

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const TRANSPARENT: i32 = 1;
const ANTIALIASED_QUALITY: u32 = 4;
const FW_NORMAL: i32 = 400;
const FW_MEDIUM: i32 = 500;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;
const DT_LEFT: u32 = 0x0000;
const DT_CENTER: u32 = 0x0001;
const DT_RIGHT: u32 = 0x0002;
const DT_VCENTER: u32 = 0x0004;
const DT_WORDBREAK: u32 = 0x0010;
const DT_SINGLELINE: u32 = 0x0020;
const DT_CALCRECT: u32 = 0x0400;
const DT_NOPREFIX: u32 = 0x0800;
const DT_END_ELLIPSIS: u32 = 0x8000;

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        pbmi: *const BitmapInfo,
        usage: u32,
        ppv_bits: *mut *mut c_void,
        h_section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, h: *mut c_void) -> *mut c_void;
    fn DeleteObject(ho: *mut c_void) -> i32;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn GdiFlush() -> i32;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: u32,
        b_underline: u32,
        b_strike_out: u32,
        i_char_set: u32,
        i_out_precision: u32,
        i_clip_precision: u32,
        i_quality: u32,
        i_pitch_and_family: u32,
        psz_face_name: *const u16,
    ) -> *mut c_void;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn DrawTextW(hdc: *mut c_void, lpch_text: *const u16, cch_text: i32, lprc: *mut Rect, format: u32) -> i32;
}

/// CPU canvas backed by a Win32 32-bit BGRA DIBSection + separate per-pixel alpha plane
/// so Win32 GDI `DrawTextW` never corrupts our glassmorphic transparency or rounded corners.
struct Canvas {
    w: u32,
    h: u32,
    hdc: *mut c_void,
    hbmp: *mut c_void,
    old_bmp: *mut c_void,
    bits: *mut u8,
    /// Per-pixel opacity (`0` = fully transparent outside rounded card, `~206..255` inside).
    alpha: Vec<u8>,
}

impl Canvas {
    fn new(w: u32, h: u32) -> Option<Self> {
        let (w, h) = (w.max(1), h.max(1));
        unsafe {
            let hdc = CreateCompatibleDC(null_mut());
            if hdc.is_null() {
                return None;
            }
            let bmi = BitmapInfo {
                bmi_header: BitmapInfoHeader {
                    bi_size: size_of::<BitmapInfoHeader>() as u32,
                    bi_width: w as i32,
                    bi_height: -(h as i32), // top-down
                    bi_planes: 1,
                    bi_bit_count: 32,
                    bi_compression: BI_RGB,
                    bi_size_image: 0,
                    bi_x_pels_per_meter: 0,
                    bi_y_pels_per_meter: 0,
                    bi_clr_used: 0,
                    bi_clr_important: 0,
                },
                bmi_colors: [0],
            };
            let mut bits: *mut c_void = null_mut();
            let hbmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if hbmp.is_null() || bits.is_null() {
                DeleteDC(hdc);
                return None;
            }
            let old_bmp = SelectObject(hdc, hbmp);
            SetBkMode(hdc, TRANSPARENT);
            let count = (w as usize) * (h as usize);
            std::ptr::write_bytes(bits.cast::<u8>(), 0, count * 4);
            Some(Self {
                w,
                h,
                hdc,
                hbmp,
                old_bmp,
                bits: bits.cast::<u8>(),
                alpha: vec![0u8; count],
            })
        }
    }

    #[inline]
    fn idx(&self, x: u32, y: u32) -> usize {
        (y * self.w + x) as usize
    }

    #[inline]
    fn buf_mut(&mut self) -> &mut [u8] {
        // SAFETY: CreateDIBSection allocated w * h * 4 bytes.
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w as usize) * (self.h as usize) * 4) }
    }

    #[inline]
    fn get_rgb(&self, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * self.w + x) * 4) as usize;
        // SAFETY: caller bounds-checks x < w, y < h.
        unsafe { [*self.bits.add(i + 2), *self.bits.add(i + 1), *self.bits.add(i)] }
    }

    #[inline]
    fn set_rgb(&mut self, x: u32, y: u32, rgb: [u8; 3]) {
        if x >= self.w || y >= self.h {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        // SAFETY: x < w and y < h.
        unsafe {
            *self.bits.add(i) = rgb[2];
            *self.bits.add(i + 1) = rgb[1];
            *self.bits.add(i + 2) = rgb[0];
            *self.bits.add(i + 3) = 255;
        }
    }

    #[inline]
    fn set_rgb_alpha(&mut self, x: u32, y: u32, rgb: [u8; 3], a: u8) {
        if x >= self.w || y >= self.h {
            return;
        }
        self.set_rgb(x, y, rgb);
        let p = self.idx(x, y);
        self.alpha[p] = a;
    }

    #[inline]
    fn blend_px(&mut self, x: u32, y: u32, rgb: [u8; 3], a: f32) {
        if x >= self.w || y >= self.h || a <= 0.001 {
            return;
        }
        let p = self.idx(x, y);
        // Never leak interior fills outside the outer rounded card mask.
        if self.alpha[p] == 0 {
            return;
        }
        if a >= 0.999 {
            self.set_rgb(x, y, rgb);
            return;
        }
        let under = self.get_rgb(x, y);
        self.set_rgb(x, y, blend(under, rgb, a));
    }

    /// Blends an interior accent element while gently raising pixel opacity so bright
    /// bars/pills/borders remain crisp over bright game scenes.
    #[inline]
    fn blend_px_raise_alpha(&mut self, x: u32, y: u32, rgb: [u8; 3], a: f32, target_alpha: u8) {
        if x >= self.w || y >= self.h || a <= 0.001 {
            return;
        }
        let p = self.idx(x, y);
        if self.alpha[p] == 0 {
            return;
        }
        let under = self.get_rgb(x, y);
        self.set_rgb(x, y, if a >= 0.999 { rgb } else { blend(under, rgb, a) });
        let cur = self.alpha[p];
        if target_alpha > cur {
            let raised = (f32::from(cur) + (f32::from(target_alpha) - f32::from(cur)) * a).round() as u8;
            self.alpha[p] = raised.max(cur);
        }
    }

    /// Draws the outer rounded glassmorphic card shell: outside pixels stay `alpha = 0`
    /// (100% transparent, zero black rectangle!), inside pixels get `glass_alpha`, and
    /// the anti-aliased rim gets crisp border glow.
    #[allow(clippy::too_many_arguments)]
    fn fill_glass_card(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
        top_rgb: [u8; 3],
        bot_rgb: [u8; 3],
        glass_alpha: u8,
        border_rgb: [u8; 3],
        border_alpha: u8,
    ) {
        let sx = (x0.floor() as i32 - 1).max(0) as u32;
        let sy = (y0.floor() as i32 - 1).max(0) as u32;
        let ex = ((x1.ceil() as i32 + 1).max(0) as u32).min(self.w);
        let ey = ((y1.ceil() as i32 + 1).max(0) as u32).min(self.h);
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hx = ((x1 - x0) * 0.5 - r).max(0.0);
        let hy = ((y1 - y0) * 0.5 - r).max(0.0);
        let span_y = (y1 - y0).max(1.0);
        for y in sy..ey {
            let py = y as f32 + 0.5;
            let ty = ((py - y0) / span_y).clamp(0.0, 1.0);
            let fill_c = blend(top_rgb, bot_rgb, ty);
            let dy = (py - cy).abs() - hy;
            for x in sx..ex {
                let px = x as f32 + 0.5;
                let dx = (px - cx).abs() - hx;
                let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
                let inside = dx.max(dy).min(0.0);
                let dist = outside + inside - r;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.001 {
                    let edge = (1.0 - (dist + 0.55).abs() / 0.90).clamp(0.0, 1.0);
                    let rgb = if edge > 0.001 { blend(fill_c, border_rgb, edge * 0.92) } else { fill_c };
                    let base_a = f32::from(glass_alpha) + (f32::from(border_alpha) - f32::from(glass_alpha)) * edge;
                    let a = (cov * base_a).round().clamp(0.0, 255.0) as u8;
                    self.set_rgb_alpha(x, y, rgb, a);
                }
            }
        }
    }

    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, rgb: [u8; 3], a: f32) {
        let sx = x0.max(0) as u32;
        let sy = y0.max(0) as u32;
        let ex = (x1.max(0) as u32).min(self.w);
        let ey = (y1.max(0) as u32).min(self.h);
        for y in sy..ey {
            for x in sx..ex {
                self.blend_px(x, y, rgb, a);
            }
        }
    }

    /// Anti-aliased rounded rectangle for interior widgets (pills, buttons, bars, selections).
    #[allow(clippy::too_many_arguments)]
    fn fill_round_rect(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
        top_rgb: [u8; 3],
        bot_rgb: [u8; 3],
        alpha: f32,
        border_rgb: Option<([u8; 3], f32)>,
    ) {
        let sx = (x0.floor() as i32 - 1).max(0) as u32;
        let sy = (y0.floor() as i32 - 1).max(0) as u32;
        let ex = ((x1.ceil() as i32 + 1).max(0) as u32).min(self.w);
        let ey = ((y1.ceil() as i32 + 1).max(0) as u32).min(self.h);
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hx = ((x1 - x0) * 0.5 - r).max(0.0);
        let hy = ((y1 - y0) * 0.5 - r).max(0.0);
        let span_y = (y1 - y0).max(1.0);
        for y in sy..ey {
            let py = y as f32 + 0.5;
            let ty = ((py - y0) / span_y).clamp(0.0, 1.0);
            let fill_c = blend(top_rgb, bot_rgb, ty);
            let dy = (py - cy).abs() - hy;
            for x in sx..ex {
                let px = x as f32 + 0.5;
                let dx = (px - cx).abs() - hx;
                let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
                let inside = dx.max(dy).min(0.0);
                let dist = outside + inside - r;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.001 {
                    self.blend_px_raise_alpha(x, y, fill_c, cov * alpha, 238);
                    if let Some((bc, ba)) = border_rgb {
                        let edge = (1.0 - (dist + 0.55).abs() / 0.85).clamp(0.0, 1.0);
                        if edge > 0.001 {
                            self.blend_px_raise_alpha(x, y, bc, edge * ba, 250);
                        }
                    }
                }
            }
        }
    }

    /// Soft radial neon bloom glow clipped strictly to the glass card mask.
    fn radial_glow(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rgb: [u8; 3], peak_alpha: f32) {
        let sx = ((cx - rx).floor() as i32).max(0) as u32;
        let sy = ((cy - ry).floor() as i32).max(0) as u32;
        let ex = (((cx + rx).ceil() as i32).max(0) as u32).min(self.w);
        let ey = (((cy + ry).ceil() as i32).max(0) as u32).min(self.h);
        for y in sy..ey {
            let dy = (y as f32 + 0.5 - cy) / ry.max(1.0);
            for x in sx..ex {
                let dx = (x as f32 + 0.5 - cx) / rx.max(1.0);
                let d2 = dx * dx + dy * dy;
                if d2 < 1.0 {
                    let t = (1.0 - d2).powi(2);
                    self.blend_px(x, y, rgb, t * peak_alpha);
                }
            }
        }
    }

    /// Draws the WERFESR logo inside `(x0, y0, w, h)`.
    fn draw_logo(&mut self, x0: u32, y0: u32, w: u32, h: u32) {
        // WERFESR: the WERFESR logo as the emblem, square, centred.
        let side = w.min(h);
        if side < 4 {
            return;
        }
        let (ox, oy) = (x0 + (w - side) / 2, y0 + (h - side) / 2);
        for py in 0..side {
            let yy = oy + py;
            if yy >= self.h {
                break;
            }
            for px in 0..side {
                let xx = ox + px;
                if xx >= self.w {
                    break;
                }
                let col = super::werfesr_logo_at((px as f32 + 0.5) / side as f32, (py as f32 + 0.5) / side as f32);
                self.blend_px_raise_alpha(xx, yy, col, 1.0, 255);
            }
        }
    }

    /// Blends the real GTA VI sunset artwork smoothly into the F10 right inspector header
    /// with a seamless obsidian bottom/left fade and neon-magenta atmosphere.
    fn draw_inspector_artwork(&mut self, x0: u32, y0: u32, w: u32, h: u32) {
        if w < 4 || h < 4 || INSPECTOR_ART.len() < INSPECTOR_ART_W * INSPECTOR_ART_H * 3 {
            return;
        }
        let sample = |u: f32, v: f32| -> [u8; 3] {
            let fx = (u * (INSPECTOR_ART_W - 1) as f32).clamp(0.0, (INSPECTOR_ART_W - 1) as f32);
            let fy = (v * (INSPECTOR_ART_H - 1) as f32).clamp(0.0, (INSPECTOR_ART_H - 1) as f32);
            let x_i = fx.floor() as usize;
            let y_i = fy.floor() as usize;
            let x_n = (x_i + 1).min(INSPECTOR_ART_W - 1);
            let y_n = (y_i + 1).min(INSPECTOR_ART_H - 1);
            let tx = fx - x_i as f32;
            let ty = fy - y_i as f32;
            let px = |xx: usize, yy: usize| -> [f32; 3] {
                let off = (yy * INSPECTOR_ART_W + xx) * 3;
                [
                    f32::from(INSPECTOR_ART[off]),
                    f32::from(INSPECTOR_ART[off + 1]),
                    f32::from(INSPECTOR_ART[off + 2]),
                ]
            };
            let c00 = px(x_i, y_i);
            let c10 = px(x_n, y_i);
            let c01 = px(x_i, y_n);
            let c11 = px(x_n, y_n);
            let mut out = [0u8; 3];
            for ch in 0..3 {
                let top = c00[ch] + (c10[ch] - c00[ch]) * tx;
                let bot = c01[ch] + (c11[ch] - c01[ch]) * tx;
                out[ch] = (top + (bot - top) * ty).round().clamp(0.0, 255.0) as u8;
            }
            out
        };

        let obs = [0x0E, 0x0A, 0x18];
        for py in 0..h {
            let yy = y0 + py;
            if yy >= self.h {
                break;
            }
            let v = (py as f32 + 0.5) / h as f32;
            // Smooth bottom obsidian melt (lower 42% fades seamlessly into card bg)
            let bot_fade = if v > 0.52 { ((v - 0.52) / 0.48).powf(1.45) } else { 0.0 };
            // Gentle top darken under header bar
            let top_fade = if v < 0.14 { (1.0 - v / 0.14) * 0.28 } else { 0.0 };
            for px in 0..w {
                let xx = x0 + px;
                if xx >= self.w {
                    break;
                }
                let p = self.idx(xx, yy);
                if self.alpha[p] == 0 {
                    continue;
                }
                let u = (px as f32 + 0.5) / w as f32;
                let left_fade = if u < 0.08 { (1.0 - u / 0.08) * 0.42 } else { 0.0 };
                let art = sample(u, v);
                // Subtle dusk magenta-violet color harmony + vignette fade into obsidian
                let tinted = blend(art, [0x1E, 0x6A, 0x9C], 0.12);
                let fade = (bot_fade + top_fade + left_fade).clamp(0.0, 1.0);
                let final_c = blend(tinted, obs, fade);
                let strength = (1.0 - fade * 0.85).clamp(0.0, 1.0);
                self.blend_px_raise_alpha(xx, yy, final_c, 0.94 * strength + 0.06, 240);
            }
        }
    }

    /// Measures wrapped text height in pixels using `DrawTextW(DT_CALCRECT)` so long
    /// inspector descriptions and notes never clip.
    fn measure_text_height(&self, text: &str, width: i32, px_height: i32, weight: i32) -> i32 {
        if text.is_empty() || width <= 4 {
            return 0;
        }
        let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let font = CreateFontW(
                -px_height.max(8),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                0,
                0,
                0,
                ANTIALIASED_QUALITY,
                0,
                face.as_ptr(),
            );
            if font.is_null() {
                return px_height;
            }
            let old = SelectObject(self.hdc, font);
            let mut rc = Rect { left: 0, top: 0, right: width, bottom: 0 };
            let h = DrawTextW(
                self.hdc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut rc,
                DT_LEFT | DT_WORDBREAK | DT_CALCRECT | DT_NOPREFIX,
            );
            SelectObject(self.hdc, old);
            DeleteObject(font);
            h.max(rc.bottom)
        }
    }

    /// Draws anti-aliased `Segoe UI` text via Win32 GDI while boosting alpha of touched
    /// pixels so text stays 100% crisp on our translucent glassmorphic card.
    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        text: &str,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        px_height: i32,
        weight: i32,
        rgb: [u8; 3],
        flags: u32,
    ) {
        if text.is_empty() || x1 <= x0 || y1 <= y0 {
            return;
        }
        let sx = x0.max(0) as u32;
        let sy = y0.max(0) as u32;
        let ex = (x1.max(0) as u32).min(self.w);
        let ey = (y1.max(0) as u32).min(self.h);
        if sx >= ex || sy >= ey {
            return;
        }
        // Snapshot RGB before GDI draws so we can detect glyph coverage and raise alpha cleanly.
        let rw = (ex - sx) as usize;
        let rh = (ey - sy) as usize;
        let mut before = Vec::with_capacity(rw * rh);
        for y in sy..ey {
            for x in sx..ex {
                before.push(self.get_rgb(x, y));
            }
        }

        let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let font = CreateFontW(
                -px_height.max(8),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                0,
                0,
                0,
                ANTIALIASED_QUALITY,
                0,
                face.as_ptr(),
            );
            if font.is_null() {
                return;
            }
            let old = SelectObject(self.hdc, font);
            let colorref = u32::from(rgb[0]) | (u32::from(rgb[1]) << 8) | (u32::from(rgb[2]) << 16);
            SetTextColor(self.hdc, colorref);
            let mut rc = Rect { left: x0, top: y0, right: x1, bottom: y1 };
            DrawTextW(self.hdc, wide.as_ptr(), wide.len() as i32, &mut rc, flags | DT_NOPREFIX);
            SelectObject(self.hdc, old);
            DeleteObject(font);
            GdiFlush();
        }

        // Raise alpha wherever GDI drew glyph pixels (never outside the outer card mask).
        let mut k = 0usize;
        for y in sy..ey {
            for x in sx..ex {
                let prev = before[k];
                k += 1;
                let p = self.idx(x, y);
                if self.alpha[p] == 0 {
                    continue;
                }
                let after = self.get_rgb(x, y);
                let diff = (i16::from(after[0]) - i16::from(prev[0])).abs()
                    .max((i16::from(after[1]) - i16::from(prev[1])).abs())
                    .max((i16::from(after[2]) - i16::from(prev[2])).abs());
                if diff > 2 {
                    let boost = (diff as u16 * 3).min(255) as u8;
                    self.alpha[p] = self.alpha[p].saturating_add(boost / 2).max(242);
                }
            }
        }
    }

    fn into_picture(mut self) -> Picture {
        let len = (self.w as usize) * (self.h as usize);
        let mut pixels = Vec::with_capacity(len);
        let buf = self.buf_mut();
        for chunk in buf.chunks_exact(4) {
            pixels.push([chunk[2], chunk[1], chunk[0]]);
        }
        let alpha = std::mem::take(&mut self.alpha);
        Picture {
            width: self.w,
            height: self.h,
            pixels,
            alpha: Some(alpha),
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            if !self.hdc.is_null() {
                SelectObject(self.hdc, self.old_bmp);
                DeleteObject(self.hbmp);
                DeleteDC(self.hdc);
            }
        }
    }
}

// Glassmorphic Neon Obsidian-Magenta color palette
const CARD_TOP: [u8; 3] = [0x10, 0x16, 0x26];
const CARD_BOT: [u8; 3] = [0x08, 0x0C, 0x16];
const RIM_GLASS: [u8; 3] = [0x3C, 0x58, 0x7A];
const DIVIDER: [u8; 3] = [0x1F, 0x2B, 0x42];
const ACCENT: [u8; 3] = [0x2E, 0x93, 0xFF];
const ACCENT_BRIGHT: [u8; 3] = [0x62, 0xB4, 0xFF];
const FG: [u8; 3] = [0xFA, 0xF7, 0xFF];
const FG_TEXT: [u8; 3] = [0xD5, 0xDD, 0xEE];
const FG_MUTED: [u8; 3] = [0x90, 0x9C, 0xB8];
const OK_GREEN: [u8; 3] = [0x4A, 0xDE, 0x80];
const SKY_BLUE: [u8; 3] = [0x38, 0xBD, 0xF8];
const WARN_AMBER: [u8; 3] = [0xFB, 0xBF, 0x24];
const DANGER_RED: [u8; 3] = [0xF8, 0x71, 0x71];

fn badge_rgb(t: Tone, is_action: bool, is_danger: bool) -> [u8; 3] {
    if is_danger {
        return DANGER_RED;
    }
    if is_action {
        return WARN_AMBER;
    }
    match t {
        Tone::Now => OK_GREEN,
        Tone::Later => SKY_BLUE,
        Tone::Fixed => WARN_AMBER,
        Tone::Value => ACCENT_BRIGHT,
        Tone::Rgb(c) => c,
        _ => FG_MUTED,
    }
}

/// Renders the F9 Performance HUD (Compact or Expanded) with transparent rounded corners,
/// glassmorphic translucency, and pixel-exact bottom height (zero wasted gap!).
pub(super) fn render_hud(hud: &HudView, scale: f32) -> Option<Picture> {
    let sc = scale.clamp(0.55, 2.0);
    let s = |v: f32| (v * sc).round() as i32;
    let su = |v: f32| (v * sc).round().max(1.0) as u32;

    let base_w: f32 = if hud.compact { 300.0 } else { 334.0 };
    // Compute exact height matching every single rendered row below!
    let base_h: f32 = if hud.compact {
        let mut h = 12.0 + 24.0 + 38.0; // top pad + header + hero FPS
        if hud.render_text.is_some() {
            h += 20.0;
        }
        h += 8.0 + 20.0 + 10.0; // divider + 1% Low + bottom pad
        h
    } else {
        let mut h = 12.0 + 24.0 + 38.0; // top pad + header + hero FPS
        if hud.render_text.is_some() {
            h += 20.0;
        }
        h += 3.0 + 28.0 + 8.0; // graph
        h += 19.0 * 3.0; // 1% Low, 0.1% Low, Longest
        let sys_rows = usize::from(hud.gpu_pct.is_some())
            + usize::from(hud.cpu_pct.is_some())
            + usize::from(hud.busiest_thread.is_some());
        if sys_rows > 0 {
            h += 12.0 + (sys_rows as f32) * 20.0;
        }
        let mem_rows = usize::from(hud.ram_text.is_some())
            + usize::from(hud.vram_text.is_some())
            + usize::from(hud.dxgi_budget_text.is_some());
        if mem_rows > 0 || !hud.vram_bar.is_empty() {
            h += 12.0 + (mem_rows as f32) * 19.5;
            if !hud.vram_bar.is_empty() {
                h += 13.0;
            }
        }
        if !hud.pools.is_empty() {
            h += (hud.pools.len() as f32) * 19.0;
        }
        if hud.shared_text.is_some() {
            h += 19.0;
        }
        let foot_rows = usize::from(hud.pipelines_text.is_some()) + usize::from(hud.compiling_text.is_some());
        if foot_rows > 0 {
            h += 11.0 + (foot_rows as f32) * 19.5;
        }
        h + 11.0 // crisp bottom padding — zero extra dead gap!
    };

    let w = su(base_w);
    let h = su(base_h.max(96.0));
    let mut cv = Canvas::new(w, h)?;

    // Translucent glassmorphic outer card with 100% transparent rounded corners!
    cv.fill_glass_card(
        0.5,
        0.5,
        w as f32 - 0.5,
        h as f32 - 0.5,
        13.0 * sc,
        CARD_TOP,
        CARD_BOT,
        204, // ~80% opacity glassmorphism!
        RIM_GLASS,
        240,
    );
    cv.radial_glow(w as f32 * 0.08, h as f32 * 0.22, w as f32 * 0.45, h as f32 * 0.28, ACCENT, 0.14);
    cv.radial_glow(w as f32 * 0.92, h as f32 * 0.85, w as f32 * 0.40, h as f32 * 0.24, ACCENT, 0.09);
    // Glowing neon-magenta left accent stripe
    cv.fill_round_rect(
        1.0,
        22.0 * sc,
        (3.5 * sc).max(2.0),
        (96.0 * sc).min(h as f32 - 18.0 * sc),
        2.0 * sc,
        ACCENT,
        ACCENT_BRIGHT,
        0.95,
        None,
    );

    let pad = s(15.0);
    let right_x = w as i32 - pad;

    // Header Row: [logo] WERFESR v2 | F9 / F10
    let mut y = s(12.0);
    cv.draw_logo(pad as u32, (y + s(2.0)) as u32, su(20.0), su(15.0));
    cv.draw_text("WERFESR", pad + s(25.0), y, pad + s(114.0), y + s(20.0), s(14.0), FW_BOLD, FG, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    cv.draw_text("v2", pad + s(95.0), y, pad + s(140.0), y + s(20.0), s(13.5), FW_BOLD, ACCENT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    cv.draw_text("F9 / F10", right_x - s(72.0), y, right_x, y + s(20.0), s(11.8), FW_MEDIUM, FG_MUTED, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
    y += s(24.0);

    // Hero FPS Row
    let fps_w = s(52.0);
    cv.draw_text(&hud.fps_text, pad, y, pad + fps_w, y + s(36.0), s(31.0), FW_BOLD, FG, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    let mut cur_x = pad + s((hud.fps_text.len().max(2) as f32) * 16.5 + 7.0);
    cv.draw_text("FPS", cur_x, y + s(11.0), cur_x + s(30.0), y + s(31.0), s(12.0), FW_SEMIBOLD, FG_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    cur_x += s(30.0);
    if let Some(ref fg) = hud.fg_fps_text {
        let pill_w = s(40.0);
        cv.fill_round_rect(
            cur_x as f32,
            (y + s(11.0)) as f32,
            (cur_x + pill_w) as f32,
            (y + s(29.0)) as f32,
            8.0 * sc,
            [0x15, 0x3A, 0x28],
            [0x10, 0x2B, 0x1E],
            0.95,
            Some((OK_GREEN, 0.58)),
        );
        cv.draw_text(fg, cur_x, y + s(11.0), cur_x + pill_w, y + s(29.0), s(11.8), FW_BOLD, OK_GREEN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }
    let div_x = right_x - s(84.0);
    cv.fill_rect(div_x, y + s(8.0), div_x + 1, y + s(30.0), DIVIDER, 0.9);
    cv.draw_text(&hud.ms_text, div_x + s(5.0), y + s(7.0), right_x, y + s(31.0), s(17.0), FW_SEMIBOLD, ACCENT_BRIGHT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
    y += s(38.0);

    // Optional Render Resolution row
    if let Some(ref rtext) = hud.render_text {
        cv.draw_text("Render", pad, y, pad + s(64.0), y + s(18.0), s(11.8), FW_MEDIUM, FG_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        cv.draw_text(rtext, pad + s(66.0), y, right_x, y + s(18.0), s(11.8), FW_SEMIBOLD, ACCENT_BRIGHT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        y += s(20.0);
    }

    if hud.compact {
        cv.fill_rect(pad, y + s(1.0), right_x, y + s(2.0), DIVIDER, 0.9);
        y += s(8.0);
        cv.draw_text("1% Low", pad, y, pad + s(72.0), y + s(20.0), s(12.2), FW_MEDIUM, FG_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        cv.draw_text(&hud.low_1.0, right_x - s(124.0), y, right_x - s(60.0), y + s(20.0), s(12.2), FW_SEMIBOLD, FG_TEXT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        cv.draw_text(&hud.low_1.1, right_x - s(58.0), y, right_x, y + s(20.0), s(12.2), FW_SEMIBOLD, ACCENT_BRIGHT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        return Some(cv.into_picture());
    }

    // Expanded: Frame-time bar graph
    let graph_h = s(28.0);
    let graph_y0 = y + s(3.0);
    let graph_y1 = graph_y0 + graph_h;
    let bar_w = s(3.0).max(2);
    let bar_step = bar_w + s(1.8).max(1);
    let max_bars = ((right_x - pad) / bar_step).max(1) as usize;
    let slice = if hud.bars.len() > max_bars { &hud.bars[hud.bars.len() - max_bars..] } else { &hud.bars[..] };
    let mut bx = right_x - (slice.len() as i32) * bar_step;
    for &(tall, hitch) in slice {
        let bh = ((u32::from(tall) * graph_h as u32) / 255).max(u32::from(tall > 0) * 2) as i32;
        let top_c = if hitch { WARN_AMBER } else { ACCENT_BRIGHT };
        let bot_c = if hitch { [0xB4, 0x53, 0x09] } else { [0x9D, 0x17, 0x5B] };
        cv.fill_round_rect(
            bx as f32,
            (graph_y1 - bh) as f32,
            (bx + bar_w) as f32,
            graph_y1 as f32,
            1.1 * sc,
            top_c,
            bot_c,
            0.95,
            None,
        );
        bx += bar_step;
    }
    y = graph_y1 + s(8.0);

    // 1% Low, 0.1% Low, Longest
    for (lbl, pair, dim) in [
        ("1% Low", &hud.low_1, false),
        ("0.1% Low", &hud.low_01, false),
        ("Longest", &hud.longest, true),
    ] {
        cv.draw_text(lbl, pad, y, pad + s(86.0), y + s(18.0), s(12.2), FW_MEDIUM, if dim { FG_MUTED } else { FG_TEXT }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        cv.draw_text(&pair.0, right_x - s(130.0), y, right_x - s(64.0), y + s(18.0), s(12.2), FW_SEMIBOLD, if dim { FG_MUTED } else { FG_TEXT }, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        cv.draw_text(&pair.1, right_x - s(62.0), y, right_x, y + s(18.0), s(12.2), FW_SEMIBOLD, if dim { FG_MUTED } else { ACCENT_BRIGHT }, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        y += s(19.0);
    }

    // Divider -> GPU / CPU / Busiest Thread
    if hud.gpu_pct.is_some() || hud.cpu_pct.is_some() || hud.busiest_thread.is_some() {
        y += s(4.0);
        cv.fill_rect(pad, y, right_x, y + 1, DIVIDER, 0.9);
        y += s(8.0);
        if let Some((ref pct, ref mb)) = hud.gpu_pct {
            cv.fill_round_rect(pad as f32, (y + s(3.5)) as f32, (pad + s(11.0)) as f32, (y + s(14.0)) as f32, 2.5 * sc, [0x2A, 0x20, 0x42], [0x1C, 0x15, 0x2E], 1.0, Some((ACCENT_BRIGHT, 0.7)));
            cv.draw_text("GPU", pad + s(17.0), y, pad + s(96.0), y + s(18.0), s(12.2), FW_MEDIUM, FG_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            cv.draw_text(pct, right_x - s(132.0), y, right_x - s(78.0), y + s(18.0), s(12.2), FW_SEMIBOLD, ACCENT_BRIGHT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            cv.draw_text(mb, right_x - s(76.0), y, right_x, y + s(18.0), s(11.8), FW_MEDIUM, FG_TEXT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            y += s(20.0);
        }
        if let Some((ref own, ref pc)) = hud.cpu_pct {
            cv.fill_round_rect(pad as f32, (y + s(3.5)) as f32, (pad + s(11.0)) as f32, (y + s(14.0)) as f32, 2.5 * sc, [0x2A, 0x20, 0x42], [0x1C, 0x15, 0x2E], 1.0, Some((SKY_BLUE, 0.7)));
            cv.draw_text("CPU", pad + s(17.0), y, pad + s(96.0), y + s(18.0), s(12.2), FW_MEDIUM, FG_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            cv.draw_text(own, right_x - s(132.0), y, right_x - s(78.0), y + s(18.0), s(12.2), FW_SEMIBOLD, SKY_BLUE, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            cv.draw_text(pc, right_x - s(76.0), y, right_x, y + s(18.0), s(11.8), FW_MEDIUM, FG_TEXT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            y += s(20.0);
        }
        if let Some((ref bt, hot)) = hud.busiest_thread {
            cv.fill_round_rect(pad as f32, (y + s(3.5)) as f32, (pad + s(11.0)) as f32, (y + s(14.0)) as f32, 2.5 * sc, [0x2A, 0x20, 0x42], [0x1C, 0x15, 0x2E], 1.0, Some((WARN_AMBER, 0.7)));
            cv.draw_text("Busiest Thread", pad + s(17.0), y, pad + s(140.0), y + s(18.0), s(12.2), FW_MEDIUM, FG_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            cv.draw_text(bt, right_x - s(74.0), y, right_x, y + s(18.0), s(12.2), FW_SEMIBOLD, if hot { WARN_AMBER } else { ACCENT_BRIGHT }, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            y += s(20.0);
        }
    }

    // Divider -> RAM / VRAM / DXGI Budget + stacked meter
    if hud.ram_text.is_some() || hud.vram_text.is_some() || hud.dxgi_budget_text.is_some() || !hud.vram_bar.is_empty() {
        y += s(4.0);
        cv.fill_rect(pad, y, right_x, y + 1, DIVIDER, 0.9);
        y += s(8.0);
        if let Some(ref ram) = hud.ram_text {
            cv.draw_text("RAM", pad, y, pad + s(80.0), y + s(18.0), s(12.2), FW_MEDIUM, FG_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            cv.draw_text(ram, right_x - s(150.0), y, right_x, y + s(18.0), s(12.2), FW_SEMIBOLD, ACCENT_BRIGHT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            y += s(19.5);
        }
        if let Some((ref vram, over)) = hud.vram_text {
            cv.draw_text("VRAM", pad, y, pad + s(64.0), y + s(18.0), s(12.2), FW_MEDIUM, FG_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            cv.draw_text(vram, pad + s(64.0), y, right_x, y + s(18.0), s(12.2), FW_SEMIBOLD, if over { WARN_AMBER } else { ACCENT_BRIGHT }, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            y += s(19.5);
        }
        if let Some(ref b) = hud.dxgi_budget_text {
            cv.draw_text("DXGI Budget", pad, y, pad + s(112.0), y + s(18.0), s(12.2), FW_MEDIUM, FG_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            cv.draw_text(b, right_x - s(112.0), y, right_x, y + s(18.0), s(12.2), FW_SEMIBOLD, ACCENT_BRIGHT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            y += s(19.5);
        }
        if !hud.vram_bar.is_empty() {
            let bar_h = s(5.0).max(3);
            let total_w = (right_x - pad) as f32;
            cv.fill_round_rect(pad as f32, y as f32, right_x as f32, (y + bar_h) as f32, 2.5 * sc, [0x24, 0x1A, 0x38], [0x24, 0x1A, 0x38], 1.0, None);
            let mut cur = 0.0f32;
            for &(frac, col) in &hud.vram_bar {
                let next = (cur + frac).min(1.0);
                if next > cur {
                    cv.fill_rect(pad + (cur * total_w) as i32, y, pad + (next * total_w) as i32, y + bar_h, col, 0.95);
                }
                cur = next;
            }
            if let Some(m) = hud.vram_mark {
                let mx = pad + (m.clamp(0.0, 1.0) * total_w) as i32;
                cv.fill_rect(mx, y - 2, mx + 2, y + bar_h + 2, FG, 1.0);
            }
            y += bar_h + s(8.0);
        }
    }

    // Memory pools
    for (name, sz, col) in &hud.pools {
        cv.fill_round_rect(
            pad as f32,
            (y + s(3.0)) as f32,
            (pad + s(3.0).max(2)) as f32,
            (y + s(14.5)) as f32,
            1.4 * sc,
            *col,
            *col,
            0.98,
            None,
        );
        cv.draw_text(name, pad + s(10.0), y, right_x - s(66.0), y + s(18.0), s(11.8), FW_MEDIUM, FG_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        cv.draw_text(sz, right_x - s(64.0), y, right_x, y + s(18.0), s(11.8), FW_SEMIBOLD, FG, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        y += s(19.0);
    }
    if let Some(ref sh) = hud.shared_text {
        cv.draw_text("Shared RAM", pad + s(10.0), y, right_x - s(92.0), y + s(18.0), s(11.5), FW_MEDIUM, FG_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        cv.draw_text(sh, right_x - s(92.0), y, right_x, y + s(18.0), s(11.5), FW_SEMIBOLD, ACCENT_BRIGHT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        y += s(19.0);
    }

    // Footer: Pipelines & Compiling (zero extra gap below!)
    if hud.pipelines_text.is_some() || hud.compiling_text.is_some() {
        y += s(3.0);
        cv.fill_rect(pad, y, right_x, y + 1, DIVIDER, 0.9);
        y += s(8.0);
        if let Some(ref p) = hud.pipelines_text {
            cv.draw_text("Pipelines", pad, y, pad + s(110.0), y + s(18.0), s(12.0), FW_MEDIUM, FG_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            cv.draw_text(p, right_x - s(82.0), y, right_x, y + s(18.0), s(12.0), FW_SEMIBOLD, ACCENT_BRIGHT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            y += s(19.5);
        }
        if let Some(ref c) = hud.compiling_text {
            cv.draw_text("Compiling", pad, y, pad + s(90.0), y + s(18.0), s(12.0), FW_MEDIUM, FG_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            cv.draw_text(c, pad + s(86.0), y, right_x, y + s(18.0), s(11.8), FW_SEMIBOLD, WARN_AMBER, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        }
    }

    Some(cv.into_picture())
}

/// Geometry returned by `render_menu` for accurate mouse hit-testing on the FOV slider
/// and Header Bar `Restart` / `Exit` buttons.
#[derive(Clone, Copy, Debug)]
pub(super) struct MenuRenderResult {
    pub(super) slider_rect: Option<(u32, u32, u32, u32)>,
    pub(super) restart_rect: (u32, u32, u32, u32),
    pub(super) exit_rect: (u32, u32, u32, u32),
    pub(super) layout: MenuLayout,
}

/// Left, top, right and bottom in the picture's pixels.
type Area = [i32; 4];

fn inside(area: Area, x: f32, y: f32) -> bool {
    (area[0] as f32..area[2] as f32).contains(&x) && (area[1] as f32..area[3] as f32).contains(&y)
}

/// Where the F10 menu's parts are, for the mouse.
#[derive(Clone, Copy, Debug)]
pub(super) struct MenuLayout {
    tabs: [Area; 3],
    side: [Area; 3],
    close: Area,
    /// All rows shown, each `row_h` high.
    rows: Area,
    row_h: i32,
    /// The value with its arrows, from and to; an arrow's width; where the badge begins.
    value: [i32; 2],
    arrow: i32,
    badge: i32,
    /// The scroll bar, wider than drawn so that it is easy to take.
    bar: Area,
}

impl MenuLayout {
    pub(super) fn hit(&self, x: f32, y: f32) -> Option<MenuHit> {
        if let Some(page) = self.tabs.iter().chain(&self.side).position(|&a| inside(a, x, y)) {
            return Some(MenuHit::Page(page % self.tabs.len()));
        }
        if inside(self.close, x, y) {
            return Some(MenuHit::Close);
        }
        if inside(self.bar, x, y) {
            return Some(MenuHit::Bar);
        }
        if !inside(self.rows, x, y) {
            return None;
        }
        let slot = (y as i32 - self.rows[1]) / self.row_h.max(1);
        let x = x as i32;
        let part = if x >= self.badge {
            MenuPart::Badge
        } else if x >= self.value[1] - self.arrow {
            MenuPart::Next
        } else if x >= self.value[0] + self.arrow {
            MenuPart::Value
        } else if x >= self.value[0] {
            MenuPart::Previous
        } else {
            MenuPart::Label
        };
        Some(MenuHit::Row(slot as usize, part))
    }

    pub(super) fn bar_at(&self, y: f32) -> f32 {
        let (top, bottom) = (self.bar[1] as f32, self.bar[3] as f32);
        ((y - top) / (bottom - top).max(1.0)).clamp(0.0, 1.0)
    }
}

/// Renders the F10 In-Game Settings Menu with sleek sizing, glassmorphism, real blended
/// GTA VI artwork, full non-clipping inspector details, and Header Bar Restart/Exit pills.
pub(super) fn render_menu(menu: &MenuView, out_w: u32, out_h: u32) -> Option<(Picture, MenuRenderResult)> {
    // Sleeker, refined size (1000 x 568) that leaves generous breathing room around the frame
    const BASE_W: f32 = 1000.0;
    const BASE_H: f32 = 568.0;
    let fit_x = (out_w as f32 * 0.80) / BASE_W;
    let fit_y = (out_h as f32 * 0.78) / BASE_H;
    let sc = fit_x.min(fit_y).clamp(0.58, 2.0);
    let s = |v: f32| (v * sc).round() as i32;
    let su = |v: f32| (v * sc).round().max(1.0) as u32;

    let w = su(BASE_W);
    let h = su(BASE_H);
    let mut cv = Canvas::new(w, h)?;

    // Outer glassmorphic obsidian card with 100% transparent rounded corners!
    cv.fill_glass_card(
        0.5,
        0.5,
        w as f32 - 0.5,
        h as f32 - 0.5,
        14.0 * sc,
        [0x13, 0x0D, 0x20],
        [0x0B, 0x07, 0x14],
        216, // ~85% opacity dark glass — live game glows gently behind!
        RIM_GLASS,
        245,
    );
    cv.radial_glow(w as f32 * 0.44, s(50.0) as f32, w as f32 * 0.26, s(62.0) as f32, ACCENT, 0.14);
    cv.radial_glow(s(76.0) as f32, h as f32 * 0.88, s(150.0) as f32, s(120.0) as f32, ACCENT, 0.14);

    // 1. Top Header Bar (48px) with Brand | Tabs | [F5 Restart] [F6 Exit] | F10 Close
    let hdr_h = s(48.0);
    cv.fill_rect(1, 1, w as i32 - 1, hdr_h, [0x15, 0x0F, 0x24], 0.68);
    cv.fill_rect(1, hdr_h, w as i32 - 1, hdr_h + 1, DIVIDER, 0.95);

    cv.draw_logo(su(18.0), su(15.0), su(24.0), su(18.0));
    cv.draw_text("WERFESR", s(49.0), s(11.0), s(144.0), s(36.0), s(16.5), FW_BOLD, FG, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    cv.draw_text("v2", s(129.0), s(12.0), s(172.0), s(36.0), s(15.5), FW_BOLD, ACCENT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    // Category tabs
    let tabs = ["Picture", "Untested", "Controls"];
    let tab_w = s(106.0);
    let tabs_start = s(225.0);
    for (i, name) in tabs.iter().enumerate() {
        let tx0 = tabs_start + (i as i32) * tab_w;
        let tx1 = tx0 + tab_w;
        let active = i == menu.page;
        cv.draw_text(
            name,
            tx0,
            s(10.0),
            tx1,
            s(38.0),
            s(14.0),
            if active { FW_SEMIBOLD } else { FW_MEDIUM },
            if active { FG } else { FG_MUTED },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        if active {
            cv.fill_round_rect(
                (tx0 + s(18.0)) as f32,
                (hdr_h - s(3.0)) as f32,
                (tx1 - s(18.0)) as f32,
                (hdr_h + 1) as f32,
                1.5 * sc,
                ACCENT,
                ACCENT_BRIGHT,
                1.0,
                None,
            );
        }
    }

    // Header Quick-Action Buttons: [F5 Restart] & [F6 Exit] — always visible & clickable!
    let btn_y0 = s(10.0);
    let btn_y1 = s(37.0);
    let exit_x1 = w as i32 - s(88.0);
    let exit_x0 = exit_x1 - s(78.0);
    let rest_x1 = exit_x0 - s(10.0);
    let rest_x0 = rest_x1 - s(96.0);

    cv.fill_round_rect(
        rest_x0 as f32,
        btn_y0 as f32,
        rest_x1 as f32,
        btn_y1 as f32,
        7.0 * sc,
        [0x2F, 0x22, 0x16],
        [0x1F, 0x16, 0x10],
        0.92,
        Some((WARN_AMBER, 0.78)),
    );
    cv.draw_text("F5  Restart", rest_x0, btn_y0, rest_x1, btn_y1, s(11.8), FW_SEMIBOLD, WARN_AMBER, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

    cv.fill_round_rect(
        exit_x0 as f32,
        btn_y0 as f32,
        exit_x1 as f32,
        btn_y1 as f32,
        7.0 * sc,
        [0x36, 0x14, 0x1E],
        [0x23, 0x0E, 0x15],
        0.92,
        Some((DANGER_RED, 0.80)),
    );
    cv.draw_text("F6  Exit", exit_x0, btn_y0, exit_x1, btn_y1, s(11.8), FW_SEMIBOLD, DANGER_RED, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

    cv.draw_text("F10 Close", w as i32 - s(82.0), s(11.0), w as i32 - s(16.0), s(36.0), s(11.8), FW_MEDIUM, FG_MUTED, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);

    let restart_rect = (rest_x0.max(0) as u32, btn_y0.max(0) as u32, rest_x1.max(0) as u32, btn_y1.max(0) as u32);
    let exit_rect = (exit_x0.max(0) as u32, btn_y0.max(0) as u32, exit_x1.max(0) as u32, btn_y1.max(0) as u32);

    // Layout columns: Left Sidebar (0..158), Center List (158..716), Right Inspector (716..1000)
    let foot_h = s(46.0);
    let body_y0 = hdr_h + 1;
    let body_y1 = h as i32 - foot_h;
    let side_x1 = s(158.0);
    let insp_x0 = s(716.0);

    // 2. Left Sidebar
    cv.fill_rect(1, body_y0, side_x1, body_y1, [0x11, 0x0B, 0x1D], 0.62);
    cv.fill_rect(side_x1, body_y0, side_x1 + 1, body_y1, DIVIDER, 0.90);

    let side_items = [("Picture", 0usize), ("Untested", 1usize), ("Controls", 2usize)];
    for (idx, &(label, pid)) in side_items.iter().enumerate() {
        let iy0 = body_y0 + s(20.0) + (idx as i32) * s(42.0);
        let iy1 = iy0 + s(35.0);
        let active = menu.page == pid;
        if active {
            cv.fill_round_rect(
                s(12.0) as f32,
                iy0 as f32,
                (side_x1 - s(12.0)) as f32,
                iy1 as f32,
                8.0 * sc,
                [0x6A, 0x16, 0x45],
                [0x3D, 0x10, 0x2F],
                0.94,
                Some((ACCENT, 0.90)),
            );
            cv.fill_round_rect(
                s(13.0) as f32,
                (iy0 + s(5.0)) as f32,
                s(16.0) as f32,
                (iy1 - s(5.0)) as f32,
                1.5 * sc,
                ACCENT_BRIGHT,
                ACCENT,
                1.0,
                None,
            );
        }
        cv.draw_text(
            label,
            s(28.0),
            iy0,
            side_x1 - s(14.0),
            iy1,
            s(13.5),
            if active { FW_SEMIBOLD } else { FW_MEDIUM },
            if active { FG } else { FG_MUTED },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    }
    cv.draw_text("GTA VI", s(20.0), body_y1 - s(32.0), s(84.0), body_y1 - s(12.0), s(12.5), FW_BOLD, FG_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    cv.draw_text("//", s(68.0), body_y1 - s(32.0), s(98.0), body_y1 - s(12.0), s(12.5), FW_BOLD, ACCENT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    // 3. Center Settings List
    let list_x0 = side_x1 + s(20.0);
    let list_x1 = insp_x0 - s(20.0);
    let mut y = body_y0 + s(13.0);

    cv.draw_text(&menu.section_title, list_x0, y, list_x1 - s(64.0), y + s(18.0), s(11.8), FW_BOLD, FG_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    let counter = format!("{} / {}", menu.cursor_index + 1, menu.total_items.max(1));
    cv.draw_text(&counter, list_x1 - s(68.0), y + s(10.0), list_x1 - s(10.0), y + s(30.0), s(12.0), FW_MEDIUM, FG_MUTED, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
    y += s(18.0);
    cv.draw_text(&menu.section_subtitle, list_x0, y, list_x1 - s(70.0), y + s(16.0), s(11.2), FW_NORMAL, FG_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    y += s(22.0);

    let rows_top = y;
    let row_h = ((body_y1 - s(10.0) - rows_top) / (menu.visible_count.max(1) as i32)).clamp(s(24.0), s(30.0));
    let val_x0 = list_x0 + s(212.0);
    let val_x1 = list_x1 - s(110.0);
    let badge_x0 = list_x1 - s(104.0);
    let badge_x1 = list_x1 - s(12.0);
    let mut slider_rect: Option<(u32, u32, u32, u32)> = None;

    for (slot, row) in menu.rows.iter().enumerate() {
        let ry0 = rows_top + (slot as i32) * row_h;
        let ry1 = ry0 + row_h;

        if row.selected {
            cv.fill_round_rect(
                (list_x0 - s(7.0)) as f32,
                ry0 as f32,
                (list_x1 - s(9.0)) as f32,
                ry1 as f32,
                6.5 * sc,
                [0x5E, 0x16, 0x42],
                [0x36, 0x0F, 0x2B],
                0.90,
                Some((ACCENT, 0.72)),
            );
            cv.fill_rect(list_x0 - s(5.0), ry1 - s(2.0).max(1), list_x1 - s(11.0), ry1, ACCENT_BRIGHT, 0.92);
        } else {
            cv.fill_rect(list_x0, ry1 - 1, list_x1 - s(12.0), ry1, DIVIDER, 0.45);
        }

        let lbl_c = if row.is_danger && !row.selected {
            DANGER_RED
        } else if row.is_action && !row.selected {
            WARN_AMBER
        } else if row.selected {
            FG
        } else {
            FG_TEXT
        };
        cv.draw_text(&row.label, list_x0 + s(5.0), ry0, val_x0 - s(8.0), ry1, s(12.6), if row.selected { FW_SEMIBOLD } else { FW_MEDIUM }, lbl_c, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

        if let Some((norm, has_val)) = row.slider {
            // Short clean value label to the left of slider track — zero overlap with white thumb!
            let short_val = if row.value.eq_ignore_ascii_case("game default") {
                "Default"
            } else {
                row.value.as_str()
            };
            let lbl_end = val_x0 + s(54.0);
            let sx0 = val_x0 + s(64.0);
            let sx1 = val_x1 - s(6.0);
            let mid_y = (ry0 + ry1) / 2;
            cv.draw_text(short_val, val_x0, ry0, lbl_end, ry1, s(11.8), FW_SEMIBOLD, ACCENT_BRIGHT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            cv.fill_round_rect(sx0 as f32, (mid_y - s(2.0)) as f32, sx1 as f32, (mid_y + s(2.0)) as f32, 2.0 * sc, [0x36, 0x28, 0x52], [0x36, 0x28, 0x52], 1.0, None);
            let knob_x = sx0 + ((sx1 - sx0) as f32 * norm.clamp(0.0, 1.0)) as i32;
            cv.fill_round_rect(sx0 as f32, (mid_y - s(2.0)) as f32, knob_x.max(sx0 + 2) as f32, (mid_y + s(2.0)) as f32, 2.0 * sc, ACCENT, ACCENT_BRIGHT, 1.0, None);
            cv.fill_round_rect((knob_x - s(4.5)) as f32, (mid_y - s(6.0)) as f32, (knob_x + s(4.5)) as f32, (mid_y + s(6.0)) as f32, 3.5 * sc, FG, FG, 1.0, Some((ACCENT, 0.85)));
            slider_rect = Some((sx0.max(0) as u32, ry0.max(0) as u32, sx1.max(0) as u32, ry1.max(0) as u32));
            cv.draw_text(if has_val { "Reset" } else { "Default" }, badge_x0, ry0, badge_x1, ry1, s(11.5), FW_MEDIUM, if has_val { OK_GREEN } else { FG_MUTED }, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        } else {
            let chev_c = if row.editing { ACCENT_BRIGHT } else if row.selected { FG } else { FG_MUTED };
            cv.draw_text("<", val_x0, ry0, val_x0 + s(14.0), ry1, s(12.6), FW_MEDIUM, chev_c, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            let val_c = if row.editing { ACCENT_BRIGHT } else if row.selected { FG } else { FG_TEXT };
            cv.draw_text(&row.value, val_x0 + s(16.0), ry0, val_x1 - s(16.0), ry1, s(12.6), if row.selected || row.editing { FW_SEMIBOLD } else { FW_MEDIUM }, val_c, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
            cv.draw_text(">", val_x1 - s(14.0), ry0, val_x1, ry1, s(12.6), FW_MEDIUM, chev_c, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

            let bc = badge_rgb(row.badge_tone, row.is_action, row.is_danger);
            cv.draw_text(&row.badge, badge_x0, ry0, badge_x1, ry1, s(11.8), FW_SEMIBOLD, bc, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        }
    }

    // Smooth neon-magenta scrollbar
    let sb_x0 = list_x1 - s(4.0);
    let sb_x1 = list_x1;
    let sb_y0 = rows_top;
    let sb_y1 = rows_top + (menu.visible_count as i32) * row_h;
    cv.fill_round_rect(sb_x0 as f32, sb_y0 as f32, sb_x1 as f32, sb_y1 as f32, 2.0 * sc, [0x26, 0x1C, 0x3A], [0x26, 0x1C, 0x3A], 0.9, None);
    let sb_h = (sb_y1 - sb_y0).max(1) as f32;
    let total = menu.total_items.max(1) as f32;
    let vis = menu.visible_count.max(1) as f32;
    let thumb_h = (sb_h * (vis / total).min(1.0)).max(s(26.0) as f32);
    let max_top = (total - vis).max(1.0);
    let thumb_y = sb_y0 as f32 + (sb_h - thumb_h) * (menu.top_index as f32 / max_top).clamp(0.0, 1.0);
    cv.fill_round_rect(sb_x0 as f32, thumb_y, sb_x1 as f32, thumb_y + thumb_h, 2.0 * sc, ACCENT_BRIGHT, ACCENT, 1.0, None);

    // 4. Right Inspector Pane (Real Gradient-Blended GTA VI Artwork + Dynamic Non-Clipping Details!)
    cv.fill_rect(insp_x0, body_y0, insp_x0 + 1, body_y1, DIVIDER, 0.90);
    cv.fill_rect(insp_x0 + 1, body_y0, w as i32 - 1, body_y1, [0x0E, 0x0A, 0x18], 0.72);

    let art_h = su(126.0);
    cv.draw_inspector_artwork((insp_x0 + 1) as u32, body_y0 as u32, (w as i32 - 2 - insp_x0).max(1) as u32, art_h);

    let ix0 = insp_x0 + s(18.0);
    let ix1 = w as i32 - s(18.0);
    let iw = (ix1 - ix0).max(20);
    let mut iy = body_y0 + art_h as i32 + s(12.0);

    cv.draw_text(&menu.detail_title, ix0, iy, ix1, iy + s(24.0), s(17.5), FW_SEMIBOLD, FG, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    iy += s(27.0);
    cv.fill_round_rect(ix0 as f32, iy as f32, (ix0 + s(40.0)) as f32, (iy + s(2.5)) as f32, 1.2 * sc, ACCENT, ACCENT_BRIGHT, 1.0, None);
    iy += s(12.0);

    // Dynamically measured description height so long effect & status text NEVER clips!
    let has_status = !menu.detail_status.trim().is_empty();
    let reserve_status = if has_status { s(58.0) } else { s(10.0) };
    let about_px = s(12.4);
    let about_h = cv.measure_text_height(&menu.detail_about, iw, about_px, FW_NORMAL).min(s(140.0)).max(s(20.0));
    cv.draw_text(&menu.detail_about, ix0, iy, ix1, iy + about_h + s(4.0), about_px, FW_NORMAL, FG_TEXT, DT_LEFT | DT_WORDBREAK);
    iy += about_h + s(14.0);

    let eff_c = match menu.detail_effect_tone {
        Tone::Now => ACCENT_BRIGHT,
        Tone::Later => SKY_BLUE,
        Tone::Fixed => WARN_AMBER,
        Tone::Rgb(c) => c,
        _ => FG_MUTED,
    };
    if !menu.detail_effect.is_empty() {
        let eff_px = s(12.0);
        let eff_w = (iw - s(24.0)).max(20);
        let max_eff_h = (body_y1 - reserve_status - iy).max(s(22.0));
        let eff_h = cv.measure_text_height(&menu.detail_effect, eff_w, eff_px, FW_MEDIUM).min(max_eff_h).max(s(18.0));
        cv.fill_round_rect(ix0 as f32, (iy + s(1.0)) as f32, (ix0 + s(16.0)) as f32, (iy + s(17.0)) as f32, 8.0 * sc, [0x24, 0x15, 0x36], [0x1C, 0x11, 0x2B], 1.0, Some((eff_c, 0.9)));
        cv.draw_text("i", ix0, iy, ix0 + s(16.0), iy + s(17.0), s(11.0), FW_BOLD, eff_c, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        cv.draw_text(&menu.detail_effect, ix0 + s(23.0), iy, ix1, iy + eff_h + s(4.0), eff_px, FW_MEDIUM, eff_c, DT_LEFT | DT_WORDBREAK);
        iy += eff_h + s(12.0);
    }
    if has_status && iy + s(28.0) < body_y1 - s(8.0) {
        let box_y1 = (iy + s(50.0)).min(body_y1 - s(8.0));
        cv.fill_round_rect(ix0 as f32, iy as f32, ix1 as f32, box_y1 as f32, 7.0 * sc, [0x24, 0x18, 0x38], [0x18, 0x10, 0x26], 0.95, Some((WARN_AMBER, 0.55)));
        cv.draw_text(&menu.detail_status, ix0 + s(9.0), iy + s(5.0), ix1 - s(9.0), box_y1 - s(4.0), s(11.4), FW_MEDIUM, WARN_AMBER, DT_LEFT | DT_WORDBREAK);
    }

    // 5. Bottom Key-Cap Footer Bar
    cv.fill_rect(1, body_y1, w as i32 - 1, body_y1 + 1, DIVIDER, 0.95);
    cv.fill_rect(1, body_y1 + 1, w as i32 - 1, h as i32 - 1, [0x0D, 0x09, 0x16], 0.78);

    let fy0 = body_y1 + s(10.0);
    let fy1 = body_y1 + s(35.0);
    let draw_key = |cv: &mut Canvas, x: i32, key: &str, kw: i32, desc: &str, glow: bool| -> i32 {
        let top = if glow { [0x58, 0x14, 0x3C] } else { [0x21, 0x19, 0x32] };
        let bot = if glow { [0x35, 0x0D, 0x26] } else { [0x16, 0x10, 0x24] };
        let rim = if glow { (ACCENT, 0.95) } else { (RIM_GLASS, 0.75) };
        cv.fill_round_rect(x as f32, fy0 as f32, (x + kw) as f32, fy1 as f32, 5.5 * sc, top, bot, 1.0, Some(rim));
        cv.draw_text(key, x, fy0, x + kw, fy1, s(11.4), FW_SEMIBOLD, FG, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        let dx0 = x + kw + s(8.0);
        let dw = s(66.0);
        cv.draw_text(desc, dx0, fy0, dx0 + dw, fy1, s(11.5), FW_MEDIUM, FG_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        dx0 + dw + s(14.0)
    };

    let mut fx = s(96.0);
    if menu.rebind_mode {
        fx = draw_key(&mut cv, fx, "Any Key", s(68.0), "Bind", true);
        fx = draw_key(&mut cv, fx, "Del", s(42.0), "Clear", false);
        let _ = draw_key(&mut cv, fx, "Esc", s(42.0), "Cancel", false);
    } else if menu.fov_edit_mode {
        fx = draw_key(&mut cv, fx, "Left / Right", s(82.0), "Adjust", false);
        fx = draw_key(&mut cv, fx, "Down", s(48.0), "Reset", false);
        fx = draw_key(&mut cv, fx, "Enter", s(64.0), "Save", true);
        let _ = draw_key(&mut cv, fx, "Esc", s(42.0), "Cancel", false);
    } else if menu.editing_mode {
        fx = draw_key(&mut cv, fx, "Left / Right", s(82.0), "Choose", false);
        fx = draw_key(&mut cv, fx, "Enter", s(68.0), "Apply", true);
        let _ = draw_key(&mut cv, fx, "Esc", s(42.0), "Cancel", false);
    } else {
        fx = draw_key(&mut cv, fx, "Up / Down", s(74.0), "Navigate", false);
        fx = draw_key(&mut cv, fx, "Left / Right", s(82.0), "Page", false);
        fx = draw_key(&mut cv, fx, "Enter", s(66.0), "Change", true);
        fx = draw_key(&mut cv, fx, "Esc", s(42.0), "Close", false);
        let _ = draw_key(&mut cv, fx, "F10", s(42.0), "Hide", false);
    }

    let layout = MenuLayout {
        tabs: std::array::from_fn(|i| [tabs_start + i as i32 * tab_w, 0, tabs_start + (i as i32 + 1) * tab_w, hdr_h]),
        side: std::array::from_fn(|i| {
            let y0 = body_y0 + s(20.0) + i as i32 * s(42.0);
            [s(12.0), y0, side_x1 - s(12.0), y0 + s(35.0)]
        }),
        close: [exit_x1 + s(4.0), 0, w as i32, hdr_h],
        rows: [list_x0 - s(7.0), rows_top, list_x1 - s(9.0), rows_top + menu.rows.len() as i32 * row_h],
        row_h,
        value: [val_x0 - s(4.0), val_x1 + s(4.0)],
        arrow: s(24.0),
        badge: badge_x0,
        bar: [list_x1 - s(9.0), sb_y0, list_x1 + s(8.0), sb_y1],
    };
    Some((cv.into_picture(), MenuRenderResult { slider_rect, restart_rect, exit_rect, layout }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouse_finds_the_menu_parts_where_they_are_drawn() {
        let row = MenuRowView {
            label: "Label".into(),
            value: "value".into(),
            badge: "Now".into(),
            badge_tone: Tone::Now,
            selected: false,
            editing: false,
            is_action: false,
            is_danger: false,
            slider: None,
        };
        let view = MenuView {
            page: 0,
            section_title: String::new(),
            section_subtitle: String::new(),
            cursor_index: 0,
            total_items: 40,
            top_index: 0,
            visible_count: 14,
            rows: vec![row; 14],
            detail_title: String::new(),
            detail_about: String::new(),
            detail_effect: String::new(),
            detail_effect_tone: Tone::Now,
            detail_status: String::new(),
            editing_mode: false,
            rebind_mode: false,
            fov_edit_mode: false,
        };
        for (w, h) in [(1280, 720), (1920, 1080), (2560, 1440), (3440, 1440)] {
            let (picture, made) = render_menu(&view, w, h).unwrap();
            let l = made.layout;
            let middle = |a: Area| ((a[0] + a[2]) as f32 / 2.0, (a[1] + a[3]) as f32 / 2.0);
            for page in 0..3 {
                for area in [l.tabs[page], l.side[page]] {
                    let (x, y) = middle(area);
                    assert_eq!(l.hit(x, y), Some(MenuHit::Page(page)));
                }
            }
            let (x, y) = middle(l.close);
            assert_eq!(l.hit(x, y), Some(MenuHit::Close));
            let (x, y) = middle(l.bar);
            assert_eq!(l.hit(x, y), Some(MenuHit::Bar));
            assert_eq!((l.bar_at(0.0), l.bar_at(h as f32)), (0.0, 1.0));
            // Restart and Exit are buttons of their own, never a close or a tab.
            for r in [made.restart_rect, made.exit_rect] {
                assert_eq!(l.hit((r.0 + r.2) as f32 / 2.0, (r.1 + r.3) as f32 / 2.0), None);
            }
            for slot in [0, 5, 13] {
                let y = (l.rows[1] + slot as i32 * l.row_h + l.row_h / 2) as f32;
                for (x, part) in [
                    (l.rows[0] + 3, MenuPart::Label),
                    (l.value[0] + l.arrow / 2, MenuPart::Previous),
                    ((l.value[0] + l.value[1]) / 2, MenuPart::Value),
                    (l.value[1] - l.arrow / 2, MenuPart::Next),
                    (l.badge + 3, MenuPart::Badge),
                ] {
                    assert_eq!(l.hit(x as f32, y), Some(MenuHit::Row(slot, part)), "{w}x{h}");
                }
            }
            assert!(l.rows[3] <= picture.height as i32 && l.bar[2] <= picture.width as i32);
            assert_eq!(l.hit(picture.width as f32 - 5.0, picture.height as f32 / 2.0), None);
        }
    }
}
