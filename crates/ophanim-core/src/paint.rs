//! Paint sprayed on an object: it only shows inside its outline, and goes where the object
//! goes.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::area::is_closed;
use crate::drawing::{REACH, Rgb, Shape};
use crate::geom::{Bounds, Pt, pt};
use crate::hand::hash;
use crate::outline::hull;

/// How far the paint spreads from where it's sprayed, of the line's width.
pub const SPREAD: f64 = 6.0;
/// How far apart puffs are along the way, of how far they spread.
pub const APART: f64 = 0.25;
/// The dots of each puff, and their sizes, of how far they spread.
const DOTS: u64 = 12;
const SIZES: [f64; 3] = [0.03, 0.05, 0.07];
/// The most puffs on one object: beyond this the oldest go, which lie under the others.
const MOST: usize = 6000;
/// The side of the triangle that says where the paint went, millimetres.
const SIDE: f64 = 1000.0;
/// Puffs are kept to this part of a millimetre, so that they read back the same.
const EXACT: f64 = 100.0;
/// Rows that an outline's sides are sorted into.
const ROWS: usize = 64;

/// All the paint on an object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Paint {
    /// Where the points `(0, 0)`, `(SIDE, 0)` and `(0, SIDE)` of the paint are now.
    place: [Pt; 3],
    /// The last one on top. Shared, as copies for undo are many.
    sprays: Arc<Vec<Spray>>,
}

/// What was sprayed in one go. Lengths are millimetres when the object was first painted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Spray {
    color: Rgb,
    /// How far it spreads.
    radius: f64,
    puffs: Vec<Pt>,
}

/// A dot of paint in the drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dot {
    pub at: Pt,
    pub radius: f64,
    pub color: Rgb,
}

impl Paint {
    /// The same in other colors.
    #[must_use]
    pub fn recolored(&self, f: impl Fn(Rgb) -> Rgb) -> Self {
        let sprays = self.sprays.iter().map(|s| Spray {
            color: f(s.color),
            ..s.clone()
        });
        Self {
            place: self.place,
            sprays: Arc::new(sprays.collect()),
        }
    }
}

impl Default for Paint {
    fn default() -> Self {
        Self {
            place: [Pt::default(), pt(SIDE, 0.0), pt(0.0, SIDE)],
            sprays: Arc::default(),
        }
    }
}

impl Paint {
    /// The paint of an object of which every point went where `f` says.
    pub fn map(&self, f: impl Fn(Pt) -> Pt) -> Self {
        Self {
            place: self.place.map(f),
            sprays: Arc::clone(&self.sprays),
        }
    }

    /// Where a point of the paint is in the drawing.
    fn now(&self, p: Pt) -> Pt {
        let [o, x, y] = self.place;
        o + (x - o) * (p.x / SIDE) + (y - o) * (p.y / SIDE)
    }

    /// How much larger the area of the object is than when it was first painted; negative
    /// in a mirror.
    fn area(&self) -> f64 {
        let [o, x, y] = self.place;
        let (x, y) = (x - o, y - o);
        (x.x * y.y - x.y * y.x) / (SIDE * SIDE)
    }

    /// How much larger the object is.
    fn scale(&self) -> f64 {
        self.area().abs().sqrt()
    }

    /// Where a point of the drawing is in the paint. `None` if the object is flat.
    fn before(&self, p: Pt) -> Option<Pt> {
        let area = self.area() * SIDE;
        let [o, x, y] = self.place;
        let (x, y, p) = (x - o, y - o, p - o);
        let at = pt(
            (p.x * y.y - p.y * y.x) / area,
            (x.x * p.y - x.y * p.x) / area,
        );
        at.is_finite().then_some(at)
    }

