//! Things made by rule instead of point by point: a tree, that's never the same twice, and
//! people and animals from above. Centimetres, y up.

use std::f64::consts::TAU;

use crate::drawing::Shape;
use crate::geom::{Pt, pt};
use crate::hand::hash;
use crate::outline::{hull, limb, outline};

/// Numbers that look random, the same for the same tree.
struct Chance(u64);

impl Chance {
    fn new(tree: u64) -> Self {
        Self(tree.wrapping_mul(0x1_0000).wrapping_add(17))
    }

    fn between(&mut self, from: f64, to: f64) -> f64 {
        self.0 = self.0.wrapping_add(1);
        from + (to - from) * hash(self.0)
    }
}

/// A clump of leaves: a rough round with few corners.
fn clump(at: Pt, r: f64, chance: &mut Chance) -> Vec<Pt> {
    let turn = chance.between(0.0, TAU);
    let sides = 9;
    let corner = |i: i32| {
        let angle = turn + (f64::from(i) + chance.between(-0.25, 0.25)) * TAU / f64::from(sides);
        let r = r * chance.between(0.88, 1.08);
        at + pt(r * angle.cos(), r * angle.sin())
    };
    hull(&(0..sides).map(corner).collect::<Vec<_>>())
}

/// Moves it so that it stands on the floor, or its middle is at zero, seen from above.
fn settled(mut lines: Vec<Vec<Pt>>) -> Vec<Vec<Pt>> {
    if let Some(b) = crate::geom::Bounds::around(lines.iter().flatten().copied()) {
        for p in lines.iter_mut().flatten() {
            *p = *p - b.min;
        }
    }
    lines
}

/// A tree about four metres high: a trunk that forks, and clumps of leaves with the branches
/// showing between them.
pub fn tree(number: u64) -> Vec<Vec<Pt>> {
    let mut chance = Chance::new(number);
    let tall = chance.between(370.0, 440.0);
    let fork = pt(
        chance.between(-14.0, 14.0),
        tall * chance.between(0.33, 0.4),
    );
    let bend = pt(fork.x * 0.2 + chance.between(-5.0, 5.0), fork.y * 0.5);
    let thick = chance.between(20.0, 27.0);
    let mut wood = vec![
        hull(&[
            pt(-thick * 0.85, 0.0),
            pt(thick * 0.85, 0.0),
            pt(thick * 0.5, 16.0),
            pt(-thick * 0.5, 16.0),
        ]),
        limb(pt(0.0, 14.0), bend, [thick, thick * 0.8]),
        limb(bend, fork, [thick * 0.8, thick * 0.72]),
    ];
    let boughs = 3 + i32::from(chance.between(0.0, 1.0) > 0.45);
    let mut leaves = Vec::new();
    let mut twigs = Vec::new();
    let mut last: Option<Pt> = None;
    for i in 0..boughs {
        let part = f64::from(i) / f64::from(boughs - 1) * 2.0 - 1.0;
        let angle = part * chance.between(0.85, 1.1) + chance.between(-0.12, 0.12);
        let far = (tall - fork.y) * mix_out(part) * chance.between(0.9, 1.08);
        let tip = fork + pt(angle.sin(), angle.cos()) * far;
        let elbow = fork.lerp(tip, 0.5) + pt(chance.between(-9.0, 9.0), chance.between(0.0, 10.0));
        wood.push(limb(fork, elbow, [thick * 0.5, thick * 0.34]));
        twigs.push(limb(elbow, tip, [thick * 0.34, thick * 0.12]));
        for side in [-1.0, 1.0] {
            let out = angle + side * chance.between(0.4, 0.8);
            let end = elbow + pt(out.sin(), out.cos()) * chance.between(34.0, 55.0);
            twigs.push(limb(elbow, end, [thick * 0.22, thick * 0.08]));
            leaves.push(clump(end, chance.between(36.0, 50.0), &mut chance));
        }
        let r = chance.between(46.0, 62.0);
        leaves.push(clump(tip, r, &mut chance));
        // Leaves between the boughs too, so that it's one crown.
        if let Some(last) = last.replace(tip) {
            let between = fork + (last.lerp(tip, 0.5) - fork) * chance.between(0.86, 1.06);
            leaves.push(clump(between, chance.between(48.0, 64.0), &mut chance));
        }
    }
    // The crown closes above the fork.
    let middle = fork + pt(chance.between(-15.0, 15.0), (tall - fork.y) * 0.62);
    leaves.push(clump(middle, chance.between(58.0, 74.0), &mut chance));
    // Two clumps in front, whose lower edges show inside the crown.
    let mut inner = Vec::new();
    for side in [-1.0, 1.0] {
        let at = middle
            + pt(
                side * chance.between(22.0, 60.0),
                chance.between(-28.0, 40.0),
            );
        let r = chance.between(26.0, 38.0);
        let round = clump(at, r, &mut chance);
        inner.push(arc_below(&round, at));
    }
    let mut lines = outline(&[wood.clone(), leaves]);
    lines.retain(|l| !is_speck(l, 9.0));
    lines.extend(inner);
    // Branches seen through the leaves, as single lines.
    lines.extend(twigs.iter().step_by(3).map(|t| spine(t)));
    settled(lines)
}

