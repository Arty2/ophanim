//! Dashed and dotted lines: which parts of a line are drawn.

use serde::{Deserialize, Serialize};

use crate::geom::Pt;

/// How a line is broken up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
}

/// The most repeats of a pattern: past it, the line is drawn whole.
const MOST: f64 = 20_000.0;

impl Dash {
    pub fn is_solid(&self) -> bool {
        *self == Self::Solid
    }

    /// The next one round: solid, dashed, dotted, dash and dot.
    pub fn next(self) -> Self {
        match self {
            Self::Solid => Self::Dashed,
            Self::Dashed => Self::Dotted,
            Self::Dotted => Self::DashDot,
            Self::DashDot => Self::Solid,
        }
    }

    /// Lengths drawn and left out by turns, in line widths. Nothing drawn is a dot.
    fn pattern(self) -> &'static [f64] {
        match self {
            Self::Solid => &[],
            Self::Dashed => &[7.0, 4.0],
            Self::Dotted => &[0.0, 3.0],
            Self::DashDot => &[8.0, 3.5, 0.0, 3.5],
        }
    }

    /// The drawn parts of a line whose width is `unit`; a part with a single point is a
    /// dot. The gaps stretch a little so that an open line ends as it starts, and a closed
    /// one has no seam.
    pub fn parts(self, line: &[Pt], unit: f64) -> Vec<Vec<Pt>> {
        let pattern = self.pattern();
        let length: f64 = line.windows(2).map(|w| w[0].dist(w[1])).sum();
        let period = pattern.iter().sum::<f64>() * unit;
        if pattern.is_empty() || length <= period || length > period * MOST {
            return vec![line.to_vec()];
        }
        let closed = line.first() == line.last();
        let end = if closed { 0.0 } else { pattern[0] * unit };
        let times = ((length - end) / period).round().max(1.0);
        let unit = unit * length / (times * period + end);

        let mut parts = Vec::new();
        let mut at = Walk {
            line,
            side: 0,
            along: 0.0,
        };
        for _ in 0..times as usize {
            for pair in pattern.chunks(2) {
                parts.push(at.advance(pair[0] * unit));
                at.advance(pair[1] * unit);
            }
        }
        if !closed {
            parts.push(at.advance(pattern[0] * unit));
        }
        parts
    }
}

/// A place along a line.
struct Walk<'a> {
    line: &'a [Pt],
    /// Between this point and the next, this far from it.
    side: usize,
    along: f64,
}

impl Walk<'_> {
    /// Moves on by `length`, at most to the end; gives the points passed, with both ends.
    fn advance(&mut self, mut length: f64) -> Vec<Pt> {
        let mut passed = vec![self.here()];
        while length > 0.0 && self.side + 1 < self.line.len() {
            let left = self.line[self.side].dist(self.line[self.side + 1]) - self.along;
            if length < left {
                self.along += length;
                passed.push(self.here());
                break;
            }
            length -= left;
            self.side += 1;
            self.along = 0.0;
            passed.push(self.here());
        }
        passed
    }

    fn here(&self) -> Pt {
        let a = self.line[self.side];
        match self.line.get(self.side + 1) {
            Some(b) if self.along > 0.0 => a.lerp(*b, self.along / a.dist(*b)),
            _ => a,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    fn length(part: &[Pt]) -> f64 {
        part.windows(2).map(|w| w[0].dist(w[1])).sum()
    }

    #[test]
    fn a_step_round_returns_to_solid() {
        let all = Dash::Solid.next().next().next();
        assert_eq!((all, all.next()), (Dash::DashDot, Dash::Solid));
    }

    #[test]
    fn open_lines_end_as_they_start() {
        let line = [pt(0.0, 0.0), pt(130.0, 0.0), pt(130.0, 77.0)];
        for dash in [Dash::Dashed, Dash::Dotted, Dash::DashDot] {
            let parts = dash.parts(&line, 1.0);
            assert_eq!(parts[0][0], line[0]);
            let last = *parts.last().unwrap().last().unwrap();
            assert!(last.dist(line[2]) < 1e-6, "{dash:?} {last:?}");
            assert!((length(&parts[0]) - length(parts.last().unwrap())).abs() < 1e-6);
        }
        assert_eq!(Dash::Solid.parts(&line, 1.0), vec![line.to_vec()]);
    }

    #[test]
    fn dashes_turn_corners_and_dots_are_points() {
        let square = [
            pt(0.0, 0.0),
            pt(50.0, 0.0),
            pt(50.0, 50.0),
            pt(0.0, 50.0),
            pt(0.0, 0.0),
        ];
        let dashes = Dash::Dashed.parts(&square, 1.0);
        assert!(dashes.iter().any(|d| d.len() == 3), "one turns a corner");
        assert!(dashes.iter().all(|d| (length(d) - 7.0).abs() < 1.0));
        let dots = Dash::Dotted.parts(&square, 1.0);
        assert!(dots.iter().all(|d| d.len() == 1));
        assert_eq!(dots.len(), 67);
    }

    #[test]
    fn a_short_line_or_a_dot_is_drawn_whole() {
        assert_eq!(Dash::Dashed.parts(&[pt(1.0, 1.0)], 1.0).len(), 1);
        let short = [pt(0.0, 0.0), pt(5.0, 0.0)];
        assert_eq!(Dash::DashDot.parts(&short, 1.0), vec![short.to_vec()]);
    }
}
