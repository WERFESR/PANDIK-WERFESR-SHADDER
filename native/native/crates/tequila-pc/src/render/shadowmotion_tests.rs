//! The passes on this machine's card. First whether they find what they should; then, by name, what the generators make of moving shadows and of a drive:
//! scenes drawn here, so that the true picture half way between two of the engine's is known. The scenes are Suspect 3.0.1's
//! (`crates/suspect-gpu/src/fsrfg/on_the_card.rs`, GPL-3.0-or-later).
use std::sync::Arc;

use super::super::dlssg;
use super::super::fsrfg;
use super::super::generate::{Copies, Inputs, Lie, tests as generated, turn as turns};
use super::super::testgpu::{Gpu, committed};
use super::*;

#[test]
fn the_words_say_whose_movements_are_corrected() {
    use Generator::*;
    let who = |word| [Dlss, Fsr, Xess].map(|who| Asked::of(word).corrects(who));
    assert_eq!((who("1"), who("all"), who(" On ")), ([false, true, false], [true; 3], [false, true, false]));
    assert_eq!([who(""), who("0"), who("off")], [[false; 3]; 3]);
}

#[test]
fn only_what_can_be_read_and_written_is_taken() {
    assert_eq!(writable(DXGI_FORMAT_R16G16_TYPELESS), Some(DXGI_FORMAT_R16G16_FLOAT));
    assert_eq!((writable(DXGI_FORMAT_R16G16B16A16_FLOAT), writable(DXGI_FORMAT_R16G16_UNORM)), (None, None));
    assert!(is_light(DXGI_FORMAT_R11G11B10_FLOAT) && !is_light(DXGI_FORMAT_R32_FLOAT));
    assert!(is_depth(DXGI_FORMAT_R32G8X24_TYPELESS) && !is_depth(DXGI_FORMAT_R16G16_FLOAT));
    assert_eq!((offset(0.25, -0.5), offset(f32::NAN, 0.1), offset(300.0, 0.0)), (0.75, 0.0, 0.0));
}

#[test]
fn light_is_compared_with_the_frame_before_and_no_other() {
    let said = Said { render: [1280, 720], ..generated::SAID_LARGE };
    let last = Last { render: said.render, jitter: [0.0; 2], view: Some(generated::view_at(0.0)) };
    let (near, far) = (generated::view_at(3.0), generated::view_at(60.0));
    assert!(last.goes_before(&said, Some(&near)) && last.goes_before(&said, None));
    assert!(!last.goes_before(&said, Some(&far)), "a cut");
    assert!(!last.goes_before(&Said { reset: true, ..said }, Some(&near)) && !last.goes_before(&Said { render: [1000, 562], ..said }, Some(&near)));
}

// ---- The scenes ----------------------------------------------------------------------------------------------------------------------------

/// The size scenes and the places in them are given in, and how large the pictures are: twice that, drawn at two thirds of it.
const W: u32 = 960;
const H: u32 = 540;
const SHOWN: [u32; 2] = [W * 2, H * 2];
const DRAWN: [u32; 2] = [1280, 720];
/// The engine's frames before the picture that is measured is made, and its time in frames.
const FRAMES: u32 = 13;
fn half_way() -> f32 {
    FRAMES as f32 - 1.5
}

fn half(v: f32) -> u16 {
    fsrfg::tests::half(v) as u16
}

/// What is left of the light in the shadow.
const DARK: f32 = 0.4;
/// The near plane of the depth given.
const NEAR: f32 = 0.1;

fn grain(x: i64, y: i64) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65535.0
}

fn noise(x: f32, y: f32) -> f32 {
    let at = |x: f32, y: f32| grain(x as i64, y as i64);
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(mix(at(i, j), at(i + 1.0, j), u), mix(at(i, j + 1.0), at(i + 1.0, j + 1.0), u), v)
}

/// The offset of the picture an upscaler asks of a frame, in render pixels (Halton 2, 3).
fn jitter(n: u32) -> [f32; 2] {
    let halton = |mut i: u32, base: u32| {
        let (mut f, mut r) = (1.0f32, 0.0f32);
        while i > 0 {
            f /= base as f32;
            r += f * (i % base) as f32;
            i /= base;
        }
        r - 0.5
    };
    [halton(n % 16 + 1, 2), halton(n % 16 + 1, 3)]
}

/// How the movement of the shadow is given.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Given {
    /// As the engine gives it: the ground's.
    Engine,
    /// The body's where the shadow came or went: what the passes do at their best.
    Edges,
    /// As the engine gives it, and then our passes over it.
    Found,
}

type Rect = [f32; 4];

fn inside(x: f32, y: f32, [left, top, right, bottom]: Rect) -> bool {
    x > left && x < right && y > top && y < bottom
}

