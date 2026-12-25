//! Things of a known real size to compare with: a standing person and a table.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::geom::{Bounds, Pt, pt};

/// Which thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Symbol {
    /// 1.83 m tall and 2.26 m to the raised hand, as Le Corbusier's Modulor. The outline
    /// is Ophanim's own.
    Person,
    /// A dining table from the front, 1.60 × 0.75 m.
    Table,
}

/// The raised hand's height, millimetres.
const PERSON_REACH: f64 = 2260.0;
const TABLE: Pt = pt(1600.0, 750.0);
/// The table's legs' and top's thickness, millimetres.
const TABLE_LEG: f64 = 50.0;
const TABLE_TOP: f64 = 35.0;
/// Straight pieces between two of the person's points.
const SMOOTH: u32 = 6;

/// The person's outline as smoothed through these points: centimetres, y up from the
/// floor, clockwise from between the legs.
const PERSON: [(f64, f64); 73] = [
    (1.0, 83.0),
    (-3.0, 66.0),
    (-5.0, 49.0),
    (-5.0, 34.0),
    (-8.0, 10.0),
    (-7.0, 3.0),
    (-9.0, 0.3),
    (-18.0, 0.0),
    (-27.0, 0.3),
    (-28.0, 3.0),
    (-18.0, 10.0),
    (-20.0, 30.0),
    (-18.5, 48.0),
    (-23.0, 68.0),
    (-24.0, 88.0),
    (-19.0, 106.0),
    (-20.0, 118.0),
    (-23.5, 131.0),
    (-27.0, 118.0),
    (-28.5, 106.0),
    (-30.5, 88.0),
    (-28.0, 80.0),
    (-29.0, 71.0),
    (-34.0, 69.0),
    (-38.0, 76.0),
    (-37.0, 88.0),
    (-38.5, 106.0),
    (-37.5, 122.0),
    (-35.0, 138.0),
    (-28.0, 147.5),
    (-16.0, 151.0),
    (-7.0, 154.0),
    (-5.5, 159.0),
    (-8.5, 164.0),
    (-9.5, 172.0),
    (-6.5, 180.5),
    (0.0, 183.0),
    (6.5, 180.5),
    (9.5, 172.0),
    (8.5, 164.0),
    (5.5, 159.0),
    (7.0, 154.5),
    (15.0, 153.5),
    (21.0, 160.0),
    (22.0, 172.0),
    (22.0, 186.0),
    (24.0, 206.0),
    (20.0, 211.0),
    (20.5, 219.0),
    (25.0, 225.0),
    (31.0, 226.0),
    (35.0, 219.0),
    (33.0, 208.0),
    (34.0, 190.0),
    (35.5, 170.0),
    (34.0, 152.0),
    (28.5, 136.0),
    (22.0, 120.0),
    (19.0, 106.0),
    (24.0, 88.0),
    (24.0, 68.0),
    (19.0, 48.0),
    (21.0, 30.0),
    (18.0, 10.0),
    (28.0, 3.0),
    (27.0, 0.3),
    (18.0, 0.0),
    (9.0, 0.3),
    (7.0, 3.0),
    (8.0, 10.0),
    (6.0, 34.0),
    (6.0, 49.0),
    (4.0, 66.0),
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
    let at = |i: usize| {
        let (x, y) = PERSON[i % PERSON.len()];
        pt(x, -y)
    };
    let n = PERSON.len();
    let smooth = (0..n)
        .flat_map(|i| {
            let around = [at(i + n - 1), at(i), at(i + 1), at(i + 2)];
            (0..SMOOTH).map(move |k| curve(around, f64::from(k) / f64::from(SMOOTH)))
        })
        .collect();
    // Smoothing goes a hair past the points; the height is what must be exact.
    let raw = Outline::new(smooth);
    let scale = PERSON_REACH / raw.bounds.height();
    Outline::new(raw.points.into_iter().map(|p| p * scale).collect())
}

/// The Catmull-Rom curve from the second to the third point, at `t` from 0 to 1.
fn curve([a, b, c, d]: [Pt; 4], t: f64) -> Pt {
    let (t2, t3) = (t * t, t * t * t);
    (b * 2.0
        + (c - a) * t
        + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t2
        + (b * 3.0 - a - c * 3.0 + d) * t3)
        * 0.5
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
