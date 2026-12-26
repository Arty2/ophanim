//! The sizes written beside lines and shapes, and typing them.

use crate::drawing::Shape;
use crate::geom::{Pt, pt};
use crate::mesh::View;
use crate::units::{Unit, inches};

/// Proportions screens are sold in, and how near counts.
const ASPECTS: [(f64, f64); 5] = [
    (16.0, 9.0),
    (16.0, 10.0),
    (21.0, 9.0),
    (4.0, 3.0),
    (9.0, 16.0),
];
const ALIKE: f64 = 0.01;

/// Width and height as written: `900 × 2100`.
pub fn text_of(size: Pt, unit: Unit) -> String {
    format!("{} × {}", unit.text(size.x), unit.text(size.y))
}

/// The proportions of a screen after the ones it has.
pub fn next_aspect(size: Pt) -> f64 {
    let now = aspect(size).map_or(0, |i| i + 1);
    let (w, h) = ASPECTS[now % ASPECTS.len()];
    w / h
}

fn aspect(size: Pt) -> Option<usize> {
    let ratio = size.x / size.y.max(1e-9);
    ASPECTS
        .iter()
        .position(|(w, h)| (ratio / (w / h) - 1.0).abs() < ALIKE)
}

/// A shape's size as written; `None` if it has none worth giving, as a pen stroke.
pub fn of(shape: &Shape, unit: Unit) -> Option<String> {
    match shape {
        Shape::Stroke { .. } => None,
        Shape::Line { a, b } | Shape::Measure { a, b } => Some(unit.text(a.dist(*b))),
        // A text's height is what matters.
        Shape::Text { .. } => Some(unit.text(shape.frame().height())),
        Shape::Screen { .. } => {
            let b = shape.frame();
            let size = pt(b.width(), b.height());
            let diagonal = inches(size.len());
            Some(match aspect(size).map(|i| ASPECTS[i]) {
                Some((w, h)) => format!("{diagonal} · {w}:{h}"),
                None => diagonal,
            })
        }
        Shape::Ellipse { .. } if is_circle(shape) => {
            Some(format!("Ø {}", unit.text(shape.frame().width())))
        }
        _ => {
            let b = shape.frame();
            Some(text_of(pt(b.width(), b.height()), unit))
        }
    }
}

fn is_circle(shape: &Shape) -> bool {
    let b = shape.frame();
    matches!(shape, Shape::Ellipse { .. }) && (b.width() - b.height()).abs() < 0.5
}

/// The angle of a line from `a` to `b` in degrees, counterclockwise from straight right.
pub fn angle(a: Pt, b: Pt) -> f64 {
    let degrees = (a.y - b.y).atan2(b.x - a.x).to_degrees().rem_euclid(360.0);
    if degrees >= 359.5 { 0.0 } else { degrees }
}

/// Where a line from `a` towards `b` ends once `text` is typed: a length, and an angle
/// after `@` if wanted (`2400 @ 45`).
pub fn line_end(a: Pt, b: Pt, text: &str, unit: Unit) -> Option<Pt> {
    let (length, turn) = match text.split_once('@') {
        None => (text, angle_exact(a, b)),
        Some((length, turn)) => {
            let turn = turn.trim().trim_end_matches('°').replace(',', ".");
            (length, turn.parse::<f64>().ok()?.to_radians())
        }
    };
    let length = if length.trim().is_empty() {
        a.dist(b)
    } else {
        unit.parse(length)?
    };
    (turn.is_finite()).then(|| a + pt(turn.cos(), -turn.sin()) * length)
}

fn angle_exact(a: Pt, b: Pt) -> f64 {
    (a.y - b.y).atan2(b.x - a.x)
}

/// The corner opposite `a`, on `b`'s side of it, once `text` is typed: `900 x 2100`, or
/// only the width.
pub fn rect_end(a: Pt, b: Pt, text: &str, unit: Unit) -> Option<Pt> {
    let size = b - a;
    let mut sides = text.split(['x', 'X', '×', '*']);
    let w = unit.parse(sides.next()?)?;
    let h = match sides.next() {
        // `900 x`, on the way to `900 x 2100`.
        Some(h) if !h.trim().is_empty() => unit.parse(h)?,
        _ => size.y.abs(),
    };
    if sides.next().is_some() {
        return None;
    }
    Some(a + pt(w.copysign(size.x), h.copysign(size.y)))
}

