//! The sizes written beside lines and shapes, and typing them.

use crate::drawing::Shape;
use crate::geom::{Pt, pt};
use crate::mesh::View;
use crate::monitors;
use crate::outline::hull;
use crate::units::{Unit, inches};

/// Width to height: `16:9`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ratio(u8, u8);

pub const LANDSCAPE: Ratio = Ratio(16, 9);
pub const PORTRAIT: Ratio = Ratio(9, 16);
/// Proportions screens are sold in, and how near counts.
pub const RATIOS: [Ratio; 5] = [
    LANDSCAPE,
    Ratio(16, 10),
    Ratio(21, 9),
    Ratio(4, 3),
    PORTRAIT,
];
const ALIKE: f64 = 0.01;

impl Ratio {
    /// The usual one that a size has, upright too: a monitor may be on its side.
    pub fn of(size: Pt) -> Option<Self> {
        let ratio = size.x / size.y.max(1e-9);
        let is_near = |r: &Self| (ratio / r.wide() - 1.0).abs() < ALIKE;
        let upright = RATIOS.into_iter().map(Self::on_side);
        RATIOS.into_iter().chain(upright).find(is_near)
    }

    /// The one after it.
    #[must_use]
    pub fn next(self) -> Self {
        let place = |of: Self| RATIOS.iter().position(|r| *r == of);
        let now = place(self).or_else(|| place(self.on_side()));
        RATIOS[now.map_or(0, |i| i + 1) % RATIOS.len()]
    }

    /// How wide it is for its height.
    pub fn wide(self) -> f64 {
        f64::from(self.0) / f64::from(self.1)
    }

    /// The same on its side.
    #[must_use]
    pub fn on_side(self) -> Self {
        Self(self.1, self.0)
    }

    /// A size with these proportions and the diagonal of `size`.
    pub fn sized(self, size: Pt) -> Pt {
        let high = size.len() / self.wide().hypot(1.0);
        pt(high * self.wide(), high)
    }
}

impl std::fmt::Display for Ratio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.0, self.1)
    }
}

/// Width and height as written: `900 × 2100`.
pub fn text_of(size: Pt, unit: Unit) -> String {
    format!("{} × {}", unit.text(size.x), unit.text(size.y))
}

/// What's seen at a slant as it is from the front, where its size can be told.
fn straight(shape: &Shape) -> Option<Shape> {
    let model = shape.model().filter(|m| m.view() == View::Isometric)?;
    Some(Shape::Model(model.clone().aimed(View::Front)))
}

/// Whether its size is written beside it with all others: notes are all as large, and what
/// lives shows none.
pub fn is_told(shape: &Shape) -> bool {
    let is_alive = match shape.model() {
        Some(model) => model.kind().is_known_by_height(),
        None => shape.person().is_some(),
    };
    !is_alive && !matches!(shape, Shape::Note { .. })
}

/// A shape's size as written; `None` if it has none worth giving, as a pen stroke.
pub fn of(shape: &Shape, unit: Unit) -> Option<String> {
    if let Some(front) = straight(shape) {
        return of(&front, unit);
    }
    match shape {
        // Words are read, not measured.
        Shape::Stroke { .. } | Shape::Text { .. } => None,
        Shape::Line { a, b } | Shape::Measure { a, b } => Some(unit.text(a.dist(*b))),
        Shape::Screen { .. } => {
            let b = shape.frame();
            let diagonal = inches(pt(b.width(), b.height()).len());
            Some(match monitors::ratio(shape) {
                Some(wide) => format!("{diagonal} · {wide}"),
                None => diagonal,
            })
        }
        _ => {
            let b = shape.frame();
            let size = pt(b.width(), b.height());
            Some(if is_round(shape) {
                diameter(size, unit)
            } else {
                text_of(size, unit)
            })
        }
    }
}

/// The size of something round as written: `Ø 220`.
pub fn diameter(size: Pt, unit: Unit) -> String {
    format!("Ø {}", unit.text(size.x))
}

/// Whether two sides are the same, as those of a circle.
pub fn is_even(size: Pt) -> bool {
    (size.x - size.y).abs() < 0.5_f64.max(size.x * 0.002)
}

