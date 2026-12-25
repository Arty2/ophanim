//! The dial of tools and colors the puck opens into: where everything on it is, the
//! colors it offers, and the line widths it steps through.
//!
//! What's picked depends on the direction from the center, and on being nearer or farther
//! than [`COLORS_FROM`], so there's nothing small to hit, as hands shake.

use std::f64::consts::TAU;

use crate::drawing::Rgb;
use crate::geom::Pt;

/// Tools or commands around the dial. With ten, one pair is exactly left and right.
pub const SECTORS: usize = 10;
/// Quarters of the outer ring: white, two recent colors, the picker.
pub const COLORS: usize = 4;

// Distances from the center, in the dial's own units.
/// Nearer than this nothing is picked.
pub const HUB: f64 = 36.0;
/// Where tools end and colors begin.
pub const COLORS_FROM: f64 = 110.0;
/// The outer edge.
pub const EDGE: f64 = 146.0;
/// How far outside a click still counts as on the dial.
const REACH: f64 = 24.0;

/// Line widths, millimetres: a fine line on a desk to a thick one on a big wall.
const WIDTHS: [f64; 17] = [
    0.5, 1.0, 2.0, 3.0, 5.0, 7.0, 10.0, 15.0, 20.0, 30.0, 50.0, 70.0, 100.0, 150.0, 200.0, 300.0,
    500.0,
];

/// What the dial shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Tools,
    /// Files, grid and the rest.
    More,
    /// Every hue.
    Hues,
}

/// Something on the dial.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    /// Counted clockwise from the top.
    Sector(usize),
    /// Counted clockwise from the top.
    Color(usize),
    /// In degrees, clockwise from the top.
    Hue(f64),
}

/// What's at `v` from the center.
pub fn spot(page: Page, v: Pt) -> Option<Spot> {
    let far = v.dist(Pt::default());
    if !(HUB..=EDGE + REACH).contains(&far) {
        return None;
    }
    let turn = (v.x.atan2(-v.y) / TAU).rem_euclid(1.0);
    let part = |n: usize| ((turn * n as f64) as usize).min(n - 1);
    Some(match page {
        Page::Hues => Spot::Hue(turn * 360.0),
        Page::Tools if far >= COLORS_FROM => Spot::Color(part(COLORS)),
        Page::Tools | Page::More => Spot::Sector(part(SECTORS)),
    })
}

/// The colors a click away: white, always, and the last two others used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    recent: [Rgb; 2],
    /// Which of `recent` was used last.
    newest: usize,
}

impl Default for Palette {
    /// Red and yellow, bright on black (Carbon Red 50 and Yellow 30).
    fn default() -> Self {
        Self {
            recent: [Rgb([0xfa, 0x4d, 0x56]), Rgb([0xf1, 0xc2, 0x1b])],
            newest: 0,
        }
    }
}

impl Palette {
    /// The colors by quarter; the last quarter is the picker.
    pub fn colors(&self) -> [Rgb; COLORS - 1] {
        [Rgb::WHITE, self.recent[0], self.recent[1]]
    }

    /// Notes that `color` was used. A new one takes the place of the one used longest ago;
    /// the others stay where the hand has learned them.
    pub fn used(&mut self, color: Rgb) {
        if color == Rgb::WHITE {
            return;
        }
        if let Some(i) = self.recent.iter().position(|c| *c == color) {
            self.newest = i;
        } else {
            self.newest = 1 - self.newest;
            self.recent[self.newest] = color;
        }
    }
}

/// The picker's color at `degrees` around it: vivid, and light enough to show when projected.
pub fn hue(degrees: f64) -> Rgb {
    let channel = |offset: f64| {
        let k = (offset + degrees / 30.0).rem_euclid(12.0);
        let v = 0.65 - 0.35 * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (v * 255.0).round() as u8
    };
    Rgb([channel(0.0), channel(8.0), channel(4.0)])
}

/// The next line width up or down from `now`.
pub fn step_width(now: f64, thicker: bool) -> f64 {
    let next = if thicker {
        WIDTHS.iter().find(|w| **w > now)
    } else {
        WIDTHS.iter().rev().find(|w| **w < now)
    };
    next.copied().unwrap_or(now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    #[test]
    fn tools_are_picked_by_direction() {
        let tools = |x, y| spot(Page::Tools, pt(x, y));
        assert_eq!(tools(10.0, 10.0), None);
        // Sectors 2 and 7 are straight right and left.
        assert_eq!(tools(70.0, 0.0), Some(Spot::Sector(2)));
        assert_eq!(tools(70.0, 15.0), Some(Spot::Sector(2)));
        assert_eq!(tools(-70.0, 0.0), Some(Spot::Sector(7)));
        assert_eq!(tools(5.0, -70.0), Some(Spot::Sector(0)));
        assert_eq!(tools(-5.0, -70.0), Some(Spot::Sector(9)));
    }

    #[test]
    fn farther_out_are_the_colors() {
        for (x, y, i) in [
            (1.0, -1.0, 0),
            (1.0, 1.0, 1),
            (-1.0, 1.0, 2),
            (-1.0, -1.0, 3),
        ] {
            let v = pt(x * 95.0, y * 95.0);
            assert_eq!(spot(Page::Tools, v), Some(Spot::Color(i)));
            assert!(matches!(spot(Page::More, v), Some(Spot::Sector(_))));
        }
    }

    #[test]
    fn far_outside_is_on_nothing() {
        let v = pt(0.0, 200.0);
        for page in [Page::Tools, Page::More, Page::Hues] {
            assert_eq!(spot(page, v), None);
        }
    }

    #[test]
    fn white_stays_and_a_new_color_replaces_the_oldest() {
        let mut p = Palette::default();
        let [_, red, yellow] = p.colors();
        let (blue, green) = (hue(240.0), hue(120.0));
        p.used(Rgb::WHITE);
        p.used(red);
        p.used(blue);
        assert_eq!(p.colors(), [Rgb::WHITE, red, blue]);
        p.used(red);
        p.used(green);
        assert_eq!(p.colors(), [Rgb::WHITE, red, green]);
        assert!(!p.colors().contains(&yellow));
    }

    #[test]
    fn hues_start_red_and_go_round() {
        assert_eq!(hue(0.0), Rgb([255, 77, 77]));
        assert_eq!(hue(120.0), Rgb([77, 255, 77]));
        assert_eq!(hue(240.0), Rgb([77, 77, 255]));
        assert_eq!(hue(360.0), hue(0.0));
    }

    #[test]
    fn widths_step_and_stop_at_the_ends() {
        assert_eq!(step_width(10.0, true), 15.0);
        assert_eq!(step_width(10.0, false), 7.0);
        assert_eq!(step_width(12.0, false), 10.0);
        assert_eq!(step_width(500.0, true), 500.0);
        assert_eq!(step_width(0.5, false), 0.5);
    }
}
