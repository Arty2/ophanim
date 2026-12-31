//! Outlines of things put together from convex pieces, as if cut out of paper: only what
//! isn't behind or inside another piece is drawn.

use crate::geom::{Bounds, Pt, pt};
use crate::mesh::part_inside;

/// The convex polygon around `points`, counterclockwise with y up.
pub fn hull(points: &[Pt]) -> Vec<Pt> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let turns = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let half = |points: &mut dyn Iterator<Item = Pt>| {
        let mut half: Vec<Pt> = Vec::new();
        for p in points {
            while let [.., a, b] = half[..]
                && turns(a, b, p) <= 0.0
            {
                half.pop();
            }
            half.push(p);
        }
        half.pop();
        half
    };
    let mut around = half(&mut sorted.iter().copied());
    around.extend(half(&mut sorted.iter().rev().copied()));
    around
}

/// A polygon that may have hollows as triangles, each going round as a [`hull`] does. One
/// that crosses itself is cut into bands instead.
pub fn triangles(around: &[Pt]) -> Vec<Vec<Pt>> {
    let turns = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let mut left = around.to_vec();
    left.dedup();
    if left.len() > 1 && left.first() == left.last() {
        left.pop();
    }
    let crossings = crossings(&left);
    if !crossings.is_empty() {
        return bands(&left, crossings);
    }
    let n = left.len();
    let area: f64 = (0..n)
        .map(|i| turns(Pt::default(), left[i], left[(i + 1) % n]))
        .sum();
    if area < 0.0 {
        left.reverse();
    }
    let mut pieces = Vec::with_capacity(n.saturating_sub(2));
    while left.len() > 2 {
        let n = left.len();
        let corner = |i: usize| (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
        // One that sticks out, with none of the others in it.
        let ear = (0..n).find(|i| {
            let (a, b, c) = corner(*i);
            turns(a, b, c) > 0.0
                && !left.iter().any(|p| {
                    ![a, b, c].contains(p)
                        && turns(a, b, *p) >= 0.0
                        && turns(b, c, *p) >= 0.0
                        && turns(c, a, *p) >= 0.0
                })
        });
        if let Some(i) = ear {
            let (a, b, c) = corner(i);
            pieces.push(vec![a, b, c]);
        }
        left.remove(ear.unwrap_or_default());
    }
    pieces
}

/// How high up the sides of a polygon cross each other.
fn crossings(around: &[Pt]) -> Vec<f64> {
    let turns = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let side = |i: usize| (around[i], around[(i + 1) % around.len()]);
    let mut found = Vec::new();
    for i in 0..around.len() {
        let (a, b) = side(i);
        for k in i + 1..around.len() {
            let (c, d) = side(k);
            let (from, to) = (turns(a, b, c), turns(a, b, d));
            if from * to < 0.0 && turns(c, d, a) * turns(c, d, b) < 0.0 {
                found.push(c.lerp(d, from / (from - to)).y);
            }
        }
    }
    found
}

/// All that a polygon goes around, however it crosses itself, in pieces between the heights
/// of its corners and `crossings`.
fn bands(around: &[Pt], crossings: Vec<f64>) -> Vec<Vec<Pt>> {
    let mut heights = crossings;
    heights.extend(around.iter().map(|p| p.y));
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    let mut pieces = Vec::new();
    for band in heights.windows(2) {
        let [low, high] = [band[0], band[1]];
        let sides = around.iter().zip(around.iter().cycle().skip(1));
        // Where each side enters and leaves the band, and whether it goes up.
        let mut sides: Vec<([Pt; 2], i32)> = sides
            .filter(|(a, b)| a.y.min(b.y) <= low && a.y.max(b.y) >= high)
            .map(|(a, b)| {
                let at = |y: f64| pt(a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y), y);
                ([at(low), at(high)], if b.y > a.y { 1 } else { -1 })
            })
            .collect();
        sides.sort_by(|(a, _), (b, _)| (a[0].x + a[1].x).total_cmp(&(b[0].x + b[1].x)));
        let (mut times, mut from) = (0, [Pt::default(); 2]);
        for (side, way) in sides {
            if times == 0 {
                from = side;
            }
            times += way;
            if times == 0 {
                pieces.push(hull(&[from[0], from[1], side[0], side[1]]));
            }
        }
    }
    pieces.retain(|p| p.len() > 2);
    pieces
}

