//! A drawing: the objects on the canvas, back to front.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::dash::Dash;
use crate::geom::{Bounds, Pt, polyline_distance, pt};
use crate::picture::PictureId;
use crate::symbol::Symbol;

/// A color, red, green and blue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub const WHITE: Self = Self([255; 3]);
}

/// How an object's outline is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub color: Rgb,
    /// Line width, millimetres.
    pub width: f64,
    #[serde(default, skip_serializing_if = "Dash::is_solid")]
    pub dash: Dash,
}

/// Straight pieces an ellipse is drawn with: under half a pixel off on the largest
/// projection.
const ELLIPSE_SIDES: usize = 128;

/// How far from the origin anything may be, millimetres: a hundred kilometres. What's further
/// comes from a broken file, and drawing it could take forever.
pub const REACH: f64 = 1e8;

/// What an object is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// A freehand line through its points. One point is a dot.
    Stroke { points: Vec<Pt> },
    /// A straight line.
    Line { a: Pt, b: Pt },
    /// A rectangle between two opposite corners, upright but for its `turn` about its middle:
    /// degrees, clockwise.
    Rect {
        a: Pt,
        b: Pt,
        #[serde(default, skip_serializing_if = "is_upright")]
        turn: f64,
    },
    /// A circle or ellipse, filling the rectangle between two opposite corners, turned as one.
    Ellipse {
        a: Pt,
        b: Pt,
        #[serde(default, skip_serializing_if = "is_upright")]
        turn: f64,
    },
    /// Straight sides between corners, closed.
    Polygon { points: Vec<Pt> },
    /// A person, standing or at a desk, filling the rectangle between two opposite corners,
    /// turned as one.
    Symbol {
        symbol: Symbol,
        a: Pt,
        b: Pt,
        #[serde(default, skip_serializing_if = "is_upright")]
        turn: f64,
        /// Left and right swapped, before it's turned.
        #[serde(default, skip_serializing_if = "is_false")]
        mirrored: bool,
    },
    /// A picture filling the rectangle between two opposite corners, turned as one.
    Picture {
        picture: PictureId,
        a: Pt,
        b: Pt,
        #[serde(default, skip_serializing_if = "is_upright")]
        turn: f64,
        /// Left and right swapped, before it's turned.
        #[serde(default, skip_serializing_if = "is_false")]
        mirrored: bool,
        /// Dark is shown light and light dark: black lines can't be projected.
        #[serde(default)]
        inverted: bool,
    },
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_false(value: &bool) -> bool {
    !value
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_upright(turn: &f64) -> bool {
    *turn == 0.0
}

/// Names an object within its drawing. Never used again once its object is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ObjectId(pub u64);

/// One thing on the canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: ObjectId,
    pub style: Style,
    pub shape: Shape,
}

impl Shape {
    /// What's drawn, as lines through points. A closed one ends where it starts.
    pub fn lines(&self) -> Vec<Vec<Pt>> {
        let mut lines = self.upright_lines();
        let turn = self.turn();
        if turn != 0.0 {
            let middle = self.frame().center();
            for p in lines.iter_mut().flatten() {
                *p = p.turned(turn, middle);
            }
        }
        lines
    }

    fn upright_lines(&self) -> Vec<Vec<Pt>> {
        match self {
            Shape::Stroke { points } => vec![points.clone()],
            Shape::Line { a, b } => vec![vec![*a, *b]],
            Shape::Rect { a, b, .. } | Shape::Picture { a, b, .. } => {
                let [p, q, r, s] = Bounds::of(*a, *b).corners();
                vec![vec![p, q, r, s, p]]
            }
            Shape::Ellipse { a, b, .. } => {
                let b = Bounds::of(*a, *b);
                let (c, r) = (b.center(), pt(b.width() / 2.0, b.height() / 2.0));
                let at = |i: usize| {
                    let turn = i as f64 / ELLIPSE_SIDES as f64 * std::f64::consts::TAU;
                    pt(c.x + r.x * turn.cos(), c.y + r.y * turn.sin())
                };
                let mut line: Vec<Pt> = (0..ELLIPSE_SIDES).map(at).collect();
                line.push(line[0]);
                vec![line]
            }
            Shape::Polygon { points } => {
                vec![points.iter().chain(points.first()).copied().collect()]
            }
            Shape::Symbol {
                symbol,
                a,
                b,
                mirrored,
                ..
            } => {
                let frame = Bounds::of(*a, *b);
                let mut lines = symbol.lines(frame);
                if *mirrored {
                    for p in lines.iter_mut().flatten() {
                        p.x = frame.min.x + frame.max.x - p.x;
                    }
                }
                lines
            }
        }
    }

    /// Distance from `p` to the nearest line.
    pub fn distance(&self, p: Pt) -> f64 {
        self.lines()
            .iter()
            .map(|l| polyline_distance(p, l))
            .fold(f64::INFINITY, f64::min)
    }

