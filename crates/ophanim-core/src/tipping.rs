//! The room tips over as it's looked at from elsewhere: from the wall down to the floor, or
//! back up.
//!
//! The wall gets lower as the floor opens out before it. Halfway, where both are as
//! high, what's seen from the front becomes what's seen from above.

use crate::body::eased;
use crate::drawing::{Drawing, Shape};
use crate::geom::{Pt, pt};
use crate::view::View;

/// How long it takes, seconds: enough to see what goes where.
const TAKES: f64 = 0.8;

/// The view on its way.
#[derive(Debug, Clone, Copy)]
pub struct Tipping {
    from: View,
    to: View,
    /// Down to the floor.
    is_down: bool,
    since: f64,
}

impl Tipping {
    pub fn new(from: View, to: View, is_down: bool) -> Self {
        Self {
            from,
            to,
            is_down,
            since: 0.0,
        }
    }

    pub fn advance(&mut self, dt: f64) {
        self.since += dt.max(0.0);
    }

    /// Where it goes.
    pub fn to(&self) -> View {
        self.to
    }

    pub fn goes_to_plan(&self) -> bool {
        self.is_down
    }

    pub fn is_over(&self) -> bool {
        self.since >= TAKES
    }

    /// Whether the room is seen from above by now.
    pub fn is_plan(&self) -> bool {
        (self.part() >= 0.5) == self.is_down
    }

    fn part(&self) -> f64 {
        eased(self.since / TAKES)
    }

    /// How far the room is tipped, radians: a quarter turn is from above.
    fn angle(&self) -> f64 {
        let part = self.part();
        std::f64::consts::FRAC_PI_2 * if self.is_down { part } else { 1.0 - part }
    }

    /// The view now. The line where wall and floor meet goes straight from where it's on
    /// screen before to where it's after.
    pub fn view(&self) -> View {
        let (sin, cos) = self.angle().sin_cos();
        let line = pt(self.from.origin.x, 0.0);
        let [a, b] = [self.from, self.to].map(|v| v.to_screen(line));
        let (view, high) = if self.is_plan() {
            (self.to, sin)
        } else {
            (self.from, cos)
        };
        view.lowered(high, line, a.lerp(b, self.part()))
    }

    /// The drawing as it's seen on the way: from the front, what stands before the wall comes
    /// down with the floor under it.
    pub fn tipped(&self, drawing: &Drawing) -> Drawing {
        let mut tipped = drawing.clone();
        if !self.is_plan() {
            // The view makes it lower, so here it's as far as it would be on the floor.
            let by = self.angle().tan();
            tipped.repose(|o| {
                let model = o.shape.model()?;
                let down = pt(0.0, model.from_wall() * by);
                let shape = Shape::Model(model.map(|p: Pt| p + down));
                Some((shape, o.traits, o.paint.clone()))
            });
        }
        tipped
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use super::*;
    use crate::drawing::{Object, ObjectId};
    use crate::mesh::View as Way;
    use crate::start;

    #[test]
    fn each_thing_stands_on_the_same_spot_as_the_views_change() {
        let front = start::scene().versions.remove(0);
        let mut above = front.clone();
        above.aim(Way::Above);
        let from = View::default();
        let mut to = from;
        to.origin = pt(0.0, 1800.0);
        for is_down in [true, false] {
            let (from, to) = if is_down { (from, to) } else { (to, from) };
            let mut tipping = Tipping::new(from, to, is_down);
            let feet = |t: &Tipping| -> HashMap<ObjectId, Pt> {
                let drawing = t.tipped(if t.is_plan() { &above } else { &front });
                let view = t.view();
                let foot = |o: &Arc<Object>| {
                    let model = o.shape.model()?;
                    Some((o.id, view.to_screen(model.foot())))
                };
                drawing.objects().iter().filter_map(foot).collect()
            };
            assert_eq!(tipping.is_plan(), !is_down);
            let mut was = feet(&tipping);
            while !tipping.is_over() {
                tipping.advance(1.0 / 240.0);
                let now = feet(&tipping);
                assert_eq!(was.len(), now.len());
                for (id, a) in &was {
                    let b = &now[id];
                    assert!(a.dist(*b) < 15.0, "{a:?} {b:?}");
                }
                was = now;
            }
            assert_eq!(tipping.is_plan(), is_down);
            let end = tipping.view();
            let p = pt(300.0, 700.0);
            assert!(end.to_screen(p).dist(to.to_screen(p)) < 1e-6);
            assert!(end.to_world(end.to_screen(p)).dist(p) < 1e-6);
        }
    }
}
