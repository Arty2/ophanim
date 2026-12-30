//! Outlines of things put together from convex pieces, as if cut out of paper: only what
//! isn't behind or inside another piece is drawn.

use crate::geom::{Bounds, Pt, pt};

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
    let meets = |k: usize, n: usize| match (&around[k], &around[n]) {
        (Some(a), Some(b)) => a.meets(b, APART * (a.min.len() + a.max.len() + b.max.len())),
        _ => false,
    };
    for (k, piece) in layer.iter().enumerate() {
        let beside = layer.iter().enumerate();
        let beside = beside.filter(|(n, _)| *n != k && meets(k, *n));
        // Of two with the same side the first has it, and where two only meet there's no
        // line at all.
        let own: Vec<_> = beside.map(|(n, p)| (p, n < k)).collect();
        for (n, a) in piece.iter().enumerate() {
            let b = piece[(n + 1) % piece.len()];
            let own = own.iter().filter_map(|(p, is_first)| {
                inside(*a, b, p, |is_same_way| *is_first || !is_same_way)
            });
            segments.extend(left(*a, b, own).into_iter().map(|side| (k, side)));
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

/// Where the outline of one body goes over any of these pieces.
pub(crate) fn outline_over(layer: &[&Vec<Pt>], under: &[&Vec<Pt>]) -> Vec<Vec<Pt>> {
    let layer: Vec<_> = layer.iter().map(|piece| (*piece).clone()).collect();
    let sides = contour(&layer).into_iter().flat_map(|(_, [a, b])| {
        // What's left without what's left without them.
        let off = left(a, b, behind(a, b, under));
        let long = a.dist(b).max(1e-12);
        let off = off.into_iter().map(|side| side.map(|p| a.dist(p) / long));
        left(a, b, off.map(|[from, to]| (from, to)))
    });
    joined(sides.collect())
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

/// Lines with their corners turned into curves, which begin no further than `reach` before a
/// corner, so that the shape stays. What turns back sharper than a right angle and a bit is
/// meant as a corner, and stays one. So are the corners that `is_kept` says.
pub(crate) fn softened(
    lines: Vec<Vec<Pt>>,
    reach: f64,
    is_kept: impl Fn(Pt) -> bool,
) -> Vec<Vec<Pt>> {
    /// The cosine of the sharpest turn that's curved: a little over a right angle.
    const SHARPEST: f64 = -0.2;
    /// The cosine of a turn too slight to see: about 5 degrees.
    const STRAIGHT: f64 = 0.996;
    /// In how many pieces each curve is.
    const PIECES: u32 = 5;
    let soft = |line: Vec<Pt>| {
        let n = line.len();
        if n < 3 {
            return line;
        }
        let is_closed = line[0].dist(line[n - 1]) < 1e-6;
        let mut out = Vec::with_capacity(n * 4);
        for i in 0..n {
            let is_end = i == 0 || i == n - 1;
            if is_end && !is_closed {
                out.push(line[i]);
                continue;
            }
            // A closed line's last point is its first.
            if i == n - 1 {
                out.extend(out.first().copied());
                break;
            }
            let at = line[i];
            let before = line[if i == 0 { n - 2 } else { i - 1 }];
            let after = line[i + 1];
            let (to, from) = (at - before, after - at);
            let long = to.len() * from.len();
            let turn = (to.x * from.x + to.y * from.y) / long.max(1e-9);
            if long < 1e-9 || !(SHARPEST..=STRAIGHT).contains(&turn) || is_kept(at) {
                out.push(at);
                continue;
            }
            let near = |other: Pt| at.lerp(other, (reach / at.dist(other)).min(0.5));
            let (a, b) = (near(before), near(after));
            out.extend((0..=PIECES).map(|j| {
                let part = f64::from(j) / f64::from(PIECES);
                a.lerp(at, part).lerp(at.lerp(b, part), part)
            }));
        }
        out
    };
    lines.into_iter().map(soft).collect()
}

/// Lines that run in one curve where they pass within `radius` of a point, where [`softened`]
/// only rounds as far as the next corner. Further out they're as they were, and so are their
/// ends.
pub(crate) fn flowing(lines: Vec<Vec<Pt>>, about: Pt, radius: f64) -> Vec<Vec<Pt>> {
    /// How many points there are in a radius, and how often each is set between its two.
    const FINE: f64 = 12.0;
    const TIMES: u32 = 60;
    let flow = |line: Vec<Pt>| {
        if line.iter().all(|p| p.dist(about) > 2.0 * radius) {
            return line;
        }
        let mut fine: Vec<Pt> = line.first().copied().into_iter().collect();
        for side in line.windows(2) {
            let (a, b) = (side[0], side[1]);
            // Only what's near is cut up.
            let is_near = about.dist(a.lerp(b, 0.5)) < radius + a.dist(b) / 2.0;
            let parts = if is_near {
                (a.dist(b) * FINE / radius).ceil().max(1.0) as u32
            } else {
                1
            };
            fine.extend((1..=parts).map(|i| a.lerp(b, f64::from(i) / f64::from(parts))));
        }
        for _ in 0..TIMES {
            let mut before = fine.first().copied().unwrap_or_default();
            for i in 1..fine.len().saturating_sub(1) {
                let here = fine[i];
                // All the way at the point, and less and less towards the radius.
                let much = (1.0 - (here.dist(about) / radius).powi(2)).max(0.0);
                let between = before.lerp(fine[i + 1], 0.5);
                fine[i] = here.lerp(between, much);
                before = here;
            }
        }
        fine
    };
    lines.into_iter().map(flow).collect()
}

/// Lines without what of them is where `is_gone` says, cut to a few millimetres if they're
/// in centimetres, and in as many parts as that leaves, but no crumbs of them.
pub(crate) fn opened(lines: Vec<Vec<Pt>>, is_gone: impl Fn(Pt) -> bool) -> Vec<Vec<Pt>> {
    const FINE: f64 = 0.4;
    /// What's shorter than this looks like a speck.
    const CRUMB: f64 = 0.9;
    let is_worth = |part: &[Pt]| part.windows(2).map(|s| s[0].dist(s[1])).sum::<f64>() > CRUMB;
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let mut part: Vec<Pt> = Vec::new();
        for side in line.windows(2) {
            let (a, b) = (side[0], side[1]);
            let pieces = (a.dist(b) / FINE).ceil().max(1.0) as u32;
            // Where the last one that stayed ends.
            let mut was = a;
            for i in 1..=pieces {
                let to = a.lerp(b, f64::from(i) / f64::from(pieces));
                if is_gone(was.lerp(to, 0.5)) {
                    if is_worth(&part) {
                        out.push(std::mem::take(&mut part));
                    }
                    part.clear();
                } else {
                    if part.is_empty() {
                        part.push(was);
                    }
                    // Only the ends of what's straight and stayed.
                    if i == pieces || is_gone(to.lerp(b, 0.5 / f64::from(pieces))) {
                        part.push(to);
                    }
                }
                was = to;
            }
        }
        if is_worth(&part) {
            out.push(part);
        }
    }
    out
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

    #[test]
    fn a_soft_line_curves_at_corners_but_not_where_it_turns_back() {
        let corner = vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0)];
        let soft = softened(vec![corner], 2.0, |_| false).remove(0);
        assert_eq!(soft.first(), Some(&pt(0.0, 0.0)));
        assert_eq!(soft.last(), Some(&pt(10.0, 10.0)));
        assert!(!soft.contains(&pt(10.0, 0.0)));
        // No further off than the reach.
        assert!(
            soft.iter()
                .all(|p| p.x <= 8.0 + 1e-9 && p.y.abs() < 1e-9 || p.x > 8.0)
        );

        let back = vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(0.0, 3.0)];
        assert_eq!(softened(vec![back.clone()], 2.0, |_| false), [back]);
    }

    #[test]
    fn a_line_flows_near_a_point_and_nowhere_else() {
        let line = vec![pt(-30.0, 0.0), pt(0.0, 0.0), pt(0.0, 30.0)];
        let flowed = flowing(vec![line.clone()], pt(0.0, 0.0), 8.0).remove(0);
        assert_eq!(flowed.first(), line.first());
        assert_eq!(flowed.last(), line.last());
        // Off the corner, and as it was further out.
        assert!(flowed.iter().all(|p| p.dist(pt(0.0, 0.0)) > 1.0));
        assert!(
            flowed
                .iter()
                .all(|p| p.len() < 8.0 || p.x.abs() < 1e-9 || p.y.abs() < 1e-9)
        );
        let far = flowing(vec![line.clone()], pt(100.0, 100.0), 8.0);
        assert_eq!(far, [line]);
    }

    #[test]
    fn an_opened_line_is_in_parts_where_it_goes() {
        let line = vec![pt(0.0, 0.0), pt(10.0, 0.0)];
        let parts = opened(vec![line.clone()], |p| (4.0..6.0).contains(&p.x));
        assert_eq!(parts.len(), 2);
        assert!(parts[0].iter().all(|p| p.x < 4.5));
        assert!(parts[1].iter().all(|p| p.x > 5.5));
        assert_eq!(opened(vec![line.clone()], |_| false), [line]);
    }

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