    /// How far it's turned, degrees clockwise. Shapes made of points are never turned: their
    /// points are where they are.
    pub fn turn(&self) -> f64 {
        match self {
            Shape::Rect { turn, .. }
            | Shape::Ellipse { turn, .. }
            | Shape::Symbol { turn, .. }
            | Shape::Picture { turn, .. } => *turn,
            Shape::Stroke { .. } | Shape::Line { .. } | Shape::Polygon { .. } => 0.0,
        }
    }

    /// The upright rectangle around it, without its line's width.
    pub fn bounds(&self) -> Bounds {
        if self.turn() == 0.0 {
            return self.frame();
        }
        Bounds::around(self.lines().into_iter().flatten()).unwrap_or_else(|| self.frame())
    }

    /// The rectangle around it as it was before it was turned: its own width and height.
    pub fn frame(&self) -> Bounds {
        match self {
            Shape::Stroke { points } | Shape::Polygon { points } => {
                Bounds::around(points.iter().copied())
                    .unwrap_or_else(|| Bounds::of(Pt::default(), Pt::default()))
            }
            Shape::Line { a, b }
            | Shape::Rect { a, b, .. }
            | Shape::Ellipse { a, b, .. }
            | Shape::Symbol { a, b, .. }
            | Shape::Picture { a, b, .. } => Bounds::of(*a, *b),
        }
    }

    /// The same shape turned `by` degrees clockwise about `about`.
    pub fn turned(&self, by: f64, about: Pt) -> Self {
        let middle = self.frame().center();
        let mut shape = match self {
            Shape::Stroke { .. } | Shape::Line { .. } | Shape::Polygon { .. } => {
                return self.map(|p| p.turned(by, about));
            }
            // It moves around, and then turns where it is.
            _ => self.map(|p| p + middle.turned(by, about) - middle),
        };
        match &mut shape {
            Shape::Rect { a, b, turn } | Shape::Ellipse { a, b, turn } => {
                *turn = (*turn + by).rem_euclid(180.0);
                // Upright again, with its sides swapped.
                if *turn == 90.0 {
                    *turn = 0.0;
                    let (c, half) = (a.lerp(*b, 0.5), (*b - *a) * 0.5);
                    (*a, *b) = (c - pt(half.y, half.x), c + pt(half.y, half.x));
                }
            }
            Shape::Symbol { turn, .. } | Shape::Picture { turn, .. } => {
                *turn = (*turn + by).rem_euclid(360.0);
            }
            _ => {}
        }
        shape
    }

    /// The same shape in a mirror: left and right swapped about `about`, or top and bottom if
    /// it's `vertical`.
    pub fn flipped(&self, vertical: bool, about: Pt) -> Self {
        let flip = |p: Pt| {
            if vertical {
                pt(p.x, 2.0 * about.y - p.y)
            } else {
                pt(2.0 * about.x - p.x, p.y)
            }
        };
        let mut shape = self.map(flip);
        match &mut shape {
            Shape::Stroke { .. } | Shape::Line { .. } | Shape::Polygon { .. } => {}
            // The same upside down.
            Shape::Rect { turn, .. } | Shape::Ellipse { turn, .. } => {
                *turn = (-*turn).rem_euclid(180.0);
            }
            Shape::Symbol { turn, mirrored, .. } | Shape::Picture { turn, mirrored, .. } => {
                // Swapping top and bottom is swapping left and right, and half a turn.
                let half = if vertical { 180.0 } else { 0.0 };
                *turn = (half - *turn).rem_euclid(360.0);
                *mirrored = !*mirrored;
            }
        }
        shape
    }

    /// The same shape with every point moved by `f`. One that's turned must keep its
    /// proportions.
    pub fn map(&self, f: impl Fn(Pt) -> Pt) -> Self {
        match self {
            Shape::Stroke { points } => Shape::Stroke {
                points: points.iter().map(|p| f(*p)).collect(),
            },
            Shape::Line { a, b } => Shape::Line { a: f(*a), b: f(*b) },
            Shape::Rect { a, b, turn } => Shape::Rect {
                a: f(*a),
                b: f(*b),
                turn: *turn,
            },
            Shape::Ellipse { a, b, turn } => Shape::Ellipse {
                a: f(*a),
                b: f(*b),
                turn: *turn,
            },
            Shape::Polygon { points } => Shape::Polygon {
                points: points.iter().map(|p| f(*p)).collect(),
            },
            Shape::Symbol {
                symbol,
                a,
                b,
                turn,
                mirrored,
            } => Shape::Symbol {
                symbol: *symbol,
                a: f(*a),
                b: f(*b),
                turn: *turn,
                mirrored: *mirrored,
            },
            Shape::Picture {
                picture,
                a,
                b,
                turn,
                mirrored,
                inverted,
            } => Shape::Picture {
                picture: *picture,
                a: f(*a),
                b: f(*b),
                turn: *turn,
                mirrored: *mirrored,
                inverted: *inverted,
            },
        }
    }