/// Whether its outline is a circle, as a ball's is, or a stool's from above.
pub fn is_round(shape: &Shape) -> bool {
    /// How much nearer to the middle a side is than a circle, at most: with 16 sides it's 2 %.
    const OFF: f64 = 0.025;
    let b = shape.frame();
    let size = pt(b.width(), b.height());
    if !is_even(size) || size.x <= 0.0 {
        return false;
    }
    match shape {
        Shape::Ellipse { .. } => true,
        Shape::Polygon { .. } | Shape::Figure { .. } | Shape::Model(_) => {
            let around = hull(&shape.lines().concat());
            let far = |p: Pt| p.dist(b.center()) / (size.x / 2.0);
            let next = around.iter().cycle().skip(1);
            let mut sides = around.iter().zip(next);
            around.len() > 2
                && sides
                    .all(|(p, q)| (far(*p) - 1.0).abs() < OFF && far(p.lerp(*q, 0.5)) > 1.0 - OFF)
        }
        _ => false,
    }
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
    if let Some(front) = straight(shape) {
        let Shape::Model(model) = retyped(&front, text, unit)? else {
            return None;
        };
        return Some(Shape::Model(model.aimed(View::Isometric)));
    }
    let new = resized(shape, text, unit)?;
    if shape.turn() == 0.0 {
        return Some(new);
    }
    let by = shape.frame().center() - new.frame().center();
    Some(new.map(|p| p + by))
}

/// Of two factors the one that changes more, for what's only scaled as a whole.
pub(crate) fn further(across: f64, up: f64) -> f64 {
    if across.ln().abs() >= up.ln().abs() {
        across
    } else {
        up
    }
}

fn resized(shape: &Shape, text: &str, unit: Unit) -> Option<Shape> {
    let text = text.trim().trim_start_matches(['Ø', 'ø', '⌀']);
    let b = shape.frame();
    let turn = shape.turn();
    match shape {
        Shape::Stroke { .. } | Shape::Note { .. } => None,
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
            let from = pt(b.min.x, b.max.y);
            let to = match unit.parse(text) {
                Some(d) if is_round(shape) => from + pt(d, -d),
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
                (None, Some(model)) if model.kind().keeps_proportions() => {
                    let to = rect_end(Pt::default(), pt(b.width(), b.height()), text, unit)?;
                    let across = to.x.abs() / b.width().max(1e-9);
                    let up = to.y.abs() / b.height().max(1e-9);
                    pt(b.width(), b.height()) * further(across, up)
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
    use crate::model::{Kind, Model};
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
        assert_eq!(LANDSCAPE.next().to_string(), "16:10");
        assert_eq!(
            Ratio::of(pt(900.0, 1600.0)).map(Ratio::next),
            Some(LANDSCAPE)
        );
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
        // So has what's round without being drawn as a circle, but not what only fits in one.
        for (kind, view, is) in [
            (Kind::Ball, View::Front, true),
            (Kind::Ball, View::Above, true),
            (Kind::Balloon, View::Front, false),
            (Kind::Riser, View::Front, false),
            (Kind::Strelitzia, View::Above, false),
        ] {
            let o = Shape::Model(Model::new(kind, view, Pt::default(), 0));
            assert_eq!(is_round(&o), is, "{kind:?} {view:?}");
        }
        let ball = Shape::Model(Model::new(Kind::Ball, View::Front, Pt::default(), 0));
        assert_eq!(of(&ball, Unit::Mm).unwrap(), "Ø 220");
        let large = retyped(&ball, "ø 650", Unit::Mm).unwrap();
        assert_eq!(of(&large, Unit::Mm).unwrap(), "Ø 650");
        let six = (0..6).map(|i| (f64::from(i) * std::f64::consts::TAU / 6.0).sin_cos());
        let points = six.map(|(y, x)| pt(x, y) * 100.0).collect();
        assert!(!is_round(&Shape::Polygon { points }));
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

    #[test]
    fn a_size_is_the_same_at_a_slant() {
        use crate::model::{Kind, Model};
        let table = Model::new(Kind::Table, View::Front, pt(0.0, 0.0), 0);
        let slanted = Shape::Model(table.clone().aimed(View::Isometric));
        let front = Shape::Model(table);
        assert_eq!(of(&slanted, Unit::Mm), of(&front, Unit::Mm));
        let [a, b] = [&slanted, &front].map(|s| retyped(s, "1200", Unit::Mm).unwrap());
        assert_eq!(of(&a, Unit::Mm), of(&b, Unit::Mm));
    }

    #[test]
    fn a_fan_keeps_its_proportions_whatever_is_typed_and_a_table_does_not() {
        let typed = |kind| {
            let model = Model::new(kind, View::Front, Pt::default(), 0);
            let b = model.frame();
            let text = format!("{}x{}", b.width() / 10.0, b.height() / 5.0);
            let new = retyped(&Shape::Model(model), &text, Unit::Cm)
                .unwrap()
                .frame();
            pt(new.width() / b.width(), new.height() / b.height())
        };
        for (kind, k) in [(Kind::Fan, pt(2.0, 2.0)), (Kind::Table, pt(1.0, 2.0))] {
            let is = typed(kind);
            assert!(is.dist(k) < 0.01, "{kind:?} {is:?}");
        }
    }
}
