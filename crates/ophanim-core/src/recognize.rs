//! Turning a freehand stroke into the regular shape it's nearly: a straight line, circle,
//! ellipse, square, rectangle or triangle. What isn't nearly one stays as it was drawn.
//!
//! Limits are parts of the stroke's own size, so a shape counts the same drawn small or
//! across the whole wall.

use crate::drawing::Shape;
use crate::geom::{Bounds, Pt, polyline_distance, pt, simplify};

/// How far a line may stray from straight, of its length.
const LINE_STRAY: f64 = 0.06;
/// How much longer than straight a line's path may be: more is a scribble back and forth.
const LINE_DETOUR: f64 = 1.2;
/// A line this near level or upright becomes exactly that, degrees.
const LEVEL: f64 = 4.0;
/// How far apart the ends of a closed shape may be, of its diagonal.
const GAP: f64 = 0.25;
/// The part of a stroke at each end where it may cross itself in closing.
const TAIL: f64 = 0.2;
/// Points a closed stroke is judged by.
const SAMPLES: usize = 96;
/// The most a closed stroke may differ from an ellipse on average, of its radius.
const ELLIPSE_STRAY: f64 = 0.09;
/// How far a corner must stand out to be one, of the diagonal.
const CORNER: f64 = 0.09;
/// How far a shape with corners may stray from its straight sides on average, of the
/// diagonal.
const SIDE_STRAY: f64 = 0.03;
/// How far a rectangle's sides may lean, as a slope: about 14°.
const LEAN: f64 = 0.25;
/// Sides nearer to equal than this make a circle or a square.
const EVEN: f64 = 0.85;

/// The regular shape a stroke through `points` is nearly. `None` if it isn't one, or is
/// smaller than `least`: small strokes are usually writing.
pub fn recognize(points: &[Pt], least: f64) -> Option<Shape> {
    let size = diagonal(&Bounds::around(points.iter().copied())?);
    if size < least {
        return None;
    }
    line(points).or_else(|| closed(points, size))
}

/// A comfortable step: how high, and how deep it is at least and at most, millimetres.
const RISER: f64 = 172.0;
const HIGHEST: f64 = 185.0;
const TREAD: std::ops::RangeInclusive<f64> = 220.0..=360.0;
/// Fewer steps than these are no stair, and more are only a very long line.
const STEPS: std::ops::RangeInclusive<f64> = 2.0..=200.0;
/// How steep a line is that's a stair, as a slope: from 20° to 55°.
const STEEP: std::ops::RangeInclusive<f64> = 0.36..=1.43;

/// The stair that a slanting line stands for, from its foot up, with steps as they're built.
/// `None` for a line that's too level, too steep or too low for one.
pub fn stair(a: Pt, b: Pt) -> Option<Shape> {
    let (foot, top) = if a.y > b.y { (a, b) } else { (b, a) };
    let (high, far) = (foot.y - top.y, (top.x - foot.x).abs());
    let steps = (high / RISER).round().max((high / HIGHEST).ceil());
    if !STEPS.contains(&steps) || !STEEP.contains(&(high / far)) {
        return None;
    }
    // It goes as high as it was drawn, and as far as it can.
    let deep = (far / steps).clamp(*TREAD.start(), *TREAD.end());
    let way = (top.x - foot.x).signum();
    let mut points = vec![foot];
    for i in 0..steps as u32 {
        let x = foot.x + way * deep * f64::from(i);
        let y = foot.y - high * f64::from(i + 1) / steps;
        points.extend([pt(x, y), pt(x + way * deep, y)]);
    }
    Some(Shape::Stroke { points })
}

fn diagonal(b: &Bounds) -> f64 {
    b.min.dist(b.max)
}

fn length(points: &[Pt]) -> f64 {
    points.windows(2).map(|w| w[0].dist(w[1])).sum()
}

