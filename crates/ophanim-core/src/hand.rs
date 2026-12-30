//! Lines that look drawn by hand: the same shape, with its points moved sideways by smooth
//! noise.

use serde::{Deserialize, Serialize};

use crate::geom::{Pt, pt};

/// Whose hand draws a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hand {
    /// A machine's.
    #[default]
    Clean,
    /// Long, soft waves, as from a slow, unsure hand.
    Wobbly,
    /// A fine tremble and a slightly uneven weight, as from a quick pen, whose strokes go a
    /// little too far and cross at the corners.
    Jittery,
}

/// The drawings of a line that take turns while it's alive.
pub const FRAMES: u64 = 4;
/// How many of them a second, as in old cartoons.
pub const PER_SECOND: f64 = 8.0;
/// The length of a wave, millimetres.
const WOBBLY: f64 = 150.0;
const JITTERY: f64 = 30.0;
/// How far a point moves at most, in line widths, and as a part of its wave: a wobbly line and
/// a jittery one.
const FAR: [f64; 2] = [1.3, 0.7];
const FAR_OF_WAVE: [f64; 2] = [0.15, 0.12];
/// Points for each wave.
const POINTS: f64 = 6.0;
/// The most points a line is given.
const MOST: f64 = 4000.0;
/// How much thinner or thicker a jittery line gets.
const UNEVEN: f64 = 0.2;
/// How far a jittery stroke goes past its end, at least and at most: in line widths, and never
/// more than this part of it.
const PAST: [f64; 2] = [0.8, 2.6];
const PAST_OF_STROKE: f64 = 0.06;
/// A turn sharper than this is a corner, which stays where it is: the cosine of 30°.
const CORNER: f64 = 0.866;

/// A piece of a line, as thick as `weight` times its style's width.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub points: Vec<Pt>,
    pub weight: f64,
}

impl Hand {
    pub fn is_clean(&self) -> bool {
        *self == Self::Clean
    }

    /// The next one round.
    pub fn next(self) -> Self {
        match self {
            Self::Clean => Self::Wobbly,
            Self::Wobbly => Self::Jittery,
            Self::Jittery => Self::Clean,
        }
    }

    /// The line as this hand draws it. The same `seed` gives the same line.
    pub fn draw(self, line: &[Pt], width: f64, seed: u64) -> Vec<Piece> {
        let whole = |points: Vec<Pt>| {
            vec![Piece {
                points,
                weight: 1.0,
            }]
        };
        let (wave, which) = match self {
            Self::Clean => return whole(line.to_vec()),
            Self::Wobbly => (WOBBLY, 0),
            Self::Jittery => (JITTERY, 1),
        };
        // A point that's there twice is no corner, nor has it a way.
        let mut single = Vec::new();
        let line = if line.windows(2).any(|w| w[0] == w[1]) {
            single.extend_from_slice(line);
            single.dedup();
            &single
        } else {
            line
        };
        let length: f64 = line.windows(2).map(|w| w[0].dist(w[1])).sum();
        // A dot, or what would take forever.
        if length <= 0.0 || !length.is_finite() {
            return whole(line.to_vec());
        }
        // Longer waves on what's huge, so that it stays drawable.
        let wave = wave.max(length * POINTS / MOST);
        let far = (width * FAR[which]).min(wave * FAR_OF_WAVE[which]);
        let mut points = Vec::new();
        // Where they are among the points.
        let mut corners = Vec::new();
        let mut along = 0.0;
        for (i, w) in line.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            let side = a.dist(b);
            if side == 0.0 {
                continue;
            }
            let out = pt(b.y - a.y, a.x - b.x) * (1.0 / side);
            let still = [is_corner(line, i), is_corner(line, i + 1)];
            if still[0] {
                corners.push(points.len());
            }
            let n = (side / wave * POINTS).ceil().max(1.0);
            for k in 0..n as u32 {
                let at = f64::from(k) / n * side;
                // Fades out towards the corners.
                let near = |is: bool, d: f64| if is { (d / (wave / 2.0)).min(1.0) } else { 1.0 };
                let give = near(still[0], at) * near(still[1], side - at);
                let off = noise(seed, (along + at) / wave * 2.0) * far * give;
                points.push(a.lerp(b, at / side) + out * off);
            }
            along += side;
        }
        points.extend(line.last());
        corners.push(points.len() - 1);
        if self == Self::Wobbly {
            return whole(points);
        }
        // A stroke from each corner to the next, in short pieces with their own weight. Every
        // piece of a stroke starts where the one before ended.
        let step = POINTS as usize / 2;
        let mut pieces = Vec::with_capacity(points.len() / step + 1);
        for (nth, ends) in corners.windows(2).enumerate() {
            let stroke = past_its_ends(&points[ends[0]..=ends[1]], width, seed ^ nth as u64);
            let mut from = 0;
            while from + 1 < stroke.len() {
                let to = (from + step).min(stroke.len() - 1);
                let weight = 1.0 + UNEVEN * noise(!seed, (ends[0] + from) as f64 / POINTS);
                pieces.push(Piece {
                    points: stroke[from..=to].to_vec(),
                    weight,
                });
                from = to;
            }
        }
        pieces
    }
}