/// Whether a line is no longer than `most`: what's left where clumps nearly meet.
fn is_speck(line: &[Pt], most: f64) -> bool {
    line.windows(2).map(|w| (w[1] - w[0]).len()).sum::<f64>() <= most
}

/// The boughs in the middle reach the top; those at the sides are shorter.
fn mix_out(part: f64) -> f64 {
    0.8 - 0.16 * part.abs()
}

/// The lower part of a round, open at the top.
fn arc_below(round: &[Pt], at: Pt) -> Vec<Pt> {
    let mut below: Vec<Pt> = round.iter().filter(|p| p.y < at.y + 6.0).copied().collect();
    below.sort_by(|a, b| a.x.total_cmp(&b.x));
    below
}

/// The line along the middle of a limb: between its two farthest corners.
fn spine(limb: &[Pt]) -> Vec<Pt> {
    let mut best = (0.0, [Pt::default(); 2]);
    for a in limb {
        for b in limb {
            if (*a - *b).len() > best.0 {
                best = ((*a - *b).len(), [*a, *b]);
            }
        }
    }
    best.1.to_vec()
}

/// The same kind of tree from above: the crown, clumps inside it, the trunk and boughs.
pub fn tree_above(number: u64) -> Vec<Vec<Pt>> {
    let mut chance = Chance::new(number);
    let trunk = chance.between(11.0, 14.0);
    let boughs = 6 + i32::from(chance.between(0.0, 1.0) > 0.5);
    let start = chance.between(0.0, TAU);
    let mut leaves = vec![clump(pt(0.0, 0.0), 80.0, &mut chance)];
    let mut lines = Vec::new();
    for i in 0..boughs {
        let angle = start + (f64::from(i) + chance.between(-0.22, 0.22)) * TAU / f64::from(boughs);
        let way = pt(angle.cos(), angle.sin());
        let aside = pt(-way.y, way.x);
        let far = chance.between(84.0, 108.0);
        leaves.push(clump(way * far, chance.between(44.0, 58.0), &mut chance));
        let elbow = way * (far * 0.5) + aside * chance.between(-10.0, 10.0);
        lines.push(vec![way * trunk, elbow, way * far]);
        let end = elbow + way * (far * 0.3) + aside * (chance.between(18.0, 30.0) * sign(i));
        lines.push(vec![elbow, end]);
    }
    lines.push(ring(pt(0.0, 0.0), pt(trunk, trunk), 10));
    let mut crown = outline(&[leaves]);
    crown.retain(|l| !is_speck(l, 60.0));
    lines.extend(crown);
    settled(lines)
}

fn sign(i: i32) -> f64 {
    if i % 2 == 0 { 1.0 } else { -1.0 }
}

fn ring(at: Pt, r: Pt, sides: i32) -> Vec<Pt> {
    let corner = |i: i32| {
        let angle = (f64::from(i % sides) + 0.5) / f64::from(sides) * TAU;
        at + pt(r.x * angle.cos(), r.y * angle.sin())
    };
    (0..=sides).map(corner).collect()
}

fn round(at: (f64, f64), r: (f64, f64)) -> Vec<Pt> {
    hull(&ring(pt(at.0, at.1), pt(r.0, r.1), 10))
}

