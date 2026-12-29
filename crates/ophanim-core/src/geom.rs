//! Points, bounds and polylines, in millimetres.

use serde::{Deserialize, Serialize};

/// A point, or an offset between two.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "(f64, f64)", into = "(f64, f64)")]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

/// Shorthand for a [`Pt`].
pub const fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

impl From<(f64, f64)> for Pt {
    fn from((x, y): (f64, f64)) -> Self {
        pt(x, y)
    }
}

impl From<Pt> for (f64, f64) {
    fn from(p: Pt) -> Self {
        (p.x, p.y)
    }
}

impl std::ops::Add for Pt {
    type Output = Pt;
    fn add(self, rhs: Pt) -> Pt {
        pt(self.x + rhs.x, self.y + rhs.y)
    }
}

impl std::ops::Sub for Pt {
    type Output = Pt;
    fn sub(self, rhs: Pt) -> Pt {
        pt(self.x - rhs.x, self.y - rhs.y)
    }
}

impl std::ops::Mul<f64> for Pt {
    type Output = Pt;
    fn mul(self, rhs: f64) -> Pt {
        pt(self.x * rhs, self.y * rhs)
    }
}

impl Pt {
    /// Distance from the origin.
    pub fn dot(self, other: Pt) -> f64 {
        self.x * other.x + self.y * other.y
    }

    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }

    /// Distance to another point.
    pub fn dist(self, o: Pt) -> f64 {
        (self - o).len()
    }

    /// The point `t` of the way to `o` (0 is here, 1 is there).
    pub fn lerp(self, o: Pt, t: f64) -> Pt {
        self + (o - self) * t
    }

    /// Where it goes when the world turns `by` degrees clockwise about `about`.
    pub fn turned(self, by: f64, about: Pt) -> Pt {
        let (sin, cos) = by.to_radians().sin_cos();
        let d = self - about;
        about + pt(d.x * cos - d.y * sin, d.x * sin + d.y * cos)
    }

    /// Whether it's within `reach` of the origin, across and up.
    pub fn is_within(self, reach: f64) -> bool {
        self.x.abs() <= reach && self.y.abs() <= reach
    }

    /// Whether both coordinates are ordinary numbers.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// An upright rectangle; `min` is its top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: Pt,
    pub max: Pt,
}

impl Bounds {
    /// The rectangle between two opposite corners, in any order.
    pub fn of(a: Pt, b: Pt) -> Self {
        Self {
            min: pt(a.x.min(b.x), a.y.min(b.y)),
            max: pt(a.x.max(b.x), a.y.max(b.y)),
        }
    }

    /// The smallest rectangle around some points; `None` for no points.
    pub fn around(points: impl IntoIterator<Item = Pt>) -> Option<Self> {
        points
            .into_iter()
            .map(|p| Self::of(p, p))
            .reduce(Self::union)
    }

    /// The smallest rectangle around both.
    pub fn union(self, o: Self) -> Self {
        Self {
            min: pt(self.min.x.min(o.min.x), self.min.y.min(o.min.y)),
            max: pt(self.max.x.max(o.max.x), self.max.y.max(o.max.y)),
        }
    }

    pub fn width(&self) -> f64 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }

    pub fn center(&self) -> Pt {
        self.min.lerp(self.max, 0.5)
    }

    /// Top left, top right, bottom right, bottom left.
    pub fn corners(&self) -> [Pt; 4] {
        [
            self.min,
            pt(self.max.x, self.min.y),
            self.max,
            pt(self.min.x, self.max.y),
        ]
    }

    /// Whether they overlap, or are at most `slack` apart.
    pub fn meets(&self, o: &Self, slack: f64) -> bool {
        self.min.x <= o.max.x + slack
            && o.min.x <= self.max.x + slack
            && self.min.y <= o.max.y + slack
            && o.min.y <= self.max.y + slack
    }

    /// Whether `o` lies fully inside.
    pub fn contains(&self, o: &Self) -> bool {
        o.min.x >= self.min.x
            && o.min.y >= self.min.y
            && o.max.x <= self.max.x
            && o.max.y <= self.max.y
    }
}

/// Distance from `p` to the segment `a`–`b`.
pub fn segment_distance(p: Pt, a: Pt, b: Pt) -> f64 {
    let d = b - a;
    let len2 = d.x * d.x + d.y * d.y;
    if len2 == 0.0 {
        return p.dist(a);
    }
    let t = ((p.x - a.x) * d.x + (p.y - a.y) * d.y) / len2;
    p.dist(a.lerp(b, t.clamp(0.0, 1.0)))
}

/// Whether the segments `a`–`b` and `c`–`d` cross. Only touching isn't crossing.
pub fn segments_cross(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let side = |p: Pt, q: Pt, r: Pt| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// Distance from `p` to a line through `points`; infinite for no points.
pub fn polyline_distance(p: Pt, points: &[Pt]) -> f64 {
    match points {
        [only] => p.dist(*only),
        _ => points
            .windows(2)
            .map(|w| segment_distance(p, w[0], w[1]))
            .fold(f64::INFINITY, f64::min),
    }
}

/// The place on the line that's nearest to `p`; `None` for a line with no points.
pub fn nearest_on(p: Pt, points: &[Pt]) -> Option<Pt> {
    if let [only] = points {
        return Some(*only);
    }
    let on = points.windows(2).map(|w| {
        let along = w[1] - w[0];
        let long = along.x * along.x + along.y * along.y;
        let to = p - w[0];
        let part = if long > 0.0 {
            ((to.x * along.x + to.y * along.y) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        w[0] + along * part
    });
    on.min_by(|a, b| a.dist(p).total_cmp(&b.dist(p)))
}

/// Fewer points for the same line: none it drops was further than `tolerance` from the
/// result (Ramer–Douglas–Peucker). The ends stay.
pub fn simplify(points: &[Pt], tolerance: f64) -> Vec<Pt> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    // A stack rather than recursion: a long stroke could otherwise go thousands deep.
    let mut spans = vec![(0, points.len() - 1)];
    while let Some((a, b)) = spans.pop() {
        let far = (a + 1..b)
            .map(|i| (i, segment_distance(points[i], points[a], points[b])))
            .max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((i, d)) = far
            && d > tolerance
        {
            keep[i] = true;
            spans.push((a, i));
            spans.push((i, b));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(p, k)| k.then_some(*p))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn simplified_lines_stay_within_tolerance(
            raw in prop::collection::vec((-1e3..1e3f64, -1e3..1e3f64), 2..60),
            tolerance in 0.1..50.0f64,
        ) {
            let points: Vec<Pt> = raw.into_iter().map(Pt::from).collect();
            let fewer = simplify(&points, tolerance);
            prop_assert_eq!(fewer.first(), points.first());
            prop_assert_eq!(fewer.last(), points.last());
            for p in &points {
                prop_assert!(polyline_distance(*p, &fewer) <= tolerance + 1e-9);
            }
        }
    }

    #[test]
    fn a_straight_stroke_becomes_two_points() {
        let points: Vec<Pt> = (0..100).map(|i| pt(f64::from(i), 5.0)).collect();
        assert_eq!(simplify(&points, 0.5), vec![pt(0.0, 5.0), pt(99.0, 5.0)]);
    }

    #[test]
    fn distance_past_a_segments_end_is_to_the_end() {
        assert_eq!(
            segment_distance(pt(13.0, 4.0), pt(0.0, 0.0), pt(10.0, 0.0)),
            5.0
        );
        assert_eq!(
            segment_distance(pt(3.0, 4.0), pt(0.0, 0.0), pt(0.0, 0.0)),
            5.0
        );
    }
}
