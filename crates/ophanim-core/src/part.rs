//! Which part of a very large picture is drawn on its own: a plan of a house on a wall is
//! many times as large as a texture can be, and only what's in sight has to be sharp.

use crate::geom::{Bounds, Pt, pt};

/// How much is drawn beyond what's in sight on each side, of that: for moving it a little.
const ROOM: f64 = 0.25;
/// How much finer than needed one may be before it's drawn again, and how much coarser.
const FINER: f64 = 2.5;
const COARSER: f64 = 0.99;
/// What rounding may take off the edges, of the picture.
const ROUNDING: f64 = 1e-9;

/// A part of a picture, and the pixels it's drawn with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// Its place, as parts of the picture from its top left: 0 to 1.
    pub at: Bounds,
    pub size: [u32; 2],
}

/// The part of a picture that's within `window`: the picture fills `frame`, turned about its
/// middle by so many degrees. `None` if none is.
pub fn sight(frame: Bounds, turn: f64, mirrored: bool, window: Bounds) -> Option<Bounds> {
    let corners = window.corners().map(|p| {
        let p = p.turned(-turn, frame.center()) - frame.min;
        let u = p.x / frame.width();
        pt(if mirrored { 1.0 - u } else { u }, p.y / frame.height())
    });
    if !corners.iter().all(|p| p.is_finite()) {
        return None;
    }
    within(Bounds::around(corners)?)
}

/// What of `at` is on the picture.
fn within(at: Bounds) -> Option<Bounds> {
    let cut = |p: Pt| pt(p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0));
    let at = Bounds {
        min: cut(at.min),
        max: cut(at.max),
    };
    (at.width() > 0.0 && at.height() > 0.0).then_some(at)
}

/// What to draw for seeing the part `sight` of a picture that's `whole` pixels large, with no
/// side longer than `most`.
pub fn wanted(sight: Bounds, whole: Pt, most: u32) -> Part {
    let whole = whole * density(sight, whole, most);
    let most = f64::from(most);
    let room = |sight: f64, whole: f64| {
        let left = (most / whole - sight) / 2.0;
        (sight * ROOM).min(left).max(0.0)
    };
    let room = pt(room(sight.width(), whole.x), room(sight.height(), whole.y));
    let at = Bounds {
        min: sight.min - room,
        max: sight.max + room,
    };
    let at = within(at).unwrap_or(sight);
    let side = |part: f64, whole: f64| (part * whole).round().clamp(1.0, most) as u32;
    Part {
        at,
        size: [side(at.width(), whole.x), side(at.height(), whole.y)],
    }
}

/// The part of its full number of pixels that what's in sight can have.
fn density(sight: Bounds, whole: Pt, most: u32) -> f64 {
    let long = (sight.width() * whole.x).max(sight.height() * whole.y);
    (f64::from(most) / long).min(1.0)
}

impl Part {
    /// How fine it is, of what `whole` needs.
    fn fineness(&self, whole: Pt) -> f64 {
        let across = f64::from(self.size[0]) / (self.at.width() * whole.x);
        let down = f64::from(self.size[1]) / (self.at.height() * whole.y);
        // The longer side is rounded the least.
        if self.size[0] >= self.size[1] {
            across
        } else {
            down
        }
    }

    /// Whether it's worth showing at this size: one much too fine would only flicker.
    pub fn suits(&self, whole: Pt) -> bool {
        self.fineness(whole) <= FINER
    }

    /// Whether it's as good as another that would be [`wanted`] now.
    pub fn serves(&self, sight: Bounds, whole: Pt, most: u32) -> bool {
        let all = Bounds {
            min: self.at.min - pt(ROUNDING, ROUNDING),
            max: self.at.max + pt(ROUNDING, ROUNDING),
        };
        let needed = density(sight, whole, most);
        let fine = self.fineness(whole);
        all.contains(&sight) && fine >= needed * COARSER && self.suits(whole)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const MOST: u32 = 4096;

    fn bounds(x: f64, y: f64, w: f64, h: f64) -> Bounds {
        Bounds::of(pt(x, y), pt(x + w, y + h))
    }

    fn near(a: Bounds, b: Bounds) -> bool {
        a.min.dist(b.min) < 1e-9 && a.max.dist(b.max) < 1e-9
    }

    #[test]
    fn what_is_in_sight_follows_a_turn_and_a_flip() {
        let frame = bounds(0.0, 0.0, 400.0, 200.0);
        let window = bounds(0.0, 0.0, 100.0, 100.0);
        let sees = |turn, mirrored| sight(frame, turn, mirrored, window).unwrap();
        assert!(near(sees(0.0, false), bounds(0.0, 0.0, 0.25, 0.5)));
        assert!(near(sees(0.0, true), bounds(0.75, 0.0, 0.25, 0.5)));
        assert!(near(sees(180.0, false), bounds(0.75, 0.5, 0.25, 0.5)));
        let beside = bounds(500.0, 0.0, 100.0, 100.0);
        assert_eq!(sight(frame, 0.0, false, beside), None);
        let flat = bounds(0.0, 0.0, 0.0, 100.0);
        assert_eq!(sight(flat, 0.0, false, window), None);
    }

    proptest! {
        #[test]
        fn what_is_wanted_serves_and_is_never_too_large(
            x in 0.0..0.99, y in 0.0..0.99, w in 1e-4..1.0, h in 1e-4..1.0,
            wide in 4096.0..1e6, high in 4096.0..1e6,
        ) {
            let whole = pt(wide, high);
            let sight = within(bounds(x, y, w, h)).unwrap();
            // At least some pixels of it are seen.
            prop_assume!(sight.width() * wide > 200.0 && sight.height() * high > 200.0);
            let part = wanted(sight, whole, MOST);
            prop_assert!(part.size.iter().all(|s| (1..=MOST).contains(s)));
            prop_assert!(part.serves(sight, whole, MOST), "{part:?}");
        }
    }

    #[test]
    fn a_little_move_needs_no_new_part_and_a_large_one_does() {
        let whole = pt(20_000.0, 14_000.0);
        let sight = bounds(0.4, 0.4, 0.1, 0.1);
        let part = wanted(sight, whole, MOST);
        assert!(part.serves(bounds(0.41, 0.42, 0.1, 0.1), whole, MOST));
        assert!(!part.serves(bounds(0.5, 0.4, 0.1, 0.1), whole, MOST));
        // Nearer: too coarse. Farther: too fine even to show.
        assert!(!part.serves(bounds(0.43, 0.43, 0.05, 0.05), whole * 2.0, MOST));
        assert!(!part.suits(whole * 0.3));
    }
}
