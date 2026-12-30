//! An L-shaped square, as carpenters have, and a sheet of paper: A4, or Letter in inches.
//!
//! Real ones are held against them to see whether sizes are right. Lengths are millimetres. The square lies on its long arm,
//! with its corner at the bottom left at 0, 0, and up is negative.

use crate::geom::{Bounds, Pt, pt};
use crate::units::{MM_PER_INCH, Unit};

/// How wide the arms are, and how long their marks, of the long arm.
const WIDE: f64 = 0.054;
const MARK: f64 = 0.026;
/// An end is at most this part of the long arm.
const END: f64 = 8.0;
/// How much of the paper's corner is folded over.
const FOLD: f64 = 50.0;

/// What the square is marked in, which also says which paper is at hand there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    Metric,
    Inches,
}

impl From<Unit> for Measure {
    fn from(unit: Unit) -> Self {
        match unit {
            Unit::Feet => Self::Inches,
            Unit::Mm | Unit::Cm | Unit::M => Self::Metric,
        }
    }
}

impl Measure {
    /// How long the long, level arm may be, the longest first. The upright one is half of that.
    pub fn arms(self) -> [f64; 6] {
        match self {
            Self::Metric => [1000.0, 500.0, 200.0, 100.0, 50.0, 20.0],
            Self::Inches => [36.0, 24.0, 12.0, 6.0, 4.0, 2.0].map(|long| long * MM_PER_INCH),
        }
    }

    /// The longest arm that fits in this much room, across and up, or else the shortest.
    pub fn longest(self, room: Pt) -> f64 {
        let arms = self.arms();
        let fits = |long: &f64| *long <= room.x && *long / 2.0 <= room.y;
        arms.into_iter().find(fits).unwrap_or(arms[5])
    }

    /// The arm nearest to this length that fits in this much room, or else the shortest.
    pub fn nearest(self, long: f64, room: Pt) -> f64 {
        let most = self.longest(room);
        let off = |arm: &f64| (arm - long).abs();
        let arms = self.arms().into_iter().filter(|arm| *arm <= most);
        arms.min_by(|a, b| off(a).total_cmp(&off(b)))
            .unwrap_or(most)
    }

    /// As many parts the long arm is marked in: 100 mm each for the one of 1 m, 3 inches each
    /// for the one of 36.
    fn parts(self) -> u32 {
        match self {
            Self::Metric => 10,
            Self::Inches => 12,
        }
    }

    /// The marks along the outer edges of the square, inwards.
    pub fn marks(self, long: f64) -> Vec<[Pt; 2]> {
        let (part, mark) = (long / f64::from(self.parts()), long * MARK);
        let up = (1..self.parts() / 2).map(|i| {
            let y = -part * f64::from(i);
            [pt(0.0, y), pt(mark, y)]
        });
        let along = (1..self.parts()).map(|i| {
            let x = part * f64::from(i);
            [pt(x, 0.0), pt(x, -mark)]
        });
        up.chain(along).collect()
    }

    /// How wide and high a sheet of paper is, upright.
    pub fn paper(self) -> Pt {
        match self {
            Self::Metric => pt(210.0, 297.0),
            Self::Inches => pt(8.5, 11.0) * MM_PER_INCH,
        }
    }

    /// What that size is called, the same in every language.
    pub fn paper_name(self) -> &'static str {
        match self {
            Self::Metric => "A4",
            Self::Inches => "Letter",
        }
    }
}

/// How wide the arms of one with an arm this long are.
pub fn width(long: f64) -> f64 {
    long * WIDE
}

/// Its outline, from the top of the upright arm on.
pub fn outline(long: f64) -> [Pt; 6] {
    let (short, wide) = (long / 2.0, width(long));
    [
        pt(0.0, -short),
        pt(wide, -short),
        pt(wide, -wide),
        pt(long, -wide),
        pt(long, 0.0),
        pt(0.0, 0.0),
    ]
}

/// Whether a place is on it, or this near.
pub fn is_on(long: f64, p: Pt, near: f64) -> bool {
    let wide = width(long);
    let arms = [pt(wide, -long / 2.0), pt(long, -wide)];
    let spot = Bounds::of(p, p);
    arms.iter()
        .any(|end| Bounds::of(Pt::default(), *end).meets(&spot, near))
}

/// An arm's end, which can be dragged for a larger or a smaller square.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The long, level arm's.
    Long,
    /// The upright one's.
    Upright,
}

impl End {
    pub const ALL: [Self; 2] = [Self::Long, Self::Upright];

    /// The middle of it, on a square with a long arm of this length.
    pub fn middle(self, long: f64) -> Pt {
        let half = width(long) / 2.0;
        match self {
            Self::Long => pt(long - half, -half),
            Self::Upright => pt(half, half - long / 2.0),
        }
    }

