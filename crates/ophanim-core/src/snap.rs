//! Snapping: to other objects' points, in line with them, then to the grid.

use crate::drawing::{Drawing, ObjectId, Shape};
use crate::geom::{Bounds, Pt, pt};
use crate::mesh::View;
use crate::model::Model;
use crate::view::nearest_grid;

/// What to snap to, and from how far (millimetres).
#[derive(Debug, Clone, Copy)]
pub struct Snapping {
    pub reach: f64,
    /// The grid's spacing, when the grid is shown.
    pub grid: Option<f64>,
    /// How high the ceiling is, if it's lowered.
    pub ceiling: Option<f64>,
}

/// A line showing what a point lines up with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guide {
    pub from: Pt,
    pub to: Pt,
}

/// Where a point ended up.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapped {
    pub at: Pt,
    pub guides: Vec<Guide>,
}

/// The points of a shape others snap to: ends, middles, corners and centers.
pub fn key_points(shape: &Shape) -> Vec<Pt> {
    match shape {
        Shape::Stroke { points } => match points[..] {
            [a, .., b] => vec![a, b],
            _ => points.clone(),
        },
        Shape::Line { a, b } | Shape::Measure { a, b } => vec![*a, a.lerp(*b, 0.5), *b],
        Shape::Polygon { points } => points.clone(),
        Shape::Model(model) => around(model.corners()),
        Shape::Note { .. } => Vec::new(),
        Shape::Rect { .. }
        | Shape::Ellipse { .. }
        | Shape::Symbol { .. }
        | Shape::Figure { .. }
        | Shape::Text { .. }
        | Shape::Screen { .. }
        | Shape::Picture { .. } => {
            let b = shape.frame();
            around(b.corners().map(|p| p.turned(shape.turn(), b.center())))
        }
    }
}

/// The corners, middles of the sides and middle of a rectangle.
fn around([p, q, r, s]: [Pt; 4]) -> Vec<Pt> {
    vec![
        p,
        q,
        r,
        s,
        p.lerp(q, 0.5),
        q.lerp(r, 0.5),
        r.lerp(s, 0.5),
        s.lerp(p, 0.5),
        p.lerp(r, 0.5),
    ]
}

/// How far to move things in the room so that they stand against others or line up with
/// them, along each side of whichever they're nearest to.
#[derive(Debug, Clone, PartialEq)]
pub struct Beside {
    pub by: Pt,
    /// Whether they were moved along the drawing's x and y.
    pub is_along: (bool, bool),
    pub guides: Vec<Guide>,
}

/// Turned alike, give or take this many degrees, two things have sides to put together.
const ALIKE: f64 = 0.5;

