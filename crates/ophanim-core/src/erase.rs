//! Rubbing out: what's left of a line after a round eraser passes over it.

use crate::drawing::{Drawing, Object, Shape};
use crate::geom::Pt;

/// Rubs out along the segment `from`–`to` with an eraser of radius `r`.
///
/// Strokes and lines lose the part under the eraser; other shapes go whole when it
/// touches their outline, or anywhere on a text or screen, and pictures stay.
pub fn erase(drawing: &mut Drawing, from: Pt, to: Pt, r: f64) {
    // Circles this close together leave scallops of under 4 % of the radius.
    let steps = (from.dist(to) / (r * 0.5)).ceil().max(1.0);
    let circles: Vec<Pt> = (0..=steps as u32)
        .map(|i| from.lerp(to, f64::from(i) / steps))
        .collect();
    drawing.replace_with(|o| {
        // Something to draw over: rubbing out a line on it mustn't take it away.
        if o.traits.locked || matches!(o.shape, Shape::Picture { .. }) {
            return None;
        }
        let reach = r + o.style.width / 2.0;
        if !circles.iter().any(|c| o.hit(*c, r)) {
            return None;
        }
        if !matches!(o.shape, Shape::Stroke { .. } | Shape::Line { .. }) {
            return Some(Vec::new());
        }
        let mut parts = o.shape.lines();
        for c in &circles {
            parts = parts.iter().flat_map(|p| cut(p, *c, reach)).collect();
        }
        let straight = matches!(o.shape, Shape::Line { .. });
        Some(
            parts
                .into_iter()
                .map(|points| match points[..] {
                    [a, b] if straight => Shape::Line { a, b },
                    _ => Shape::Stroke { points },
                })
                .collect(),
        )
    });
}

/// Whether an eraser at `p` is on paint, with nothing drawn over it there.
pub fn is_on_paint(drawing: &Drawing, p: Pt, r: f64) -> bool {
    let objects = drawing.objects().iter().filter(|o| !o.traits.locked);
    let has_paint = |o: &Object| {
        let left = o.paint.as_ref().and_then(|paint| paint.rubbed(p, p, r));
        left.is_some()
    };
    // The frontmost that it touches, one way or the other.
    let mut touched = objects.rev().filter_map(|o| {
        let has_paint = has_paint(o);
        (has_paint || o.hit(p, r)).then_some(has_paint)
    });
    touched.next().unwrap_or(false)
}

/// Rubs out only paint along `from`–`to`.
pub fn erase_paint(drawing: &mut Drawing, from: Pt, to: Pt, r: f64) {
    let objects = drawing.objects().iter().filter(|o| !o.traits.locked);
    let rubbed: Vec<_> = objects
        .filter_map(|o| Some((o.id, o.paint.as_ref()?.rubbed(from, to, r)?)))
        .collect();
    for (id, paint) in rubbed {
        drawing.set_paint(id, Some(paint).filter(|p| !p.is_empty()));
    }
}

/// The parts of a line outside the circle at `c`.
fn cut(points: &[Pt], c: Pt, r: f64) -> Vec<Vec<Pt>> {
    if let [only] = points {
        return if only.dist(c) < r {
            Vec::new()
        } else {
            vec![points.to_vec()]
        };
    }
    let mut parts = Vec::new();
    let mut part: Vec<Pt> = Vec::new();
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let Some((enter, leave)) = inside(a, b, c, r) else {
            if part.is_empty() {
                part.push(a);
            }
            part.push(b);
            continue;
        };
        if enter > 0.0 {
            if part.is_empty() {
                part.push(a);
            }
            part.push(a.lerp(b, enter));
        }
        parts.push(std::mem::take(&mut part));
        if leave < 1.0 {
            part.extend([a.lerp(b, leave), b]);
        }
    }
    parts.push(part);
    parts.retain(|p| p.len() > 1);
    parts
}

/// The stretch of the segment `a`–`b` inside the circle, as fractions of its length.
fn inside(a: Pt, b: Pt, c: Pt, r: f64) -> Option<(f64, f64)> {
    let (d, f) = (b - a, a - c);
    let qa = d.x * d.x + d.y * d.y;
    if qa == 0.0 {
        return (f.len() < r).then_some((0.0, 1.0));
    }
    let half_b = f.x * d.x + f.y * d.y;
    let disc = half_b * half_b - qa * (f.x * f.x + f.y * f.y - r * r);
    if disc <= 0.0 {
        return None;
    }
    let root = disc.sqrt();
    let (t0, t1) = ((-half_b - root) / qa, (-half_b + root) / qa);
    (t1 > 0.0 && t0 < 1.0).then_some((t0.max(0.0), t1.min(1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dash::Dash;
    use crate::drawing::{Rgb, Style};
    use crate::geom::pt;
    use crate::hand::Hand;

    const STYLE: Style = Style {
        color: Rgb::WHITE,
        width: 2.0,
        dash: Dash::Solid,
        hand: Hand::Clean,
    };

    fn after(shape: Shape, from: Pt, to: Pt, r: f64) -> Vec<Shape> {
        let mut d = Drawing::default();
        d.add(STYLE, shape);
        erase(&mut d, from, to, r);
        d.objects().iter().map(|o| o.shape.clone()).collect()
    }

    #[test]
    fn a_text_goes_when_its_letters_are_rubbed() {
        let text = Shape::Text {
            text: "a".to_owned(),
            a: pt(0.0, -300.0),
            b: pt(200.0, 0.0),
            turn: 0.0,
        };
        let p = pt(100.0, -150.0);
        assert!(after(text, p, p, 9.0).is_empty());
    }

    #[test]
    fn a_line_rubbed_in_the_middle_becomes_two() {
        let line = Shape::Line {
            a: pt(0.0, 0.0),
            b: pt(100.0, 0.0),
        };
        // Radius 9 and half the line's width: 10 either side.
        let p = pt(50.0, 0.0);
        assert_eq!(
            after(line, p, p, 9.0),
            vec![
                Shape::Line {
                    a: pt(0.0, 0.0),
                    b: pt(40.0, 0.0)
                },
                Shape::Line {
                    a: pt(60.0, 0.0),
                    b: pt(100.0, 0.0)
                },
            ]
        );
    }

    #[test]
    fn a_fast_swipe_leaves_nothing_behind() {
        let points = (0..=100).map(|i| pt(f64::from(i), 0.0)).collect();
        let left = after(
            Shape::Stroke { points },
            pt(-20.0, 0.0),
            pt(120.0, 0.0),
            5.0,
        );
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn nothing_changes_away_from_the_eraser() {
        let s = Shape::Stroke {
            points: vec![pt(0.0, 0.0), pt(5.0, 5.0)],
        };
        let p = pt(50.0, 50.0);
        assert_eq!(after(s.clone(), p, p, 9.0), vec![s]);
    }

    #[test]
    fn a_rectangle_goes_whole_when_its_outline_is_touched() {
        let rect = Shape::Rect {
            a: pt(0.0, 0.0),
            b: pt(100.0, 100.0),
            turn: 0.0,
        };
        let inside = pt(50.0, 50.0);
        assert_eq!(after(rect.clone(), inside, inside, 5.0).len(), 1);
        let edge = pt(100.0, 50.0);
        assert!(after(rect, edge, edge, 5.0).is_empty());
    }

    #[test]
    fn a_dot_can_be_rubbed_out() {
        let dot = Shape::Stroke {
            points: vec![pt(1.0, 1.0)],
        };
        let p = pt(0.0, 0.0);
        assert!(after(dot, p, p, 5.0).is_empty());
    }
}
