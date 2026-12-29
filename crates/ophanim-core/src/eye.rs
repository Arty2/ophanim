//! Perspective. It's only how things look: sizes, snapping and Play stay as they are.
//!
//! In the flat one everything keeps its real size and its place where its front stands on the
//! floor, and only what's behind that is drawn smaller, towards an eye on the floor: so all of it
//! stays on the floor's line. In the receding one the whole room gets smaller towards its back.
//! From above, things stay where they are on the floor, and get larger the higher they reach.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::drawing::{Drawing, Object, ObjectId, Shape};
use crate::geom::{Pt, pt};
use crate::mesh::View;
use crate::remote::CAMERA;

/// How depth is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Perspective {
    /// Not at all, as in a plan of a wall.
    #[default]
    Off,
    /// In each thing by itself. Up to version 2 of the settings, this was also whose eye it is.
    #[serde(alias = "standing", alias = "remote")]
    Flat,
    /// In the whole room.
    Receding,
}

impl Perspective {
    /// The next one round.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Flat,
            Self::Flat => Self::Receding,
            Self::Receding => Self::Off,
        }
    }
}

/// How high the eyes of someone who stands are, and how far they are from the wall,
/// millimetres. From nearer, things at the sides look bent.
const HIGH: f64 = 1600.0;
const FAR: f64 = 5000.0;
/// How high over the floor the eye is, looking down: so far that only a little of a table's
/// height is seen.
const OVER: f64 = 12_000.0;
/// The eye goes in steps of this, millimetres: each takes everything to be drawn anew, and
/// smaller ones can't be seen.
const STEP: f64 = 20.0;

/// Where it's seen from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    /// In the drawing.
    pub at: Pt,
    /// How far from what's as large as it is.
    pub far: f64,
    /// How near that is in the room, for all of it; `None` for the front of each thing.
    pub plane: Option<f64>,
}

impl Eye {
    /// On the floor before the middle `x`, moved aside as whoever looks is.
    pub fn flat(x: f64, off: Held) -> Self {
        Self {
            at: pt(x + off.aside.x, 0.0),
            far: off.far,
            plane: None,
        }
        .in_steps()
    }

    /// As high as someone's who stands before a room with its front so near.
    pub fn receding(x: f64, off: Held, front: f64) -> Self {
        Self {
            at: pt(x, -HIGH) + off.aside,
            far: off.far,
            plane: Some(front),
        }
        .in_steps()
    }

    /// Over this place on the floor.
    pub fn over(at: Pt) -> Self {
        Self {
            at,
            far: OVER,
            plane: Some(0.0),
        }
        .in_steps()
    }

    /// So much farther away, up to where nothing is smaller for being farther.
    #[must_use]
    pub fn farther(self, part: f64) -> Self {
        let far = self.far / (1.0 - part.clamp(0.0, 1.0)).max(1e-3);
        Self { far, ..self }.in_steps()
    }

    /// How large something looks that's so near, of 1.
    pub fn shrinks(&self, near: f64) -> f64 {
        let Some(plane) = self.plane else {
            return 1.0;
        };
        // As in a model: nothing reaches the eye.
        self.far / (self.far + plane - near).max(self.far * 0.5)
    }

    /// This one if from there the whole room gets smaller towards its back.
    pub fn recedes(self, view: View) -> Option<Self> {
        (self.plane.is_some() && view.is_level()).then_some(self)
    }

    /// Where a place that's so near is seen, and back.
    pub fn sees(&self, p: Pt, near: f64) -> Pt {
        self.at + (p - self.at) * self.shrinks(near)
    }

    pub fn unsees(&self, p: Pt, near: f64) -> Pt {
        self.at + (p - self.at) * (1.0 / self.shrinks(near))
    }

    fn in_steps(self) -> Self {
        let step = |v: f64| (v / STEP).round() * STEP;
        Self {
            at: pt(step(self.at.x), step(self.at.y)),
            far: step(self.far),
            plane: self.plane,
        }
    }
}

/// How far the room goes from who looks, from its nearest to its farthest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Depth {
    pub near: f64,
    pub far: f64,
}

