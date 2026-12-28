// SPDX-License-Identifier: GPL-3.0-or-later

//! What stands near the player stays there from one picture to the next.
//!
//! Once a frame the title takes the corners of its view, near and far, and draws with full detail what lies between them. It finds a
//! corner by undoing the product of three matrices of single precision. The near side is 5 cm away and the far one 10 km, which is
//! more than such numbers can tell apart: the far corners jump by hundreds of metres between two pictures of a camera that stands still,
//! and small things near the player are left out for a picture and are there again in the next.
//!
//! With this the far corner is worked out again from the same three matrices in double precision. The near one is the title's.
//!
//! Whose work this is: the place, its cause and the cure are of PengVIn (`cull_area.rs`), read in Coroq 1.5.1
//! (`hooks/near_detail.rs`) and SHADDER v12.0 (`near_far.rs`), all GPL-3.0-or-later. Written anew here.
//!
//! `LARP_NEAR_DETAIL=1`: the above; unset or 0: as the title has it.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The image these places were read in.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const SWITCH: &str = "LARP_NEAR_DETAIL";

/// The title's function for one corner: the view, the place on the screen, and where the near and the far point go.
const CORNER: usize = 0x55C_A220;
const CORNER_BYTES: [u8; 104] = [
    0x48, 0x81, 0xEC, 0x88, 0x00, 0x00, 0x00, 0xC5, 0x78, 0x29, 0x6C, 0x24, 0x70, 0xC5, 0x78, 0x29, 0x64, 0x24, 0x60, 0xC5, 0x78, 0x29, 0x5C, 0x24, 0x50, 0xC5,
    0x78, 0x29, 0x54, 0x24, 0x40, 0xC5, 0x78, 0x29, 0x4C, 0x24, 0x30, 0xC5, 0x78, 0x29, 0x44, 0x24, 0x20, 0xC5, 0xF8, 0x29, 0x7C, 0x24, 0x10, 0xC5, 0xF8, 0x29,
    0x34, 0x24, 0xC5, 0xF8, 0x28, 0xA9, 0x90, 0x00, 0x00, 0x00, 0xC4, 0xE2, 0x79, 0x18, 0x41, 0x44, 0xC5, 0x78, 0x28, 0x81, 0xB0, 0x00, 0x00, 0x00, 0xC4, 0x62,
    0x79, 0x18, 0x49, 0x4C, 0xC5, 0xF8, 0x28, 0xB1, 0x80, 0x00, 0x00, 0x00, 0xC4, 0xE2, 0x79, 0x18, 0x59, 0x40, 0xC5, 0xF8, 0x28, 0xB9, 0xA0, 0x00, 0x00, 0x00,
];
/// Its eight calls for this: four corners, on either way through the function that wants them.
const CALLS: [usize; 8] = [0xA1_C6C9, 0xA1_C6E6, 0xA1_C703, 0xA1_C720, 0xA1_C8AB, 0xA1_C8CD, 0xA1_C8EF, 0xA1_C914];

/// In the view: the world to the camera, that to the lens, and that to the screen.
const CAMERA: usize = 0x40;
const LENS: usize = 0x80;
const SCREEN: usize = 0x200;

type Corner = unsafe extern "system" fn(*const u8, f32, f32, *mut [f32; 4], *mut [f32; 4]);
/// Rows; a point is a row that stands before it.
type Matrix = [[f64; 4]; 4];

static BASE: AtomicUsize = AtomicUsize::new(0);

fn times(a: &Matrix, b: &Matrix) -> Matrix {
    a.map(|row| std::array::from_fn(|c| (0..4).map(|k| row[k] * b[k][c]).sum()))
}

/// The point `matrix` puts at `at`, divided by its last number. Nothing: there is none, or not one.
fn undone(matrix: &Matrix, at: [f64; 4]) -> Option<[f32; 4]> {
    // point * matrix = at, one equation to a column.
    let mut rows: [[f64; 5]; 4] = std::array::from_fn(|r| std::array::from_fn(|c| if c < 4 { matrix[c][r] } else { at[r] }));
    for k in 0..4 {
        let largest = (k..4).max_by(|&a, &b| rows[a][k].abs().total_cmp(&rows[b][k].abs()))?;
        rows.swap(k, largest);
        let lead = rows[k];
        for (r, row) in rows.iter_mut().enumerate() {
            if r != k {
                let share = row[k] / lead[k];
                row.iter_mut().zip(lead).for_each(|(v, l)| *v -= share * l);
            }
        }
    }
    let point: [f64; 4] = std::array::from_fn(|r| rows[r][4] / rows[r][r]);
    let point = point.map(|v| (v / point[3]) as f32);
    point.iter().all(|v| v.is_finite()).then_some(point)
}

