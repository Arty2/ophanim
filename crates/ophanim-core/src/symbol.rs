//! Things of a known real size to compare with: a standing person, and
//! one sitting at a desk.
//!
//! Both are drawn here in centimetres, y up from the floor, with straight edges.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::geom::{Bounds, Pt, pt};

/// Which thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Symbol {
    /// 1.83 m tall and 2.26 m to the raised hand, the heights of Le Corbusier's Modulor.
    /// The figure is Ophanim's own drawing: his is under copyright.
    Person,
    /// Someone writing at a desk, seen from the side: 1.35 m tall and 0.875 m deep, the
    /// desk 0.75 m high and the seat 0.465 m.
    // Drawings from the first 0.1.0 builds have a table here.
    #[serde(alias = "table")]
    Desk,
}

/// The standing person: weight on one leg, the other stepping out.
const STANDING: &[(f64, f64)] = &[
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

/// The sitting person, facing left.
const SITTING: &[(f64, f64)] = &[
    (54.0, 113.0),
    (51.0, 118.0),
    (52.0, 129.0),
    (57.0, 135.0),
    (64.0, 134.0),
    (69.0, 128.0),
    (68.0, 118.0),
    (65.0, 113.0),
    (67.0, 108.0),
    (75.0, 99.0),
    (78.0, 84.0),
    (74.0, 66.0),
    (75.0, 54.0),
    (73.0, 46.5),
    (42.0, 46.5),
    (36.0, 41.0),
    (38.0, 28.0),
    (35.0, 10.0),
    (40.0, 3.0),
    (40.0, 0.0),
    (24.0, 0.0),
    (24.0, 3.0),
    (30.0, 9.0),
    (30.0, 24.0),
    (27.0, 37.0),
    (25.0, 24.0),
    (18.0, 9.0),
    (21.0, 3.0),
    (21.0, 0.0),
    (5.0, 0.0),
    (5.0, 3.0),
    (12.0, 9.0),
    (15.0, 26.0),
    (18.0, 46.0),
    (20.0, 54.0),
    (25.0, 59.0),
    (42.0, 61.0),
    (56.0, 63.0),
    (57.0, 73.0),
    (44.0, 75.0),
    (24.0, 75.0),
    (13.0, 75.0),
    (12.0, 77.5),
    (23.0, 81.0),
    (44.0, 83.0),
    (51.0, 88.0),
    (57.0, 102.0),
    (60.0, 108.0),
    (59.0, 112.0),
    (54.0, 113.0),
];

/// The near arm's back edge, inside the sitting person's outline.
const ARM: &[(f64, f64)] = &[(57.0, 73.0), (63.0, 81.0), (67.0, 97.0)];

/// The pen in hand.
const PEN: &[(f64, f64)] = &[(17.0, 79.0), (24.0, 92.0)];

/// The desk, from the side: plain planks, in the manner of Enzo Mari's Autoprogettazione
/// (1974), like the chair. The brace passes over the knee.
const DESK: &[&[(f64, f64)]] = &[
    &[
        (0.0, 72.5),
        (0.0, 75.0),
        (43.5, 75.0),
        (43.5, 72.5),
        (0.0, 72.5),
    ],
    &[(14.5, 72.5), (14.5, 75.0)],
    &[(29.0, 72.5), (29.0, 75.0)],
    &[(1.0, 72.5), (1.0, 68.0), (42.0, 68.0), (42.0, 72.5)],
    &[(2.0, 68.0), (2.0, 0.0), (6.5, 0.0), (6.5, 68.0)],
    &[(6.5, 52.0), (22.0, 68.0)],
    &[(6.5, 47.0), (27.0, 68.0)],
];

/// The chair, from the side: its seat under the sitter, two planks at the back.
const CHAIR: &[&[(f64, f64)]] = &[
    &[
        (43.0, 46.5),
        (79.4, 46.5),
        (79.2, 44.0),
        (43.0, 44.0),
        (43.0, 46.5),
    ],
    &[(45.0, 44.0), (45.0, 0.0), (49.5, 0.0), (49.5, 35.0)],
    &[(49.5, 44.0), (49.5, 35.0), (78.6, 35.0)],
    &[
        (76.0, 0.0),
        (82.6, 90.0),
        (87.5, 90.0),
        (80.9, 0.0),
        (76.0, 0.0),
    ],
    &[(80.4, 60.0), (78.0, 60.0), (78.9, 72.0), (81.3, 72.0)],
    &[(81.5, 75.0), (79.1, 75.0), (80.0, 87.0), (82.4, 87.0)],
    &[(49.5, 16.0), (77.2, 16.0)],
    &[(49.5, 11.0), (76.8, 11.0)],
];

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

static PERSON_FIGURE: LazyLock<Figure> = LazyLock::new(|| Figure::new(&[STANDING]));
static DESK_FIGURE: LazyLock<Figure> =
    LazyLock::new(|| Figure::new(&[&[SITTING, ARM, PEN], DESK, CHAIR].concat()));

impl Symbol {
    fn natural(self) -> &'static Figure {
        match self {
            Self::Person => &PERSON_FIGURE,
            Self::Desk => &DESK_FIGURE,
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
        let Figure { lines, bounds } = self.natural();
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
        for (symbol, height) in [(Symbol::Person, 2260.0), (Symbol::Desk, 1350.0)] {
            let lines = symbol.lines(symbol.standing_at(500.0));
            let b = Bounds::around(lines.into_iter().flatten()).unwrap();
            assert!(b.max.y.abs() < 1e-6, "{symbol:?}");
            assert!((b.height() - height).abs() < 1e-6, "{symbol:?}");
            assert!((b.center().x - 500.0).abs() < 1e-6, "{symbol:?}");
        }
        assert!((Symbol::Desk.size().x - 875.0).abs() < 1e-6);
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
