//! The size calibration: how large a display's pixels are in the real world, and where its
//! corners must go for the projection to be square.
//!
//! A large grid is projected. Its corners are dragged until it's square, and then a bar is made
//! longer or shorter until a tape says it's as long as is written beside it.

use serde::{Deserialize, Serialize};

use crate::geom::{Pt, pt};

/// Where the measured rectangle starts, as a part of the canvas from each edge.
pub const INSET: f64 = 0.05;
/// The least a pixel's depth counts, so that what's far outside the canvas of a very skewed
/// projection stays in front.
const NEAREST: f64 = 0.05;
/// Pixels smaller or larger than this, millimetres, are a slip of the tape.
const PIXEL: std::ops::RangeInclusive<f64> = 0.01..=100.0;

/// A flat picture seen from an angle: takes four corners to any other four, and straight
/// lines to straight lines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Warp {
    there: [f64; 9],
    back: [f64; 9],
}

impl Default for Warp {
    fn default() -> Self {
        let same = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        Self {
            there: same,
            back: same,
        }
    }
}

impl Warp {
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

    /// Makes what's drawn `k` times as high, from the line at zero.
    pub fn down_by(k: f64) -> Self {
        let scaled = |k: f64| [1.0, 0.0, 0.0, 0.0, k, 0.0, 0.0, 0.0, 1.0];
        Self {
            there: scaled(k),
            back: scaled(1.0 / k),
        }
    }

    /// Moves everything by so much.
    fn moved_by(by: Pt) -> Self {
        let move_by = |by: Pt| [1.0, 0.0, by.x, 0.0, 1.0, by.y, 0.0, 0.0, 1.0];
        Self {
            there: move_by(by),
            back: move_by(by * -1.0),
        }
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

    /// What it does after `first`, both as matrices, row by row.
    pub fn times(&self, first: &[f64; 9]) -> [f64; 9] {
        times(&self.there, first)
    }

    /// Whether it bends nothing: right angles stay right, and a circle stays round.
    pub fn is_straight(&self) -> bool {
        let [across, down] = [self.there[0], self.there[4]];
        [1, 3, 6, 7].iter().all(|i| self.there[*i] == 0.0) && (across - down).abs() < 1e-9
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

/// One display's calibration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "Kept")]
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
    /// Millimetres in a pixel, across.
    pub mm: f64,
    /// Millimetres in a pixel down, where width and height were set apart; `None` where
    /// pixels are square.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mm_down: Option<f64>,
}

/// A calibration as it's in the file.
#[derive(Deserialize)]
struct Kept {
    display: String,
    resolution: [u32; 2],
    canvas: [u32; 2],
    corners: [Pt; 4],
    #[serde(default)]
    mm: f64,
    mm_down: Option<f64>,
    /// Up to 0.4.0-beta: how large the rectangle was, instead.
    measured: Option<Measured>,
}

#[derive(Deserialize)]
struct Measured {
    width: f64,
}

impl From<Kept> for Calibration {
    fn from(kept: Kept) -> Self {
        let across = f64::from(kept.canvas[0]) * (1.0 - 2.0 * INSET);
        Self {
            display: kept.display,
            resolution: kept.resolution,
            canvas: kept.canvas,
            corners: kept.corners,
            mm: kept.measured.map_or(kept.mm, |m| m.width / across),
            mm_down: kept.mm_down,
        }
    }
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

/// The canvas's own corners, as parts of it, in the order of [`square_corners`].
const WHOLE: [Pt; 4] = [pt(0.0, 0.0), pt(1.0, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)];

/// Where the canvas's own corners go when those of [`square_corners`] go to `corners`: these
/// are what's dragged. `None` if the corners make no sense.
pub fn handles(corners: [Pt; 4]) -> Option<[Pt; 4]> {
    let warp = Warp::between(square_corners(), corners)?;
    Some(WHOLE.map(|c| warp.apply(c)))
}

/// What [`Calibration::corners`] are once the canvas's own corners are dragged to `handles`.
/// `None` if the handles make no sense.
pub fn corners_for(handles: [Pt; 4]) -> Option<[Pt; 4]> {
    let warp = Warp::between(WHOLE, handles)?;
    Some(square_corners().map(|c| warp.apply(c)))
}

/// How the canvas is bent to square up the projection: positions are pixels from its bottom
/// left. `None` if the corners make no sense.
pub fn squaring(corners: [Pt; 4], canvas: Pt) -> Option<Warp> {
    let at = |c: Pt| pt(c.x * canvas.x, (c.y - 1.0) * canvas.y);
    Warp::between(square_corners().map(at), corners.map(at))
}

impl Calibration {
    /// Millimetres in a pixel down.
    pub fn down(&self) -> f64 {
        self.mm_down.unwrap_or(self.mm)
    }

    /// Whether it can be used. One from a file may say anything.
    pub fn is_valid(&self) -> bool {
        let near = |c: &Pt| (-1.0..=2.0).contains(&c.x) && (-1.0..=2.0).contains(&c.y);
        PIXEL.contains(&self.mm)
            && PIXEL.contains(&self.down())
            && self.corners.iter().all(near)
            && self.warp(self.canvas, Pt::default()).is_some()
    }

    /// How a canvas of this size is drawn so that a millimetre is as long across as down, with
    /// its bottom left corner `at` so many pixels from the display's.
    ///
    /// What's drawn has square pixels, as wide as the display's are: where those aren't
    /// square it's squashed or stretched from the bottom. The corners bend all of the
    /// display, so a window shows its part of that, and things are as large in it as in full
    /// screen. Those dragged on only a part of the display only count on a canvas as large.
    pub fn warp(&self, canvas: [u32; 2], at: Pt) -> Option<Warp> {
        let squash = Warp::down_by(self.mm / self.down());
        let is_whole = is_alike(self.canvas, self.resolution);
        if !is_whole && !is_alike(self.canvas, canvas) {
            return Some(squash);
        }
        let [w, h] = self.canvas.map(f64::from);
        let all = squash.then(&squaring(self.corners, pt(w, h))?);
        if !is_whole || at == Pt::default() {
            return Some(all);
        }
        let into = Warp::moved_by(all.undo(at));
        Some(into.then(&all).then(&Warp::moved_by(at * -1.0)))
    }
}

/// Whether two canvases are as large, give or take a rounded pixel.
fn is_alike(a: [u32; 2], b: [u32; 2]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1)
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
            mm: 2.94,
            mm_down: None,
        }
    }