/// A scene: times are in frames of the engine, places and moves in pixels of a picture of [`W`] by [`H`].
trait World: Sync {
    fn light(&self, n: f32, x: f32, y: f32) -> f32;
    /// The depth (reversed) and the move to the last frame, as the engine gives them.
    fn input(&self, n: f32, x: f32, y: f32) -> (f32, [f32; 2]);
    /// The move of what casts the shadow, where one came to or left that place of the ground since the last frame.
    fn caster(&self, n: f32, x: f32, y: f32) -> Option<[f32; 2]>;
    /// How much the light of a pixel changes by itself from frame to frame before the upscaler.
    fn grain(&self) -> f32 {
        0.0
    }
    /// What the light before the upscaler is multiplied by in a frame, as with a pre-exposure; the pictures shown are not.
    fn exposure(&self, _n: u32) -> f32 {
        1.0
    }
    /// The camera of a frame in the world: its place, and which way its right and its forward are.
    fn camera(&self, _n: f32) -> [[f32; 3]; 3] {
        STILL
    }
    /// The places that are measured.
    fn watched(&self) -> Vec<(&'static str, Rect)>;
}

/// A camera that does not move: what the engine's frames were given with up to 2.3.0 .
const STILL: [[f32; 3]; 3] = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];

/// A body before a flat ground, and its shadow.
#[derive(Clone, Copy)]
struct Flat {
    /// What the body and the ground move by in a frame, to the right.
    walk: f32,
    scroll: f32,
    /// How strong the ground's own pattern is.
    texture: f32,
    /// Slabs of two shades, this far apart.
    slabs: f32,
    /// The pixels over which the shadow's edge fades.
    soft: f32,
    grain: f32,
    /// The body has an arm that swings and whose light changes as it goes; or the ground mirrored in it.
    arm: bool,
    mirror: bool,
    /// The body's shadow is there.
    casts: bool,
    /// What the exposure before the upscaler goes up by in a frame.
    gain: f32,
}

const FLAT: Flat = Flat {
    walk: 0.0,
    scroll: 0.0,
    texture: 0.05,
    slabs: 0.0,
    soft: 0.0,
    grain: 0.0,
    arm: false,
    mirror: false,
    casts: true,
    gain: 1.0,
};
/// What the arm moves by in a frame against the body.
const SWING: f32 = 9.0;

impl Flat {
    fn body(&self, n: f32) -> Rect {
        let at = 380.0 + self.walk * n;
        [at, 120.0, at + 160.0, 260.0]
    }
    fn shadow(&self, n: f32) -> Rect {
        let at = 340.0 + self.walk * n;
        [at, 262.0, at + 240.0, 340.0]
    }
    fn arm_at(&self, n: f32) -> Option<Rect> {
        let at = self.body(n)[0] - 125.0 + SWING * n;
        self.arm.then_some([at, 150.0, at + 18.0, 240.0])
    }
    fn ground(&self, n: f32, x: f32, y: f32) -> f32 {
        let at = x - self.scroll * n + 4000.0;
        let slab = if ((at / 42.0).floor() + (y / 26.0).floor()) as i64 % 2 == 0 { 0.5 } else { -0.5 };
        let joint = if self.slabs > 0.0 && (at.rem_euclid(42.0) < 3.0 || y.rem_euclid(26.0) < 3.0) { -0.6 * self.slabs } else { 0.0 };
        let fine = self.texture * (noise(at / 5.0, y / 5.0) - 0.5);
        (0.55 + fine + 0.1 * (noise(at / 60.0, y / 60.0) - 0.5) + self.slabs * slab + joint).max(0.03)
    }
    /// How much of the light the shadow takes at a place, 0 to 1.
    fn shade(&self, n: f32, x: f32, y: f32) -> f32 {
        let [left, top, right, bottom] = self.shadow(n);
        let deep = (x - left).min(right - x).min(y - top).min(bottom - y);
        match (self.casts, self.soft) {
            (false, _) => 0.0,
            (_, 0.0) => f32::from(u8::from(deep > 0.0)),
            (_, soft) => (deep / soft + 0.5).clamp(0.0, 1.0),
        }
    }
}