fn part(a: (f64, f64), b: (f64, f64), wide: [f64; 2]) -> Vec<Pt> {
    limb(pt(a.0, a.1), pt(b.0, b.1), wide)
}

/// A tree in the wind, or while the ground shakes, both of which are 1 when usual. Its foot
/// stays where it is; from above, its trunk.
pub fn swaying(shape: &Shape, is_above: bool, wind: f64, quake: f64, time: f64) -> Shape {
    let b = shape.bounds();
    let (wind, quake) = (wind.min(3.0), quake.min(3.0));
    let size = b.width().max(b.height()).max(1.0);
    // No two trees in step.
    let own = b.center().x * 0.0013;
    let gust = 0.55 + 0.3 * (time * 1.3 + own).sin() + 0.15 * (time * 2.9 + own * 3.0).sin();
    let shake = (time * 31.0 + own).sin() + 0.6 * (time * 47.0).sin();
    let sway = size * (0.045 * wind * gust + 0.012 * quake * shake);
    let rustle = size * (0.0035 * wind + 0.004 * quake);
    let middle = b.center();
    shape.map(|p| {
        let far = if is_above {
            p.dist(middle) / size * 0.6
        } else {
            ((b.max.y - p.y) / size).max(0.0)
        };
        let leaf = (p.x * 0.011 + p.y * 0.007, p.x * 0.006 - p.y * 0.012);
        let flutter = pt(
            (time * 7.0 + leaf.0).sin() + 0.5 * (time * 11.0 + leaf.1).sin(),
            (time * 6.0 + leaf.1).sin(),
        );
        p + pt(sway * far.powf(1.7), 0.0) + flutter * (rustle * far)
    })
}

/// Someone standing: the shoulders, the head, the feet below and one arm out, as the person
/// seen from the front.
pub fn person_above(_: u64) -> Vec<Vec<Pt>> {
    let feet = vec![
        part((-11.0, 2.0), (-17.0, -15.0), [9.0, 9.0]),
        part((13.0, 2.0), (21.0, -14.0), [9.0, 9.0]),
    ];
    let mut body = vec![round((0.0, 0.0), (23.0, 11.5))];
    for side in [-1.0, 1.0] {
        body.push(round((22.0 * side, 0.0), (8.0, 7.5)));
        body.push(part((25.0 * side, 0.0), (28.0 * side, -9.0), [10.0, 7.0]));
        body.push(part((28.0 * side, -9.0), (26.0 * side, -17.0), [8.0, 7.0]));
    }
    let nose = part((0.0, -8.0), (0.0, -11.5), [5.0, 2.5]);
    settled(outline(&[
        feet,
        body,
        vec![round((0.0, -1.0), (7.8, 9.5)), nose],
    ]))
}

/// A child, smaller and with its arms close.
pub fn child_above(_: u64) -> Vec<Vec<Pt>> {
    let feet = vec![
        part((-7.0, 0.0), (-9.0, -12.0), [7.0, 7.0]),
        part((7.0, 0.0), (9.0, -12.0), [7.0, 7.0]),
    ];
    let mut body = vec![round((0.0, 0.0), (15.0, 8.0))];
    for side in [-1.0, 1.0] {
        body.push(part((15.0 * side, 1.0), (17.0 * side, -7.0), [8.0, 6.0]));
    }
    let nose = part((0.0, -8.0), (0.0, -10.5), [4.5, 2.5]);
    settled(outline(&[
        feet,
        body,
        vec![round((0.0, -0.5), (7.2, 9.0)), nose],
    ]))
}