/// The part of the line from `a` to `b`, from 0 to 1, that's inside the convex `piece`. Whether
/// what's along one of its sides is inside too is up to `along`, which is told whether both go
/// the same way.
fn inside(a: Pt, b: Pt, piece: &[Pt], along: impl Fn(bool) -> bool) -> Option<(f64, f64)> {
    /// How far off a side something along it may be, of how far off the middle both are.
    const OFF: f64 = 1e-9;
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    let d = b - a;
    let off_most = (OFF * (a.len() + b.len())).powi(2);
    for (i, p) in piece.iter().enumerate() {
        let side = piece[(i + 1) % piece.len()] - *p;
        let off = a - *p;
        // How far inside this side `a` is, and how that changes along the line.
        let is = side.x * off.y - side.y * off.x;
        let by = side.x * d.y - side.y * d.x;
        let most = off_most * (side.x * side.x + side.y * side.y);
        if is * is <= most && (is + by).powi(2) <= most {
            if !along(side.x * d.x + side.y * d.y > 0.0) {
                return None;
            }
        } else if by.abs() < 1e-12 {
            if is <= 0.0 {
                return None;
            }
        } else if by > 0.0 {
            from = from.max(-is / by);
        } else {
            to = to.min(-is / by);
        }
    }
    (to - from > 1e-9).then_some((from, to))
}

/// The outline of `layers` of convex pieces, the nearest last. The pieces of one layer are
/// one body; a layer hides what's behind it. A closed line ends where it starts.
pub fn outline(layers: &[Vec<Vec<Pt>>]) -> Vec<Vec<Pt>> {
    let of = |(i, layer): (usize, &Vec<Vec<Pt>>)| {
        let nearer: Vec<_> = layers[i + 1..].iter().flatten().collect();
        outline_behind(layer, &nearer)
    };
    layers.iter().enumerate().flat_map(of).collect()
}

/// The outline of one body made of convex pieces, where none of those that are nearer hides
/// it.
pub(crate) fn outline_behind(layer: &[Vec<Pt>], nearer: &[&Vec<Pt>]) -> Vec<Vec<Pt>> {
    let sides = contour(layer).into_iter();
    joined(
        sides
            .flat_map(|(_, [a, b])| left(a, b, behind(a, b, nearer)))
            .collect(),
    )
}

/// The sides of that outline, each with which piece it's of.
pub(crate) fn contour(layer: &[Vec<Pt>]) -> Vec<(usize, [Pt; 2])> {
    /// What's farther apart than this part of where they are doesn't touch.
    const APART: f64 = 1e-6;
    let mut segments = Vec::new();
    let around = layer.iter().map(|p| Bounds::around(p.iter().copied()));
    let around: Vec<_> = around.collect();
    let meets =
        |a: &Bounds, b: &Bounds| a.meets(b, APART * (a.min.len() + a.max.len() + b.max.len()));
    for (k, piece) in layer.iter().enumerate() {
        let Some(whole) = &around[k] else {
            continue;
        };
        let beside = layer.iter().zip(&around).enumerate();
        let beside = beside.filter_map(|(n, (p, b))| Some((n, p, b.as_ref()?)));
        let beside = beside.filter(|(n, _, b)| *n != k && meets(whole, b));
        // Of two with the same side the first has it, and where two only meet there's no
        // line at all.
        let own: Vec<_> = beside.map(|(n, p, b)| (p, b, n < k)).collect();
        for (n, a) in piece.iter().enumerate() {
            let b = piece[(n + 1) % piece.len()];
            let edge = Bounds::of(*a, b);
            let near = own.iter().filter(|(_, around, _)| meets(&edge, around));
            let mut hidden = Vec::new();
            for (p, _, is_first) in near {
                let part = inside(*a, b, p, |is_same_way| *is_first || !is_same_way);
                // All of it is: no other can hide more.
                if part.is_some_and(|(from, to)| from <= 0.0 && to >= 1.0) {
                    hidden = vec![(0.0, 1.0)];
                    break;
                }
                hidden.extend(part);
            }
            let left = left(*a, b, hidden.into_iter());
            segments.extend(left.into_iter().map(|side| (k, side)));
        }
    }
    segments
}

