//! Perspective, a false one, so that sizes, snapping and Play stay as they are.
//!
//! Everything keeps its real size and its place where its front stands on the floor. Only
//! what's behind that is drawn smaller, towards the eye.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::drawing::{Drawing, Object, ObjectId, Shape};
use crate::geom::{Pt, pt};
use crate::remote::CAMERA;

/// Whose eye it's seen from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Perspective {
    /// Without: depth isn't seen, as in a plan of a wall.
    #[default]
    Off,
    /// Someone who stands before the middle of the wall.
    Standing,
    /// Where the Wii Remote is, while it sees the sensor bar.
    Remote,
}

impl Perspective {
    /// The other one of off and on.
    pub fn toggled(self) -> Self {
        match self {
            Self::Off => Self::Standing,
            Self::Standing | Self::Remote => Self::Off,
        }
    }
}

/// How high the eyes of someone who stands are, and how far they are from the wall,
/// millimetres. From nearer, things at the sides look bent.
const HIGH: f64 = 1600.0;
const FAR: f64 = 5000.0;
/// The eye goes in steps of this, millimetres: each takes everything to be drawn anew, and
/// smaller ones can't be seen.
const STEP: f64 = 20.0;

/// Where it's seen from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    /// In the drawing.
    pub at: Pt,
    /// How far from the front of things.
    pub far: f64,
}

impl Eye {
    /// Someone who stands there.
    pub fn standing(x: f64) -> Self {
        Self {
            at: pt(x, -HIGH),
            far: FAR,
        }
        .in_steps()
    }

    /// Someone who stands before the middle `x`, moved as the remote is.
    pub fn held(x: f64, off: Held) -> Self {
        Self {
            at: pt(x, -HIGH) + off.aside,
            far: off.far,
        }
        .in_steps()
    }

    fn in_steps(self) -> Self {
        let step = |v: f64| (v / STEP).round() * STEP;
        Self {
            at: pt(step(self.at.x), step(self.at.y)),
            far: step(self.far),
        }
    }
}

/// Where the remote is, for someone who holds it straight ahead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    /// From straight before the sensor bar, right and down, millimetres.
    pub aside: Pt,
    pub far: f64,
}

impl Default for Held {
    fn default() -> Self {
        Self {
            aside: Pt::default(),
            far: FAR,
        }
    }
}

impl Held {
    /// From the bar's middle in the camera's view, and how far apart its two dots are there.
    pub fn seen(middle: Pt, apart: f64) -> Self {
        /// Between the bar's two lamps, millimetres.
        const BAR: f64 = 200.0;
        /// The camera sees this much from side to side, degrees.
        const SEES: f64 = 33.0;
        /// Nearer or farther than this nobody plays, and the picture would tear.
        const LEAST: f64 = 1000.0;
        const MOST: f64 = 8000.0;
        let steps = CAMERA[0] / 2.0 / (SEES / 2.0).to_radians().tan();
        let far = (BAR * steps / apart.max(1.0)).clamp(LEAST, MOST);
        // It sees the bar to the right when it's held to the left, and low when it's high.
        let off = (pt(CAMERA[0], CAMERA[1]) * 0.5 - middle) * (far / steps);
        Self {
            aside: pt(
                off.x.clamp(-MOST / 2.0, MOST / 2.0),
                (-off.y).clamp(-HIGH, HIGH * 0.7),
            ),
            far,
        }
    }

    /// Goes to `to` once it's far enough away to be seen: a hand is never still, and all is
    /// drawn anew each time the eye moves.
    pub fn go(&mut self, to: Self) {
        if self.aside.dist(to.aside).max((self.far - to.far).abs()) > STEP {
            *self = to;
        }
    }

    /// Goes towards `to`, as a hand trembles: `dt` seconds later.
    pub fn towards(&mut self, to: Self, dt: f64) {
        /// How quickly it follows, seconds.
        const FOLLOWS: f64 = 0.18;
        let part = 1.0 - (-dt.max(0.0) / FOLLOWS).exp();
        self.aside = self.aside.lerp(to.aside, part);
        self.far += (to.far - self.far) * part;
    }
}

/// A drawing as it's seen from somewhere, kept as long as things stay where they are.
#[derive(Debug, Default)]
pub struct Eyed {
    eye: Option<Eye>,
    of: HashMap<ObjectId, (Arc<Object>, Arc<Object>)>,
}

impl Eyed {
    /// The drawing as `eye` sees it.
    pub fn see(&mut self, drawing: &Drawing, eye: Option<Eye>) -> Drawing {
        if eye.is_none() {
            self.eye = None;
            self.of.clear();
            return drawing.clone();
        }
        let is_same = self.eye == eye;
        self.eye = eye;
        let was = std::mem::take(&mut self.of);
        let mut seen = drawing.clone();
        seen.replace_each(|o| {
            let kept = was
                .get(&o.id)
                .filter(|(of, _)| is_same && (Arc::ptr_eq(of, o) || of == o));
            let new = match kept {
                Some((_, seen)) => Arc::clone(seen),
                None => looked_at(o, eye)?,
            };
            self.of.insert(o.id, (Arc::clone(o), Arc::clone(&new)));
            Some(new)
        });
        seen
    }
}

