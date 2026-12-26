//! The size calibration: how large a display's pixels are in the real world, and where its
//! corners must go for the projection to be square.
//!
//! A large rectangle is projected. Its corners are dragged until it looks square, and then its
//! width, height and both diagonals are measured with a tape.

use serde::{Deserialize, Serialize};

use crate::geom::{Pt, pt};

/// Where the measured rectangle starts, as a part of the canvas from each edge.
pub const INSET: f64 = 0.05;
/// The part of the canvas it covers, across and down.
const COVERS: f64 = 1.0 - 2.0 * INSET;
/// The least a pixel's depth counts, so that what's far outside the canvas of a very skewed
/// projection stays in front.
const NEAREST: f64 = 0.05;
/// Pixels smaller or larger than this, millimetres, are a slip of the tape.
const PIXEL: std::ops::RangeInclusive<f64> = 0.01..=100.0;
/// How much the two directions may differ: more is a mistyped side.
const LEAST_ALIKE: f64 = 0.5;

/// A flat picture seen from an angle: takes four corners to any other four, and straight
/// lines to straight lines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Warp {
    there: [f64; 9],
    back: [f64; 9],
}

impl Default for Warp {
    fn default() -> Self {
        Self::stretch(1.0)
    }
}

impl Warp {
    /// Only makes everything `down` times as high.
    pub fn stretch(down: f64) -> Self {
        let scale = |k| [1.0, 0.0, 0.0, 0.0, k, 0.0, 0.0, 0.0, 1.0];
        Self {
            there: scale(down),
            back: scale(1.0 / down),
        }
    }

    /// Takes each corner of `from` to the same one of `to`. `None` if either isn't a
    /// four-sided shape with its corners in order.
    pub fn between(from: [Pt; 4], to: [Pt; 4]) -> Option<Self> {
        if !is_convex(&from) || !is_convex(&to) {
            return None;
        }
        let there = solve(from, to)?;
        let back = solve(to, from)?;
        Some(Self { there, back })
    }

    /// First `self`, then `next`.
    pub fn then(&self, next: &Self) -> Self {
        Self {
            there: times(&next.there, &self.there),
            back: times(&self.back, &next.back),
        }
    }

    pub fn apply(&self, p: Pt) -> Pt {
        through(&self.there, p)
    }

    pub fn undo(&self, p: Pt) -> Pt {
        through(&self.back, p)
    }

    /// Whether it bends nothing: right angles stay right.
    pub fn is_straight(&self) -> bool {
        [1, 3, 6, 7].iter().all(|i| self.there[*i] == 0.0)
    }
}

fn through(m: &[f64; 9], p: Pt) -> Pt {
    let w = (m[6] * p.x + m[7] * p.y + m[8]).max(NEAREST);
    pt(
        (m[0] * p.x + m[1] * p.y + m[2]) / w,
        (m[3] * p.x + m[4] * p.y + m[5]) / w,
    )
}

fn times(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    std::array::from_fn(|i| (0..3).map(|k| a[i / 3 * 3 + k] * b[k * 3 + i % 3]).sum())
}

fn is_convex(corners: &[Pt; 4]) -> bool {
    let turn = |i: usize| {
        let [a, b, c] = [0, 1, 2].map(|k| corners[(i + k) % 4]);
        let (u, v) = (b - a, c - b);
        // Of the sides' lengths, so that nearly flat corners don't count.
        (u.x * v.y - u.y * v.x) / (u.len() * v.len())
    };
    let turns = [0, 1, 2, 3].map(turn);
    turns.iter().all(|t| *t > 0.01) || turns.iter().all(|t| *t < -0.01)
}

/// The eight unknowns of the map from `from` to `to`, by elimination.
#[expect(
    clippy::needless_range_loop,
    reason = "rows and columns are read across each other"
)]
fn solve(from: [Pt; 4], to: [Pt; 4]) -> Option<[f64; 9]> {
    let mut m = [[0.0; 9]; 8];
    for i in 0..4 {
        let (p, q) = (from[i], to[i]);
        m[2 * i] = [p.x, p.y, 1.0, 0.0, 0.0, 0.0, -p.x * q.x, -p.y * q.x, q.x];
        m[2 * i + 1] = [0.0, 0.0, 0.0, p.x, p.y, 1.0, -p.x * q.y, -p.y * q.y, q.y];
    }
    for col in 0..8 {
        let best = (col..8).max_by(|a, b| m[*a][col].abs().total_cmp(&m[*b][col].abs()))?;
        if m[best][col].abs() < 1e-12 {
            return None;
        }
        m.swap(col, best);
        for row in 0..8 {
            if row != col {
                let k = m[row][col] / m[col][col];
                for i in col..9 {
                    m[row][i] -= k * m[col][i];
                }
            }
        }
    }
    let mut h = [1.0; 9];
    for i in 0..8 {
        h[i] = m[i][8] / m[i][i];
    }
    h.iter().all(|v| v.is_finite()).then_some(h)
}

/// What the tape said, millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Measured {
    pub width: f64,
    pub height: f64,
    /// From the top left to the bottom right, and from the bottom left to the top right.
    pub diagonals: Option<[f64; 2]>,
}

/// One display's calibration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Calibration {
    /// Which display, as [`crate::devices::Display::key`] names it.
    pub display: String,
    /// The display's resolution, pixels: another has pixels of another size. Zero if it isn't
    /// known.
    pub resolution: [u32; 2],
    /// The canvas it was made on, pixels.
    pub canvas: [u32; 2],
    /// Where the rectangle's corners were dragged to, as parts of the canvas from its top
    /// left: top left, top right, bottom right, bottom left.
    pub corners: [Pt; 4],
    pub measured: Measured,
}

