//! Rubbing out: what's left of a line after a round eraser passes over it.

use crate::drawing::{Drawing, Object, Shape};
use crate::geom::{Pt, polyline_distance, segments_cross};
use crate::paint::Paint;

/// Rubs out along the segment `from`–`to` with an eraser of radius `r`.
///
/// Strokes, lines and drawn shapes lose the part under the eraser; other things go whole
/// when it touches their outline, or anywhere on a text, note or screen, and pictures stay.
pub fn erase(drawing: &mut Drawing, from: Pt, to: Pt, r: f64) {
    let circles = circles(from, to, r);
    let sights = in_sight(drawing, &circles);
    let mut place = 0;
    let has_flat = drawing.view().is_drawn_on();
    drawing.replace_with(|o| {
        let circles: Vec<Pt> = seen_at(&sights, place).collect();
        place += 1;
        // Something to draw over: rubbing out a line on it mustn't take it away.
        let is_away = !has_flat && o.shape.model().is_none();
        if is_away || o.traits.locked || matches!(o.shape, Shape::Picture { .. }) {
            return None;
        }
        let reach = r + o.style.width / 2.0;
        if !circles.iter().any(|c| o.hit(*c, r)) {
            return None;
        }
        if !is_line(&o.shape) {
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

/// Whether it's only its lines, so that part of it can go.
fn is_line(shape: &Shape) -> bool {
    matches!(
        shape,
        Shape::Stroke { .. }
            | Shape::Line { .. }
            | Shape::Rect { .. }
            | Shape::Ellipse { .. }
            | Shape::Polygon { .. }
    )
}

/// Takes away whole whatever the eraser touches along `from`–`to`, and every line that's
/// connected to it, over as many as it takes. Pictures and locked ones stay.
pub fn erase_connected(drawing: &mut Drawing, from: Pt, to: Pt, r: f64) {
    let circles = circles(from, to, r);
    let sights = in_sight(drawing, &circles);
    let objects = drawing.objects();
    let is_free = |o: &Object| {
        !o.traits.locked && !matches!(o.shape, Shape::Picture { .. }) && drawing.reaches(o)
    };
    let mut gone = vec![false; objects.len()];
    let mut next: Vec<usize> = (0..objects.len())
        .filter(|&place| {
            let o = &objects[place];
            is_free(o) && seen_at(&sights, place).any(|c| o.hit(c, r))
        })
        .collect();
    for &place in &next {
        gone[place] = true;
    }
    let lines: Vec<_> = objects
        .iter()
        .map(|o| {
            let is_joining = is_free(o) && is_line(&o.shape);
            is_joining.then(|| (o.shape.lines(), o.shape.bounds(), o.style.width / 2.0))
        })
        .collect();
    while let Some(place) = next.pop() {
        let Some((a, a_box, a_wide)) = &lines[place] else {
            continue;
        };
        for (other, found) in lines.iter().enumerate() {
            let Some((b, b_box, b_wide)) = found.as_ref().filter(|_| !gone[other]) else {
                continue;
            };
            // Ends drawn a hair apart still meet.
            let near = a_wide + b_wide + JOINS;
            if a_box.meets(b_box, near) && meet(a, b, near) {
                gone[other] = true;
                next.push(other);
            }
        }
    }
    let ids = objects.iter().zip(&gone).filter(|(_, gone)| **gone);
    let ids: Vec<_> = ids.map(|(o, _)| o.id).collect();
    if !ids.is_empty() {
        drawing.remove(&ids);
    }
}

/// The straight pieces of some lines.
fn pieces(lines: &[Vec<Pt>]) -> Vec<[Pt; 2]> {
    let pairs = lines.iter().flat_map(|l| l.windows(2));
    pairs.map(|w| [w[0], w[1]]).collect()
}

/// How far apart two lines still are connected, besides their widths, millimetres.
const JOINS: f64 = 2.0;

/// Whether some of these lines cross some of those, or come this near.
fn meet(a: &[Vec<Pt>], b: &[Vec<Pt>], near: f64) -> bool {
    let touches = |from: &[Vec<Pt>], to: &[Vec<Pt>]| {
        let mut points = from.iter().flatten();
        points.any(|p| to.iter().any(|line| polyline_distance(*p, line) <= near))
    };
    touches(a, b) || touches(b, a) || {
        let other = pieces(b);
        pieces(a)
            .iter()
            .any(|[p, q]| other.iter().any(|[s, t]| segments_cross(*p, *q, *s, *t)))
    }
}

/// Where a round eraser is on its way.
fn circles(from: Pt, to: Pt, r: f64) -> Vec<Pt> {
    // Circles this close together leave scallops of under 4 % of the radius.
    let steps = (from.dist(to) / (r * 0.5)).ceil().max(1.0);
    (0..=steps as u32)
        .map(|i| from.lerp(to, f64::from(i) / steps))
        .collect()
}

/// These points, each with the place of the frontmost thing that hides what's behind it
/// there: nobody rubs out what they can't see.
fn in_sight(drawing: &Drawing, points: &[Pt]) -> Vec<(Pt, usize)> {
    let front = |p: Pt| drawing.objects().iter().rposition(|o| o.covers(p));
    points
        .iter()
        .map(|p| (*p, front(*p).unwrap_or(0)))
        .collect()
}

/// Those points where the object at `place` isn't hidden.
fn seen_at(sights: &[(Pt, usize)], place: usize) -> impl Iterator<Item = Pt> {
    let seen = sights.iter().filter(move |(_, front)| place >= *front);
    seen.map(|(p, _)| *p)
}

/// Whether an eraser at `p` is on paint, with nothing drawn over it there.
pub fn is_on_paint(drawing: &Drawing, p: Pt, r: f64) -> bool {
    let front = in_sight(drawing, &[p]);
    let front = front.first().map_or(0, |(_, front)| *front);
    let seen = drawing.objects().iter().skip(front);
    let objects = seen.filter(|o| !o.traits.locked && drawing.reaches(o));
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
    let sights = in_sight(drawing, &circles(from, to, r));
    let objects = drawing.objects().iter().enumerate();
    let rubbed: Vec<_> = objects
        .filter(|(_, o)| !o.traits.locked && drawing.reaches(o))
        .filter_map(|(place, o)| {
            let was = o.paint.as_ref()?;
            let left = seen_at(&sights, place).fold(None, |left: Option<Paint>, p| {
                left.as_ref().unwrap_or(was).rubbed(p, p, r).or(left)
            });
            Some((o.id, left?))
        })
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
    use crate::mesh::View;
    use crate::model::{Kind, Model};

    const STYLE: Style = Style {
        color: Rgb::WHITE,
        width: 2.0,
        dash: Dash::Solid,
        heads: crate::heads::Heads::None,
    };

    fn after(shape: Shape, from: Pt, to: Pt, r: f64) -> Vec<Shape> {
        let mut d = Drawing::default();
        d.add(STYLE, shape);
        erase(&mut d, from, to, r);
        d.objects().iter().map(|o| o.shape.clone()).collect()
    }

    #[test]
    fn what_something_solid_hides_is_not_rubbed_out() {
        let mut d = Drawing::default();
        let line = Shape::Line {
            a: pt(-3000.0, -400.0),
            b: pt(3000.0, -400.0),
        };
        d.add(STYLE, line.clone());
        let sofa = Model::new(Kind::Sofa, View::Front, pt(0.0, 0.0), 0);
        d.add(STYLE, Shape::Model(sofa));
        let here = pt(300.0, -400.0);
        assert!(d.objects()[1].covers(here));
        erase(&mut d, here, here, 5.0);
        assert_eq!(d.objects()[0].shape, line);
        // Beside it, it is.
        erase(&mut d, pt(2500.0, -400.0), pt(2500.0, -400.0), 5.0);
        assert_eq!(d.objects().len(), 3);
        // Where the line is hidden, so is its paint.
        let id = d.objects()[0].id;
        d.puff(id, here, 10.0, Rgb::WHITE, true);
        let painted = d.clone();
        assert!(!is_on_paint(&d, here, 20.0));
        erase_paint(&mut d, here, here, 20.0);
        assert_eq!(d, painted);
    }

    #[test]
    fn paint_on_what_is_not_seen_from_there_stays() {
        let mut d = Drawing::default();
        let rect = Shape::Rect {
            a: pt(0.0, -500.0),
            b: pt(500.0, 0.0),
            turn: 0.0,
        };
        let id = d.add(STYLE, rect);
        let here = pt(250.0, -250.0);
        d.puff(id, here, 10.0, Rgb::WHITE, true);
        d.aim(View::Left);
        let painted = d.clone();
        assert!(!is_on_paint(&d, here, 20.0));
        erase_paint(&mut d, here, here, 20.0);
        assert_eq!(d, painted);
        d.aim(View::Front);
        assert!(is_on_paint(&d, here, 20.0));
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
    fn what_is_connected_goes_together() {
        let line = |a: (f64, f64), b: (f64, f64)| Shape::Line {
            a: pt(a.0, a.1),
            b: pt(b.0, b.1),
        };
        let mut d = Drawing::default();
        // A corner, a line across the second, and one on its own.
        d.add(STYLE, line((0.0, 0.0), (100.0, 0.0)));
        d.add(STYLE, line((100.0, 0.0), (100.0, 100.0)));
        d.add(STYLE, line((50.0, 50.0), (150.0, 50.0)));
        let alone = line((500.0, 0.0), (600.0, 0.0));
        d.add(STYLE, alone.clone());
        erase_connected(&mut d, pt(20.0, 0.0), pt(20.0, 0.0), 5.0);
        let left: Vec<_> = d.objects().iter().map(|o| o.shape.clone()).collect();
        assert_eq!(left, [alone]);
    }

    #[test]
    fn a_rectangle_loses_only_what_is_rubbed() {
        let rect = Shape::Rect {
            a: pt(0.0, 0.0),
            b: pt(100.0, 100.0),
            turn: 0.0,
        };
        let inside = pt(50.0, 50.0);
        assert_eq!(after(rect.clone(), inside, inside, 5.0).len(), 1);
        let edge = pt(100.0, 50.0);
        let left = after(rect, edge, edge, 5.0);
        assert!(left.iter().all(|s| matches!(s, Shape::Stroke { .. })) && !left.is_empty());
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