    /// The long arm's length with this end's middle moved to `p`.
    pub fn long_for(self, p: Pt) -> f64 {
        match self {
            Self::Long => p.x / (1.0 - WIDE / 2.0),
            Self::Upright => -p.y / (0.5 - WIDE / 2.0),
        }
    }

    /// Which end a point is on, or this near to the middle of. Most of a small square is
    /// left to drag it by.
    pub fn at(long: f64, p: Pt, near: f64) -> Option<Self> {
        let reach = near.max(width(long)).min(long / END);
        Self::ALL
            .into_iter()
            .find(|end| end.middle(long).dist(p) <= reach)
    }
}

/// The outline of a sheet of this size with its top left at 0, 0, and the line of its fold.
pub fn sheet(paper: Pt) -> ([Pt; 5], [Pt; 3]) {
    let Pt { x, y } = paper;
    let (from, to) = (pt(x - FOLD, 0.0), pt(x, FOLD));
    (
        [Pt::default(), from, to, pt(x, y), pt(0.0, y)],
        [from, pt(x - FOLD, FOLD), to],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_that_fits_keeps_its_shape() {
        let metric = Measure::Metric;
        assert_eq!(metric.longest(pt(3000.0, 2000.0)), 1000.0);
        // Too narrow, or too low.
        assert_eq!(metric.longest(pt(999.0, 2000.0)), 500.0);
        assert_eq!(metric.longest(pt(3000.0, 120.0)), 200.0);
        assert_eq!(metric.longest(pt(1.0, 1.0)), 20.0);
        for (measure, count) in [(metric, 13), (Measure::Inches, 16)] {
            for long in measure.arms() {
                let b = Bounds::around(outline(long)).unwrap();
                assert_eq!((b.width(), b.height()), (long, long / 2.0));
                let marks = measure.marks(long);
                assert_eq!(marks.len(), count);
                assert!(marks.iter().flatten().all(|p| is_on(long, *p, 0.0)));
            }
        }
    }

    #[test]
    fn an_end_drags_it_to_a_size_that_fits() {
        let (metric, room) = (Measure::Metric, pt(700.0, 700.0));
        assert_eq!(metric.nearest(2000.0, room), 500.0);
        assert_eq!(metric.nearest(190.0, room), 200.0);
        assert_eq!(metric.nearest(-5.0, room), 20.0);
        assert_eq!(metric.nearest(500.0, pt(1.0, 1.0)), 20.0);
        for long in metric.arms() {
            for end in End::ALL {
                let middle = end.middle(long);
                assert!(is_on(long, middle, 0.0));
                assert!((end.long_for(middle) - long).abs() < 1e-9);
                assert_eq!(End::at(long, middle, 5.0), Some(end));
            }
            assert_eq!(End::at(long, pt(0.0, 0.0), 5.0), None);
        }
    }

    #[test]
    fn with_feet_it_is_in_whole_inches() {
        let inches = Measure::from(Unit::Feet);
        assert!((inches.longest(pt(3000.0, 2000.0)) - 914.4).abs() < 1e-9);
        for long in inches.arms() {
            let half = long / 2.0 / 25.4;
            assert!((half - half.round()).abs() < 1e-9, "{long}");
        }
        // Three inches between two marks.
        let [first, second] = [inches.marks(914.4)[0], inches.marks(914.4)[1]];
        assert!((first[0].dist(second[0]) - 76.2).abs() < 1e-9);
        for unit in [Unit::Mm, Unit::Cm, Unit::M] {
            assert_eq!(Measure::from(unit), Measure::Metric);
        }
    }

    #[test]
    fn between_the_arms_is_the_drawing() {
        assert!(is_on(1000.0, pt(20.0, -450.0), 0.0));
        assert!(is_on(1000.0, pt(980.0, -20.0), 0.0));
        assert!(!is_on(1000.0, pt(250.0, -250.0), 0.0));
        assert!(is_on(1000.0, pt(60.0, -300.0), 10.0));
    }

    #[test]
    fn the_sheet_is_an_a4_or_a_letter() {
        for (measure, wide, high) in [
            (Measure::Metric, 210.0, 297.0),
            (Measure::Inches, 215.9, 279.4),
        ] {
            let (outline, fold) = sheet(measure.paper());
            let b = Bounds::around(outline).unwrap();
            assert!((b.width() - wide).abs() < 1e-9 && (b.height() - high).abs() < 1e-9);
            assert!(fold.iter().all(|p| b.contains(&Bounds::of(*p, *p))));
        }
    }
}
