//! What a style makes of a shape's lines: the hand that draws them, and the dashes. The canvas
//! and the export draw the same pieces.

use crate::drawing::{Object, Shape, Style};
use crate::geom::Pt;
use crate::hand::{Hand, Piece};
use crate::heads::heads;

/// A line to draw, with round ends.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    /// A closed one doesn't repeat its first point.
    pub points: Vec<Pt>,
    pub is_closed: bool,
    /// Its width, as a part of the style's.
    pub weight: f64,
}

/// Who draws a line, and what its look comes from.
#[derive(Debug, Clone, Copy, Default)]
pub struct Look {
    pub hand: Hand,
    pub seed: u64,
}

impl Look {
    /// From what never changes about its object.
    pub fn of(hand: Hand, object: &Object, frame: u64) -> Self {
        let seed = object.id.0.wrapping_mul(crate::hand::FRAMES) + frame % crate::hand::FRAMES;
        Self { hand, seed }
    }
}

/// The pieces a shape is drawn with. `unit` is the width that dashes go by.
pub fn pieces(shape: &Shape, style: Style, unit: f64, look: Look) -> Vec<Drawn> {
    // A stroke stays open even when its ends happen to meet.
    let can_close = !matches!(shape, Shape::Stroke { .. });
    let mut drawn = Vec::new();
    for (i, line) in shape.lines().iter().enumerate() {
        if look.hand.is_clean() && style.dash.is_solid() {
            let is_closed = can_close && line.len() > 2 && line.first() == line.last();
            let mut points = line.clone();
            if is_closed {
                points.pop();
            }
            drawn.push(Drawn {
                points,
                is_closed,
                weight: 1.0,
            });
            continue;
        }
        let seed = look.seed.wrapping_add((i as u64) << 32);
        let by_hand = look.hand.draw(line, style.width, seed);
        if style.dash.is_solid() {
            drawn.extend(by_hand.into_iter().map(open));
            continue;
        }
        // The dashes follow the whole stroke, not each of its pieces.
        let goes_on = |a: &Piece, b: &Piece| a.points.last() == b.points.first();
        for stroke in by_hand.chunk_by(goes_on) {
            let mut whole: Vec<Pt> = Vec::new();
            for piece in stroke {
                let from = usize::from(!whole.is_empty());
                whole.extend(piece.points.iter().skip(from));
            }
            let parts = style.dash.parts(&whole, unit);
            let all = parts.len();
            drawn.extend(parts.into_iter().enumerate().map(|(k, points)| Drawn {
                points,
                is_closed: false,
                weight: stroke[k * stroke.len() / all].weight,
            }));
        }
    }
    // Whole, also where the line is dashed.
    for (i, head) in heads(shape, style).iter().enumerate() {
        let seed = look.seed.wrapping_add((i as u64 + 1) << 48);
        let by_hand = look.hand.draw(head, style.width, seed);
        drawn.extend(by_hand.into_iter().map(open));
    }
    drawn
}

fn open(piece: Piece) -> Drawn {
    Drawn {
        points: piece.points,
        is_closed: false,
        weight: piece.weight,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dash::Dash;
    use crate::drawing::Rgb;
    use crate::geom::pt;

    #[test]
    fn an_arrowhead_is_whole_on_a_dashed_line() {
        let line = Shape::Line {
            a: pt(0.0, 0.0),
            b: pt(2000.0, 0.0),
        };
        let style = Style {
            color: Rgb::WHITE,
            width: 5.0,
            dash: Dash::Dashed,
            heads: crate::heads::Heads::Both,
        };
        let bent = |look| {
            let all = pieces(&line, style, 5.0, look);
            all.iter().filter(|d| d.points.len() == 3).count()
        };
        assert_eq!(bent(Look::default()), 2);
    }

    #[test]
    fn dashes_and_the_hand_go_together() {
        let rect = Shape::Rect {
            a: pt(0.0, 0.0),
            b: pt(900.0, 2100.0),
            turn: 0.0,
        };
        let clean = Style {
            color: Rgb::WHITE,
            width: 5.0,
            dash: Dash::Solid,
            heads: crate::heads::Heads::None,
        };
        let one = pieces(&rect, clean, 5.0, Look::default());
        assert!(one.len() == 1 && one[0].is_closed && one[0].points.len() == 4);
        let both = Style {
            dash: Dash::Dashed,
            ..clean
        };
        let jittery = Look {
            hand: Hand::Jittery,
            seed: 1,
        };
        let many = pieces(&rect, both, 5.0, jittery);
        assert!(many.len() > 50 && many.iter().any(|p| p.weight != 1.0));
        assert!(many.iter().all(|p| !p.is_closed));
    }
}