/// An object as `eye` sees it; `None` for what's flat.
pub fn looked_at(o: &Arc<Object>, eye: Option<Eye>) -> Option<Arc<Object>> {
    let model = o.shape.model()?;
    let seen = model.clone().eyed(eye);
    if seen.is_eyed_as(model) {
        return None;
    }
    let mut new = Object::clone(o);
    new.shape = Shape::Model(seen);
    Some(Arc::new(new))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Bounds;
    use crate::mesh::View;
    use crate::model::{Kind, Model};

    fn table(x: f64) -> Model {
        Model::new(Kind::Table, View::Front, pt(x, 0.0), 0)
    }

    fn lines(model: &Model) -> Vec<Vec<Pt>> {
        Shape::Model(model.clone()).lines()
    }

    fn around(model: &Model) -> Bounds {
        Bounds::around(lines(model).into_iter().flatten()).unwrap()
    }

    #[test]
    fn the_front_stays_and_the_top_is_seen_from_above() {
        let plain = table(0.0);
        let seen = plain.clone().eyed(Some(Eye::standing(0.0)));
        assert_eq!(plain, seen, "it's the same table");
        assert_eq!(plain.frame(), seen.frame());
        let (a, b) = (around(&plain), around(&seen));
        assert!((a.max.y - b.max.y).abs() < 0.01, "it stands on the floor");
        assert!((a.min.x - b.min.x).abs() < 30.0 && (a.max.x - b.max.x).abs() < 30.0);
        assert!(b.min.y < a.min.y - 10.0, "its top shows: {a:?} {b:?}");
        assert!(b.min.y > -1600.0, "but not above the eye");
    }

    #[test]
    fn what_stands_aside_shows_the_side_towards_the_eye() {
        let left = around(&table(-3000.0).eyed(Some(Eye::standing(0.0))));
        let right = around(&table(3000.0).eyed(Some(Eye::standing(0.0))));
        let plain = around(&table(3000.0));
        assert!(right.min.x < plain.min.x - 10.0);
        assert!((right.max.x - plain.max.x).abs() < 60.0);
        assert!(
            (left.max.x + right.min.x).abs() < 0.01,
            "the same on both sides"
        );
    }

    #[test]
    fn everything_stands_on_the_floor() {
        for kind in Kind::ALL {
            let plain = Model::new(kind, View::Front, pt(1800.0, 0.0), 0);
            let seen = plain.clone().eyed(Some(Eye::standing(0.0)));
            let (a, b) = (around(&plain).max.y, around(&seen).max.y);
            // A movable wall's boards end 2 cm above the floor, and hide its wheels.
            let off = if kind == Kind::Wall { 21.0 } else { 15.0 };
            assert!((a - b).abs() < off, "{kind:?} at {b} and not {a}");
        }
    }

    #[test]
    fn from_above_and_without_an_eye_nothing_changes() {
        let above = Model::new(Kind::Table, View::Above, Pt::default(), 0);
        let eye = Some(Eye::standing(900.0));
        assert_eq!(lines(&above), lines(&above.clone().eyed(eye)));
        let there_and_back = table(0.0).eyed(eye).eyed(None);
        assert_eq!(lines(&table(0.0)), lines(&there_and_back));
    }

    #[test]
    fn only_what_moved_is_drawn_anew() {
        let style = crate::board::Board::default().style;
        let mut d = Drawing::default();
        let still = d.add(style, Shape::Model(table(0.0)));
        let other = d.add(style, Shape::Model(table(2000.0)));
        let (mut eyed, eye) = (Eyed::default(), Some(Eye::standing(500.0)));
        let first = eyed.see(&d, eye);
        d.repose(|o| (o.id == other).then(|| (Shape::Model(table(2050.0)), o.traits, None)));
        let second = eyed.see(&d, eye);
        let find = |d: &Drawing, id| Arc::clone(d.objects().iter().find(|o| o.id == id).unwrap());
        assert!(Arc::ptr_eq(&find(&first, still), &find(&second, still)));
        assert!(!Arc::ptr_eq(&find(&first, other), &find(&second, other)));
        assert_eq!(eyed.see(&d, None), d);
    }

    #[test]
    fn the_eye_goes_where_the_remote_goes() {
        let middle = pt(CAMERA[0], CAMERA[1]) * 0.5;
        let straight = Held::seen(middle, 100.0);
        assert!(straight.aside.len() < 1e-9);
        assert!((3000.0..4000.0).contains(&straight.far), "{straight:?}");
        assert!(Held::seen(middle, 200.0).far < straight.far);
        // Held to the left and higher, it sees the bar to the right and lower.
        let there = Held::seen(middle + pt(200.0, -100.0), 100.0);
        assert!(
            there.aside.x < -300.0 && there.aside.y < -100.0,
            "{there:?}"
        );
        for odd in [0.0, f64::MIN_POSITIVE, 1e9] {
            let held = Held::seen(pt(1e6, -1e6), odd);
            assert!(held.far >= 1000.0 && held.aside.is_within(1e4));
        }
        let mut held = Held::default();
        for _ in 0..200 {
            held.towards(there, 1.0 / 60.0);
        }
        assert!(held.aside.dist(there.aside) < 1.0);
        // A hand that's nearly still moves nothing; one that goes on does.
        let mut eye = held;
        for i in 0..100 {
            let aside = held.aside + pt(f64::from(i % 3) * 7.0, 0.0);
            eye.go(Held { aside, ..held });
        }
        assert_eq!(eye, held);
        let aside = held.aside + pt(60.0, 0.0);
        eye.go(Held { aside, ..held });
        assert_eq!(eye.aside, aside);
    }
}