/// The stroke, and a little on in its direction at both ends.
fn past_its_ends(stroke: &[Pt], width: f64, seed: u64) -> Vec<Pt> {
    let length: f64 = stroke.windows(2).map(|w| w[0].dist(w[1])).sum();
    let past = |end: Pt, before: Pt, of: u64| {
        let part = PAST[0] + (PAST[1] - PAST[0]) * hash(!seed ^ of);
        let far = (width * part).min(length * PAST_OF_STROKE);
        let long = end.dist(before);
        (long > 0.0).then(|| end + (end - before) * (far / long))
    };
    // Its direction is told by more than one point, as they tremble.
    let last = stroke.len() - 1;
    let on = last.min(POINTS as usize);
    let mut all = Vec::with_capacity(stroke.len() + 2);
    all.extend(past(stroke[0], stroke[on], 1 << 32));
    all.extend(stroke);
    all.extend(past(stroke[last], stroke[last - on], 2 << 32));
    all
}

/// Whether the line's point `i` is an end or a sharp turn.
fn is_corner(line: &[Pt], i: usize) -> bool {
    // Where a closed line starts, the noise wouldn't meet its own end.
    if i == 0 || i == line.len() - 1 {
        return true;
    }
    let (before, after) = (line[i - 1], line[i + 1]);
    let (u, v) = (line[i] - before, after - line[i]);
    u.x * v.x + u.y * v.y < CORNER * u.len() * v.len()
}

/// Smooth noise between -1 and 1.
fn noise(seed: u64, at: f64) -> f64 {
    let whole = at.floor();
    let value = |i: f64| hash(seed ^ (i as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let t = at - whole;
    let t = t * t * (3.0 - 2.0 * t);
    (value(whole) * (1.0 - t) + value(whole + 1.0) * t) * 2.0 - 1.0
}

/// A number between 0 and 1 that looks random (splitmix64).
pub(crate) fn hash(mut x: u64) -> f64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::polyline_distance;

    #[test]
    fn a_point_that_is_there_twice_changes_nothing() {
        let [a, b, c] = [pt(0.0, 0.0), pt(900.0, 0.0), pt(900.0, 900.0)];
        for hand in [Hand::Wobbly, Hand::Jittery] {
            let once = hand.draw(&[a, b, c], 5.0, 7);
            assert_eq!(hand.draw(&[a, a, b, b, c, c], 5.0, 7), once);
        }
    }

    #[test]
    fn stays_near_the_line_and_on_its_corners() {
        let square = [
            pt(0.0, 0.0),
            pt(900.0, 0.0),
            pt(900.0, 900.0),
            pt(0.0, 900.0),
            pt(0.0, 0.0),
        ];
        for (hand, far) in [(Hand::Wobbly, 6.5), (Hand::Jittery, 13.5)] {
            let pieces = hand.draw(&square, 5.0, 7);
            assert_eq!(pieces, hand.draw(&square, 5.0, 7), "the same each time");
            assert_ne!(pieces, hand.draw(&square, 5.0, 8));
            let points: Vec<Pt> = pieces.iter().flat_map(|p| p.points.clone()).collect();
            assert!(points.iter().all(|p| polyline_distance(*p, &square) <= far));
            assert!(points.iter().any(|p| polyline_distance(*p, &square) > 0.5));
            for corner in square {
                assert!(points.contains(&corner), "{hand:?} {corner:?}");
            }
            // A jittery one crosses itself at the three corners and where it closes.
            let gaps = pieces
                .windows(2)
                .filter(|w| w[0].points.last() != w[1].points.first());
            assert_eq!(gaps.count(), if hand == Hand::Jittery { 3 } else { 0 });
            let is_past = points.iter().any(|p| p.x > 907.0 || p.y > 907.0);
            assert_eq!(is_past, hand == Hand::Jittery);
            assert!(pieces.iter().all(|p| (0.5..1.5).contains(&p.weight)));
        }
    }

    #[test]
    fn dots_and_endless_lines_are_no_trouble() {
        let dot = [pt(1.0, 1.0)];
        assert_eq!(Hand::Wobbly.draw(&dot, 5.0, 1)[0].points, dot);
        let long = [pt(-1e8, 0.0), pt(1e8, 0.0)];
        let points: usize = Hand::Jittery
            .draw(&long, 5.0, 1)
            .iter()
            .map(|p| p.points.len())
            .sum();
        assert!(points < 3 * MOST as usize);
    }
}
