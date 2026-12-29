//! People of a known real size to compare with: one standing and one sitting.
//!
//! Both are drawn here in centimetres, y up from the floor, with straight edges.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::build::DRAWN;
pub use crate::front::YAWN;
use crate::front::{self, Gesture};
use crate::geom::{Bounds, Pt, pt};

/// Which thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Symbol {
    /// 1.83 m tall and 2.26 m to the raised hand, the heights of Le Corbusier's Modulor.
    /// The figure is Ophanim's own drawing: his is under copyright.
    Person,
    /// Someone sitting on the catalog's chair, seen from the side: 1.35 m tall and 0.85 m
    /// deep.
    // Earlier drawings have a desk or a table here.
    #[serde(alias = "desk", alias = "table")]
    Sitting,
}

/// The standing person without their hair: weight on one leg, the other stepping out.
pub(crate) const STANDING: &[(f64, f64)] = &[
    (4.0, 87.0),
    (1.0, 64.0),
    (-3.0, 49.0),
    (-2.0, 36.0),
    (-8.0, 10.0),
    (-5.0, 3.0),
    (-5.0, 0.0),
    (-27.0, 0.0),
    (-27.0, 3.0),
    (-15.0, 10.0),
    (-17.0, 35.0),
    (-13.0, 50.0),
    (-20.0, 74.0),
    (-20.0, 92.0),
    (-11.0, 113.0),
    (-19.0, 139.0),
    (-28.0, 117.0),
    (-33.0, 97.0),
    (-28.0, 91.0),
    (-31.0, 79.0),
    (-38.0, 76.0),
    (-42.0, 86.0),
    (-40.0, 98.0),
    (-37.0, 119.0),
    (-34.0, 143.0),
    (-27.0, 151.0),
    (-5.0, 156.0),
    (-4.0, 161.0),
    (-8.0, 165.0),
    (-9.0, 175.0),
    (-5.0, 182.0),
    (2.0, 183.0),
    (8.0, 178.0),
    (8.0, 166.0),
    (4.0, 161.0),
    (5.0, 156.0),
    (17.0, 158.0),
    (21.0, 181.0),
    (20.0, 202.0),
    (12.0, 207.0),
    (13.0, 212.0),
    (20.0, 213.0),
    (21.0, 223.0),
    (26.0, 226.0),
    (33.0, 224.0),
    (35.0, 213.0),
    (27.0, 202.0),
    (30.0, 180.0),
    (31.0, 154.0),
    (23.0, 137.0),
    (11.0, 113.0),
    (21.0, 95.0),
    (28.0, 76.0),
    (28.0, 54.0),
    (36.0, 37.0),
    (37.0, 11.0),
    (51.0, 3.0),
    (51.0, 0.0),
    (30.0, 0.0),
    (29.0, 4.0),
    (30.0, 11.0),
    (25.0, 38.0),
    (18.0, 52.0),
    (13.0, 70.0),
    (4.0, 87.0),
];

/// The sitting person, facing right as the chair does, hands on the knees.
const SITTING: &[(f64, f64)] = &[
    (24.0, 113.0),
    (27.0, 118.0),
    (26.0, 129.0),
    (21.0, 135.0),
    (14.0, 134.0),
    (9.0, 128.0),
    (10.0, 118.0),
    (13.0, 113.0),
    (11.0, 108.0),
    (3.0, 99.0),
    (0.0, 84.0),
    (4.0, 66.0),
    (3.0, 54.0),
    (5.0, 44.7),
    (40.5, 46.8),
    (46.5, 41.0),
    (44.5, 28.0),
    (47.5, 10.0),
    (42.5, 3.0),
    (42.5, 0.0),
    (58.5, 0.0),
    (58.5, 3.0),
    (52.5, 9.0),
    (52.5, 24.0),
    (55.5, 37.0),
    (57.5, 24.0),
    (64.5, 9.0),
    (61.5, 3.0),
    (61.5, 0.0),
    (77.5, 0.0),
    (77.5, 3.0),
    (70.5, 9.0),
    (67.5, 26.0),
    (64.5, 46.0),
    (66.5, 54.0),
    (65.5, 60.0),
    (58.5, 65.0),
    (51.5, 66.0),
    (36.8, 72.0),
    (28.0, 80.0),
    (22.0, 96.0),
    (18.0, 108.0),
    (19.0, 112.0),
    (24.0, 113.0),
];