impl World for Flat {
    fn light(&self, n: f32, x: f32, y: f32) -> f32 {
        if let Some(arm) = self.arm_at(n).filter(|arm| inside(x, y, *arm)) {
            return (0.12 + 0.3 * noise((x - arm[0] + 900.0) / 7.0, y / 7.0)) * (1.0 + 0.5 * (n * 2.1 + y / 23.0).sin());
        }
        if inside(x, y, self.body(n)) {
            let own = 0.15 + 0.5 * noise((x - self.walk * n + 4000.0) / 8.0, y / 8.0);
            return if self.mirror { 0.3 * own + 0.7 * self.ground(n, x, 520.0 - y) } else { own };
        }
        self.ground(n, x, y) * (1.0 - (1.0 - DARK) * self.shade(n, x, y))
    }
    fn input(&self, n: f32, x: f32, y: f32) -> (f32, [f32; 2]) {
        if self.arm_at(n).is_some_and(|arm| inside(x, y, arm)) {
            (0.0068, [-self.walk - SWING, 0.0])
        } else if inside(x, y, self.body(n)) {
            (0.0067, [-self.walk, 0.0])
        } else {
            (0.005, [-self.scroll, 0.0])
        }
    }
    fn caster(&self, n: f32, x: f32, y: f32) -> Option<[f32; 2]> {
        let on_ground = !inside(x, y, self.body(n)) && !self.arm_at(n).is_some_and(|arm| inside(x, y, arm));
        let changed = (self.shade(n, x, y) - self.shade(n - 1.0, x - self.scroll, y)).abs() > 0.02;
        (on_ground && changed).then_some([-self.walk, 0.0])
    }
    fn grain(&self) -> f32 {
        self.grain
    }
    fn exposure(&self, n: u32) -> f32 {
        if self.gain == 1.0 { 1.0 } else { 0.2 * self.gain.powi(n as i32) }
    }
    fn watched(&self) -> Vec<(&'static str, Rect)> {
        let ([bl, bt, br, bb], [sl, st, sr, sb]) = (self.body(half_way()), self.shadow(half_way()));
        let around = (self.scroll - self.walk).abs() / 2.0 + 6.0;
        let left = self.arm_at(half_way()).map_or(bl, |arm| arm[0] - 12.0);
        vec![
            ("shadow", [sl - around, st, sr + around, sb]),
            ("body", [left, bt, br, bb]),
            ("ground", [40.0, 380.0, 920.0, 520.0]),
        ]
    }
}

/// A drive: the camera follows a car along a road between two walls.
#[derive(Clone, Copy)]
struct Drive {
    /// Metres a frame, and radians the camera turns to the right in one.
    speed: f32,
    turn: f32,
    /// How bright the marks and joints of the road are against it.
    marks: f32,
    grain: f32,
    /// How high the camera is and how far off the car's back, in metres.
    eye: f32,
    car: f32,
    /// The shadow under the car, in metres on the road from the camera's place.
    under: Rect,
    /// The metres over which its edge fades.
    soft: f32,
    /// All of it lies in the shade of something else: no shadow of the car's own, and little light.
    shade: bool,
    /// White lines across the road, as at a crossing.
    lines: bool,
}

const DRIVE: Drive =
    Drive { speed: 0.55, turn: 0.0, marks: 0.45, grain: 0.0, eye: 1.6, car: 6.0, under: [-1.25, 5.5, 1.05, 10.4], soft: 0.0, shade: false, lines: false };
const DRIVE_TURNING: Drive = Drive { turn: 0.05, grain: 0.1, ..DRIVE };
/// As the game shows it with the sun high: the car's back is low in the picture and of its shadow a strip looks out from under
/// it, 19 pixels high, while the road there goes by 25 in a frame at 30 km/h and 75 at 90.
const DRIVE_NEAR: Drive = Drive { eye: 2.3, car: 4.7, under: [-0.95, 4.95, 0.9, 9.0], soft: 0.06, grain: 0.1, ..DRIVE };

const FOCAL: f32 = 620.0;
const HORIZON: f32 = 230.0;
const WALL: f32 = 6.5;
/// The car's back is as wide on either side, and goes from this height to that one.
const CAR_HALF: f32 = 0.95;
const CAR_LOW: f32 = 0.32;
const CAR_TOP: f32 = 1.45;

enum Hit {
    Car(f32, f32),
    Road(f32, f32),
    Wall(f32, f32, f32),
    Sky(f32),
}

