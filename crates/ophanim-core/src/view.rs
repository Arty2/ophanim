//! Which part of the drawing is on screen, and how large.

use crate::geom::{Pt, pt};

/// Millimetres one pixel stands for until the size calibration exists: about what an 11 m
/// wide projection of 3782 pixels gives.
pub const UNCALIBRATED_MM_PER_PX: f64 = 3.0;

/// The least and most the view can zoom.
const ZOOM: std::ops::RangeInclusive<f64> = 0.02..=50.0;

/// The view: positions on screen are display pixels from the canvas's bottom-left corner,
/// y down, so what's on the canvas has a negative y.
///
/// The bottom edge is the floor until the view is moved, whatever the window's height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The drawing's point at the canvas's bottom-left corner.
    pub origin: Pt,
    /// 1 shows the calibrated size.
    zoom: f64,
}

impl Default for View {
    fn default() -> Self {
        Self {
            origin: Pt::default(),
            zoom: 1.0,
        }
    }
}

impl View {
    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    pub fn px_per_mm(&self) -> f64 {
        self.zoom / UNCALIBRATED_MM_PER_PX
    }

    /// A length on screen, in the drawing.
    pub fn to_mm(&self, px: f64) -> f64 {
        px / self.px_per_mm()
    }

    pub fn to_world(&self, screen: Pt) -> Pt {
        self.origin + screen * (1.0 / self.px_per_mm())
    }

    pub fn to_screen(&self, world: Pt) -> Pt {
        (world - self.origin) * self.px_per_mm()
    }

    /// Moves the picture by so many pixels.
    pub fn pan(&mut self, px: Pt) {
        self.origin = self.origin - px * (1.0 / self.px_per_mm());
    }

    /// Zooms by `factor`, keeping what's at `screen` where it is.
    pub fn zoom_at(&mut self, screen: Pt, factor: f64) {
        let fixed = self.to_world(screen);
        self.zoom = (self.zoom * factor).clamp(*ZOOM.start(), *ZOOM.end());
        self.origin = self.origin + (fixed - self.to_world(screen));
    }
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

    proptest! {
        #[test]
        fn zooming_keeps_the_point_under_the_pointer(
            x in 0.0..4000.0f64, y in 0.0..2000.0f64, factor in 0.1..10.0f64,
        ) {
            let mut v = View { origin: pt(-300.0, 120.0), ..View::default() };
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
}