/// The near arm's lower edge, inside the sitting person's outline.
const ARM: &[(f64, f64)] = &[
    (61.5, 57.0),
    (52.5, 60.0),
    (34.2, 64.0),
    (18.0, 72.0),
    (11.0, 97.0),
];

/// Where the near leg ends before the far one: up the back of its calf from where the calves
/// part, and along under its thigh until that's over the seat.
const LEG: &[(f64, f64)] = &[(55.5, 37.0), (54.8, 48.7), (39.6, 47.3)];

/// The sitting person without the chair: these lines come first.
const SITTER: [&[(f64, f64)]; SITTER_LINES] = [SITTING, ARM, LEG];
pub(crate) const SITTER_LINES: usize = 3;

/// The chair, on its own and under the sitting person, from the side: Enzo Mari's Sedia,
/// 1123 xP (1973), of planks 20 and strips 5 wide, all 2.5 thick. The seat falls to the
/// back, which leans on the sides and hides what's behind it.
pub(crate) const CHAIR: &[&[(f64, f64)]] = &[
    // The side.
    &[(8.0, 44.0), (2.5, 44.0), (2.5, 24.0), (11.8, 24.0)],
    &[(13.1, 44.0), (49.5, 44.0), (49.5, 24.0), (13.4, 24.0)],
    // The planks across, behind and in front.
    &[
        (2.5, 21.5),
        (0.0, 21.5),
        (0.0, 41.5),
        (2.5, 41.5),
        (2.5, 21.5),
    ],
    &[
        (49.5, 24.5),
        (52.0, 24.5),
        (52.0, 44.5),
        (49.5, 44.4),
        (49.5, 24.5),
    ],
    // The legs.
    &[(2.5, 24.0), (2.5, 0.0), (7.5, 0.0), (7.5, 24.0)],
    &[(44.5, 24.0), (44.5, 0.0), (49.5, 0.0), (49.5, 24.0)],
    // The seat, left and right of the back's strip.
    &[(0.0, 41.5), (0.0, 44.0), (7.9, 44.5)],
    &[(12.9, 44.7), (52.0, 47.0), (52.0, 44.5), (43.3, 44.0)],
    // That strip, and the plank on it.
    &[
        (0.4, 83.6),
        (11.9, 23.7),
        (16.8, 24.6),
        (5.3, 84.5),
        (0.4, 83.6),
    ],
    &[(5.3, 84.5), (7.8, 85.0), (11.5, 65.4), (9.1, 64.9)],
];

/// How far left of the sitting person's zero the chair's is: their back is at its planks and
/// their knees are at the edge of the seat.
const CHAIR_LEFT: f64 = 7.8;

/// A symbol's lines, millimetres, and the rectangle around them.
struct Figure {
    lines: Vec<Vec<Pt>>,
    bounds: Bounds,
}

impl Figure {
    fn new(lines: &[&[(f64, f64)]]) -> Self {
        let lines: Vec<Vec<Pt>> = lines
            .iter()
            .map(|l| l.iter().map(|(x, y)| pt(x * 10.0, -y * 10.0)).collect())
            .collect();
        let bounds = Bounds::around(lines.iter().flatten().copied()).expect("a symbol has points");
        Self { lines, bounds }
    }
}

static PERSON_FIGURE: LazyLock<Figure> = LazyLock::new(|| {
    let lines = front::lines(Gesture::default(), &DRAWN);
    let lines = lines.iter().map(|l| l.iter().map(|p| (p.x, p.y)).collect());
    let lines: Vec<Vec<_>> = lines.collect();
    let lines: Vec<_> = lines.iter().map(Vec::as_slice).collect();
    Figure::new(&lines)
});
static SITTING_FIGURE: LazyLock<Figure> = LazyLock::new(|| {
    let chair = CHAIR.iter().map(|line| {
        let line = line.iter().map(|(x, y)| (x - CHAIR_LEFT, *y));
        line.collect::<Vec<_>>()
    });
    let chair: Vec<_> = chair.collect();
    let mut lines = SITTER.to_vec();
    lines.extend(chair.iter().map(Vec::as_slice));
    Figure::new(&lines)
});