fn line(points: &[Pt]) -> Option<Shape> {
    let (a, b) = (*points.first()?, *points.last()?);
    let far = a.dist(b);
    let straight = length(points) <= far * LINE_DETOUR
        && points
            .iter()
            .all(|p| polyline_distance(*p, &[a, b]) <= far * LINE_STRAY);
    if !straight {
        return None;
    }
    let (a, b) = leveled(a, b);
    Some(Shape::Line { a, b })
}

/// The ends of a line, made exactly level or upright if it nearly is.
fn leveled(a: Pt, b: Pt) -> (Pt, Pt) {
    let (across, down) = ((b.x - a.x).abs(), (b.y - a.y).abs());
    let slope = LEVEL.to_radians().tan();
    let middle = a.lerp(b, 0.5);
    if down <= across * slope {
        (pt(a.x, middle.y), pt(b.x, middle.y))
    } else if across <= down * slope {
        (pt(middle.x, a.y), pt(middle.x, b.y))
    } else {
        (a, b)
    }
}

/// A shape between corners, its nearly level and upright sides made exactly so.
fn polygon(mut points: Vec<Pt>) -> Shape {
    let n = points.len();
    for i in 0..n {
        let j = (i + 1) % n;
        (points[i], points[j]) = leveled(points[i], points[j]);
    }
    Shape::Polygon { points }
}

fn closed(points: &[Pt], size: f64) -> Option<Shape> {
    let ring = close(&evenly(points, SAMPLES), size)?;
    let bounds = Bounds::around(ring.iter().copied())?;
    if bounds.width().min(bounds.height()) < size * 0.05 {
        return None;
    }
    if ellipse_stray(&ring, &bounds) <= ELLIPSE_STRAY {
        let (a, b) = evened(bounds.min, bounds.max);
        return Some(Shape::Ellipse { a, b, turn: 0.0 });
    }
    let corners = corners(&ring, size);
    let sides: Vec<Pt> = corners.iter().chain(corners.first()).copied().collect();
    let stray = ring
        .iter()
        .map(|p| polyline_distance(*p, &sides))
        .sum::<f64>()
        / ring.len() as f64;
    if stray > size * SIDE_STRAY {
        return None;
    }
    match corners.len() {
        3 => Some(polygon(corners)),
        4 if is_upright(&corners) => {
            let mut xs: Vec<f64> = corners.iter().map(|p| p.x).collect();
            let mut ys: Vec<f64> = corners.iter().map(|p| p.y).collect();
            xs.sort_by(f64::total_cmp);
            ys.sort_by(f64::total_cmp);
            let mid = f64::midpoint;
            let min = pt(mid(xs[0], xs[1]), mid(ys[0], ys[1]));
            let max = pt(mid(xs[2], xs[3]), mid(ys[2], ys[3]));
            let (a, b) = evened(min, max);
            Some(Shape::Rect { a, b, turn: 0.0 })
        }
        4 => Some(polygon(corners)),
        _ => None,
    }
}

/// `n` points at equal steps along a stroke.
fn evenly(points: &[Pt], n: usize) -> Vec<Pt> {
    let step = length(points) / (n - 1) as f64;
    let mut out = vec![points[0]];
    let mut left = step;
    for w in points.windows(2) {
        let side = w[0].dist(w[1]);
        while left <= side && out.len() < n {
            out.push(w[0].lerp(w[1], left / side));
            left += step;
        }
        left -= side;
    }
    out
}

/// The stroke between the nearest points of its two ends, so without what overshot;
/// `None` if they're too far apart to be one closed shape.
fn close(points: &[Pt], size: f64) -> Option<Vec<Pt>> {
    let n = points.len();
    let tail = (n as f64 * TAIL) as usize;
    let (i, j, gap) = (0..tail)
        .flat_map(|i| (n - tail..n).map(move |j| (i, j)))
        .map(|(i, j)| (i, j, points[i].dist(points[j])))
        .min_by(|a, b| a.2.total_cmp(&b.2))?;
    (gap <= size * GAP).then(|| points[i..=j].to_vec())
}