/// Lines without what's hidden by the convex pieces that are nearer.
pub(crate) fn uncovered(lines: &[Vec<Pt>], nearer: &[&Vec<Pt>]) -> Vec<Vec<Pt>> {
    let sides = lines.iter().flat_map(|line| line.windows(2));
    joined(
        sides
            .flat_map(|w| left(w[0], w[1], behind(w[0], w[1], nearer)))
            .collect(),
    )
}

/// Lines without what's hidden by the convex pieces `hiding`, but for where `nearer` ones are
/// before those: what's on the edge of these, or `slack` beside it, is still theirs.
pub(crate) fn uncovered_but(
    lines: &[Vec<Pt>],
    hiding: &[Vec<Pt>],
    nearer: &[Vec<Pt>],
    slack: f64,
) -> Vec<Vec<Pt>> {
    /// Millimetres.
    const HAIR: f64 = 0.1;
    let within = |a: Pt, b: Pt, pieces: &[Vec<Pt>], slack: f64| -> Vec<(f64, f64)> {
        let around = Bounds::of(a, b);
        let near = pieces.iter().filter(|piece| {
            Bounds::around(piece.iter().copied()).is_some_and(|b| b.meets(&around, slack))
        });
        near.filter_map(|piece| part_inside(a, b, piece, slack))
            .collect()
    };
    let sides = lines.iter().flat_map(|line| line.windows(2));
    let shown = sides.flat_map(|w| {
        let (a, b) = (w[0], w[1]);
        let hidden = within(a, b, hiding, 0.0);
        if hidden.is_empty() {
            return vec![[a, b]];
        }
        // Only where nothing of theirs is it hidden.
        let mut bare = Vec::new();
        let mut from = 0.0;
        let mut own = within(a, b, nearer, slack);
        own.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (start, end) in own.into_iter().chain([(1.0, 1.0)]) {
            if start > from {
                bare.push((from, start));
            }
            from = f64::max(from, end);
        }
        let both = hidden.into_iter().flat_map(|(from, to)| {
            let both = bare.iter().map(move |b| (from.max(b.0), to.min(b.1)));
            both.filter(|(from, to)| from < to).collect::<Vec<_>>()
        });
        // Of one that only reaches out from under a piece by a hair nothing's left.
        let mut shown = left(a, b, both);
        shown.retain(|[a, b]| a.dist(*b) > HAIR);
        shown
    });
    joined(shown.collect())
}

/// The parts of the line from `a` to `b` that are inside any of these.
fn behind(a: Pt, b: Pt, nearer: &[&Vec<Pt>]) -> impl Iterator<Item = (f64, f64)> {
    nearer
        .iter()
        .filter_map(move |p| inside(a, b, p, |_| false))
}

/// What's left of the line from `a` to `b` without its hidden parts.
fn left(a: Pt, b: Pt, hidden: impl Iterator<Item = (f64, f64)>) -> Vec<[Pt; 2]> {
    let mut hidden: Vec<_> = hidden.collect();
    hidden.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut parts = Vec::new();
    let mut from = 0.0;
    for (start, end) in hidden.into_iter().chain([(1.0, 1.0)]) {
        if start - from > 1e-6 {
            parts.push([a.lerp(b, from), a.lerp(b, start)]);
        }
        from = f64::max(from, end);
    }
    parts
}

/// Pieces of lines that meet, as whole lines.
pub(crate) fn joined(mut segments: Vec<[Pt; 2]>) -> Vec<Vec<Pt>> {
    let size = segments
        .iter()
        .flatten()
        .fold(0.0, |s, p| p.x.abs().max(p.y.abs()).max(s));
    let near = |a: Pt, b: Pt| (a - b).len() <= size * 1e-5;
    let mut lines = Vec::new();
    while let Some([a, b]) = segments.pop() {
        let mut line = std::collections::VecDeque::from([a, b]);
        // They all go around the same way: one starts where the one before it ends.
        while let Some(i) = segments
            .iter()
            .position(|s| near(s[0], line[line.len() - 1]))
        {
            line.push_back(segments.swap_remove(i)[1]);
        }
        while let Some(i) = segments.iter().position(|s| near(s[1], line[0])) {
            line.push_front(segments.swap_remove(i)[0]);
        }
        let mut line = Vec::from(line);
        if let [first, .., last] = &mut *line
            && near(*first, *last)
        {
            *last = *first;
        }
        lines.push(line);
    }
    lines
}