    fn is_valid(&self) -> bool {
        let good = |p: &Pt| p.is_within(REACH);
        match self {
            Shape::Polygon { points } => points.len() > 2 && points.iter().all(good),
            Shape::Stroke { points } => !points.is_empty() && points.iter().all(good),
            Shape::Line { a, b } => good(a) && good(b),
            Shape::Rect { a, b, turn }
            | Shape::Ellipse { a, b, turn }
            | Shape::Symbol { a, b, turn, .. }
            | Shape::Picture { a, b, turn, .. } => good(a) && good(b) && turn.is_finite(),
        }
    }
}

impl Object {
    /// Whether the rectangles around both, with their lines, overlap.
    fn overlaps(&self, o: &Self) -> bool {
        let slack = f64::midpoint(self.style.width, o.style.width);
        self.shape.bounds().meets(&o.shape.bounds(), slack)
    }

    /// Whether `p` is on the outline, or anywhere on a picture, give or take `slack`.
    pub fn hit(&self, p: Pt, slack: f64) -> bool {
        if matches!(self.shape, Shape::Picture { .. }) {
            let frame = self.shape.frame();
            let p = p.turned(-self.shape.turn(), frame.center());
            return frame.meets(&Bounds::of(p, p), slack);
        }
        self.shape.distance(p) <= slack + self.style.width / 2.0
    }
}

/// Where to put objects among the others, front to back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Front,
    /// Past the next one in front that they overlap, so there's something to see.
    Forward,
    Backward,
    Back,
}

/// The objects, back to front.
///
/// Objects are shared, so keeping a copy of a drawing for undo is cheap.
#[derive(Debug, Clone, Default)]
pub struct Drawing {
    objects: Vec<Arc<Object>>,
    next_id: u64,
}

/// Compares the objects. Those shared by both aren't looked into, so comparing a drawing
/// with a recent copy of itself is quick enough for every frame.
impl PartialEq for Drawing {
    fn eq(&self, other: &Self) -> bool {
        self.objects.len() == other.objects.len()
            && self
                .objects
                .iter()
                .zip(&other.objects)
                .all(|(a, b)| Arc::ptr_eq(a, b) || a == b)
    }
}

impl Drawing {
    /// A drawing of objects from a file. `None` if two share an id, or a number in one
    /// makes no sense (no points, a negative width, a place a thousand kilometres away).
    pub fn from_objects(objects: Vec<Object>) -> Option<Self> {
        let mut seen = std::collections::HashSet::with_capacity(objects.len());
        let good = |o: &Object| o.shape.is_valid() && o.style.width > 0.0 && o.style.width <= REACH;
        if !objects.iter().all(|o| good(o) && seen.insert(o.id)) {
            return None;
        }
        let last = objects.iter().map(|o| o.id.0).max();
        Some(Self {
            next_id: last.map_or(Some(0), |n| n.checked_add(1))?,
            objects: objects.into_iter().map(Arc::new).collect(),
        })
    }

    pub fn objects(&self) -> &[Arc<Object>] {
        &self.objects
    }