/// Has `moving`, which move together, stand side to side with others or in line with their
/// sides and middles, also when both are turned. `None` if nothing is within `reach`.
pub fn beside(moving: &[Model], others: &[&Model], reach: f64) -> Option<Beside> {
    let mut best: Option<(f64, Beside)> = None;
    // Aslant, along the floor isn't along the page.
    for other in others.iter().filter(|o| o.view() != View::Isometric) {
        let corners = other.corners();
        let [p, q, ..] = corners;
        let turn = (q - p).y.atan2((q - p).x).to_degrees();
        // Along the other's own sides.
        let own = |p: Pt| p.turned(-turn, Pt::default());
        let to = Bounds::around(corners.map(own))?;
        for model in moving {
            let corners = model.corners();
            let [p, q, ..] = corners;
            let off = (q - p).y.atan2((q - p).x).to_degrees() - turn;
            if ((off + 45.0).rem_euclid(90.0) - 45.0).abs() > ALIKE {
                continue;
            }
            let is = Bounds::around(corners.map(own))?;
            // Far apart one way, being in line the other way says nothing.
            let near = |a: (f64, f64), b: (f64, f64)| {
                a.0 - b.1 <= reach.max(b.1 - b.0) && b.0 - a.1 <= reach.max(b.1 - b.0)
            };
            let sides = |b: &Bounds| ((b.min.x, b.max.x), (b.min.y, b.max.y));
            let ((in_x, in_y), (to_x, to_y)) = (sides(&is), sides(&to));
            if !near(in_x, to_x) || !near(in_y, to_y) {
                continue;
            }
            let least = |i: (f64, f64), t: (f64, f64)| {
                let middle = f64::midpoint(t.0, t.1) - f64::midpoint(i.0, i.1);
                [t.0 - i.1, t.1 - i.0, t.0 - i.0, t.1 - i.1, middle]
                    .into_iter()
                    .filter(|d| d.abs() <= reach)
                    .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            };
            let (dx, dy) = (least(in_x, to_x), least(in_y, to_y));
            if dx.is_none() && dy.is_none() {
                continue;
            }
            let by = pt(dx.unwrap_or_default(), dy.unwrap_or_default());
            // Both ways are better than one, and then the nearest is.
            let missing = f64::from(u8::from(dx.is_none()) + u8::from(dy.is_none()));
            let gap = is.center().dist(to.center()) - (to.width() + to.height()) / 2.0;
            let far = by.len() + missing * reach + gap.max(0.0) * 0.1;
            if best.as_ref().is_some_and(|(least, _)| *least <= far) {
                continue;
            }
            let back = |p: Pt| p.turned(turn, Pt::default());
            let now = Bounds {
                min: is.min + by,
                max: is.max + by,
            };
            let all = now.union(to);
            let mut guides = Vec::new();
            let on = |a: f64, b: (f64, f64)| (a - b.0).abs() < 1e-6 || (a - b.1).abs() < 1e-6;
            if dx.is_some() {
                let at = [now.min.x, now.max.x].into_iter().find(|x| on(*x, to_x));
                let x = at.unwrap_or(now.center().x);
                guides.push((pt(x, all.min.y), pt(x, all.max.y)));
            }
            if dy.is_some() {
                let at = [now.min.y, now.max.y].into_iter().find(|y| on(*y, to_y));
                let y = at.unwrap_or(now.center().y);
                guides.push((pt(all.min.x, y), pt(all.max.x, y)));
            }
            let guides = guides.into_iter().map(|(from, to)| Guide {
                from: back(from),
                to: back(to),
            });
            let square = (turn + 45.0).rem_euclid(90.0) - 45.0;
            let is_swapped = (turn.rem_euclid(180.0) - 90.0).abs() < 45.0;
            let is_along = if square.abs() > ALIKE {
                // At a slant neither x nor y is left to be found otherwise.
                (true, true)
            } else if is_swapped {
                (dy.is_some(), dx.is_some())
            } else {
                (dx.is_some(), dy.is_some())
            };
            let found = Beside {
                by: back(by),
                is_along,
                guides: guides.collect(),
            };
            best = Some((far, found));
        }
    }
    best.map(|(_, found)| found)
}

/// Every point to snap to, except those of the objects in `skip`.
pub fn targets(drawing: &Drawing, skip: &[ObjectId]) -> Vec<Pt> {
    drawing
        .objects()
        .iter()
        .filter(|o| !skip.contains(&o.id) && drawing.reaches(o))
        .flat_map(|o| key_points(&o.shape))
        .collect()
}

/// Snaps one point.
pub fn snap(p: Pt, targets: &[Pt], how: Snapping) -> Snapped {
    snap_any(&[p], targets, how).map_or(
        Snapped {
            at: p,
            guides: Vec::new(),
        },
        |(by, guides)| Snapped { at: p + by, guides },
    )
}

