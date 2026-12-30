//! How far things are from what's beside, above and below them.

use crate::drawing::{Drawing, ObjectId, Shape};
use crate::geom::{Bounds, Pt, pt};
use crate::mesh::View;

/// Nearer than this, things touch, and overlap no more than that, millimetres.
const TOUCHES: f64 = 0.5;

/// Where a neighbor is, as it's seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toward {
    Left,
    Right,
    Up,
    Down,
}

impl Toward {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Up, Self::Down];

    /// One step this way.
    fn way(self) -> Pt {
        match self {
            Self::Left => pt(-1.0, 0.0),
            Self::Right => pt(1.0, 0.0),
            Self::Up => pt(0.0, -1.0),
            Self::Down => pt(0.0, 1.0),
        }
    }
}

/// What's free between things and their neighbor on one side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gap {
    pub toward: Toward,
    /// On what it's measured from, and on the neighbor.
    pub from: Pt,
    pub to: Pt,
    /// The neighbor; `None` for the floor or the ceiling.
    pub other: Option<ObjectId>,
}

impl Gap {
    /// How wide it is, millimetres.
    pub fn wide(&self) -> f64 {
        self.from.dist(self.to)
    }

    /// How far what it's measured from has to go for it to be so `wide`.
    pub fn to_be(&self, wide: f64) -> Pt {
        self.toward.way() * (self.wide() - wide)
    }
}

/// The gaps around `held`, taken as one, to the nearest thing on each side.
///
/// That's one level with it, or straight above or below. On the wall the floor is below, and above is the `ceiling`, if
/// there's one. None at a slant, where nothing's as long as it looks.
pub fn around(drawing: &Drawing, held: &[ObjectId], ceiling: Option<f64>) -> Vec<Gap> {
    let view = drawing.view();
    if view == View::Isometric {
        return Vec::new();
    }
    let is_thing = |shape: &Shape| !matches!(shape, Shape::Note { .. } | Shape::Measure { .. });
    let of = drawing.objects().iter();
    let of = of.filter(|o| held.contains(&o.id) && is_thing(&o.shape) && drawing.reaches(o));
    let Some(is) = of.map(|o| o.shape.bounds()).reduce(Bounds::union) else {
        return Vec::new();
    };
    let others = drawing.objects().iter();
    let others: Vec<_> = others
        .filter(|o| !held.contains(&o.id) && is_thing(&o.shape) && drawing.reaches(o))
        .map(|o| (o.id, o.shape.bounds()))
        .collect();
    let nearest = |toward| {
        let beside = others.iter().filter_map(|(id, b)| {
            let (from, to) = between(&is, b, toward)?;
            Some(Gap {
                toward,
                from,
                to,
                other: Some(*id),
            })
        });
        let end = match toward {
            Toward::Down if view.is_level() => Some((is.max.y, 0.0)),
            Toward::Up if view.is_level() => ceiling.map(|y| (is.min.y, y)),
            _ => None,
        };
        let x = is.center().x;
        let end = end.map(|(from, to)| Gap {
            toward,
            from: pt(x, from),
            to: pt(x, to),
            other: None,
        });
        // What's through the floor or the ceiling isn't away from it.
        let end = end.filter(|g| (g.to.y - g.from.y) * toward.way().y >= 0.0);
        let near = beside
            .chain(end)
            .min_by(|a, b| a.wide().total_cmp(&b.wide()));
        // What touches is the neighbor, and there's nothing to measure.
        near.filter(|g| g.wide() > TOUCHES)
    };
    Toward::ALL.into_iter().filter_map(nearest).collect()
}