/// `shape` with the size typed.
///
/// A line keeps its first point and direction, a person or picture where it stands, and the
/// others their bottom-left corner. One number is a circle's diameter, a person's or
/// picture's height (the proportions stay) and a rectangle's width. What's turned stays about its middle.
pub fn retyped(shape: &Shape, text: &str, unit: Unit) -> Option<Shape> {
    let new = resized(shape, text, unit)?;
    if shape.turn() == 0.0 {
        return Some(new);
    }
    let by = shape.frame().center() - new.frame().center();
    Some(new.map(|p| p + by))
}

fn resized(shape: &Shape, text: &str, unit: Unit) -> Option<Shape> {
    let b = shape.frame();
    let turn = shape.turn();
    match shape {
        Shape::Stroke { .. } => None,
        Shape::Line { a, b } => Some(Shape::Line {
            a: *a,
            b: line_end(*a, *b, text, unit)?,
        }),
        Shape::Measure { a, b } => Some(Shape::Measure {
            a: *a,
            b: line_end(*a, *b, text, unit)?,
        }),
        Shape::Rect { .. } => {
            let from = pt(b.min.x, b.max.y);
            let to = rect_end(from, pt(b.max.x, b.min.y), text, unit)?;
            Some(Shape::Rect {
                a: from,
                b: to,
                turn,
            })
        }
        Shape::Ellipse { .. } | Shape::Polygon { .. } | Shape::Figure { .. } => {
            let text = text.trim().trim_start_matches(['Ø', 'ø']);
            let from = pt(b.min.x, b.max.y);
            let to = match unit.parse(text) {
                Some(d) if is_circle(shape) => from + pt(d, -d),
                _ => rect_end(from, pt(b.max.x, b.min.y), text, unit)?,
            };
            let across = (to.x - from.x) / b.width().max(1e-9);
            let up = (from.y - to.y) / b.height().max(1e-9);
            Some(shape.map(|p| {
                pt(
                    from.x + (p.x - from.x) * across,
                    from.y + (p.y - from.y) * up,
                )
            }))
        }
        // `55"`, with what's written after it left out.
        Shape::Screen { .. } => {
            let diagonal = text.split('·').next()?.trim();
            let diagonal = diagonal.trim_end_matches(['"', '″']).replace(',', ".");
            let mm = Unit::Mm.parse(&format!("{diagonal}\""))?;
            let k = mm / pt(b.width(), b.height()).len().max(1e-9);
            Some(shape.map(|p| b.center() + (p - b.center()) * k))
        }
        Shape::Symbol { .. } | Shape::Picture { .. } | Shape::Text { .. } | Shape::Model(_) => {
            let size = match (unit.parse(text), shape.model()) {
                // Someone is known by their height, also from above, a table by its width.
                (Some(h), Some(model)) if model.kind().is_known_by_height() => {
                    pt(b.width(), b.height()) * (h / model.size()[2].max(1e-9))
                }
                (Some(w), Some(_)) => pt(w, b.height() * w / b.width().max(1e-9)),
                (Some(h), None) => pt(b.width() * h / b.height().max(1e-9), h),
                (None, _) => rect_end(Pt::default(), pt(b.width(), b.height()), text, unit)?,
            };
            // Text is read from its start.
            let is_text = matches!(shape, Shape::Text { .. });
            let is_above = shape.view() == Some(View::Above);
            let foot = pt(
                if is_text { b.min.x } else { b.center().x },
                if is_above { b.center().y } else { b.max.y },
            );
            let size = if is_text {
                pt(b.width() * size.y / b.height().max(1e-9), size.y)
            } else {
                size
            };
            let (across, up) = (size.x / b.width().max(1e-9), size.y / b.height().max(1e-9));
            Some(shape.map(|p| {
                pt(
                    foot.x + (p.x - foot.x) * across,
                    foot.y + (p.y - foot.y) * up,
                )
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbol::Symbol;

    fn near(a: Pt, b: Pt) {
        assert!(a.dist(b) < 1e-6, "{a:?} {b:?}");
    }

    #[test]
    fn lengths_are_millimetres_unless_they_say() {
        for (text, mm) in [
            ("2400", 2400.0),
            (" 2.4 m", 2400.0),
            ("2,4m", 2400.0),
            ("240cm", 2400.0),
            ("35 mm", 35.0),
        ] {
            assert!((Unit::Mm.parse(text).unwrap() - mm).abs() < 1e-9, "{text}");
        }
        for text in ["", "0", "-5", "abc", "NaN", "inf", "1e99", "200m"] {
            assert_eq!(Unit::Mm.parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_screen_is_sized_by_its_diagonal() {
        let screen = Shape::Screen {
            a: pt(0.0, 0.0),
            b: pt(1600.0, 900.0),
            turn: 0.0,
        };
        let sold = retyped(&screen, "55\" · 16:9", Unit::Mm).unwrap();
        assert_eq!(of(&sold, Unit::Mm).unwrap(), "55\" · 16:9");
        near(sold.frame().center(), pt(800.0, 450.0));
        assert!((sold.frame().width() - 1217.6).abs() < 0.1);
        assert!((next_aspect(pt(1600.0, 900.0)) - 1.6).abs() < 1e-9);
        assert!((next_aspect(pt(900.0, 1600.0)) - 16.0 / 9.0).abs() < 1e-9);
    }

    #[test]
    fn a_typed_line_keeps_its_start_and_direction_or_takes_an_angle() {
        let a = pt(100.0, -100.0);
        near(
            line_end(a, pt(100.0, -300.0), "1000", Unit::Mm).unwrap(),
            pt(100.0, -1100.0),
        );
        near(
            line_end(a, pt(500.0, -100.0), "1000 @ 90°", Unit::Mm).unwrap(),
            pt(100.0, -1100.0),
        );
        near(
            line_end(a, pt(500.0, -100.0), "@180", Unit::Mm).unwrap(),
            pt(-300.0, -100.0),
        );
        assert_eq!(line_end(a, a, "1000@", Unit::Mm), None);
        assert!((angle(a, pt(100.0, -300.0)) - 90.0).abs() < 1e-9);
    }

    #[test]
    fn a_typed_rectangle_grows_from_its_corner() {
        let (a, b) = (pt(0.0, 0.0), pt(-10.0, -20.0));
        near(
            rect_end(a, b, "900 x 2100", Unit::Mm).unwrap(),
            pt(-900.0, -2100.0),
        );
        near(rect_end(a, b, "900", Unit::Mm).unwrap(), pt(-900.0, -20.0));
        near(rect_end(a, b, "900×", Unit::Mm).unwrap(), pt(-900.0, -20.0));
        assert_eq!(rect_end(a, b, "1x2x3", Unit::Mm), None);
        let rect = Shape::Rect {
            a: pt(0.0, -50.0),
            b: pt(100.0, 0.0),
            turn: 0.0,
        };
        let b = retyped(&rect, "900 × 2100", Unit::Mm).unwrap().bounds();
        near(b.min, pt(0.0, -2100.0));
        near(b.max, pt(900.0, 0.0));
        assert_eq!(of(&rect, Unit::Mm).unwrap(), "100 × 50");
    }

    #[test]
    fn a_circle_has_a_diameter() {
        let circle = Shape::Ellipse {
            a: pt(0.0, -100.0),
            b: pt(100.0, 0.0),
            turn: 0.0,
        };
        assert_eq!(of(&circle, Unit::Mm).unwrap(), "Ø 100");
        for typed in ["Ø 600", "600"] {
            let b = retyped(&circle, typed, Unit::Mm).unwrap().bounds();
            near(b.min, pt(0.0, -600.0));
            near(b.max, pt(600.0, 0.0));
        }
        let oval = retyped(&circle, "600x300", Unit::Mm).unwrap();
        assert_eq!(of(&oval, Unit::Mm).unwrap(), "600 × 300");
    }

    #[test]
    fn a_persons_typed_height_keeps_them_standing_and_in_proportion() {
        let at = Symbol::Person.standing_at(500.0);
        let person = Shape::Symbol {
            symbol: Symbol::Person,
            a: at.min,
            b: at.max,
            turn: 0.0,
            mirrored: false,
        };
        let b = retyped(&person, "1130", Unit::Mm).unwrap().bounds();
        assert!((b.width() - at.width() / 2.0).abs() < 1e-6);
        assert!(b.max.y.abs() < 1e-6 && (b.center().x - 500.0).abs() < 1e-6);
    }
}