unsafe extern "system" fn corner(view: *const u8, x: f32, y: f32, near: *mut [f32; 4], far: *mut [f32; 4]) {
    // SAFETY: the function these calls were of ([`place`]), with its caller's arguments; the view has the three matrices that function
    // reads, and `far` is where it has just written.
    unsafe {
        std::mem::transmute::<usize, Corner>(BASE.load(Relaxed) + CORNER)(view, x, y, near, far);
        let [camera, lens, screen] = [CAMERA, LENS, SCREEN].map(|at| view.add(at).cast::<[[f32; 4]; 4]>().read_unaligned().map(|row| row.map(f64::from)));
        if let Some(point) = undone(&times(&times(&camera, &lens), &screen), [x.into(), y.into(), 1.0, 1.0]) {
            far.write_unaligned(point);
        }
    }
}

/// The call at `at` as the title has it.
const fn call(at: usize) -> [u8; 5] {
    let far = ((CORNER - at - 5) as u32).to_le_bytes();
    [0xE8, far[0], far[1], far[2], far[3]]
}

/// # Safety
/// `base` is a mapped image that has these places, and nothing of it runs yet.
unsafe fn place(base: usize) -> Result<(), String> {
    // SAFETY: inside the image, by contract.
    let is = |rva: usize, bytes: &[u8]| unsafe { std::slice::from_raw_parts((base + rva) as *const u8, bytes.len()) } == bytes;
    if !is(CORNER, &CORNER_BYTES) {
        return Err(format!("title+{CORNER:#x} is not the code this was written for"));
    }
    if let Some(at) = CALLS.into_iter().find(|&at| !is(at, &call(at))) {
        return Err(format!("title+{at:#x} is not the call this was written for"));
    }
    BASE.store(base, Relaxed);
    for at in CALLS {
        // SAFETY: a direct call, just compared; ours takes what theirs takes.
        unsafe { crate::call_site(base + at, &call(at), corner as *const () as usize) }.map_err(|e| format!("title+{at:#x}: {e}"))?;
    }
    Ok(())
}

fn on(value: Option<&str>) -> bool {
    matches!(value.map(str::trim).map(str::to_ascii_lowercase).as_deref(), Some("1" | "on" | "true" | "yes"))
}

