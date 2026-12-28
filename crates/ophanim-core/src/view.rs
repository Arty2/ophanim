//! Which part of the drawing is on screen, and how large.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::geom::{Pt, pt};
use crate::mesh::View as Side;

/// Millimetres one pixel stands for until the display is calibrated: about what an 11 m wide
/// projection of 3782 pixels gives.
pub const UNCALIBRATED_MM_PER_PX: f64 = 3.0;

/// The least and most the view can zoom.
const ZOOM: std::ops::RangeInclusive<f64> = 0.002..=50.0;

/// The largest and the smallest scale to slide to; any can be typed.
pub const SLID: std::ops::RangeInclusive<f64> = 1.0..=100.0;

/// The view: positions on screen are display pixels from the canvas's bottom-left corner,
/// y down, so what's on the canvas has a negative y.
///
/// The bottom edge is the floor until the view is moved, whatever the window's height, or
/// what's [raised](Self::raise) above it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The drawing's point at the canvas's bottom-left corner, or as far above it as the
    /// floor's raised.
    pub origin: Pt,
    /// How far the floor's above the bottom edge, pixels: the same at every scale.
    raised: f64,
    /// 1 shows the calibrated size.
    zoom: f64,
    /// Millimetres of the real world in a pixel.
    mm_per_px: f64,
    /// Quarter turns clockwise: a plan on the floor is seen from all sides.
    quarters: u8,
    /// How wide and how high the drawing is, of 1, while the room turns or tips over.
    wide: f64,
    high: f64,
    /// How far it's aside then, pixels.
    aside: Pt,
}

impl Default for View {
    fn default() -> Self {
        Self::new(UNCALIBRATED_MM_PER_PX)
    }
}

impl View {
    /// At real size, for a display with pixels this large.
    pub fn new(mm_per_px: f64) -> Self {
        Self {
            origin: Pt::default(),
            raised: 0.0,
            zoom: 1.0,
            mm_per_px,
            quarters: 0,
            wide: 1.0,
            high: 1.0,
            aside: Pt::default(),
        }
    }

    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    pub fn quarters(&self) -> u8 {
        self.quarters
    }

    /// Takes on another size of pixel, as after calibrating; the scale stays.
    pub fn set_mm_per_px(&mut self, mm_per_px: f64) {
        self.mm_per_px = mm_per_px;
    }

    /// Has the floor be so many millimetres of the real world above the bottom edge.
    pub fn raise(&mut self, mm: f64) {
        self.raised = mm / self.mm_per_px;
    }

    /// The same with the drawing only so `wide` and `high`, of 1, and `line`, a point in it, at
    /// `screen`.
    #[must_use]
    pub fn squeezed(mut self, [wide, high]: [f64; 2], line: Pt, screen: Pt) -> Self {
        /// Any less, and nothing could be found back.
        const LEAST: f64 = 1e-3;
        (self.wide, self.high) = (wide.max(LEAST), high.max(LEAST));
        self.aside = Pt::default();
        self.aside = screen - self.to_screen(line);
        self
    }

    pub fn px_per_mm(&self) -> f64 {
        self.zoom / self.mm_per_px
    }

    /// A length on screen, in the drawing.
    pub fn to_mm(&self, px: f64) -> f64 {
        px / self.px_per_mm()
    }

    pub fn to_world(&self, screen: Pt) -> Pt {
        let from = screen - self.aside + pt(0.0, self.raised);
        let off = quarter_turned(from, 4 - self.quarters) * (1.0 / self.px_per_mm());
        self.origin + pt(off.x / self.wide, off.y / self.high)
    }

    pub fn to_screen(&self, world: Pt) -> Pt {
        let off = world - self.origin;
        let from = quarter_turned(pt(off.x * self.wide, off.y * self.high), self.quarters);
        from * self.px_per_mm() - pt(0.0, self.raised) + self.aside
    }

    /// Moves the picture by so many pixels.
    pub fn pan(&mut self, px: Pt) {
        let by = quarter_turned(px, 4 - self.quarters);
        self.origin = self.origin - by * (1.0 / self.px_per_mm());
    }

    /// Zooms by `factor`, keeping what's at `screen` where it is.
    pub fn zoom_at(&mut self, screen: Pt, factor: f64) {
        self.set_zoom_at(screen, self.zoom * factor);
    }

    /// Shows the drawing at one to `scale`, keeping what's at `screen` where it is.
    pub fn set_scale_at(&mut self, screen: Pt, scale: f64) {
        self.set_zoom_at(screen, 1.0 / scale);
    }

    fn set_zoom_at(&mut self, screen: Pt, zoom: f64) {
        let fixed = self.to_world(screen);
        self.zoom = zoom.clamp(*ZOOM.start(), *ZOOM.end());
        self.origin = self.origin + (fixed - self.to_world(screen));
    }