impl Depth {
    /// Of all that's in the room, and the wall behind it.
    pub fn of(drawing: &Drawing) -> Self {
        /// It grows and shrinks in such steps, so that little changes when something is moved.
        const STEP: f64 = 500.0;
        let view = drawing.view();
        let models = drawing.objects().iter().filter_map(|o| o.shape.model());
        let mut depth: Option<Self> = None;
        for m in models {
            let (near, far) = (m.nearest(), 2.0 * m.nearness() - m.nearest());
            let was = depth.unwrap_or(Self { near, far });
            depth = Some(Self {
                near: was.near.max(near),
                far: was.far.min(far),
            });
        }
        let mut depth = depth.unwrap_or(Self {
            near: 0.0,
            far: 0.0,
        });
        if matches!(view, View::Front | View::Back) {
            (depth.near, depth.far) = (depth.near.max(0.0), depth.far.min(0.0));
        }
        Self {
            near: (depth.near / STEP).ceil() * STEP,
            far: (depth.far / STEP).floor() * STEP,
        }
    }

    /// How bright something that's so near is without perspective, of 1.
    pub fn light(&self, near: f64) -> f64 {
        /// How much darker the farthest is.
        const DARKER: f64 = 0.58;
        let long = (self.near - self.far).max(1.0);
        let part = ((self.near - near) / long).clamp(0.0, 1.0);
        1.0 - DARKER * part * part
    }