impl Drive {
    /// What a pixel of frame `n` shows, in metres from the camera's place, along the road.
    fn hit(&self, n: f32, x: f32, y: f32) -> Hit {
        // The car turns with the camera; the road and the walls do not.
        let car = [(x - W as f32 / 2.0) * self.car / FOCAL, self.eye - (y - HORIZON) * self.car / FOCAL];
        if car[0].abs() < CAR_HALF && car[1] > CAR_LOW && car[1] < CAR_TOP {
            return Hit::Car(car[0], car[1]);
        }
        let (sin, cos) = (self.turn * (n - half_way())).sin_cos();
        let ahead = [(x - W as f32 / 2.0) / FOCAL, 1.0];
        let way = [ahead[0] * cos + sin, cos - ahead[0] * sin];
        let down = (y - HORIZON) / FOCAL;
        let road = if down > 1e-4 { self.eye / down } else { f32::MAX };
        let wall = if way[0].abs() > 1e-4 { WALL / way[0].abs() } else { f32::MAX };
        if road.min(wall) > 400.0 {
            Hit::Sky((x + self.turn * (n - half_way()) * FOCAL) / 90.0 + y / 40.0)
        } else if road <= wall {
            Hit::Road(way[0] * road, way[1] * road)
        } else {
            Hit::Wall(way[0].signum() * WALL, self.eye - down * wall, way[1] * wall)
        }
    }
    /// Where frame `n` shows a place that lies there from the camera's place, and how far off.
    fn seen(&self, n: f32, [x, up, ahead]: [f32; 3]) -> ([f32; 2], f32) {
        let (sin, cos) = (self.turn * (n - half_way())).sin_cos();
        let (side, far) = (x * cos - ahead * sin, x * sin + ahead * cos);
        ([W as f32 / 2.0 + side * FOCAL / far, HORIZON + (self.eye - up) * FOCAL / far], far)
    }
    /// How much of the light the shadow takes at a place of the road, 0 to 1.
    fn shaded(&self, n: f32, x: f32, ahead: f32) -> f32 {
        // The shadow goes with the car, which turns with the camera.
        let (sin, cos) = (self.turn * (n - half_way())).sin_cos();
        let ([left, near, right, far], x, ahead) = (self.under, x * cos - ahead * sin, x * sin + ahead * cos);
        let deep = (x - left).min(right - x).min(ahead - near).min(far - ahead);
        if self.soft == 0.0 { f32::from(u8::from(deep > 0.0)) } else { (deep / self.soft + 0.5).clamp(0.0, 1.0) }
    }
    fn road(&self, x: f32, z: f32) -> f32 {
        let line = (x.abs() - 1.9).abs() < 0.08 && z.rem_euclid(6.0) < 3.0 || (x.abs() - 5.6).abs() < 0.08;
        let joint = z.rem_euclid(4.0) < 0.1;
        let plain = 0.32 + 0.10 * (noise(x * 14.0 + 900.0, z * 14.0 + 900.0) - 0.5) + 0.08 * (noise(x * 1.3 + 90.0, z * 1.3 + 90.0) - 0.5);
        let across = self.lines && (z + 0.25 * x).rem_euclid(2.6) < 0.22;
        plain + if line || across { self.marks } else { 0.0 } - if joint { 0.3 * self.marks } else { 0.0 }
    }
}

impl World for Drive {
    fn light(&self, n: f32, x: f32, y: f32) -> f32 {
        let gone = self.speed * n;
        match self.hit(n, x, y) {
            Hit::Car(side, up) => {
                let lamp = side.abs() > 0.65 && (0.75..0.95).contains(&up);
                let glass = side.abs() < 0.75 && up > 1.05;
                let mirrored = 0.12 * noise(side * 6.0 + 50.0, gone * 0.9 + up * 5.0 + 50.0);
                if lamp { 0.85 } else if glass { 0.10 + 2.0 * mirrored } else { 0.42 + mirrored + 0.1 * (noise(side * 20.0 + 90.0, up * 20.0) - 0.5) }
            }
            Hit::Road(x, ahead) => {
                self.road(x, ahead + gone) * if self.shade { 0.3 } else { 1.0 - 0.75 * self.shaded(n, x, ahead) }
            }
            Hit::Wall(side, up, ahead) => {
                let z = ahead + gone;
                let post = z.rem_euclid(5.0) < 0.5;
                let bricks = 0.25 * (noise(z * 5.0 + 900.0, up * 9.0 + 90.0) - 0.5);
                if up > 4.0 { 0.75 } else if post { 0.18 } else { 0.5 + bricks + 0.04 * side.signum() }
            }
            Hit::Sky(at) => 0.8 + 0.1 * (noise(at + 90.0, at * 0.7 + 90.0) - 0.5),
        }
    }
    fn input(&self, n: f32, x: f32, y: f32) -> (f32, [f32; 2]) {
        let place = match self.hit(n, x, y) {
            Hit::Car(..) => return (NEAR / self.car, [0.0; 2]),
            Hit::Sky(_) => return (0.0, [self.turn * FOCAL, 0.0]),
            Hit::Road(x, ahead) => [x, 0.0, ahead],
            Hit::Wall(side, up, ahead) => [side, up, ahead],
        };
        let far = self.seen(n, place).1;
        let ([was_x, was_y], _) = self.seen(n - 1.0, [place[0], place[1], place[2] + self.speed]);
        (NEAR / far, [was_x - x, was_y - y])
    }
    fn caster(&self, n: f32, x: f32, y: f32) -> Option<[f32; 2]> {
        let Hit::Road(side, ahead) = self.hit(n, x, y) else { return None };
        if self.shade {
            return None;
        }
        ((self.shaded(n, side, ahead) - self.shaded(n - 1.0, side, ahead + self.speed)).abs() > 0.02).then_some([0.0; 2])
    }
    fn grain(&self) -> f32 {
        self.grain
    }
    fn camera(&self, n: f32) -> [[f32; 3]; 3] {
        let (sin, cos) = (self.turn * (n - half_way())).sin_cos();
        [[0.0, self.eye, self.speed * n], [cos, 0.0, -sin], [sin, 0.0, cos]]
    }
    fn watched(&self) -> Vec<(&'static str, Rect)> {
        let of = |far: f32, up: f32| HORIZON + (self.eye - up) * FOCAL / far;
        let (wide, car) = (CAR_HALF * FOCAL / self.car, self.car);
        let middle = W as f32 / 2.0;
        vec![
            ("shadow", [middle - 1.5 * wide, of(car, CAR_LOW), middle + 1.5 * wide, of(self.under[1] - 0.9, 0.0).min(H as f32)]),
            ("body", [middle - wide - 4.0, of(car, CAR_TOP) - 4.0, middle + wide + 4.0, of(car, CAR_LOW)]),
            ("beside the car", [middle - wide - 60.0, of(car, CAR_TOP), middle - wide, of(car, CAR_LOW)]),
            ("road", [120.0, 420.0, 840.0, 530.0]),
            ("walls", [0.0, 120.0, 260.0, 400.0]),
        ]
    }
}

