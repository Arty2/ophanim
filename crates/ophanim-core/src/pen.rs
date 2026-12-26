//! What a style makes of a shape's lines: the hand that draws them, and the dashes. The canvas
//! and the export draw the same pieces.

use crate::drawing::{Object, Shape, Style};
use crate::geom::Pt;
use crate::hand::Hand;

/// A line to draw, with round ends.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    /// A closed one doesn't repeat its first point.
    pub points: Vec<Pt>,
    pub is_closed: bool,
    /// Its width, as a part of the style's.
    pub weight: f64,
}

/// The seed of a line's look, from what never changes about its object.
pub fn seed(object: &Object, frame: u64) -> u64 {
    object.id.0.wrapping_mul(crate::hand::FRAMES) + frame % crate::hand::FRAMES
}

/// The pieces a shape is drawn with. `unit` is the width that dashes go by, `seed` what the
/// hand's look comes from.
pub fn pieces(shape: &Shape, style: Style, unit: f64, seed: u64) -> Vec<Drawn> {
    // A stroke stays open even when its ends happen to meet.
    let can_close = !matches!(shape, Shape::Stroke { .. });
    let mut drawn = Vec::new();
    for (i, line) in shape.lines().iter().enumerate() {
        if style.hand == Hand::Clean && style.dash.is_solid() {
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
        let seed = seed.wrapping_add((i as u64) << 32);
        let by_hand = style.hand.draw(line, style.width, seed);
        if style.dash.is_solid() {
            drawn.extend(by_hand.into_iter().map(open));
            continue;
        }
        // The dashes follow the whole line, not each of its pieces.
        let mut whole: Vec<Pt> = Vec::new();
        for piece in &by_hand {
            let from = usize::from(!whole.is_empty());
            whole.extend(piece.points.iter().skip(from));
        }
        let parts = style.dash.parts(&whole, unit);
        let of = by_hand.len();
        let all = parts.len();
        drawn.extend(parts.into_iter().enumerate().map(|(k, points)| Drawn {
            points,
            is_closed: false,
            weight: by_hand[k * of / all].weight,
        }));
    }
    drawn
}

fn open(piece: crate::hand::Piece) -> Drawn {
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
            hand: Hand::Clean,
        };
        let one = pieces(&rect, clean, 5.0, 1);
        assert!(one.len() == 1 && one[0].is_closed && one[0].points.len() == 4);
        let both = Style {
            dash: Dash::Dashed,
            hand: Hand::Jittery,
            ..clean
        };
        let many = pieces(&rect, both, 5.0, 1);
        assert!(many.len() > 50 && many.iter().any(|p| p.weight != 1.0));
        assert!(many.iter().all(|p| !p.is_closed));
    }
}