    #[test]
    fn a_square_of_a_metre_is_as_many_millimetres_each_way() {
        let c = calibration();
        assert!(c.is_valid());
        let warp = c.warp([3782, 1200], Pt::default()).unwrap();
        let metre = 1000.0 / c.mm;
        let corner = warp.apply(pt(metre, -metre));
        assert!((corner.x * c.mm - 1000.0).abs() < 1e-6);
        assert!((corner.y * c.mm + 1000.0).abs() < 1e-6);
    }

    #[test]
    fn a_metre_is_a_metre_each_way_where_pixels_are_not_square() {
        let mut c = calibration();
        c.mm_down = Some(2.5);
        assert!(c.is_valid());
        for canvas in [[3782, 1200], [1280, 800]] {
            let warp = c.warp(canvas, Pt::default()).unwrap();
            let metre = 1000.0 / c.mm;
            // Where it's drawn, pixels of the display.
            let at = warp.apply(pt(metre, -metre));
            assert!((at.x * c.mm - 1000.0).abs() < 1e-6, "{at:?}");
            assert!((at.y * c.down() + 1000.0).abs() < 1e-6, "{at:?}");
            assert!(!warp.is_straight());
        }
        let back: Calibration = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn one_from_an_earlier_version_still_holds() {
        let mut old = serde_json::to_value(calibration()).unwrap();
        let fields = old.as_object_mut().unwrap();
        fields.remove("mm");
        let measured = serde_json::json!({"width": 2.94 * 3782.0 * 0.9, "height": 3175.2});
        fields.insert("measured".to_owned(), measured);
        let read: Calibration = serde_json::from_value(old).unwrap();
        assert!(read.is_valid() && (read.mm - 2.94).abs() < 1e-9);
    }

    #[test]
    fn a_window_shows_its_part_of_the_squared_up_display() {
        let mut c = calibration();
        c.corners[0] = pt(0.08, 0.02);
        let from = pt(INSET * 3782.0, -(1.0 - INSET) * 1200.0);
        let whole = c.warp([3782, 1200], Pt::default()).unwrap();
        let to = whole.apply(from);
        assert!(to.dist(pt(0.08 * 3782.0, -0.98 * 1200.0)) < 1e-6, "{to:?}");
        // A window whose bottom left corner is there on the display.
        let at = pt(700.0, -150.0);
        let window = c.warp([1280, 800], at).unwrap();
        assert!(
            window.apply(Pt::default()).len() < 1e-6,
            "from its own corner"
        );
        // What's drawn there is on the wall what it would be in full screen, so as large.
        let start = whole.undo(at);
        for p in [pt(300.0, -100.0), pt(1200.0, -700.0)] {
            let on_display = at + window.apply(p);
            assert!(on_display.dist(whole.apply(start + p)) < 1e-6);
            assert!(window.undo(window.apply(p)).dist(p) < 1e-6);
        }
        // Corners dragged on a part of the display: nobody knows on which.
        c.canvas = [1000, 700];
        assert!(c.warp([1000, 700], at).is_some_and(|w| !w.is_straight()));
        assert!(c.warp([1280, 800], at).is_some_and(|w| w.is_straight()));
    }

    #[test]
    fn what_is_dragged_starts_at_the_canvas_s_corners_and_comes_back() {
        let start = handles(square_corners()).unwrap();
        for (at, whole) in start.iter().zip(WHOLE) {
            assert!(at.dist(whole) < 1e-9, "{at:?}");
        }
        let dragged = [pt(0.0, 0.0), pt(0.9, 0.1), pt(1.0, 1.0), pt(0.05, 0.97)];
        let back = handles(corners_for(dragged).unwrap()).unwrap();
        for (a, b) in back.iter().zip(dragged) {
            assert!(a.dist(b) < 1e-9, "{a:?} {b:?}");
        }
    }

    #[test]
    fn slips_are_refused() {
        let mut crossed = calibration();
        crossed.corners.swap(0, 1);
        let mut short = calibration();
        short.mm = 0.001;
        let mut odd = calibration();
        odd.mm = f64::NAN;
        let mut flat = calibration();
        flat.mm_down = Some(0.0);
        for bad in [crossed, short, odd, flat] {
            assert!(!bad.is_valid(), "{bad:?}");
        }
    }
}
