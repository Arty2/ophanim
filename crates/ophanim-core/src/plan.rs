//! Plans: a page of a PDF knows how large its paper is, and with its scale, how large what
//! it shows is.

use std::ops::RangeInclusive;

use crate::geom::{Pt, pt};
use crate::view::parse_ratio;

/// The scales offered: one to so much.
pub const SCALES: [f64; 4] = [20.0, 50.0, 100.0, 200.0];

/// The extension of a plan's file, without the dot.
pub const EXTENSION: &str = "pdf";

/// Millimetres in a PDF's own unit, unless the page says that its unit is larger.
const POINT: f64 = 25.4 / 72.0;
/// How much larger a page's unit may be: the sheets of large projects need up to a hundred.
const UNITS: RangeInclusive<f64> = 1.0..=1000.0;
/// The sides of paper that make sense, and of what's shown on it, millimetres.
const PAPER: RangeInclusive<f64> = 1.0..=100_000.0;
const REAL: RangeInclusive<f64> = 1.0..=1e6;

/// The size of a page's paper, millimetres, from its size in units of so many points.
pub fn paper(points: [f64; 2], unit: f64) -> Option<Pt> {
    let unit = if UNITS.contains(&unit) { unit } else { 1.0 };
    let [w, h] = points.map(|side| side * unit * POINT);
    (PAPER.contains(&w) && PAPER.contains(&h)).then_some(pt(w, h))
}

/// The scale as typed: `1:50`, `1/50` or `50`.
pub fn scale(text: &str) -> Option<f64> {
    parse_ratio(text)
}

/// How large what's on the paper is at one to `scale`; `None` if that's no size of a plan.
pub fn real(paper: Pt, scale: f64) -> Option<Pt> {
    let size = paper * scale;
    (REAL.contains(&size.x) && REAL.contains(&size.y)).then_some(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_of_a1_at_1_50_is_42_by_30_metres() {
        let a1 = paper([2384.0, 1684.0], 1.0).unwrap();
        assert!(a1.dist(pt(841.0, 594.0)) < 0.5, "{a1:?}");
        let real = real(a1, scale("1:50").unwrap()).unwrap();
        assert!(real.dist(pt(42_050.0, 29_704.0)) < 10.0, "{real:?}");
    }

    #[test]
    fn a_page_may_have_a_larger_unit_but_not_any() {
        assert_eq!(paper([100.0, 200.0], 10.0), paper([1000.0, 2000.0], 1.0));
        for bad in [0.0, -2.0, f64::NAN, 1e30] {
            assert_eq!(paper([100.0, 200.0], bad), paper([100.0, 200.0], 1.0));
        }
        for bad in [[0.0, 10.0], [f64::INFINITY, 10.0], [10.0, 1e9]] {
            assert_eq!(paper(bad, 1.0), None);
        }
    }

    #[test]
    fn a_scale_that_makes_no_sense_gives_no_size() {
        let a4 = pt(297.0, 210.0);
        for text in ["", "0", "1:0", "0:1", "-50", "x", "1:1e300", "inf", "nan"] {
            assert_eq!(scale(text).and_then(|s| real(a4, s)), None, "{text}");
        }
        // A site plan's, which the view has no use for.
        assert!(real(a4, scale("1:1000").unwrap()).is_some());
    }
}