/// Snaps several points that move together, by whichever gets there with the least
/// movement. Gives how far to move them; `None` for no points.
///
/// A point near another object's point goes onto it. Otherwise each direction on its own
/// lines up with a point, or else the first of `points` goes to the grid.
pub fn snap_any(points: &[Pt], targets: &[Pt], how: Snapping) -> Option<(Pt, Vec<Guide>)> {
    let first = *points.first()?;
    let pairs = || {
        points
            .iter()
            .flat_map(|p| targets.iter().map(move |t| (*p, *t)))
    };
    let on = pairs()
        .filter(|(p, t)| p.dist(*t) <= how.reach)
        .min_by(|a, b| a.0.dist(a.1).total_cmp(&b.0.dist(b.1)));
    if let Some((p, t)) = on {
        return Some((t - p, Vec::new()));
    }
    let nearest = |along: fn(Pt) -> f64| {
        pairs()
            .map(|(p, t)| (along(t) - along(p), p, t))
            .filter(|(d, ..)| d.abs() <= how.reach)
            .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
    };
    let (in_x, in_y) = (nearest(|p| p.x), nearest(|p| p.y));
    let to_grid = how
        .grid
        .map_or(Pt::default(), |step| nearest_grid(first, step) - first);
    // Whichever of them comes nearest to it.
    let to_ceiling = how.ceiling.and_then(|y| {
        let off = points.iter().map(|p| y - p.y);
        off.filter(|d| d.abs() <= how.reach)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
    });
    let to_y = to_ceiling.unwrap_or(to_grid.y);
    let by = pt(
        in_x.map_or(to_grid.x, |(d, ..)| d),
        in_y.map_or(to_y, |(d, ..)| d),
    );
    let guides = [in_x, in_y]
        .into_iter()
        .flatten()
        .map(|(_, p, t)| Guide {
            from: t,
            to: p + by,
        })
        .collect();
    Some((by, guides))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOW: Snapping = Snapping {
        reach: 5.0,
        grid: Some(100.0),
        ceiling: None,
    };

    #[test]
    fn a_near_point_beats_the_grid() {
        let s = snap(pt(98.0, 98.0), &[pt(95.0, 96.0)], HOW);
        assert_eq!(
            s,
            Snapped {
                at: pt(95.0, 96.0),
                guides: Vec::new()
            }
        );
    }

    #[test]
    fn lines_up_one_way_and_uses_the_grid_the_other() {
        let s = snap(pt(33.0, 260.0), &[pt(30.0, 0.0)], HOW);
        assert_eq!(s.at, pt(30.0, 300.0));
        assert_eq!(
            s.guides,
            vec![Guide {
                from: pt(30.0, 0.0),
                to: pt(30.0, 300.0)
            }]
        );
    }

    #[test]
    fn stays_put_with_nothing_near_and_no_grid() {
        let s = snap(
            pt(33.0, 260.0),
            &[pt(90.0, 0.0)],
            Snapping { grid: None, ..HOW },
        );
        assert_eq!(s.at, pt(33.0, 260.0));
    }

    #[test]
    fn what_comes_near_the_ceiling_reaches_it() {
        let how = Snapping {
            ceiling: Some(-2430.0),
            ..HOW
        };
        assert_eq!(snap(pt(12.0, -2427.0), &[], how).at, pt(0.0, -2430.0));
        assert_eq!(snap(pt(12.0, -2402.0), &[], how).at, pt(0.0, -2400.0));
    }

    #[test]
    fn walls_meet_side_to_side_also_when_they_are_turned() {
        use crate::mesh::View;
        use crate::model::Kind;
        for turn in [0.0, 30.0, 90.0] {
            let wall = Model::new(Kind::Wall, View::Above, Pt::default(), 0).spun(turn);
            let to = |p: Pt| p.turned(turn, Pt::default());
            // 1600 wide each, 30 too far and 20 out of line.
            let off = wall.map(|p| p + to(pt(1630.0, 20.0)));
            let found = beside(&[off], &[&wall], 50.0).unwrap();
            assert!(
                found.by.dist(to(pt(-30.0, -20.0))) < 1e-6,
                "{turn} {found:?}"
            );
            // Pushed on, they overlap.
            let over = wall.map(|p| p + to(pt(1400.0, 300.0)));
            assert_eq!(beside(&[over], &[&wall], 50.0), None);
        }
    }
}