/// How far points are from the ellipse filling `b`, on average, of its radius.
fn ellipse_stray(ring: &[Pt], b: &Bounds) -> f64 {
    let c = b.center();
    let (rx, ry) = (b.width() / 2.0, b.height() / 2.0);
    let stray = |p: &Pt| (((p.x - c.x) / rx).hypot((p.y - c.y) / ry) - 1.0).abs();
    ring.iter().map(stray).sum::<f64>() / ring.len() as f64
}

/// The corners of a closed stroke, in order.
fn corners(ring: &[Pt], size: f64) -> Vec<Pt> {
    // Begun at the point farthest from the middle, which is a corner if there are any: it
    // may have been drawn from halfway along a side.
    let middle = ring.iter().fold(Pt::default(), |sum, p| sum + *p) * (1.0 / ring.len() as f64);
    let start = (0..ring.len())
        .max_by(|a, b| ring[*a].dist(middle).total_cmp(&ring[*b].dist(middle)))
        .unwrap_or(0);
    let turned: Vec<Pt> = (0..=ring.len())
        .map(|i| ring[(start + i) % ring.len()])
        .collect();
    let mut corners = simplify(&turned, size * CORNER);
    corners.pop();
    corners
}

fn is_upright(corners: &[Pt]) -> bool {
    (0..corners.len()).all(|i| {
        let d = corners[(i + 1) % corners.len()] - corners[i];
        let (x, y) = (d.x.abs(), d.y.abs());
        x.min(y) <= x.max(y) * LEAN
    })
}

