//! Areas and the way around: what a shape encloses.

use crate::drawing::Shape;
use crate::geom::{Pt, segments_cross};

/// A hand-drawn stroke is closed when its ends are this near, of the way around.
const CLOSED: f64 = 0.05;

/// What a closed outline measures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Area {
    /// Square millimetres inside, and millimetres around.
    Of { inside: f64, around: f64 },
    /// It crosses itself, so what's inside isn't clear.
    Crossed { around: f64 },
}

/// The area of a shape; `None` for lines, open strokes and things that aren't one outline.
pub fn of(shape: &Shape) -> Option<Area> {
    match shape {
        Shape::Rect { .. } | Shape::Screen { .. } | Shape::Picture { .. } => {
            let b = shape.frame();
            Some(Area::Of {
                inside: b.width() * b.height(),
                around: 2.0 * (b.width() + b.height()),
            })
        }
        Shape::Ellipse { .. } => {
            let b = shape.frame();
            Some(Area::Of {
                inside: std::f64::consts::PI * b.width() * b.height() / 4.0,
                around: length(&shape.lines()[0]),
            })
        }
        Shape::Polygon { points } | Shape::Stroke { points } => {
            let open = length(points);
            let gap = points.first()?.dist(*points.last()?);
            let is_stroke = matches!(shape, Shape::Stroke { .. });
            if points.len() < 3 || (is_stroke && !is_closed(points)) {
                return None;
            }
            let around = open + gap;
            Some(if crosses(points) {
                Area::Crossed { around }
            } else {
                Area::Of {
                    inside: enclosed(points),
                    around,
                }
            })
        }
        Shape::Line { .. }
        | Shape::Measure { .. }
        | Shape::Symbol { .. }
        | Shape::Text { .. }
        | Shape::Figure { .. }
        | Shape::Note { .. }
        | Shape::Model(_) => None,
    }
}

/// Whether a line's ends meet, or nearly so.
pub(crate) fn is_closed(points: &[Pt]) -> bool {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return false;
    };
    points.len() > 2 && first.dist(*last) <= length(points) * CLOSED
}

fn length(points: &[Pt]) -> f64 {
    points.windows(2).map(|w| w[0].dist(w[1])).sum()
}

fn enclosed(points: &[Pt]) -> f64 {
    let next = points.iter().cycle().skip(1);
    // From the first point, or far from the origin the differences drown in rounding.
    let o = points[0];
    let twice: f64 = points
        .iter()
        .zip(next)
        .map(|(a, b)| {
            let (a, b) = (*a - o, *b - o);
            a.x * b.y - b.x * a.y
        })
        .sum();
    twice.abs() / 2.0
}

/// Whether any two sides that aren't neighbors cross.
fn crosses(points: &[Pt]) -> bool {
    let n = points.len();
    let mut sides: Vec<(usize, Pt, Pt)> = (0..n)
        .map(|i| (i, points[i], points[(i + 1) % n]))
        .collect();
    // By their left ends, so that each is only held against those it may reach.
    sides.sort_by(|p, q| p.1.x.min(p.2.x).total_cmp(&q.1.x.min(q.2.x)));
    sides.iter().enumerate().any(|(k, (i, a, b))| {
        let right = a.x.max(b.x);
        sides[k + 1..]
            .iter()
            .take_while(|(_, c, d)| c.x.min(d.x) <= right)
            .any(|(j, c, d)| {
                let apart = i.abs_diff(*j);
                apart > 1 && apart < n - 1 && segments_cross(*a, *b, *c, *d)
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    #[test]
    fn a_triangle_and_a_loose_loop_have_an_area() {
        let points = vec![pt(1e6, 0.0), pt(1e6 + 300.0, 0.0), pt(1e6, 400.0)];
        let Some(Area::Of { inside, around }) = of(&Shape::Polygon { points }) else {
            panic!()
        };
        assert!((inside - 60_000.0).abs() < 1e-3 && (around - 1200.0).abs() < 1e-6);
        // Its ends nearly meet.
        let mut points = vec![
            pt(0.0, 0.0),
            pt(100.0, 0.0),
            pt(100.0, 100.0),
            pt(0.0, 100.0),
        ];
        assert_eq!(
            of(&Shape::Stroke {
                points: points.clone()
            }),
            None
        );
        points.push(pt(0.0, 5.0));
        assert!(matches!(
            of(&Shape::Stroke { points }),
            Some(Area::Of { inside, .. }) if (inside - 10_000.0).abs() < 1.0
        ));
    }

    #[test]
    fn a_figure_of_eight_says_it_crosses() {
        let points = vec![
            pt(0.0, 0.0),
            pt(100.0, 100.0),
            pt(100.0, 0.0),
            pt(0.0, 100.0),
        ];
        assert!(matches!(
            of(&Shape::Polygon { points }),
            Some(Area::Crossed { .. })
        ));
    }
}