    /// Sprays once at `at`; `is_new` starts a spray of its own.
    pub(crate) fn puff(&mut self, at: Pt, radius: f64, color: Rgb, is_new: bool) {
        let radius = radius / self.scale();
        let Some(at) = self.before(at).filter(|_| radius.is_finite()) else {
            return;
        };
        let at = pt(
            (at.x * EXACT).round() / EXACT,
            (at.y * EXACT).round() / EXACT,
        );
        let sprays = Arc::make_mut(&mut self.sprays);
        match sprays.last_mut().filter(|_| !is_new) {
            Some(spray) => spray.puffs.push(at),
            None => sprays.push(Spray {
                color,
                radius,
                puffs: vec![at],
            }),
        }
        let all: usize = sprays.iter().map(|s| s.puffs.len()).sum();
        if all > MOST
            && let Some(oldest) = sprays.first_mut()
        {
            oldest.puffs.drain(..(all - MOST).min(oldest.puffs.len()));
            sprays.retain(|s| !s.puffs.is_empty());
        }
    }

    /// What's left once the puffs that an eraser of radius `r` touches, along `from`–`to`,
    /// are gone; `None` if it touches none.
    pub(crate) fn rubbed(&self, from: Pt, to: Pt, r: f64) -> Option<Self> {
        let scale = self.scale();
        let is_left = |p: Pt, radius: f64| {
            // Its middle, where most of it is.
            let reach = r + radius * scale / 2.0;
            crate::geom::segment_distance(self.now(p), from, to) > reach
        };
        let mut left = Vec::clone(&self.sprays);
        for spray in &mut left {
            let radius = spray.radius;
            spray.puffs.retain(|p| is_left(*p, radius));
        }
        left.retain(|s| !s.puffs.is_empty());
        (left != *self.sprays).then(|| Self {
            place: self.place,
            sprays: Arc::new(left),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.sprays.is_empty()
    }

    /// The dots that show on an object of this shape, the last ones on top.
    pub fn dots(&self, shape: &Shape) -> Vec<Dot> {
        let inside = Inside::of(shape);
        let scale = self.scale();
        let mut dots = Vec::new();
        for spray in self.sprays.iter() {
            for p in &spray.puffs {
                // The same dots each time, whatever is sprayed or rubbed out beside them.
                let [x, y] = [p.x, p.y].map(|v| (v * EXACT).round() as i64 as u64);
                let seed = x.rotate_left(32) ^ y;
                for i in 0..DOTS {
                    let random = |k: u64| hash(seed ^ ((i * 4 + k) << 56));
                    let turn = random(0) * std::f64::consts::TAU;
                    // Evenly from the middle outwards, so it's denser there.
                    let off = pt(turn.cos(), turn.sin()) * (random(1) * spray.radius);
                    let at = self.now(*p + off);
                    if inside.has(at) {
                        let size = SIZES[(random(2) * SIZES.len() as f64) as usize % SIZES.len()];
                        dots.push(Dot {
                            at,
                            radius: size * spray.radius * scale,
                            color: spray.color,
                        });
                    }
                }
            }
        }
        dots
    }

    pub(crate) fn is_valid(&self) -> bool {
        // What's painted lies on its object, but the triangle may lie far beside it.
        let far = REACH * 1000.0;
        let puffs: usize = self.sprays.iter().map(|s| s.puffs.len()).sum();
        let is_good = |s: &Spray| {
            s.radius > 0.0 && s.radius <= far && s.puffs.iter().all(|p| p.is_within(far))
        };
        puffs <= MOST
            && self.place.iter().all(|p| p.is_within(far))
            && self.sprays.iter().all(is_good)
    }
}

/// Whether paint can go on a shape at `p`: it has an inside, and that's there.
pub(crate) fn can_paint(shape: &Shape, p: Pt) -> bool {
    shape.bounds().meets(&Bounds::of(p, p), 0.0) && Inside::of(shape).has(p)
}

/// The closed lines that a shape's inside is in. None for lines and open strokes. A thing
/// drawn with open lines has the inside of what goes around all of it.
fn loops(shape: &Shape) -> Vec<Vec<Pt>> {
    match shape {
        Shape::Line { .. } | Shape::Measure { .. } | Shape::Note { .. } => return Vec::new(),
        Shape::Stroke { points } => {
            return if is_closed(points) {
                vec![points.clone()]
            } else {
                Vec::new()
            };
        }
        Shape::Rect { .. }
        | Shape::Ellipse { .. }
        | Shape::Polygon { .. }
        | Shape::Text { .. }
        | Shape::Screen { .. }
        | Shape::Picture { .. } => return shape.lines(),
        Shape::Model(_) => {
            let pieces = shape.pieces();
            if !pieces.is_empty() {
                return pieces;
            }
        }
        Shape::Symbol { .. } | Shape::Figure { .. } => {}
    }
    let lines = shape.lines();
    let all: Vec<Pt> = lines.iter().flatten().copied().collect();
    let closed: Vec<Vec<Pt>> = lines.into_iter().filter(|l| is_closed(l)).collect();
    let around = |points: &[Pt]| Bounds::around(points.iter().copied());
    let is_body = |line: &Vec<Pt>| {
        around(line).zip(around(&all)).is_some_and(|(b, whole)| {
            b.width() * 2.0 >= whole.width() && b.height() * 2.0 >= whole.height()
        })
    };
    if closed.iter().any(is_body) {
        closed
    } else {
        vec![hull(&all)]
    }
}

/// The inside of a shape, to ask of many points.
struct Inside {
    top: f64,
    /// The height of a row.
    row: f64,
    /// The sides that pass through each row, with the line they're of.
    rows: Vec<Vec<(usize, Pt, Pt)>>,
}

impl Inside {
    fn of(shape: &Shape) -> Self {
        let loops = loops(shape);
        let b = Bounds::around(loops.iter().flatten().copied());
        let b = b.unwrap_or_else(|| Bounds::of(Pt::default(), Pt::default()));
        let mut inside = Self {
            top: b.min.y,
            row: (b.height() / ROWS as f64).max(1e-9),
            rows: vec![Vec::new(); ROWS],
        };
        for (i, line) in loops.iter().enumerate() {
            let next = line.iter().cycle().skip(1);
            for (a, b) in line.iter().zip(next).filter(|(a, b)| a.y != b.y) {
                let (from, to) = (inside.row_of(a.y.min(b.y)), inside.row_of(a.y.max(b.y)));
                for row in &mut inside.rows[from..=to] {
                    row.push((i, *a, *b));
                }
            }
        }
        inside
    }

    fn row_of(&self, y: f64) -> usize {
        // Below zero becomes the first.
        (((y - self.top) / self.row) as usize).min(ROWS - 1)
    }

    /// Whether it's inside any of the closed lines.
    fn has(&self, p: Pt) -> bool {
        let sides = &self.rows[self.row_of(p.y)];
        sides.chunk_by(|a, b| a.0 == b.0).any(|line| {
            let right_of = line.iter().filter(|(_, a, b)| {
                (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
            });
            right_of.count() % 2 == 1
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> Shape {
        Shape::Rect {
            a: pt(0.0, -1000.0),
            b: pt(2000.0, 0.0),
            turn: 0.0,
        }
    }

    fn painted() -> Paint {
        let mut paint = Paint::default();
        for i in 0..20 {
            let at = pt(f64::from(i) * 10.0, -500.0);
            paint.puff(at, 40.0, Rgb::WHITE, i == 0);
        }
        paint
    }

    #[test]
    fn paint_stays_inside_and_goes_where_its_object_goes() {
        let (shape, paint) = (rect(), painted());
        let dots = paint.dots(&shape);
        assert!(dots.len() > 100 && dots.iter().all(|d| d.at.x >= 0.0));
        // Some fell beside it.
        assert!(dots.len() < 20 * DOTS as usize);
        // A quarter turn leaves an upright rectangle: the paint must know better.
        let about = pt(300.0, 200.0);
        for turn in [30.0, 90.0, 180.0, 250.0] {
            let f = |p: Pt| p.turned(turn, about) * 2.0;
            let there = paint
                .map(f)
                .dots(&shape.turned(turn, about).map(|p| p * 2.0));
            assert!(there.len().abs_diff(dots.len()) <= 2, "{turn}");
            assert!(there[50].at.dist(f(dots[50].at)) < 1.0, "{turn}");
            assert!((there[50].radius - dots[50].radius * 2.0).abs() < 1e-9);
        }
    }

    #[test]
    fn what_is_painted_after_a_move_is_where_it_was_sprayed() {
        let f = |p: Pt| (p + pt(5000.0, 0.0)).turned(40.0, pt(900.0, 0.0)) * 0.5;
        let mut paint = painted().map(f);
        let at = f(pt(1000.0, -500.0));
        paint.puff(at, 10.0, Rgb([1, 2, 3]), true);
        let there = Shape::Polygon {
            points: rect().lines()[0].iter().map(|p| f(*p)).collect(),
        };
        let new: Vec<Dot> = paint.dots(&there);
        let new: Vec<_> = new.iter().filter(|d| d.color == Rgb([1, 2, 3])).collect();
        assert_eq!(new.len(), DOTS as usize);
        assert!(new.iter().all(|d| d.at.dist(at) <= 10.1));
    }

    #[test]
    fn rubbing_out_leaves_the_rest_as_it_was() {
        let (shape, paint) = (rect(), painted());
        assert!(
            paint
                .rubbed(pt(900.0, -500.0), pt(900.0, 0.0), 20.0)
                .is_none()
        );
        let left = paint
            .rubbed(pt(190.0, -900.0), pt(190.0, 0.0), 20.0)
            .unwrap();
        let (was, is) = (paint.dots(&shape), left.dots(&shape));
        assert!(is.len() < was.len() && is.iter().all(|d| was.contains(d)));
        let all = left.rubbed(pt(-50.0, -500.0), pt(300.0, -500.0), 20.0);
        assert!(all.unwrap().is_empty());
    }

    #[test]
    fn what_has_an_inside_can_be_painted() {
        let ring = |to: f64| -> Vec<Pt> {
            let at = |i: i32| f64::from(i).to_radians() * 10.0;
            let points = (0..36).filter(|i| f64::from(*i) < to);
            points
                .map(|i| pt(at(i).cos(), at(i).sin()) * 100.0)
                .collect()
        };
        let middle = pt(1.0, 2.0);
        assert!(can_paint(&Shape::Stroke { points: ring(36.0) }, middle));
        assert!(!can_paint(&Shape::Stroke { points: ring(20.0) }, middle));
        let line = Shape::Line {
            a: pt(-100.0, 0.0),
            b: pt(100.0, 5.0),
        };
        assert!(!can_paint(&line, middle));
        // Everything in the catalog, in its middle or near it.
        for thing in crate::catalog::THINGS.iter() {
            let shapes = thing.placed(Pt::default(), None);
            let can = shapes.iter().any(|(s, _)| {
                let b = s.bounds();
                let across = (1..20).map(|i| b.min.lerp(b.max, f64::from(i) / 20.0));
                across.into_iter().any(|p| can_paint(s, p))
            });
            let lines = shapes.iter().all(|(s, _)| matches!(s, Shape::Line { .. }));
            assert!(can || lines, "{}", thing.id);
        }
    }

    #[test]
    fn the_oldest_paint_goes_when_there_is_too_much() {
        let mut paint = painted();
        for i in 0..MOST {
            let at = pt((i % 1900) as f64, -100.0);
            paint.puff(at, 40.0, Rgb([9, 9, 9]), i == 0);
        }
        assert_eq!(paint.sprays.len(), 1);
        assert_eq!(paint.sprays[0].puffs.len(), MOST);
        assert!(paint.is_valid());
    }
}