/// A limb from `a` to `b`, so wide at each end, with blunt ends.
pub fn limb(a: Pt, b: Pt, wide: [f64; 2]) -> Vec<Pt> {
    let d = b - a;
    let along = d * (1.0 / d.len().max(1e-9));
    let aside = pt(-along.y, along.x);
    let mut points = Vec::with_capacity(8);
    for (end, wide, way) in [(a, wide[0], -1.0), (b, wide[1], 1.0)] {
        let r = wide / 2.0;
        for side in [-1.0, 1.0] {
            points.push(end + aside * (r * side));
            points.push(end + aside * (r * 0.5 * side) + along * (r * 0.8 * way));
        }
    }
    hull(&points)
}

/// Lines of someone without the specks where a shoulder is open and under their hair, in what
/// so much is a centimetre of.
pub(crate) fn without_specks(mut lines: Vec<Vec<Pt>>, cm: f64) -> Vec<Vec<Pt>> {
    const SPECK: f64 = 9.0;
    lines.retain(|line| {
        let around = Bounds::around(line.iter().copied());
        around.is_some_and(|b| b.width().max(b.height()) > SPECK * cm)
    });
    lines
}

/// Whether `p` is in a piece without hollows that goes round as a [`hull`] does.
pub(crate) fn is_in(piece: &[Pt], p: Pt) -> bool {
    let sides = piece.iter().zip(piece.iter().cycle().skip(1));
    piece.len() > 2
        && sides.into_iter().all(|(a, b)| {
            let (side, off) = (*b - *a, p - *a);
            side.x * off.y - side.y * off.x >= 0.0
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64) -> Vec<Pt> {
        hull(&[
            pt(x, y),
            pt(x + 2.0, y),
            pt(x + 2.0, y + 2.0),
            pt(x, y + 2.0),
        ])
    }

    fn long(lines: &[Vec<Pt>]) -> f64 {
        let of = |l: &Vec<Pt>| l.windows(2).map(|w| (w[1] - w[0]).len()).sum::<f64>();
        lines.iter().map(of).sum()
    }

    #[test]
    fn two_in_one_layer_have_one_outline() {
        let lines = outline(&[vec![square(0.0, 0.0), square(1.0, 1.0)]]);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].first(), lines[0].last());
        assert!((long(&lines) - 12.0).abs() < 1e-9);
    }

    #[test]
    fn where_two_pieces_meet_is_no_line() {
        for (other, long_is) in [(square(2.0, 0.0), 12.0), (square(0.0, 0.0), 8.0)] {
            let lines = outline(&[vec![square(0.0, 0.0), other]]);
            assert_eq!(lines.len(), 1);
            assert!((long(&lines) - long_is).abs() < 1e-9, "{lines:?}");
        }
    }

    #[test]
    fn what_crosses_itself_is_filled_too() {
        // A frame's end over its beginning.
        let around = [
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 10.0),
            (-2.0, 10.0),
            (-2.0, 4.0),
            (4.0, 4.0),
            (4.0, 6.0),
            (0.0, 6.0),
        ];
        let around = around.map(|(x, y)| pt(x, y));
        let pieces = triangles(&around);
        let is_filled = |x: f64, y: f64| pieces.iter().any(|p| is_in(p, pt(x, y)));
        for (x, y) in [(5.0, 1.0), (9.0, 9.0), (-1.0, 8.0), (-1.0, 5.0), (2.0, 5.0)] {
            assert!(is_filled(x, y), "{x} {y}");
        }
        assert!(!is_filled(-1.0, 1.0) && !is_filled(11.0, 5.0));
    }

    #[test]
    fn the_nearer_layer_hides_the_one_behind() {
        let lines = outline(&[vec![square(0.0, 0.0)], vec![square(1.0, 1.0)]]);
        assert_eq!(lines.len(), 2);
        assert!((long(&lines) - 14.0).abs() < 1e-9);
        // All of what's behind something is gone.
        assert_eq!(
            outline(&[
                vec![square(0.0, 0.0)],
                vec![hull(&[pt(-9.0, -9.0), pt(9.0, -9.0), pt(0.0, 30.0)])]
            ])
            .len(),
            1
        );
    }
}