    /// How near an object is: what's flat is on the wall.
    pub fn near_of(o: &Object, view: View) -> f64 {
        match o.shape.model() {
            Some(model) => model.nearness(),
            None => view.see([o.shape.bounds().center().x, 0.0, 0.0]).1,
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
    view: View,
    eye: Option<Eye>,
    of: HashMap<ObjectId, (Arc<Object>, Arc<Object>)>,
}

impl Eyed {
    /// The drawing as `eye` sees it. From the sides that nothing can be drawn on, what's flat is
    /// where it is on the wall.
    pub fn see(&mut self, drawing: &Drawing, eye: Option<Eye>) -> Drawing {
        let view = drawing.view();
        if self.view != view {
            *self = Self {
                view,
                ..Self::default()
            };
        }
        if eye.is_none() && view.is_drawn_on() {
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
                .filter(|(of, _)| is_same && (Arc::ptr_eq(of, o) || is_as(of, o)));
            let new = match kept {
                Some((_, seen)) => Arc::clone(seen),
                None if o.shape.model().is_none() => on_wall(o, view, eye)?,
                None => looked_at(o, eye)?,
            };
            self.of.insert(o.id, (Arc::clone(o), Arc::clone(&new)));
            Some(new)
        });
        seen
    }
}

/// Whether both are the same, seen from the same side.
fn is_as(a: &Object, b: &Object) -> bool {
    a == b && a.shape.view() == b.shape.view()
}

/// What's flat, as it's seen on the wall from there; `None` if that's as it is.
fn on_wall(o: &Arc<Object>, view: View, eye: Option<Eye>) -> Option<Arc<Object>> {
    let seen = o.shape.on_wall(view);
    let middle = o.shape.bounds().center();
    let k = eye.map_or(1.0, |eye| eye.shrinks(view.see([middle.x, 0.0, 0.0]).1));
    let is_far = k != 1.0 && view.is_level();
    if seen.is_none() && !is_far {
        return None;
    }
    let mut new = Object::clone(o);
    if let Some(shape) = seen {
        new.shape = shape;
        (new.traits.role, new.paint) = (None, None);
    }
    if let Some(eye) = eye.filter(|_| is_far) {
        let to = |p: Pt| eye.at + (p - eye.at) * k;
        (new.shape, new.paint) = (new.shape.map(to), new.painted(to));
    }
    Some(Arc::new(new))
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
    fn the_front_stays_and_all_of_it_is_on_the_floor() {
        let plain = table(0.0);
        let seen = plain.clone().eyed(Some(Eye::flat(0.0, Held::default())));
        assert_eq!(plain, seen, "it's the same table");
        assert_eq!(plain.frame(), seen.frame());
        let (a, b) = (around(&plain), around(&seen));
        assert!((a.max.y - b.max.y).abs() < 0.01, "it stands on the floor");
        assert!((a.min.x - b.min.x).abs() < 30.0 && (a.max.x - b.max.x).abs() < 30.0);
        assert!(
            (a.min.y - b.min.y).abs() < 0.01,
            "no top shows: {a:?} {b:?}"
        );
        // Its back legs are nearer to the eye's middle, on the same line.
        assert_ne!(lines(&plain), lines(&seen));
    }

    #[test]
    fn what_is_farther_in_the_room_is_smaller_and_higher() {
        let eye = Some(Eye::receding(0.0, Held::default(), 3000.0));
        let high = |kind, near: f64| {
            let model = Model::new(kind, View::Front, pt(500.0, 0.0), 0).put_from_wall(near);
            around(&model.eyed(eye))
        };
        for kind in [Kind::Person, Kind::Shelf, Kind::Monitor] {
            let (far, near) = (high(kind, 300.0), high(kind, 2500.0));
            assert!(far.height() < near.height() * 0.85, "{kind:?}");
            assert!(far.max.y < near.max.y - 50.0, "{kind:?}: {far:?} {near:?}");
        }
        // At the front of the room it's as large as it is.
        let flat = Model::new(Kind::Person, View::Front, pt(500.0, 0.0), 0);
        assert!((high(Kind::Person, 3000.0).height() - around(&flat).height()).abs() < 1e-6);
    }

    #[test]
    fn what_is_farther_is_darker() {
        let mut drawing = Drawing::default();
        let style = crate::board::Board::default().style;
        for near in [400.0, 2600.0] {
            drawing.add(style, Shape::Model(table(0.0).put_from_wall(near)));
        }
        let depth = Depth::of(&drawing);
        assert_eq!((depth.near, depth.far), (3000.0, 0.0));
        assert_eq!(depth.light(3000.0), 1.0);
        assert!(depth.light(2600.0) > 0.95 && depth.light(400.0) < 0.6);
        assert!((depth.light(-900.0) - 0.42).abs() < 1e-9);
        drawing.aim(View::Back);
        let back = Depth::of(&drawing);
        assert!(back.light(-400.0) > back.light(-2600.0));
    }

    #[test]
    fn what_is_on_the_wall_is_seen_from_every_side() {
        let mut drawing = Drawing::default();
        let style = crate::board::Board::default().style;
        let (a, b) = (pt(500.0, -900.0), pt(800.0, -1900.0));
        let id = drawing.add(style, Shape::Rect { a, b, turn: 0.0 });
        let mut from = |view, eye| {
            drawing.aim(view);
            let seen = Eyed::default().see(&drawing, eye);
            seen.get(id).unwrap().shape.bounds()
        };
        let front = from(View::Front, None);
        assert_eq!(from(View::Above, None), front, "on the floor");
        let back = from(View::Back, None);
        assert_eq!((back.min.x, back.max.x), (-800.0, -500.0));
        for view in [View::Left, View::Right] {
            let side = from(view, None);
            assert_eq!((side.width(), side.height()), (0.0, 1000.0), "{view:?}");
        }
        assert!(from(View::Isometric, None).width() < 300.0);
        let far = from(
            View::Front,
            Some(Eye::receding(0.0, Held::default(), 4000.0)),
        );
        assert!(far.width() < front.width() * 0.7 && far.max.x < front.max.x);
    }

    #[test]
    fn from_above_things_stay_on_their_spot_and_lean_away() {
        let at = pt(2500.0, 1000.0);
        let plain = Model::new(Kind::Table, View::Above, at, 0);
        let seen = plain.clone().eyed(Some(Eye::over(pt(0.0, 0.0))));
        assert_eq!(plain.frame(), seen.frame());
        let (a, b) = (around(&plain), around(&seen));
        // Its top leans away from the middle, and its legs show on the other side.
        assert!(
            b.max.x > a.max.x + 50.0 && b.max.x < a.max.x + 500.0,
            "{a:?} {b:?}"
        );
        assert!((a.min.x - b.min.x).abs() < 200.0);
    }

    #[test]
    fn what_stands_aside_shows_the_side_towards_the_eye() {
        let left = around(&table(-3000.0).eyed(Some(Eye::flat(0.0, Held::default()))));
        let right = around(&table(3000.0).eyed(Some(Eye::flat(0.0, Held::default()))));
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
            let seen = plain.clone().eyed(Some(Eye::flat(0.0, Held::default())));
            let (a, b) = (around(&plain).max.y, around(&seen).max.y);
            // A movable wall's boards end 2 cm above the floor, and hide its wheels.
            let off = if kind == Kind::Wall { 21.0 } else { 15.0 };
            assert!((a - b).abs() < off, "{kind:?} at {b} and not {a}");
        }
    }

    #[test]
    fn without_an_eye_nothing_changes() {
        let eye = Some(Eye::flat(900.0, Held::default()));
        let there_and_back = table(0.0).eyed(eye).eyed(None);
        assert_eq!(lines(&table(0.0)), lines(&there_and_back));
    }

    #[test]
    fn only_what_moved_is_drawn_anew() {
        let style = crate::board::Board::default().style;
        let mut d = Drawing::default();
        let still = d.add(style, Shape::Model(table(0.0)));
        let other = d.add(style, Shape::Model(table(2000.0)));
        let (mut eyed, eye) = (Eyed::default(), Some(Eye::flat(500.0, Held::default())));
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