/// Puts this in the image at `base`, if it is asked for and it is the build it was written for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    if !on(std::env::var(SWITCH).ok().as_deref()) {
        return;
    }
    if !blake3_hex.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("near detail: not known for this build: as the title has it ({SWITCH})");
        return;
    }
    // SAFETY: the mapped image of the build, before any title thread runs.
    match unsafe { place(base) } {
        Ok(()) => tracing::info!("near detail: the far corners of what is drawn with full detail are worked out in double precision, so that small things nearby stay in the picture ({SWITCH})"),
        Err(why) => tracing::warn!("near detail: as the title has it: {why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: f64 = 416.0;
    const HIGH: f64 = 240.0;
    const CORNERS: [[f64; 2]; 4] = [[0.0, 0.0], [WIDE, 0.0], [WIDE, HIGH], [0.0, HIGH]];
    /// How wide and how high the lens sees, and the two numbers of its depth as the title has them.
    const SEES: [f64; 2] = [1.21875, 2.166667];
    const DEPTH: [f64; 2] = [-1.000005, -0.05000025];

    /// A camera at a place of the map, turned so far, with its picture moved by `shift`; every number as single as the title's.
    fn view(turn: f64, shift: f64) -> [Matrix; 3] {
        let (sin, cos) = turn.sin_cos();
        let axes = [[cos, sin, 0.0], [0.0, 0.0, 1.0], [sin, -cos, 0.0]];
        let eye = [-3805.496, -6096.476, 2592.557];
        let mut camera = [[0.0; 4]; 4];
        for (c, axis) in axes.iter().enumerate() {
            for r in 0..3 {
                camera[r][c] = axis[r];
            }
            camera[3][c] = -(0..3).map(|k| eye[k] * axis[k]).sum::<f64>();
        }
        camera[3][3] = 1.0;
        let lens = [[SEES[0], 0.0, 0.0, 0.0], [0.0, SEES[1], 0.0, 0.0], [shift, shift, DEPTH[0], -1.0], [0.0, 0.0, DEPTH[1], 0.0]];
        let screen = [[WIDE / 2.0, 0.0, 0.0, 0.0], [0.0, -HIGH / 2.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [WIDE / 2.0, HIGH / 2.0, 0.0, 1.0]];
        [camera, lens, screen].map(|m| m.map(|row| row.map(|v| f64::from(v as f32))))
    }

    fn all([camera, lens, screen]: &[Matrix; 3]) -> Matrix {
        times(&times(camera, lens), screen)
    }

    #[test]
    fn a_far_corner_is_where_the_lens_has_it() {
        for turn in [0.0, 0.7, 2.9] {
            let view = view(turn, 0.0);
            let depth = f64::from(DEPTH[1] as f32) / (1.0 + f64::from(DEPTH[0] as f32));
            for [x, y] in CORNERS {
                let point = undone(&all(&view), [x, y, 1.0, 1.0]).unwrap();
                let seen = times(&[point.map(f64::from); 4], &view[0])[0];
                let side = [2.0 * x / WIDE - 1.0, 1.0 - 2.0 * y / HIGH];
                for axis in 0..2 {
                    assert!((seen[axis] - side[axis] * depth.abs() / f64::from(SEES[axis] as f32)).abs() < 0.02, "{turn} {x} {y}: {seen:?}");
                }
                assert!((seen[2].abs() - depth.abs()).abs() < 0.02 && point[3] == 1.0, "{turn} {x} {y}: {seen:?}");
            }
        }
    }

    /// What this is for: the numbers of two pictures of a camera that stands still differ in their last digit alone.
    #[test]
    fn the_far_corners_stay_where_they_are() {
        for [x, y] in CORNERS {
            let still = undone(&all(&view(0.7, 0.0)), [x, y, 1.0, 1.0]).unwrap();
            for shift in [1e-7, -5e-7, 1e-6] {
                let moved = undone(&all(&view(0.7, shift)), [x, y, 1.0, 1.0]).unwrap();
                assert!((0..3).all(|k| (moved[k] - still[k]).abs() < 0.1), "{moved:?} and not {still:?}");
            }
        }
    }

    #[test]
    fn a_view_that_cannot_be_undone_keeps_the_titles_point() {
        let [camera, _, screen] = view(0.0, 0.0);
        assert_eq!(undone(&times(&times(&camera, &[[0.0; 4]; 4]), &screen), [0.0, 0.0, 1.0, 1.0]), None);
        assert_eq!(undone(&[[f64::NAN; 4]; 4], [0.0, 0.0, 1.0, 1.0]), None);
    }

    /// The title's own function is asked first, and its far point is the only thing that is written over.
    #[test]
    fn ours_stands_between_the_caller_and_the_titles_own() {
        unsafe extern "system" fn titles(_: *const u8, x: f32, y: f32, near: *mut [f32; 4], far: *mut [f32; 4]) {
            // SAFETY: the test's own arrays.
            unsafe { (*near, *far) = ([x, y, 7.0, 1.0], [9.0; 4]) };
        }
        let matrices = view(0.7, 0.0);
        let mut bytes = vec![0u8; SCREEN + 64];
        for (at, m) in [CAMERA, LENS, SCREEN].into_iter().zip(&matrices) {
            for (k, v) in m.iter().flatten().enumerate() {
                bytes[at + k * 4..][..4].copy_from_slice(&(*v as f32).to_le_bytes());
            }
        }
        BASE.store((titles as *const () as usize).wrapping_sub(CORNER), Relaxed);
        let (mut near, mut far) = ([0.0; 4], [0.0; 4]);
        // SAFETY: a view that has the three matrices, and two arrays of the test.
        unsafe { corner(bytes.as_ptr(), 416.0, 0.0, &mut near, &mut far) };
        assert_eq!(near, [416.0, 0.0, 7.0, 1.0]);
        assert_eq!(Some(far), undone(&all(&matrices), [416.0, 0.0, 1.0, 1.0]));
        bytes[LENS..LENS + 64].fill(0);
        // SAFETY: as above.
        unsafe { corner(bytes.as_ptr(), 0.0, 0.0, &mut near, &mut far) };
        assert_eq!(far, [9.0; 4], "the title's own");
    }

    #[test]
    fn only_a_clear_yes_turns_it_on() {
        assert_eq!([Some("1"), Some(" On "), Some("0"), Some(""), Some("2"), None].map(on), [true, true, false, false, false, false]);
    }
}
