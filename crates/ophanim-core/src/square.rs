//! An L-shaped square, as carpenters have, and a sheet of A4.
//!
//! Real ones are held against them to see whether sizes are right. Lengths are millimetres. The square lies on its long arm,
//! with its corner at the bottom left at 0, 0, and up is negative.

use crate::geom::{Bounds, Pt, pt};

/// How long the long, level arm is: the first that fits. The upright one is half of that.
pub const ARMS: [f64; 6] = [1000.0, 500.0, 200.0, 100.0, 50.0, 20.0];
/// How wide the arms are, and how long their marks, of the long arm.
const WIDE: f64 = 0.054;
const MARK: f64 = 0.026;
/// As many parts the long arm is marked in: 100 mm each for the one of 1 m.
const PARTS: u32 = 10;

/// A sheet of A4, upright, and how much of its corner is folded over.
pub const A4: Pt = pt(210.0, 297.0);
const FOLD: f64 = 50.0;

/// The longest arm that fits in this much room, across and up.
pub fn longest(room: Pt) -> f64 {
    let fits = |long: &&f64| **long <= room.x && **long / 2.0 <= room.y;
    *ARMS.iter().find(fits).unwrap_or(&ARMS[5])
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

/// The marks along its outer edges, inwards.
pub fn marks(long: f64) -> Vec<[Pt; 2]> {
    let (part, mark) = (long / f64::from(PARTS), long * MARK);
    let up = (1..PARTS / 2).map(|i| {
        let y = -part * f64::from(i);
        [pt(0.0, y), pt(mark, y)]
    });
    let along = (1..PARTS).map(|i| {
        let x = part * f64::from(i);
        [pt(x, 0.0), pt(x, -mark)]
    });
    up.chain(along).collect()
}

/// Whether a place is on it, or this near.
pub fn is_on(long: f64, p: Pt, near: f64) -> bool {
    let wide = width(long);
    let arms = [pt(wide, -long / 2.0), pt(long, -wide)];
    let spot = Bounds::of(p, p);
    arms.iter()
        .any(|end| Bounds::of(Pt::default(), *end).meets(&spot, near))
}

/// The sheet's outline with its top left at 0, 0, and the line of its fold.
pub fn sheet() -> ([Pt; 5], [Pt; 3]) {
    let Pt { x, y } = A4;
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
        assert_eq!(longest(pt(3000.0, 2000.0)), 1000.0);
        // Too narrow, or too low.
        assert_eq!(longest(pt(999.0, 2000.0)), 500.0);
        assert_eq!(longest(pt(3000.0, 120.0)), 200.0);
        assert_eq!(longest(pt(1.0, 1.0)), 20.0);
        for long in ARMS {
            let b = Bounds::around(outline(long)).unwrap();
            assert_eq!((b.width(), b.height()), (long, long / 2.0));
            assert_eq!(marks(long).len(), 13);
            assert!(marks(long).iter().flatten().all(|p| is_on(long, *p, 0.0)));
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
    fn the_sheet_is_an_a4() {
        let (outline, fold) = sheet();
        let b = Bounds::around(outline).unwrap();
        assert_eq!((b.width(), b.height()), (210.0, 297.0));
        assert!(fold.iter().all(|p| b.contains(&Bounds::of(*p, *p))));
    }
}