/// The ends of a line straight from `a` to `b`, if `b` is on that side: in the middle of what
/// they have in common the other way.
fn between(a: &Bounds, b: &Bounds, toward: Toward) -> Option<(Pt, Pt)> {
    let middle = |a: (f64, f64), b: (f64, f64)| {
        let (from, to) = (a.0.max(b.0), a.1.min(b.1));
        // A level line has no height, and still has a side.
        let least = TOUCHES.min(a.1 - a.0).min(b.1 - b.0);
        (to - from >= least).then(|| f64::midpoint(from, to))
    };
    let (from, to) = match toward {
        Toward::Left => (a.min.x, b.max.x),
        Toward::Right => (a.max.x, b.min.x),
        Toward::Up => (a.min.y, b.max.y),
        Toward::Down => (a.max.y, b.min.y),
    };
    let way = toward.way();
    if (to - from) * (way.x + way.y) < -TOUCHES {
        return None;
    }
    Some(if way.y == 0.0 {
        let y = middle((a.min.y, a.max.y), (b.min.y, b.max.y))?;
        (pt(from, y), pt(to, y))
    } else {
        let x = middle((a.min.x, a.max.x), (b.min.x, b.max.x))?;
        (pt(x, from), pt(x, to))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;

    fn frames(all: &[[f64; 4]]) -> (Drawing, Vec<ObjectId>) {
        let mut d = Drawing::default();
        let style = Board::default().style;
        let ids = all.iter().map(|[x, y, w, h]| {
            let (a, b) = (pt(*x, *y), pt(x + w, y + h));
            d.add(style, Shape::Rect { a, b, turn: 0.0 })
        });
        let ids = ids.collect();
        (d, ids)
    }

    fn told(gaps: &[Gap]) -> Vec<(Toward, f64, Option<ObjectId>)> {
        gaps.iter().map(|g| (g.toward, g.wide(), g.other)).collect()
    }

    #[test]
    fn the_nearest_on_each_side_counts_and_the_floor() {
        let (d, ids) = frames(&[
            [1000.0, -1500.0, 500.0, 500.0],
            [0.0, -1400.0, 600.0, 200.0],
            [-900.0, -1500.0, 600.0, 500.0],
            [2000.0, -1200.0, 300.0, 1200.0],
            // Higher than it, and not above it.
            [1600.0, -2500.0, 100.0, 100.0],
        ]);
        use Toward::{Down, Left, Right, Up};
        let one = [ids[0]];
        let gaps = around(&d, &one, None);
        let expected = [
            (Left, 400.0, Some(ids[1])),
            (Right, 500.0, Some(ids[3])),
            (Down, 1000.0, None),
        ];
        assert_eq!(told(&gaps), expected);
        // In the middle of the part they're both at.
        assert_eq!(gaps[0].from, pt(1000.0, -1300.0));
        assert_eq!(gaps[1].to, pt(2000.0, -1100.0));
        let gaps = around(&d, &one, Some(-2700.0));
        assert_eq!(told(&gaps)[2], (Up, 1200.0, None));
        // Two are taken as one.
        let gaps = around(&d, &ids[..2], None);
        assert_eq!(told(&gaps)[0], (Left, 300.0, Some(ids[2])));
        assert!(around(&d, &[], None).is_empty());
    }

    #[test]
    fn what_touches_or_overlaps_has_no_gap() {
        let (d, ids) = frames(&[
            [0.0, -500.0, 500.0, 500.0],
            [500.0, -500.0, 500.0, 500.0],
            [1200.0, -500.0, 500.0, 500.0],
            [-300.0, -500.0, 400.0, 500.0],
        ]);
        // On the floor, with one against it and one partly behind it.
        assert_eq!(told(&around(&d, &ids[..1], None)), []);
        let gaps = around(&d, &ids[1..2], None);
        assert_eq!(told(&gaps), [(Toward::Right, 200.0, Some(ids[2]))]);
    }

    #[test]
    fn going_as_far_as_it_says_makes_it_so_wide() {
        let (d, ids) = frames(&[
            [1000.0, -1500.0, 500.0, 500.0],
            [0.0, -1500.0, 600.0, 500.0],
            [2000.0, -1500.0, 600.0, 500.0],
            [1000.0, -2500.0, 500.0, 500.0],
        ]);
        let on = |d: &Drawing, toward| {
            let gaps = around(d, &ids[..1], None);
            gaps.into_iter().find(|g| g.toward == toward).unwrap()
        };
        for toward in Toward::ALL {
            let gap = on(&d, toward);
            let mut d = d.clone();
            let by = gap.to_be(150.0);
            let shape = d.get(ids[0]).unwrap().shape.map(|p| p + by);
            d.set_shape(ids[0], shape);
            assert_eq!(on(&d, toward).wide(), 150.0, "{toward:?}");
        }
    }

    #[test]
    fn a_line_has_neighbors_too() {
        let (mut d, ids) = frames(&[[1000.0, -1500.0, 500.0, 500.0]]);
        let (a, b) = (pt(0.0, -1200.0), pt(700.0, -1200.0));
        let line = d.add(Board::default().style, Shape::Line { a, b });
        let gaps = around(&d, &ids, None);
        assert_eq!(told(&gaps)[0], (Toward::Left, 300.0, Some(line)));
        assert_eq!(gaps[0].from.y, -1200.0);
    }
}