impl Symbol {
    fn natural(self) -> &'static Figure {
        match self {
            Self::Person => &PERSON_FIGURE,
            Self::Sitting => &SITTING_FIGURE,
        }
    }

    /// Its real width and height, millimetres.
    pub fn size(self) -> Pt {
        let b = self.natural().bounds;
        pt(b.width(), b.height())
    }

    /// The rectangle it fills at its real size, standing on the floor around `x`.
    pub fn standing_at(self, x: f64) -> Bounds {
        let size = self.size();
        Bounds::of(pt(x - size.x / 2.0, -size.y), pt(x + size.x / 2.0, 0.0))
    }

    /// Its lines, filling `into`. A closed one ends where it starts.
    pub fn lines(self, into: Bounds) -> Vec<Vec<Pt>> {
        self.fitted(&self.natural().lines, into)
    }

    /// The chair under the one who sits, who fills `into` with it.
    pub(crate) fn chair(self, into: Bounds) -> Vec<Vec<Pt>> {
        let all = &self.natural().lines;
        self.fitted(all.get(SITTER_LINES..).unwrap_or_default(), into)
    }

    /// The person yawning, so many seconds after they began: as they're drawn before and
    /// after. `None` once it's over, or for one who doesn't.
    pub fn yawning(self, seconds: f64, into: Bounds) -> Option<Vec<Vec<Pt>>> {
        let is_on = self == Self::Person && (0.0..front::YAWN).contains(&seconds);
        is_on.then(|| self.moved_by(Gesture::yawning(seconds), into))
    }

    /// The same one waving with the raised arm.
    pub(crate) fn waving(self, seconds: f64, into: Bounds) -> Option<Vec<Vec<Pt>>> {
        let is_on = self == Self::Person && (0.0..front::WAVE).contains(&seconds);
        is_on.then(|| self.moved_by(Gesture::waving(seconds), into))
    }

    /// The standing person's lines in the middle of a gesture.
    fn moved_by(self, gesture: Gesture, into: Bounds) -> Vec<Vec<Pt>> {
        let mut lines = front::lines(gesture, &DRAWN);
        for p in lines.iter_mut().flatten() {
            *p = pt(p.x * 10.0, p.y * -10.0);
        }
        self.fitted(&lines, into)
    }

    /// Lines in its millimetres, where it fills `into`.
    fn fitted(self, lines: &[Vec<Pt>], into: Bounds) -> Vec<Vec<Pt>> {
        let bounds = self.natural().bounds;
        let place = |p: &Pt| {
            pt(
                into.min.x + (p.x - bounds.min.x) / bounds.width() * into.width(),
                into.min.y + (p.y - bounds.min.y) / bounds.height() * into.height(),
            )
        };
        lines
            .iter()
            .map(|l| l.iter().map(place).collect())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stands_on_the_floor_at_its_real_size() {
        for (symbol, height) in [(Symbol::Person, 2260.0), (Symbol::Sitting, 1350.0)] {
            let lines = symbol.lines(symbol.standing_at(500.0));
            let b = Bounds::around(lines.into_iter().flatten()).unwrap();
            assert!(b.max.y.abs() < 1e-6, "{symbol:?}");
            assert!((b.height() - height).abs() < 1e-6, "{symbol:?}");
            assert!((b.center().x - 500.0).abs() < 1e-6, "{symbol:?}");
        }
        assert!((Symbol::Sitting.size().x - 853.0).abs() < 1e-6);
    }

    #[test]
    fn a_person_at_a_desk_is_read_as_one_sitting() {
        for old in ["\"desk\"", "\"table\"", "\"sitting\""] {
            assert_eq!(
                serde_json::from_str::<Symbol>(old).unwrap(),
                Symbol::Sitting
            );
        }
    }

    #[test]
    fn the_persons_head_ends_at_1_83_m() {
        // Left of the raised arm, the head is the highest point.
        let top = Symbol::Person.natural().lines[0]
            .iter()
            .filter(|p| p.x < 100.0)
            .map(|p| -p.y)
            .fold(0.0, f64::max);
        assert!((top - 1830.0).abs() < 10.0, "{top}");
    }
}
