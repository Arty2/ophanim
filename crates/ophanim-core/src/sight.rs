//! From which side the joints of someone, of an animal or of a tree are seen: one place in
//! the room for each, and so one drawing out of them from every side.
//!
//! Up the page here, as those are made: they're put down the page where they're drawn.

use crate::geom::{Pt, pt};
use crate::mesh::View;

/// How much larger things are drawn isometrically than they'd be seen from there: lengths
/// along the walls and upright are true.
const TRUE: f64 = 1.224_744_871_391_589;

/// A look at something from the side, or also from above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sight {
    /// How far it's turned for who looks, clockwise seen from above, degrees.
    turn: f64,
    turned: (f64, f64),
    /// How far down one looks at it.
    down: (f64, f64),
    /// How far what's seen lies back.
    tipped: (f64, f64),
    /// How much larger it's drawn than it's seen.
    scale: f64,
}

impl Sight {
    /// Level with it, while it's turned so far.
    pub(crate) fn level(turn: f64) -> Self {
        Self {
            turn,
            turned: turn.to_radians().sin_cos(),
            down: (0.0, 1.0),
            tipped: (0.0, 1.0),
            scale: 1.0,
        }
    }

    /// From one of the sides of the room, by how far it's turned for who looks from there.
    pub(crate) fn of(view: View, turn: f64) -> Self {
        let mut sight = Self::level(turn);
        if !view.is_level() {
            sight.down = view.down().to_radians().sin_cos();
        }
        if view == View::Isometric {
            sight.scale = TRUE;
        }
        sight
    }

    /// The same look at what's turned so much further.
    pub(crate) fn turned(self, by: f64) -> Self {
        Self {
            turn: self.turn + by,
            turned: (self.turn + by).to_radians().sin_cos(),
            ..self
        }
    }

    /// The same look at what lies back so far, degrees: at 90 what was up is behind it.
    pub(crate) fn tipped(self, by: f64) -> Self {
        Self {
            tipped: by.to_radians().sin_cos(),
            ..self
        }
    }

    pub(crate) fn turn(self) -> f64 {
        self.turn
    }

    pub(crate) fn is_level(self) -> bool {
        self.down.0 == 0.0
    }

    pub(crate) fn scale(self) -> f64 {
        self.scale
    }

    /// Where something is seen that's so far along its own x, up, and before it, as its front
    /// is; and how near that is.
    pub(crate) fn see(self, along: f64, up: f64, before: f64) -> (Pt, f64) {
        let ((sin, cos), (down, level)) = (self.turned, self.down);
        let (back, stands) = self.tipped;
        let (up, before) = (up * stands + before * back, before * stands - up * back);
        let near = along * sin + before * cos;
        (
            pt(along * cos - before * sin, up * level - near * down),
            near * level + up * down,
        )
    }

    /// As [`Self::see`], but only where.
    pub(crate) fn at(self, along: f64, up: f64, before: f64) -> Pt {
        self.see(along, up, before).0
    }

    /// How wide and how high something is seen that's a ball but for its height.
    pub(crate) fn round(self, wide: f64, high: f64) -> Pt {
        let (down, level) = self.down;
        pt(wide, (high * level).hypot(wide * down))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joints_are_where_the_room_has_them() {
        for view in View::ALL {
            for yaw in [0.0, 30.0, 135.0, 250.0] {
                let sight = Sight::of(view, yaw - view.round());
                let (sin, cos) = f64::to_radians(yaw).sin_cos();
                let [x, y, z] = [3.0, 5.0, 7.0];
                let (p, _) = view.see([x * cos - y * sin, x * sin + y * cos, z]);
                let is = sight.at(x, z, y) * sight.scale();
                assert!(
                    is.dist(pt(p.x, -p.y)) < 1e-9,
                    "{view:?} {yaw}: {is:?} {p:?}"
                );
            }
        }
    }
}