/// The corners before any is dragged.
pub fn square_corners() -> [Pt; 4] {
    let far = 1.0 - INSET;
    [
        pt(INSET, INSET),
        pt(far, INSET),
        pt(far, far),
        pt(INSET, far),
    ]
}

/// How the canvas is bent to square up the projection: positions are pixels from its bottom
/// left. `None` if the corners make no sense.
pub fn squaring(corners: [Pt; 4], canvas: Pt) -> Option<Warp> {
    let at = |c: Pt| pt(c.x * canvas.x, (c.y - 1.0) * canvas.y);
    Warp::between(square_corners().map(at), corners.map(at))
}

impl Calibration {
    /// Millimetres in a pixel, across and down.
    pub fn mm_per_px(&self) -> Pt {
        let [w, h] = self.canvas.map(f64::from);
        pt(
            self.measured.width / (w * COVERS),
            self.measured.height / (h * COVERS),
        )
    }

    /// Whether it can be used. One from a file may say anything.
    pub fn is_valid(&self) -> bool {
        let mm = self.mm_per_px();
        let near = |c: &Pt| (-1.0..=2.0).contains(&c.x) && (-1.0..=2.0).contains(&c.y);
        PIXEL.contains(&mm.x)
            && PIXEL.contains(&mm.y)
            && (LEAST_ALIKE..=1.0 / LEAST_ALIKE).contains(&(mm.x / mm.y))
            && self.corners.iter().all(near)
            && self.warp(self.canvas).is_some()
    }

    /// How a canvas of this size is drawn so that a millimetre is as long across as down. The
    /// corners only count on the canvas they were dragged on: elsewhere it's the pixels alone.
    pub fn warp(&self, canvas: [u32; 2]) -> Option<Warp> {
        let mm = self.mm_per_px();
        let even = Warp::stretch(mm.x / mm.y);
        if !self.is_for(canvas) {
            return Some(even);
        }
        let [w, h] = canvas.map(f64::from);
        Some(even.then(&squaring(self.corners, pt(w, h))?))
    }

    /// Whether it was made on a canvas of this size.
    pub fn is_for(&self, canvas: [u32; 2]) -> bool {
        self.canvas
            .iter()
            .zip(canvas)
            .all(|(a, b)| a.abs_diff(b) <= 1)
    }
}

impl Measured {
    /// How far the diagonals are from those of a true rectangle with these sides, millimetres:
    /// what's left of a skewed projection.
    pub fn skew(&self) -> Option<f64> {
        let true_one = self.width.hypot(self.height);
        let [a, b] = self.diagonals?.map(|d| (d - true_one).abs());
        Some(a.max(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn a_warp_undoes_itself_and_keeps_lines_straight(
            bend in prop::collection::vec(-0.1..0.1f64, 8),
            x in 0.0..1.0f64, y in 0.0..1.0f64, t in 0.0..1.0f64,
        ) {
            let mut corners = square_corners();
            for (c, d) in corners.iter_mut().zip(bend.chunks(2)) {
                *c = *c + pt(d[0], d[1]);
            }
            let canvas = pt(3782.0, 1200.0);
            let warp = squaring(corners, canvas).unwrap();
            let p = pt(x * canvas.x, (y - 1.0) * canvas.y);
            prop_assert!(warp.undo(warp.apply(p)).dist(p) < 1e-6);
            let (a, b) = (pt(200.0, -100.0), pt(3000.0, -900.0));
            let on = warp.apply(a.lerp(b, t));
            let off = crate::geom::segment_distance(on, warp.apply(a), warp.apply(b));
            prop_assert!(off < 1e-6, "{off}");
        }
    }

    fn calibration() -> Calibration {
        Calibration {
            display: "a".to_owned(),
            resolution: [3782, 1200],
            canvas: [3782, 1200],
            corners: square_corners(),
            measured: Measured {
                width: 11_130.0 * COVERS,
                height: 3500.0 * COVERS,
                diagonals: None,
            },
        }
    }

    #[test]
    fn a_square_of_a_metre_is_as_many_millimetres_each_way() {
        let c = calibration();
        assert!(c.is_valid());
        let mm = c.mm_per_px();
        assert!((mm.x - 2.943).abs() < 0.001 && (mm.y - 2.917).abs() < 0.001);
        let warp = c.warp([3782, 1200]).unwrap();
        let metre = 1000.0 / mm.x;
        let corner = warp.apply(pt(metre, -metre));
        assert!((corner.x * mm.x - 1000.0).abs() < 1e-6);
        assert!((corner.y * mm.y + 1000.0).abs() < 1e-6);
    }

    #[test]
    fn corners_go_where_they_were_dragged_only_on_their_canvas() {
        let mut c = calibration();
        c.corners[0] = pt(0.08, 0.02);
        let even = c.mm_per_px().x / c.mm_per_px().y;
        let from = pt(INSET * 3782.0, -(1.0 - INSET) * 1200.0 / even);
        let to = c.warp([3782, 1200]).unwrap().apply(from);
        assert!(to.dist(pt(0.08 * 3782.0, -0.98 * 1200.0)) < 1e-6, "{to:?}");
        assert!(c.warp([1280, 800]).unwrap().is_straight());
    }

    #[test]
    fn slips_are_refused() {
        let mut crossed = calibration();
        crossed.corners.swap(0, 1);
        let mut short = calibration();
        short.measured.width = 100.0;
        let mut odd = calibration();
        odd.measured.height = f64::NAN;
        for bad in [crossed, short, odd] {
            assert!(!bad.is_valid(), "{bad:?}");
        }
        let skewed = Measured {
            width: 3000.0,
            height: 4000.0,
            diagonals: Some([5010.0, 4970.0]),
        };
        assert_eq!(skewed.skew(), Some(30.0));
    }
}