/// `h` rows of `w` texels, drawn on some threads.
fn drawn<T: Copy + Default + Send>(w: u32, h: u32, texel: impl Fn(f32, f32) -> T + Sync) -> Vec<T> {
    let mut out = vec![T::default(); (w * h) as usize];
    std::thread::scope(|threads| {
        for (part, rows) in out.chunks_mut((w * h.div_ceil(6)) as usize).enumerate() {
            let texel = &texel;
            threads.spawn(move || {
                for (i, to) in rows.iter_mut().enumerate() {
                    let at = part as u32 * h.div_ceil(6) + i as u32 / w;
                    *to = texel((i as u32 % w) as f32 + 0.5, at as f32 + 0.5);
                }
            });
        }
    });
    out
}

/// What the engine gives of a frame.
struct Drawn {
    light: Vec<[u16; 4]>,
    depths: Vec<f32>,
    moves: Vec<[u16; 2]>,
}

fn painted(scene: &dyn World, given: Given, n: u32) -> Drawn {
    let ([w, h], at, [jx, jy], to_picture) = (DRAWN, n as f32, jitter(n), W as f32 / DRAWN[0] as f32);
    let place = |x: f32, y: f32| ((x - jx) * to_picture, (y - jy) * to_picture);
    let light = |x: f32, y: f32| {
        let own = 1.0 + scene.grain() * 2.0 * (grain(x as i64 + 7919 * i64::from(n), y as i64 + 104_729) - 0.5);
        let (x, y) = place(x, y);
        let v = half(scene.light(at, x, y).max(0.0) * own * scene.exposure(n));
        [v, v, v, half(1.0)]
    };
    Drawn {
        light: if given == Given::Found { drawn(w, h, light) } else { Vec::new() },
        depths: drawn(w, h, |x, y| {
            let (x, y) = place(x, y);
            scene.input(at, x, y).0
        }),
        moves: drawn(w, h, |x, y| {
            let (x, y) = place(x, y);
            let caster = (given == Given::Edges).then(|| scene.caster(at, x, y)).flatten();
            caster.unwrap_or_else(|| scene.input(at, x, y).1).map(|v| half(v / to_picture))
        }),
    }
}

fn bytes<T: Copy>(of: &[T]) -> &[u8] {
    // SAFETY: plain numbers without gaps, read as the bytes they are.
    unsafe { std::slice::from_raw_parts(of.as_ptr().cast(), size_of_val(of)) }
}

/// Every texel of a texture; its rows fill whole pitches.
fn fill(gpu: &Gpu, texture: &ID3D12Resource, format: DXGI_FORMAT, size: [u32; 2], texels: &[u8]) {
    let pitch = texels.len() as u32 / size[1];
    let (row, pitch) = (pitch as usize, pitch.next_multiple_of(256));
    let padded: Vec<u8> = texels.chunks_exact(row).flat_map(|r| r.iter().copied().chain(std::iter::repeat_n(0, pitch as usize - row))).collect();
    let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, padded.len() as u64, D3D12_RESOURCE_FLAG_NONE);
    gpu.write_buffer(&buffer, 0, &padded);
    // SAFETY: open lists; the texture lives.
    let turned = |from, to| gpu.run(|l| unsafe { turns(l, &[texture], from, to) });
    turned(Lie::Home, Lie::CopiedInto);
    gpu.copy_rows(texture, &buffer, format, size, pitch, true);
    turned(Lie::CopiedInto, Lie::Home);
}

/// The texels of a texture, of four bytes each.
fn read(gpu: &Gpu, texture: &ID3D12Resource, format: DXGI_FORMAT, size: [u32; 2]) -> Vec<u8> {
    let (row, pitch) = (size[0] as usize * 4, (size[0] * 4).next_multiple_of(256));
    let all = u64::from(pitch) * u64::from(size[1]);
    let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, all, D3D12_RESOURCE_FLAG_NONE);
    gpu.copy_rows(texture, &buffer, format, size, pitch, false);
    gpu.read_buffer(&buffer, 0, all).chunks_exact(pitch as usize).flat_map(|r| r[..row].to_vec()).collect()
}

const COLOUR: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;
const MOVES: DXGI_FORMAT = DXGI_FORMAT_R16G16_FLOAT;
const DEPTH: DXGI_FORMAT = DXGI_FORMAT_R32_FLOAT;

/// What the engine hands its upscaler, on the card.
struct Handed {
    color: ID3D12Resource,
    copies: Arc<Copies>,
}