    /// The way in the drawing that looks like `way` on the screen, without its scale.
    pub fn way(&self, way: Pt) -> Pt {
        quarter_turned(way, 4 - self.quarters)
    }

    /// Turns the picture a quarter clockwise about `screen`.
    pub fn turn_at(&mut self, screen: Pt) {
        let fixed = self.to_world(screen);
        self.quarters = (self.quarters + 1) % 4;
        self.origin = self.origin + (fixed - self.to_world(screen));
    }

    /// Has nothing be turned.
    pub fn unturn(&mut self) {
        self.quarters = 0;
    }

    /// The scale as written: `1:10`, or `2:1` when it's larger than real.
    pub fn scale_text(&self) -> String {
        written(self.scale())
    }

    /// How many times larger what's real is.
    pub fn scale(&self) -> f64 {
        1.0 / self.zoom
    }
}

/// Where each side of the room was looked at last, so that nothing done from one moves another.
/// The scale is the same for all.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cameras {
    kept: BTreeMap<Side, Place>,
    /// The side the room was looked at from last, for going back from above.
    level: Side,
}

/// Where a view is: all of it that isn't the scale.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Place {
    origin: Pt,
    quarters: u8,
}

impl Cameras {
    /// Keeps where `view` is on that side. From the front, left, back and right that's where to
    /// go back to.
    pub fn keep(&mut self, side: Side, view: &View) {
        let (origin, quarters) = (view.origin, view.quarters);
        self.kept.insert(side, Place { origin, quarters });
        if side.is_level() {
            self.level = side;
        }
    }

    /// Has `view` be where it was on that side; `false` if it never was there.
    pub fn go(&self, side: Side, view: &mut View) -> bool {
        let kept = self.kept.get(&side).filter(|p| p.is_valid());
        if let Some(place) = kept {
            (view.origin, view.quarters) = (place.origin, place.quarters);
        }
        kept.is_some()
    }

    /// Has that side be as if it was never looked from.
    pub fn forget(&mut self, side: Side) {
        self.kept.remove(&side);
    }

    /// The front, left, back or right, whichever was looked from last.
    pub fn level(&self) -> Side {
        if self.level.is_level() {
            self.level
        } else {
            Side::Front
        }
    }
}

impl Place {
    fn is_valid(&self) -> bool {
        self.origin.is_finite() && self.quarters < 4
    }
}

/// `p` turned by quarters clockwise about the origin, without rounding.
fn quarter_turned(p: Pt, quarters: u8) -> Pt {
    match quarters % 4 {
        0 => p,
        1 => pt(-p.y, p.x),
        2 => pt(-p.x, -p.y),
        _ => pt(p.y, -p.x),
    }
}

/// `1:10` for 10, and `2:1` for a half.
pub fn written(scale: f64) -> String {
    let trimmed = |n: f64| {
        let text = format!("{n:.1}");
        text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
    };
    if scale < 1.0 {
        format!("{}:1", trimmed(1.0 / scale))
    } else {
        format!("1:{}", trimmed(scale))
    }
}

/// The nearest scale that's usual on drawings, for one that's slid to.
pub fn round_scale(scale: f64) -> f64 {
    let step = match scale {
        s if s < 10.0 => 1.0,
        s if s < 50.0 => 5.0,
        _ => 10.0,
    };
    (scale / step).round() * step
}

/// A scale as typed: `1:25`, `1/25`, `25` or `2:1`.
pub fn parse_scale(text: &str) -> Option<f64> {
    let scale = parse_ratio(text)?;
    (1.0 / *ZOOM.end()..=1.0 / *ZOOM.start())
        .contains(&scale)
        .then_some(scale)
}

/// As [`parse_scale`], but any that's more than nothing.
pub(crate) fn parse_ratio(text: &str) -> Option<f64> {
    let number = |t: &str| t.trim().replace(',', ".").parse::<f64>().ok();
    let ratio = match text.split_once([':', '/']) {
        Some((a, b)) => number(b)? / number(a)?,
        None => number(text)?,
    };
    (ratio.is_finite() && ratio > 0.0).then_some(ratio)
}

/// The grid's spacing: 1, 2 or 5 times a power of ten millimetres, the smallest at least
/// `min_px` pixels apart.
pub fn grid_step(px_per_mm: f64, min_px: f64) -> f64 {
    let least = min_px / px_per_mm;
    let power = 10f64.powf(least.log10().floor());
    [1.0, 2.0, 5.0]
        .into_iter()
        .map(|k| k * power)
        .find(|s| *s >= least)
        .unwrap_or(10.0 * power)
}