    pub fn get(&self, id: ObjectId) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id).map(|o| &**o)
    }

    /// Puts a new object in front of the others.
    pub fn add(&mut self, style: Style, shape: Shape) -> ObjectId {
        let id = self.new_id();
        self.objects.push(Arc::new(Object { id, style, shape }));
        id
    }

    pub fn remove(&mut self, ids: &[ObjectId]) {
        self.objects.retain(|o| !ids.contains(&o.id));
    }

    /// Changes an object's shape, if it's there.
    pub fn set_shape(&mut self, id: ObjectId, shape: Shape) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.id == id) {
            Arc::make_mut(o).shape = shape;
        }
    }

    /// Changes an object's style, if it's there.
    pub fn set_style(&mut self, id: ObjectId, style: Style) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.id == id) {
            Arc::make_mut(o).style = style;
        }
    }

    /// Moves these objects to the front or back, keeping their order among themselves.
    pub fn reorder(&mut self, ids: &[ObjectId], order: Order) {
        // Backward is forward, seen from behind.
        let behind = matches!(order, Order::Backward | Order::Back);
        if behind {
            self.objects.reverse();
        }
        let is_moving = |o: &Arc<Object>| ids.contains(&o.id);
        let past = match order {
            Order::Front | Order::Back => Some(self.objects.len()),
            Order::Forward | Order::Backward => (0..self.objects.len())
                .find(|i| {
                    let other = &self.objects[*i];
                    !is_moving(other)
                        && self.objects[..*i]
                            .iter()
                            .any(|o| is_moving(o) && o.overlaps(other))
                })
                .map(|i| i + 1),
        };
        if let Some(past) = past {
            let (moving, staying): (Vec<_>, Vec<_>) =
                self.objects.drain(..past).partition(|o| is_moving(o));
            self.objects.splice(..0, staying.into_iter().chain(moving));
        }
        if behind {
            self.objects.reverse();
        }
    }

    /// Replaces each object by the shapes `f` gives for it, in the same place in the
    /// order; `None` leaves it as it is.
    pub fn replace_with(&mut self, mut f: impl FnMut(&Object) -> Option<Vec<Shape>>) {
        let old = std::mem::take(&mut self.objects);
        for o in old {
            match f(&o) {
                None => self.objects.push(o),
                Some(shapes) => {
                    for shape in shapes {
                        self.add(o.style, shape);
                    }
                }
            }
        }
    }

    /// The frontmost object with its outline at `p`, give or take `slack`.
    pub fn hit(&self, p: Pt, slack: f64) -> Option<ObjectId> {
        self.objects
            .iter()
            .rev()
            .find(|o| o.hit(p, slack))
            .map(|o| o.id)
    }

    /// The pictures it shows. One shown twice is there twice.
    pub fn pictures(&self) -> impl Iterator<Item = PictureId> {
        self.objects.iter().filter_map(|o| match o.shape {
            Shape::Picture { picture, .. } => Some(picture),
            _ => None,
        })
    }

    /// The rectangle around these objects; `None` if none of them is there.
    pub fn bounds_of(&self, ids: &[ObjectId]) -> Option<Bounds> {
        self.objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .map(|o| o.shape.bounds())
            .reduce(Bounds::union)
    }

    fn new_id(&mut self) -> ObjectId {
        let id = ObjectId(self.next_id);
        self.next_id += 1;
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mirror_swaps_every_point_of_every_shape() {
        let (a, b, turn) = (pt(100.0, -900.0), pt(500.0, 0.0), 30.0);
        let picture = PictureId::of(b"");
        let (mirrored, inverted) = (false, false);
        let symbol = Symbol::Person;
        for shape in [
            Shape::Stroke { points: vec![a, b] },
            Shape::Rect { a, b, turn },
            Shape::Ellipse { a, b, turn },
            Shape::Symbol {
                symbol,
                a,
                b,
                turn,
                mirrored,
            },
            Shape::Picture {
                picture,
                a,
                b,
                turn,
                mirrored,
                inverted,
            },
        ] {
            let about = pt(40.0, 70.0);
            for vertical in [false, true] {
                let flipped = shape.flipped(vertical, about);
                // Each point lands on the mirrored outline.
                for p in shape.lines().into_iter().flatten() {
                    let there = if vertical {
                        pt(p.x, 140.0 - p.y)
                    } else {
                        pt(80.0 - p.x, p.y)
                    };
                    assert!(flipped.distance(there) < 1e-6, "{shape:?} {vertical}");
                }
                let back = flipped.flipped(vertical, about);
                assert!((back.turn() - shape.turn()).abs() < 1e-9);
                assert_eq!(back.bounds(), shape.bounds());
            }
        }
    }

    #[test]
    fn objects_move_among_those_they_overlap() {
        // 0, 1 and 3 overlap; 2 stands apart.
        let mut d = Drawing::default();
        let style = Style {
            color: Rgb::WHITE,
            width: 1.0,
            dash: Dash::Solid,
        };
        for x in [0.0, 50.0, 1000.0, 20.0] {
            let (a, b) = (pt(x, 0.0), pt(x + 100.0, 100.0));
            d.add(style, Shape::Rect { a, b, turn: 0.0 });
        }
        let ordered = |ids: &[u64], order: Order| {
            let mut d = d.clone();
            let ids: Vec<_> = ids.iter().copied().map(ObjectId).collect();
            d.reorder(&ids, order);
            d.objects().iter().map(|o| o.id.0).collect::<Vec<_>>()
        };
        assert_eq!(ordered(&[0], Order::Front), [1, 2, 3, 0]);
        assert_eq!(ordered(&[3, 1], Order::Back), [1, 3, 0, 2]);
        assert_eq!(ordered(&[0], Order::Forward), [1, 0, 2, 3]);
        assert_eq!(ordered(&[1], Order::Forward), [0, 2, 3, 1]);
        assert_eq!(ordered(&[3], Order::Backward), [0, 3, 1, 2]);
        assert_eq!(ordered(&[0, 1], Order::Forward), [2, 3, 0, 1]);
        for (ids, order) in [
            (2, Order::Forward),
            (3, Order::Forward),
            (0, Order::Backward),
        ] {
            assert_eq!(ordered(&[ids], order), [0, 1, 2, 3], "nothing to pass");
        }
    }
}
