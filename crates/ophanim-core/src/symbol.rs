//! Things of a known real size to compare with: a standing person and a table.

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
    /// A dining table from the front, 1.60 × 0.75 m.
    Table,
}

const TABLE: Pt = pt(1600.0, 750.0);
/// The table's legs' and top's thickness, millimetres.
const TABLE_LEG: f64 = 50.0;
const TABLE_TOP: f64 = 35.0;
/// The person's outline: centimetres, y up from the floor, clockwise from between the
/// legs. Straight edges, weight on one leg and the other stepping out.
const PERSON: [(f64, f64); 64] = [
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
];

/// A closed outline, millimetres, and the rectangle around it.
struct Outline {
    points: Vec<Pt>,
    bounds: Bounds,
}

impl Outline {
    fn new(points: Vec<Pt>) -> Self {
        let bounds = Bounds::around(points.iter().copied()).expect("a symbol has points");
        Self { points, bounds }
    }
}

static OUTLINES: LazyLock<[Outline; 2]> = LazyLock::new(|| [person(), table()]);

impl Symbol {
    fn natural(self) -> &'static Outline {
        &OUTLINES[match self {
            Self::Person => 0,
            Self::Table => 1,
        }]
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

    /// The outline, closed (its last point is its first), filling `into`.
    pub fn outline(self, into: Bounds) -> Vec<Pt> {
        let o = self.natural();
        let mut points: Vec<Pt> = o
            .points
            .iter()
            .map(|p| {
                pt(
                    into.min.x + (p.x - o.bounds.min.x) / o.bounds.width() * into.width(),
                    into.min.y + (p.y - o.bounds.min.y) / o.bounds.height() * into.height(),
                )
            })
            .collect();
        points.extend(points.first().copied());
        points
    }
}

fn person() -> Outline {
    Outline::new(
        PERSON
            .iter()
            .map(|(x, y)| pt(x * 10.0, -y * 10.0))
            .collect(),
    )
}

fn table() -> Outline {
    let (w, h) = (TABLE.x, -TABLE.y);
    let under = h + TABLE_TOP;
    Outline::new(vec![
        pt(0.0, 0.0),
        pt(0.0, h),
        pt(w, h),
        pt(w, 0.0),
        pt(w - TABLE_LEG, 0.0),
        pt(w - TABLE_LEG, under),
        pt(TABLE_LEG, under),
        pt(TABLE_LEG, 0.0),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stands_on_the_floor_at_its_real_height() {
        for (symbol, height) in [(Symbol::Person, 2260.0), (Symbol::Table, 750.0)] {
            let b = Bounds::around(symbol.outline(symbol.standing_at(500.0))).unwrap();
            assert!(b.max.y.abs() < 1e-6, "{symbol:?}");
            assert!((b.height() - height).abs() < 1e-6, "{symbol:?}");
            assert!((b.center().x - 500.0).abs() < 1e-6, "{symbol:?}");
        }
    }

    #[test]
    fn the_persons_head_ends_at_1_83_m() {
        // Left of the raised arm, the head is the highest point.
        let outline = Symbol::Person.natural();
        let top = outline
            .points
            .iter()
            .filter(|p| p.x < 100.0)
            .map(|p| -p.y)
            .fold(0.0, f64::max);
        assert!((top - 1830.0).abs() < 10.0, "{top}");
    }
}
