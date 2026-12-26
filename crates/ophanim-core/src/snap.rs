//! Snapping: to other objects' points, in line with them, then to the grid.

use crate::drawing::{Drawing, ObjectId, Shape};
use crate::geom::{Pt, pt};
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
        Shape::Rect { .. }
        | Shape::Ellipse { .. }
        | Shape::Symbol { .. }
        | Shape::Figure { .. }
        | Shape::Text { .. }
        | Shape::Screen { .. }
        | Shape::Picture { .. } => {
            let b = shape.frame();
            let [p, q, r, s] = b.corners().map(|p| p.turned(shape.turn(), b.center()));
            let middles = [
                p.lerp(q, 0.5),
                q.lerp(r, 0.5),
                r.lerp(s, 0.5),
                s.lerp(p, 0.5),
            ];
            let mut points = Vec::with_capacity(9);
            points.extend([p, q, r, s]);
            points.extend(middles);
            points.push(b.center());
            points
        }
    }
}

/// Every point to snap to, except those of the objects in `skip`.
pub fn targets(drawing: &Drawing, skip: &[ObjectId]) -> Vec<Pt> {
    drawing
        .objects()
        .iter()
        .filter(|o| !skip.contains(&o.id))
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
}