/// Someone on the catalog's chair, looking right as they do from the side.
pub fn sitting_above(_: u64) -> Vec<Vec<Pt>> {
    let rect = |x: f64, y: f64, w: f64, h: f64| {
        hull(&[pt(x, y), pt(x + w, y), pt(x + w, y + h), pt(x, y + h)])
    };
    let chair = vec![rect(0.0, -25.0, 52.0, 50.0)];
    let mut shoes = Vec::new();
    let mut legs = Vec::new();
    let mut body = vec![round((20.0, 0.0), (11.0, 21.0))];
    for side in [-1.0, 1.0] {
        shoes.push(part((58.0, 11.0 * side), (77.0, 13.0 * side), [9.0, 8.0]));
        legs.push(part((22.0, 9.0 * side), (62.0, 11.0 * side), [17.0, 12.0]));
        body.push(part((20.0, 20.0 * side), (36.0, 23.0 * side), [12.0, 9.0]));
        body.push(part((36.0, 23.0 * side), (58.0, 13.0 * side), [9.0, 6.0]));
    }
    let nose = part((28.0, 0.0), (32.0, 0.0), [5.0, 2.5]);
    let head = vec![round((21.0, 0.0), (9.5, 7.8)), nose];
    settled(outline(&[chair, shoes, legs, body, head]))
}

/// A cat looking right.
pub fn cat_above(_: u64) -> Vec<Vec<Pt>> {
    let mut body = vec![
        round((11.0, 0.0), (9.0, 6.6)),
        round((25.0, 0.0), (9.5, 5.6)),
        part((11.0, 0.0), (25.0, 0.0), [12.0, 10.4]),
        part((4.0, 0.0), (-8.0, 3.0), [3.6, 3.0]),
        part((-8.0, 3.0), (-17.0, 0.0), [3.0, 2.6]),
        part((-17.0, 0.0), (-25.0, 3.0), [2.6, 2.0]),
    ];
    for side in [-1.0, 1.0] {
        body.push(part((30.0, 3.4 * side), (36.0, 4.0 * side), [3.6, 3.2]));
    }
    let mut head = vec![
        round((37.0, 0.0), (5.2, 5.0)),
        round((41.0, 0.0), (2.6, 2.2)),
    ];
    for side in [-1.0, 1.0] {
        head.push(hull(&[
            pt(33.6, 1.2 * side),
            pt(33.2, 5.4 * side),
            pt(37.4, 4.6 * side),
        ]));
    }
    settled(outline(&[body, head]))
}

/// A dog looking right.
pub fn dog_above(_: u64) -> Vec<Vec<Pt>> {
    let mut body = vec![
        round((14.0, 0.0), (12.0, 9.0)),
        round((44.0, 0.0), (15.0, 10.5)),
        part((14.0, 0.0), (44.0, 0.0), [15.0, 18.0]),
        part((4.0, 0.0), (-8.0, 2.0), [5.0, 3.6]),
        part((-8.0, 2.0), (-20.0, 7.0), [3.6, 2.0]),
        part((50.0, 0.0), (64.0, 0.0), [15.0, 11.0]),
    ];
    for side in [-1.0, 1.0] {
        body.push(part((52.0, 6.0 * side), (61.0, 7.0 * side), [6.0, 5.0]));
    }
    let mut head = vec![
        round((68.0, 0.0), (8.0, 7.4)),
        part((72.0, 0.0), (83.0, 0.0), [9.0, 6.4]),
    ];
    for side in [-1.0, 1.0] {
        head.push(part((66.0, 6.4 * side), (62.0, 11.0 * side), [6.0, 4.0]));
    }
    settled(outline(&[body, head]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Bounds;

    #[test]
    fn no_two_trees_are_the_same_but_each_is_a_tree() {
        for draw in [tree, tree_above] {
            assert_eq!(draw(5), draw(5));
            for number in 0..300 {
                let lines = draw(number);
                assert_ne!(lines, draw(number + 1));
                let b = Bounds::around(lines.iter().flatten().copied()).unwrap();
                assert!((190.0..460.0).contains(&b.width()), "{number}: {b:?}");
                assert!((240.0..560.0).contains(&b.height()), "{number}: {b:?}");
            }
        }
    }

    #[test]
    fn a_tree_sways_on_its_foot() {
        let shape = Shape::Figure { lines: tree(1) };
        let upside = shape.map(|p| pt(p.x * 10.0, p.y * -10.0));
        let sways = swaying(&upside, false, 1.0, 1.0, 2.0);
        let (was, is) = (upside.bounds(), sways.bounds());
        assert!((was.max.y - is.max.y).abs() < 1.0);
        assert!(was.max.x != is.max.x && (was.max.x - is.max.x).abs() < 400.0);
        assert_eq!(swaying(&upside, false, 0.0, 0.0, 2.0), upside);
    }
}
