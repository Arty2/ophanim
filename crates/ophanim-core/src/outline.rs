//! Outlines of things put together from convex pieces, as if cut out of paper: only what
//! isn't behind or inside another piece is drawn.

use crate::geom::{Pt, pt};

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

/// A convex piece on its way from `a` to `b`: without hollows and corners that jump.
pub(crate) fn between(a: &[Pt], b: &[Pt], part: f64) -> Vec<Pt> {
    let corners = a.iter().flat_map(|a| b.iter().map(|b| a.lerp(*b, part)));
    hull(&corners.collect::<Vec<_>>())
}

/// A polygon that may have hollows as triangles, each going round as a [`hull`] does. One
/// that crosses itself becomes what can be made of it.
pub fn triangles(around: &[Pt]) -> Vec<Vec<Pt>> {
    let turns = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let mut left = around.to_vec();
    left.dedup();
    if left.len() > 1 && left.first() == left.last() {
        left.pop();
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

/// The parts of the line from `a` to `b`, from 0 to 1, that are inside the convex `piece`.
fn inside(a: Pt, b: Pt, piece: &[Pt]) -> Option<(f64, f64)> {
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    let d = b - a;
    for (i, p) in piece.iter().enumerate() {
        let side = piece[(i + 1) % piece.len()] - *p;
        let off = a - *p;
        // How far inside this side `a` is, and how that changes along the line.
        let is = side.x * off.y - side.y * off.x;
        let by = side.x * d.y - side.y * d.x;
        if by.abs() < 1e-12 {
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
    let mut lines = Vec::new();
    for (i, layer) in layers.iter().enumerate() {
        let mut segments = Vec::new();
        for (k, piece) in layer.iter().enumerate() {
            let beside = layer.iter().enumerate().filter(|(n, _)| *n != k);
            let hiding: Vec<&Vec<Pt>> = beside
                .map(|(_, p)| p)
                .chain(layers[i + 1..].iter().flatten())
                .collect();
            for (n, a) in piece.iter().enumerate() {
                let b = piece[(n + 1) % piece.len()];
                let mut hidden: Vec<_> = hiding.iter().filter_map(|p| inside(*a, b, p)).collect();
                hidden.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut from = 0.0;
                for (start, end) in hidden.into_iter().chain([(1.0, 1.0)]) {
                    if start - from > 1e-6 {
                        segments.push([a.lerp(b, from), a.lerp(b, start)]);
                    }
                    from = f64::max(from, end);
                }
            }
        }
        lines.extend(joined(segments));
    }
    lines
}

/// Pieces of lines that meet, as whole lines.
fn joined(mut segments: Vec<[Pt; 2]>) -> Vec<Vec<Pt>> {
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