/// The grid point nearest to `p`.
pub fn nearest_grid(p: Pt, step: f64) -> Pt {
    pt((p.x / step).round() * step, (p.y / step).round() * step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_scale_reads_back_and_slides_to_round_ones() {
        for scale in [0.5, 1.0, 2.0, 7.5, 25.0, 100.0] {
            assert_eq!(parse_scale(&written(scale)), Some(scale));
        }
        for (slid, to) in [
            (1.2, 1.0),
            (6.6, 7.0),
            (23.0, 25.0),
            (9.8, 10.0),
            (58.0, 60.0),
        ] {
            assert_eq!(round_scale(slid), to);
        }
    }

    #[test]
    fn going_round_leaves_the_front_as_it_was() {
        let mut cameras = Cameras::default();
        let mut view = View::new(2.9);
        view.pan(pt(-123.4, 56.7));
        let front = view;
        cameras.keep(Side::Front, &view);
        for side in Side::ALL.into_iter().filter(|s| *s != Side::Front) {
            cameras.go(side, &mut view);
            // Moved, turned and made larger there.
            view.pan(pt(37.1, -11.3));
            view.turn_at(pt(500.0, 300.0));
            cameras.keep(side, &view);
        }
        assert_eq!(cameras.level(), Side::Right);
        assert!(cameras.go(Side::Front, &mut view));
        assert_eq!(view, front, "to the last bit");
        // At another scale it keeps the point at its bottom left.
        cameras.go(Side::Left, &mut view);
        view.zoom_at(pt(200.0, 100.0), 3.0);
        cameras.go(Side::Front, &mut view);
        assert_eq!(view.to_world(Pt::default()), front.to_world(Pt::default()));
        // And after a restart.
        let text = serde_json::to_string(&cameras).unwrap();
        assert_eq!(serde_json::from_str::<Cameras>(&text).unwrap(), cameras);
        assert!(!Cameras::default().go(Side::Front, &mut view));
    }

    proptest! {
        #[test]
        fn zooming_keeps_the_point_under_the_pointer(
            x in 0.0..4000.0f64, y in 0.0..2000.0f64, factor in 0.1..10.0f64, turns in 0..4,
        ) {
            let mut v = View { origin: pt(-300.0, 120.0), ..View::new(2.9) };
            for _ in 0..turns {
                let before = v.to_world(pt(x, y));
                v.turn_at(pt(x, y));
                prop_assert!(v.to_world(pt(x, y)).dist(before) < 1e-6);
            }
            let before = v.to_world(pt(x, y));
            v.zoom_at(pt(x, y), factor);
            prop_assert!(v.to_world(pt(x, y)).dist(before) < 1e-6);
            prop_assert!(v.to_screen(before).dist(pt(x, y)) < 1e-6);
        }

        #[test]
        fn grid_dots_are_never_too_close_or_far(px_per_mm in 0.001..100.0f64) {
            let px = grid_step(px_per_mm, 24.0) * px_per_mm;
            prop_assert!((24.0 - 1e-6..=60.0 + 1e-6).contains(&px), "{px}");
        }
    }

    #[test]
    fn scales_are_typed_and_written() {
        for (text, scale) in [("1:25", 25.0), ("1/2", 2.0), ("10", 10.0), ("2:1", 0.5)] {
            assert_eq!(parse_scale(text), Some(scale), "{text}");
        }
        for text in ["", "0", "1:0", "0:1", "-5", "NaN", "1:99999", "a:b"] {
            assert_eq!(parse_scale(text), None, "{text}");
        }
        let mut v = View::default();
        v.set_scale_at(pt(0.0, 0.0), 25.0);
        assert_eq!(v.scale_text(), "1:25");
        v.set_scale_at(pt(0.0, 0.0), 0.5);
        assert_eq!(v.scale_text(), "2:1");
    }

    #[test]
    fn a_quarter_turn_puts_what_was_up_to_the_right() {
        let mut v = View::new(1.0);
        v.turn_at(pt(0.0, 0.0));
        assert_eq!(v.to_screen(pt(0.0, -10.0)), pt(10.0, 0.0));
    }

    #[test]
    fn a_raised_floor_stays_there_at_every_scale() {
        let mut view = View::new(2.0);
        view.raise(300.0);
        assert_eq!(view.to_screen(Pt::default()), pt(0.0, -150.0));
        view.set_scale_at(pt(0.0, -150.0), 10.0);
        assert_eq!(view.to_screen(Pt::default()), pt(0.0, -150.0));
        // Real millimetres on the wall, whatever a pixel is.
        view.set_mm_per_px(3.0);
        view.raise(300.0);
        assert_eq!(view.to_screen(Pt::default()), pt(0.0, -100.0));
        let p = pt(320.0, -80.0);
        assert!(view.to_screen(view.to_world(p)).dist(p) < 1e-9);
        view.zoom_at(p, 3.0);
        let there = view.to_world(p);
        view.turn_at(p);
        assert!(view.to_world(p).dist(there) < 1e-9);
    }
}