impl Handed {
    fn new(gpu: &Gpu) -> Handed {
        let of = |format| texture(&gpu.device, DRAWN, format).unwrap();
        Handed { color: of(COLOUR), copies: Arc::new(Copies::for_tests(of(DEPTH), of(MOVES))) }
    }

    /// Frame `n` of a scene, its movements corrected if they are to be; the camera is that of the scene.
    fn frame(&self, gpu: &Gpu, scene: &dyn World, given: Given, n: u32) -> Inputs {
        let drawn = painted(scene, given, n);
        fill(gpu, &self.copies.depth, DEPTH, DRAWN, bytes(&drawn.depths));
        fill(gpu, &self.copies.vectors, MOVES, DRAWN, bytes(&drawn.moves));
        let said = Said { render: DRAWN, vectors_size: DRAWN, jitter: jitter(n), reset: n == 0, ..generated::SAID_LARGE };
        // (The world's third axis is turned round: the engine's cameras look down it.)
        let [at, right, forward] = scene.camera(n as f32).map(|[x, y, z]| [x, y, -z]);
        let view = generated::view_with([right, [0.0, 1.0, 0.0], forward.map(|v| -v), at], [NEAR, 5000.0], 2.0 * (H as f32 / 2.0 / FOCAL).atan(), W as f32 / H as f32);
        if given == Given::Found {
            fill(gpu, &self.color, COLOUR, DRAWN, bytes(&drawn.light));
            let of = Of { color: (&self.color, COLOUR), depth: &self.copies.depth, vectors: &self.copies.vectors, said: &said, view: Some(&view) };
            let mut corrected = false;
            gpu.run(|l| corrected = record(&gpu.device, l, &of));
            assert_eq!(corrected, n > 0, "frame {n}");
        }
        Inputs { copies: self.copies.clone(), moves: true, said, view: Some(view), consumed: Default::default() }
    }
}

/// Tests that share what is kept from frame to frame take turns.
static ALONE: Mutex<()> = Mutex::new(());

/// The share, in per cent, of the places whose shadow came or went that have the body's movement after the passes, and of the others whose movement is
/// not the engine's any more.
fn found(gpu: &Gpu, scene: &dyn World) -> [f32; 2] {
    let handed = Handed::new(gpu);
    let frames = 4;
    (0..frames).for_each(|n| _ = handed.frame(gpu, scene, Given::Found, n));
    let last = frames - 1;
    let got: Vec<[u16; 2]> = read(gpu, &handed.copies.vectors, MOVES, DRAWN).chunks_exact(4).map(|t| [u16::from_le_bytes([t[0], t[1]]), u16::from_le_bytes([t[2], t[3]])]).collect();
    let [engine, want] = [Given::Engine, Given::Edges].map(|given| painted(scene, given, last).moves);
    let (mut hit, mut of, mut wrong, mut others) = (0, 0, 0, 0);
    for ((got, engine), want) in got.iter().zip(&engine).zip(&want) {
        if engine != want {
            of += 1;
            hit += u32::from(got != engine);
        } else {
            others += 1;
            wrong += u32::from(got != engine);
        }
    }
    [100.0 * hit as f32 / of.max(1) as f32, 100.0 * wrong as f32 / others as f32]
}

