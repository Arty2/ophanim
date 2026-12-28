//! Arrowheads: at which ends of a line they are, and what they look like.

use serde::{Deserialize, Serialize};

use crate::drawing::{Shape, Style};
use crate::geom::{Pt, pt};

/// The ends of a line that have an arrowhead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Heads {
    #[default]
    None,
    /// Where it was drawn to.
    End,
    /// Where it was drawn from.
    Start,
    Both,
}

/// How long an arrowhead's sides are, in line widths, and at most, of the line's length.
const LONG: f64 = 8.0;
const MOST: f64 = 0.4;
/// How far its sides are from the line, degrees.
const WIDE: f64 = 28.0;
/// An end this near to where it was is the same one, millimetres.
const SAME: f64 = 1e-6;

impl Heads {
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }

    /// The next one round: none, at its end, at its start, at both.
    pub fn next(self) -> Self {
        match self {
            Self::None => Self::End,
            Self::End => Self::Start,
            Self::Start => Self::Both,
            Self::Both => Self::None,
        }
    }

    fn of([start, end]: [bool; 2]) -> Self {
        match (start, end) {
            (false, false) => Self::None,
            (false, true) => Self::End,
            (true, false) => Self::Start,
            (true, true) => Self::Both,
        }
    }

    /// Whether there's one at its start, and at its end.
    fn at(self) -> [bool; 2] {
        [
            matches!(self, Self::Start | Self::Both),
            matches!(self, Self::End | Self::Both),
        ]
    }

    /// Those that a part of a line keeps: the ones at the ends it still has.
    pub(crate) fn left_on(self, whole: &Shape, part: &Shape) -> Self {
        if self.is_none() || whole == part {
            return self;
        }
        let ([start, end], Some(whole), Some(part)) = (self.at(), ends(whole), ends(part)) else {
            return Self::None;
        };
        let is_same = |i: usize| whole[i].dist(part[i]) < SAME;
        Self::of([start && is_same(0), end && is_same(1)])
    }
}

/// How far an arrowhead reaches from the line's end at most, millimetres.
pub fn reach(style: Style) -> f64 {
    if style.heads.is_none() {
        0.0
    } else {
        LONG * style.width
    }
}

/// Whether it's a line that can have arrowheads.
pub(crate) fn can_have(shape: &Shape) -> bool {
    ends(shape).is_some()
}

/// Where a line begins and ends; `None` for what's no line.
pub(crate) fn ends(shape: &Shape) -> Option<[Pt; 2]> {
    match shape {
        Shape::Line { a, b } => Some([*a, *b]),
        Shape::Stroke { points } => match points.as_slice() {
            [first, .., last] => Some([*first, *last]),
            _ => None,
        },
        _ => None,
    }
}

/// The arrowheads of a line, each as a line around its tip.
pub(crate) fn heads(shape: &Shape, style: Style) -> Vec<Vec<Pt>> {
    if style.heads.is_none() || !can_have(shape) {
        return Vec::new();
    }
    let mut line = shape.lines().concat();
    let long: f64 = line.windows(2).map(|w| w[0].dist(w[1])).sum();
    let side = (LONG * style.width).min(MOST * long);
    if side <= 0.0 {
        return Vec::new();
    }
    let [start, end] = style.heads.at();
    let mut heads = Vec::new();
    if start {
        heads.extend(head(&line, side));
    }
    if end {
        line.reverse();
        heads.extend(head(&line, side));
    }
    heads
}

/// The arrowhead where a line begins. It points along the line as it goes that far, not as its
/// very end does: that may be a hook.
fn head(line: &[Pt], side: f64) -> Option<Vec<Pt>> {
    let tip = *line.first()?;
    let far = line.iter().find(|p| p.dist(tip) >= side * 0.7);
    let back = *far.or(line.last())? - tip;
    let long = back.dist(Pt::default());
    if long <= 0.0 {
        return None;
    }
    let back = back * (side / long);
    let turned = |by: f64| tip + back.turned(by, pt(0.0, 0.0));
    Some(vec![turned(WIDE), tip, turned(-WIDE)])
}

