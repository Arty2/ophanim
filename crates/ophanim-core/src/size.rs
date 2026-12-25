//! The sizes written beside lines and shapes, and typing them: whole millimetres, as on a
//! construction drawing, so `2400` is 2.4 m.

use crate::drawing::Shape;
use crate::geom::{Pt, pt};

/// The longest length that can be typed, millimetres: 100 m.
const LONGEST: f64 = 100_000.0;

/// A length as written: `2400`.
pub fn text(mm: f64) -> String {
    format!("{mm:.0}")
}

/// Width and height as written: `900 × 2100`.
pub fn text_of(size: Pt) -> String {
    format!("{} × {}", text(size.x), text(size.y))
}

/// A shape's size as written; `None` if it has none worth giving, as a pen stroke.
pub fn of(shape: &Shape) -> Option<String> {
    match shape {
        Shape::Stroke { .. } => None,
        Shape::Line { a, b } => Some(text(a.dist(*b))),
        Shape::Ellipse { .. } if is_circle(shape) => {
            Some(format!("Ø {}", text(shape.frame().width())))
        }
        _ => {
            let b = shape.frame();
            Some(text_of(pt(b.width(), b.height())))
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

/// A length: millimetres, or with a unit of its own (`2.4m`, `240 cm`), with a point or a
/// comma. `None` if it isn't one, or is nothing or too long.
pub fn parse(text: &str) -> Option<f64> {
    let text = text.trim().to_lowercase().replace(',', ".");
    let (number, unit) = [("mm", 1.0), ("cm", 10.0), ("m", 1000.0)]
        .into_iter()
        .find_map(|(u, mm)| Some((text.strip_suffix(u)?, mm)))
        .unwrap_or((&text, 1.0));
    let mm = number.trim().parse::<f64>().ok()? * unit;
    (mm > 0.0 && mm <= LONGEST).then_some(mm)
}

/// Where a line from `a` towards `b` ends once `text` is typed: a length, and an angle
/// after `@` if wanted (`2400 @ 45`).
pub fn line_end(a: Pt, b: Pt, text: &str) -> Option<Pt> {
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
        parse(length)?
    };
    (turn.is_finite()).then(|| a + pt(turn.cos(), -turn.sin()) * length)
}

fn angle_exact(a: Pt, b: Pt) -> f64 {
    (a.y - b.y).atan2(b.x - a.x)
}

/// The corner opposite `a`, on `b`'s side of it, once `text` is typed: `900 x 2100`, or
/// only the width.
pub fn rect_end(a: Pt, b: Pt, text: &str) -> Option<Pt> {
    let size = b - a;
    let mut sides = text.split(['x', 'X', '×', '*']);
    let w = parse(sides.next()?)?;
    let h = match sides.next() {
        // `900 x`, on the way to `900 x 2100`.
        Some(h) if !h.trim().is_empty() => parse(h)?,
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
pub fn retyped(shape: &Shape, text: &str) -> Option<Shape> {
    let new = resized(shape, text)?;
    if shape.turn() == 0.0 {
        return Some(new);
    }
    let by = shape.frame().center() - new.frame().center();
    Some(new.map(|p| p + by))
}

fn resized(shape: &Shape, text: &str) -> Option<Shape> {
    let b = shape.frame();
    let turn = shape.turn();
    match shape {
        Shape::Stroke { .. } => None,
        Shape::Line { a, b } => Some(Shape::Line {
            a: *a,
            b: line_end(*a, *b, text)?,
        }),
        Shape::Rect { .. } => {
            let from = pt(b.min.x, b.max.y);
            let to = rect_end(from, pt(b.max.x, b.min.y), text)?;
            Some(Shape::Rect {
                a: from,
                b: to,
                turn,
            })
        }
        Shape::Ellipse { .. } | Shape::Polygon { .. } => {
            let text = text.trim().trim_start_matches(['Ø', 'ø']);
            let from = pt(b.min.x, b.max.y);
            let to = match parse(text) {
                Some(d) if is_circle(shape) => from + pt(d, -d),
                _ => rect_end(from, pt(b.max.x, b.min.y), text)?,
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
        Shape::Symbol { .. } | Shape::Picture { .. } => {
            let size = match parse(text) {
                Some(h) => pt(b.width() * h / b.height().max(1e-9), h),
                None => rect_end(Pt::default(), pt(b.width(), b.height()), text)?,
            };
            let foot = pt(b.center().x, b.max.y);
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
            assert!((parse(text).unwrap() - mm).abs() < 1e-9, "{text}");
        }
        for text in ["", "0", "-5", "abc", "NaN", "inf", "1e99", "200m"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_typed_line_keeps_its_start_and_direction_or_takes_an_angle() {
        let a = pt(100.0, -100.0);
        near(
            line_end(a, pt(100.0, -300.0), "1000").unwrap(),
            pt(100.0, -1100.0),
        );
        near(
            line_end(a, pt(500.0, -100.0), "1000 @ 90°").unwrap(),
            pt(100.0, -1100.0),
        );
        near(
            line_end(a, pt(500.0, -100.0), "@180").unwrap(),
            pt(-300.0, -100.0),
        );
        assert_eq!(line_end(a, a, "1000@"), None);
        assert!((angle(a, pt(100.0, -300.0)) - 90.0).abs() < 1e-9);
    }

    #[test]
    fn a_typed_rectangle_grows_from_its_corner() {
        let (a, b) = (pt(0.0, 0.0), pt(-10.0, -20.0));
        near(rect_end(a, b, "900 x 2100").unwrap(), pt(-900.0, -2100.0));
        near(rect_end(a, b, "900").unwrap(), pt(-900.0, -20.0));
        near(rect_end(a, b, "900×").unwrap(), pt(-900.0, -20.0));
        assert_eq!(rect_end(a, b, "1x2x3"), None);
        let rect = Shape::Rect {
            a: pt(0.0, -50.0),
            b: pt(100.0, 0.0),
            turn: 0.0,
        };
        let b = retyped(&rect, "900 × 2100").unwrap().bounds();
        near(b.min, pt(0.0, -2100.0));
        near(b.max, pt(900.0, 0.0));
        assert_eq!(of(&rect).unwrap(), "100 × 50");
    }

    #[test]
    fn a_circle_has_a_diameter() {
        let circle = Shape::Ellipse {
            a: pt(0.0, -100.0),
            b: pt(100.0, 0.0),
            turn: 0.0,
        };
        assert_eq!(of(&circle).unwrap(), "Ø 100");
        for typed in ["Ø 600", "600"] {
            let b = retyped(&circle, typed).unwrap().bounds();
            near(b.min, pt(0.0, -600.0));
            near(b.max, pt(600.0, 0.0));
        }
        let oval = retyped(&circle, "600x300").unwrap();
        assert_eq!(of(&oval).unwrap(), "600 × 300");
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
        let b = retyped(&person, "1130").unwrap().bounds();
        assert!((b.width() - at.width() / 2.0).abs() < 1e-6);
        assert!(b.max.y.abs() < 1e-6 && (b.center().x - 500.0).abs() < 1e-6);
    }
}