#[test]
fn a_shadow_goes_with_what_casts_it_and_the_ground_does_not() {
    let Some(gpu) = Gpu::get() else { return };
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    rests();
    let slabs = Flat { texture: 0.2, slabs: 0.25, ..FLAT };
    let scenes: [(&str, Box<dyn World>, f32, f32); 5] = [
        ("a person followed over slabs", Box::new(Flat { scroll: -36.0, ..slabs }), 60.0, 3.0),
        ("one who passes", Box::new(Flat { walk: 24.0, ..FLAT }), 60.0, 3.0),
        ("a drive at 60 km/h", Box::new(Drive { speed: 0.66, ..DRIVE_NEAR }), 40.0, 3.0),
        ("the same in the shade", Box::new(Drive { speed: 0.66, lines: true, shade: true, ..DRIVE_NEAR }), 0.0, 1.0),
        ("no shadow", Box::new(Flat { scroll: -24.0, casts: false, grain: 0.15, ..slabs }), 0.0, 1.0),
    ];
    for (what, scene, least, most) in scenes {
        let [hit, wrong] = found(&gpu, scene.as_ref());
        println!("{what}: {hit:.1} % of the shadow's edges go with the body, {wrong:.2} % of the rest was changed");
        rests();
        assert!(hit >= least && wrong <= most, "{what}: {hit} {wrong}");
    }
    let said: Vec<_> = gpu.complaints().into_iter().filter(|s| !s.contains("only Barrier commands")).collect();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

// ---- What the generators make of it --------------------------------------------------------------------------------------------------------

/// The mean error to the true picture and the pixels, in per cent, that are off by more than a tenth of the white.
fn error(truth: &[u8], out: &[u8], place: Rect) -> (f32, f32) {
    let ([w, h], [left, top, right, bottom]) = (SHOWN, place.map(|v| v * 2.0));
    let (mut sum, mut bad, mut of) = (0.0, 0, 0);
    for y in top.max(0.0) as u32..(bottom as u32).min(h) {
        for x in left.max(0.0) as u32..(right as u32).min(w) {
            let at = (y * w + x) as usize;
            let by = truth[at].abs_diff(out[at]);
            sum += f32::from(by);
            bad += u32::from(by > 25);
            of += 1;
        }
    }
    (sum / of.max(1) as f32, 100.0 * bad as f32 / of.max(1) as f32)
}

fn shown(scene: &dyn World, n: f32) -> Vec<u8> {
    drawn(SHOWN[0], SHOWN[1], |x, y| (scene.light(n, x / 2.0, y / 2.0).clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// The picture between the engine's last two frames.
fn made(gpu: &Gpu, scene: &dyn World, given: Given, who: Generator) -> Vec<u8> {
    let format = DXGI_FORMAT_R8G8B8A8_UNORM;
    let of = |format| texture(&gpu.device, SHOWN, format).unwrap();
    let (picture, into, handed) = (of(format), [of(format)], Handed::new(gpu));
    let mut fsr = None;
    let mut dlss = None;
    let mut earlier = None;
    for n in 0..FRAMES {
        let gray: Vec<u32> = shown(scene, n as f32).iter().map(|v| u32::from(*v) * 0x01_0101 | 0xFF00_0000).collect();
        fill(gpu, &picture, format, SHOWN, bytes(&gray));
        let inputs = handed.frame(gpu, scene, given, n);
        let view = inputs.view.unwrap();
        let earlier = earlier.replace(view).unwrap_or(view);
        let work = dlssg::Work { picture: &picture, into: &into, inputs: &inputs, view: &view, earlier: &earlier, reset: n == 0, bright: false, field: None };
        let mut done = Err(String::new());
        if who == Generator::Fsr {
            let context = fsr.get_or_insert_with(|| fsrfg::Context::new(&gpu.device, fsrfg::For::of(SHOWN, format, &inputs.said, false)).expect("a context"));
            // SAFETY: an open list; all live until it has run.
            gpu.run(|l| done = unsafe { context.record(l, &work, 50.0) });
        } else {
            let feature = dlss.get_or_insert_with(|| {
                let mut feature = Err(String::new());
                gpu.run(|l| feature = dlssg::Feature::new(l, dlssg::For { size: SHOWN, format, render: DRAWN }));
                feature.expect("a feature")
            });
            let reads = [&picture, &inputs.copies.depth, &inputs.copies.vectors];
            // SAFETY: as above.
            gpu.run(|l| unsafe {
                turns(l, &reads, Lie::Home, Lie::Read);
                turns(l, &[&into[0]], Lie::Home, Lie::Written);
                done = feature.record(l, &work);
                turns(l, &[&into[0]], Lie::Written, Lie::Home);
                turns(l, &reads, Lie::Read, Lie::Home);
            });
        }
        done.expect("a picture");
    }
    read(gpu, &into[0], format, SHOWN).chunks_exact(4).map(|t| t[0]).collect()
}

/// Alone in its process. `PANDİK_TEST_GENERATOR`: `fsr` (with `LARP_FSR_PATH`) or `dlss` (with `LARP_STREAMLINE_DIR`, and what the card needs of
/// `unlock.rs`); `PANDİK_TEST_PICTURES`: a folder for them; `PANDİK_TEST_SCENES`: some of them, with commas.
#[test]
#[ignore = "needs a card and a generator's files"]
fn what_a_generator_makes_of_moving_shadows_and_a_drive() {
    let var = |name: &str| std::env::var(name).ok();
    let who = if var("PANDİK_TEST_GENERATOR").as_deref() == Some("dlss") { Generator::Dlss } else { Generator::Fsr };
    if who == Generator::Dlss {
        super::super::unlock::before_the_device();
    }
    let gpu = Gpu::get().expect("a card");
    if who == Generator::Fsr {
        super::super::fsr::install(&gpu.device);
        assert!(super::super::fsr::library().is_some(), "no library in LARP_FSR_PATH");
    }
    let slabs = Flat { texture: 0.2, slabs: 0.25, ..FLAT };
    let hard = Flat { soft: 14.0, grain: 0.15, ..slabs };
    let scenes: Vec<(&str, Box<dyn World>)> = vec![
        ("follow-slabs", Box::new(Flat { scroll: -36.0, ..slabs })),
        ("follow-slabs-soft-grain", Box::new(Flat { scroll: -36.0, ..hard })),
        ("pass-asphalt", Box::new(Flat { walk: 24.0, ..FLAT })),
        ("arm", Box::new(Flat { walk: 6.0, scroll: -8.0, arm: true, grain: 0.1, ..slabs })),
        ("mirror", Box::new(Flat { scroll: -24.0, mirror: true, grain: 0.1, ..slabs })),
        ("no-shadow", Box::new(Flat { scroll: -24.0, casts: false, grain: 0.15, ..slabs })),
        ("exposure-slabs", Box::new(Flat { scroll: -36.0, gain: 1.2, ..slabs })),
        ("drive-50", Box::new(DRIVE)),
        ("drive-100", Box::new(Drive { speed: 1.1, ..DRIVE })),
        ("drive-50-turn", Box::new(DRIVE_TURNING)),
        ("near-30", Box::new(Drive { speed: 0.33, ..DRIVE_NEAR })),
        ("near-60", Box::new(Drive { speed: 0.66, ..DRIVE_NEAR })),
        ("near-90", Box::new(Drive { speed: 1.0, ..DRIVE_NEAR })),
        ("lines-60", Box::new(Drive { speed: 0.66, lines: true, ..DRIVE_NEAR })),
        ("shade-60", Box::new(Drive { speed: 0.66, lines: true, shade: true, ..DRIVE_NEAR })),
        ("near-60-turn", Box::new(Drive { speed: 0.66, turn: 0.03, ..DRIVE_NEAR })),
    ];
    if who == Generator::Dlss {
        println!("{:?}", super::super::dlss::prepare(&gpu.device, &super::super::nvidia_files::folders()));
    }
    println!("{who:?}. scene, movements: place: mean error of 255 to the true picture, % of its pixels off by more than a tenth");
    let picked = var("PANDİK_TEST_SCENES");
    for (what, scene) in scenes.iter().filter(|(what, _)| picked.as_ref().is_none_or(|p| p.split(',').any(|one| one.trim() == *what))) {
        let truth = shown(scene.as_ref(), half_way());
        let keep = |name: &str, out: &[u8]| {
            if let Some(folder) = var("PANDİK_TEST_PICTURES") {
                let mut file = format!("P5\n{} {}\n255\n", SHOWN[0], SHOWN[1]).into_bytes();
                file.extend(out);
                std::fs::write(std::path::Path::new(&folder).join(format!("{what}-{name}.pgm")), file).unwrap();
            }
        };
        keep("true", &truth);
        for given in [Given::Engine, Given::Edges, Given::Found] {
            let out = made(&gpu, scene.as_ref(), given, who);
            rests();
            let places: Vec<String> = (scene.watched().into_iter())
                .map(|(place, rect)| {
                    let (mean, bad) = error(&truth, &out, rect);
                    format!("{place} {mean:.1} ({bad:.1} %)")
                })
                .collect();
            println!("{what}, {given:?}: {}", places.join(", "));
            keep(&format!("{given:?}"), &out);
        }
    }
}

/// The card's time for the passes in a frame that is driven, at what the engine draws.
#[test]
#[ignore = "measures the card's time"]
fn what_the_passes_cost() {
    let gpu = Gpu::get().expect("a card");
    let handed = Handed::new(&gpu);
    let mut heap: Option<ID3D12QueryHeap> = None;
    let desc = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: 2, NodeMask: 0 };
    // SAFETY: a plain creation.
    unsafe { gpu.device.CreateQueryHeap(&desc, &mut heap) }.expect("a heap for times");
    let (heap, back) = (heap.unwrap(), committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, 16, D3D12_RESOURCE_FLAG_NONE));
    // SAFETY: a plain question.
    let ticks = unsafe { gpu.queue.GetTimestampFrequency() }.expect("the card's clock") as f64;
    let frames: Vec<Inputs> = (0..2).map(|n| handed.frame(&gpu, &DRIVE_TURNING, Given::Found, n)).collect();
    // (Only the last ones count: a card that had nothing to do runs slowly for the first seconds.)
    let mut took: Vec<f64> = (0..6000)
        .map(|_| {
            let said = Said { reset: false, ..frames[1].said };
            let of = Of { color: (&handed.color, COLOUR), depth: &handed.copies.depth, vectors: &handed.copies.vectors, said: &said, view: frames[1].view.as_ref() };
            // SAFETY: an open list; all live until it has run.
            gpu.run(|l| unsafe {
                l.EndQuery(&heap, D3D12_QUERY_TYPE_TIMESTAMP, 0);
                assert!(record(&gpu.device, l, &of));
                l.EndQuery(&heap, D3D12_QUERY_TYPE_TIMESTAMP, 1);
                l.ResolveQueryData(&heap, D3D12_QUERY_TYPE_TIMESTAMP, 0, 2, &back, 0);
            });
            let at: Vec<u64> = gpu.read_buffer(&back, 0, 16).chunks_exact(8).map(|b| u64::from_le_bytes(b.try_into().unwrap())).collect();
            (at[1] - at[0]) as f64 * 1000.0 / ticks
        })
        .collect();
    took.drain(..5800);
    took.sort_by(f64::total_cmp);
    println!("{}x{}: {:.2} ms ({:.2} to {:.2})", DRAWN[0], DRAWN[1], took[100], took[0], took[199]);
    rests();
}