/// Two opposite corners, moved to make equal sides if they nearly are. The middle and the
/// bottom stay, so what stood on the floor still does.
fn evened(min: Pt, max: Pt) -> (Pt, Pt) {
    let (w, h) = (max.x - min.x, max.y - min.y);
    if w.min(h) < w.max(h) * EVEN {
        return (min, max);
    }
    let side = f64::midpoint(w, h);
    let x = f64::midpoint(min.x, max.x) - side / 2.0;
    (pt(x, max.y - side), pt(x + side, max.y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::f64::consts::TAU;

    /// Drawn along `corners`, with a hand's wobble of `wobble` of the size.
    fn drawn(corners: &[Pt], wobble: f64) -> Vec<Pt> {
        let size = diagonal(&Bounds::around(corners.iter().copied()).unwrap());
        evenly(corners, 200)
            .into_iter()
            .enumerate()
            .map(|(i, p)| {
                let t = i as f64;
                p + pt((t * 0.31).sin(), (t * 0.23).cos()) * (wobble * size)
            })
            .collect()
    }

    fn round(rx: f64, ry: f64, from: f64, turns: f64) -> Vec<Pt> {
        (0..=60)
            .map(|i| from + turns * f64::from(i) / 60.0)
            .map(|t| pt(rx * (t * TAU).cos(), ry * (t * TAU).sin()))
            .collect()
    }

    fn sides(shape: &Shape) -> (f64, f64) {
        (shape.bounds().width(), shape.bounds().height())
    }

    #[test]
    fn nearly_straight_is_straight_and_nearly_level_is_level() {
        let wobbly = drawn(&[pt(0.0, 0.0), pt(1000.0, 30.0)], 0.01);
        let Some(Shape::Line { a, b }) = recognize(&wobbly, 10.0) else {
            panic!("not a line");
        };
        assert!((a.y - b.y).abs() < 1e-9);
        let slanted = drawn(&[pt(0.0, 0.0), pt(1000.0, 500.0)], 0.01);
        let Some(Shape::Line { a, b }) = recognize(&slanted, 10.0) else {
            panic!("not a line");
        };
        assert!((b.y - a.y) > 400.0);
    }

    #[test]
    fn nearly_equal_sides_are_equal() {
        let circle = recognize(&drawn(&round(100.0, 92.0, 0.1, 1.0), 0.01), 10.0).unwrap();
        assert!(matches!(circle, Shape::Ellipse { .. }), "{circle:?}");
        let (w, h) = sides(&circle);
        assert!((w - h).abs() < 1e-9);
        let square = [
            pt(0.0, 0.0),
            pt(100.0, 5.0),
            pt(97.0, 92.0),
            pt(-3.0, 95.0),
            pt(0.0, 0.0),
        ];
        let square = recognize(&drawn(&square, 0.008), 10.0).unwrap();
        assert!(matches!(square, Shape::Rect { .. }), "{square:?}");
        let (w, h) = sides(&square);
        assert!((w - h).abs() < 1e-9);
    }

    #[test]
    fn long_ones_stay_long() {
        let oval = recognize(&round(200.0, 100.0, 0.3, 1.0), 10.0).unwrap();
        assert!(matches!(oval, Shape::Ellipse { .. }));
        assert!((sides(&oval).0 - 400.0).abs() < 10.0 && (sides(&oval).1 - 200.0).abs() < 10.0);
        // A door, begun halfway up a side.
        let door = [
            pt(0.0, -1000.0),
            pt(0.0, -2100.0),
            pt(900.0, -2100.0),
            pt(900.0, 0.0),
            pt(0.0, 0.0),
            pt(0.0, -950.0),
        ];
        let door = recognize(&drawn(&door, 0.005), 10.0).unwrap();
        assert!(matches!(door, Shape::Rect { .. }), "{door:?}");
        assert!((sides(&door).0 - 900.0).abs() < 60.0 && (sides(&door).1 - 2100.0).abs() < 60.0);
    }

    #[test]
    fn triangles_and_diamonds_get_straight_sides() {
        let triangle = [pt(0.0, 0.0), pt(100.0, 3.0), pt(40.0, -90.0), pt(0.0, 0.0)];
        let diamond = [
            pt(0.0, 0.0),
            pt(50.0, -50.0),
            pt(100.0, 0.0),
            pt(50.0, 50.0),
            pt(0.0, 0.0),
        ];
        for (corners, n) in [(&triangle[..], 3), (&diamond[..], 4)] {
            match recognize(&drawn(corners, 0.006), 10.0) {
                Some(Shape::Polygon { points }) => {
                    assert_eq!(points.len(), n);
                    let level = (0..n).any(|i| points[i].y == points[(i + 1) % n].y);
                    assert_eq!(level, n == 3, "only the triangle has a nearly level side");
                }
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn a_circle_may_overshoot_or_not_quite_close() {
        for turns in [0.93, 1.0, 1.1] {
            let c = recognize(&round(100.0, 100.0, 0.2, turns), 10.0);
            assert!(matches!(c, Some(Shape::Ellipse { .. })), "{turns} {c:?}");
        }
    }

    #[test]
    fn other_strokes_stay_as_drawn() {
        let half = round(100.0, 100.0, 0.0, 0.5);
        let spiral: Vec<Pt> = (0..200)
            .map(|i| f64::from(i) / 200.0)
            .map(|t| pt((t * 3.0 * TAU).cos(), (t * 3.0 * TAU).sin()) * (t * 100.0))
            .collect();
        let zigzag: Vec<Pt> = (0..8)
            .map(|i| pt(f64::from(i) * 30.0, f64::from(i % 2) * 80.0))
            .collect();
        let eight: Vec<Pt> = (0..=80)
            .map(|i| f64::from(i) / 80.0 * TAU)
            .map(|t| pt(100.0 * t.sin(), 100.0 * (2.0 * t).sin()))
            .collect();
        for points in [half, spiral, zigzag, eight] {
            assert_eq!(recognize(&points, 10.0), None);
        }
        let small = [pt(0.0, 0.0), pt(5.0, 0.0)];
        assert_eq!(recognize(&small, 10.0), None);
        assert_eq!(recognize(&[pt(1.0, 1.0)], 10.0), None);
        assert_eq!(recognize(&[], 10.0), None);
    }

    proptest! {
        #[test]
        fn any_stroke_gives_a_finite_shape_or_none(
            raw in prop::collection::vec((-1e4..1e4f64, -1e4..1e4f64), 0..40),
        ) {
            let points: Vec<Pt> = raw.into_iter().map(Pt::from).collect();
            if let Some(shape) = recognize(&points, 0.0) {
                prop_assert!(shape.lines().iter().flatten().all(|p| p.is_finite()));
            }
        }
    }
}