/// The arrowheads of a line that's partly behind something, by what's seen of it: those whose
/// tips are. Only for one that has any.
pub fn seen(whole: &Shape, shown: &Shape, style: Style) -> Option<Shape> {
    if style.heads.is_none() {
        return None;
    }
    let shown = shown.lines();
    let mut lines = heads(whole, style);
    lines.retain(|head| {
        let mut ends = shown.iter().flat_map(|l| [l.first(), l.last()]).flatten();
        ends.any(|p| p.dist(head[1]) < SAME)
    });
    (!lines.is_empty()).then_some(Shape::Figure { lines })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dash::Dash;
    use crate::drawing::Rgb;

    fn with(heads: Heads) -> Style {
        Style {
            color: Rgb::WHITE,
            width: 5.0,
            dash: Dash::Solid,
            heads,
        }
    }

    fn line() -> Shape {
        Shape::Line {
            a: pt(0.0, 0.0),
            b: pt(1000.0, 0.0),
        }
    }

    #[test]
    fn they_go_round_and_are_at_the_ends_they_say() {
        let mut now = Heads::None;
        let mut tips = Vec::new();
        for _ in 0..4 {
            now = now.next();
            let all = heads(&line(), with(now));
            tips.push(all.iter().map(|h| h[1].x).collect::<Vec<_>>());
            for h in all {
                // Its sides go back along the line.
                assert!(h[0].x > 0.0 && h[0].x < 1000.0 && h[2].x == h[0].x);
                assert!((h[0].dist(h[1]) - 40.0).abs() < 1e-9);
            }
        }
        assert!(now.is_none());
        assert_eq!(tips, [vec![1000.0], vec![0.0], vec![0.0, 1000.0], vec![]]);
    }

    #[test]
    fn they_are_seen_isometrically_too() {
        let seen = line().on_wall(crate::mesh::View::Isometric).unwrap();
        assert_eq!(heads(&seen, with(Heads::Both)).len(), 2);
    }

    #[test]
    fn they_are_at_the_same_end_from_the_side() {
        use crate::mesh::View;
        let (low, high) = (pt(0.0, 0.0), pt(700.0, -1000.0));
        for (a, b) in [(low, high), (high, low)] {
            for shape in [Shape::Line { a, b }, Shape::Stroke { points: vec![a, b] }] {
                for side in [View::Left, View::Right] {
                    let seen = shape.on_wall(side).unwrap();
                    let all = heads(&seen, with(Heads::End));
                    assert_eq!(all[0][1].y, b.y);
                }
            }
        }
    }

    #[test]
    fn a_dot_and_a_circle_have_none_and_a_short_line_small_ones() {
        let dot = Shape::Stroke {
            points: vec![pt(3.0, 3.0)],
        };
        let circle = Shape::Ellipse {
            a: pt(0.0, 0.0),
            b: pt(50.0, 50.0),
            turn: 0.0,
        };
        for shape in [dot, circle] {
            assert!(heads(&shape, with(Heads::Both)).is_empty());
        }
        let nowhere = Shape::Line {
            a: pt(1.0, 1.0),
            b: pt(1.0, 1.0),
        };
        assert!(heads(&nowhere, with(Heads::Both)).is_empty());
        let short = Shape::Line {
            a: pt(0.0, 0.0),
            b: pt(10.0, 0.0),
        };
        let head = &heads(&short, with(Heads::End))[0];
        assert!((head[0].dist(head[1]) - 4.0).abs() < 1e-9);
    }

    #[test]
    fn a_part_keeps_those_at_its_own_ends() {
        let part = |a: f64, b: f64| Shape::Line {
            a: pt(a, 0.0),
            b: pt(b, 0.0),
        };
        let left = |a, b| Heads::Both.left_on(&line(), &part(a, b));
        assert_eq!(left(0.0, 300.0), Heads::Start);
        assert_eq!(left(300.0, 600.0), Heads::None);
        assert_eq!(left(600.0, 1000.0), Heads::End);
        // What's behind something has none either.
        let shown = Shape::Figure {
            lines: vec![vec![pt(0.0, 0.0), pt(300.0, 0.0)]],
        };
        let Some(Shape::Figure { lines }) = seen(&line(), &shown, with(Heads::Both)) else {
            panic!("one is seen");
        };
        assert!(lines.len() == 1 && lines[0][1] == pt(0.0, 0.0));
    }
}
