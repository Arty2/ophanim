//! Things made by rule instead of point by point: a tree, that's never the same twice, and
//! people and animals from above. Centimetres, y up.

use std::f64::consts::TAU;

use crate::drawing::Shape;
use crate::geom::{Bounds, Pt, pt};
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

/// Something drawn from pieces without hollows, and the pieces: what it hides.
#[derive(Debug, Clone, PartialEq)]
pub struct Grown {
    pub lines: Vec<Vec<Pt>>,
    pub pieces: Vec<Vec<Pt>>,
}

impl Grown {
    /// Pieces in layers, the nearest last.
    fn of(layers: &[Vec<Vec<Pt>>]) -> Self {
        Self {
            lines: outline(layers),
            pieces: layers.iter().flatten().cloned().collect(),
        }
    }
}

/// The kinds of trees there are.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Grows {
    /// A few large clumps on a trunk that forks.
    Round,
    /// Wide and flat, on several boughs.
    Wide,
    /// A poplar.
    Narrow,
    /// Pointed, about a trunk that goes all the way up.
    Pointed,
}

/// What a tree of this number is.
fn grows(number: u64) -> Grows {
    // The one in the gallery is the usual one.
    match number % 7 {
        0 | 3 | 5 => Grows::Round,
        1 | 6 => Grows::Wide,
        2 => Grows::Pointed,
        _ => Grows::Narrow,
    }
}

/// Leaves as an architect draws them: an angular clump whose edge is broken by smaller ones,
/// in pieces without hollows.
fn clump(at: Pt, r: Pt, chance: &mut Chance) -> Vec<Vec<Pt>> {
    let mut facets = |at: Pt, r: Pt, sides: i32| {
        let turn = chance.between(0.0, TAU);
        let corners: Vec<Pt> = (0..sides)
            .map(|i| {
                let off = chance.between(-0.32, 0.32);
                let angle = turn + (f64::from(i) + off) * TAU / f64::from(sides);
                let far = chance.between(0.86, 1.06);
                at + pt(r.x * far * angle.cos(), r.y * far * angle.sin())
            })
            .collect();
        hull(&corners)
    };
    let mut pieces = vec![facets(at, r * 0.86, 8)];
    let start = facets(Pt::default(), pt(1.0, 1.0), 3)[0];
    let start = start.y.atan2(start.x);
    // As many as make an edge of short, straight strokes.
    let around = 5 + ((r.x + r.y) / 60.0) as i32;
    for i in 0..around {
        let angle = start + f64::from(i) * TAU / f64::from(around);
        let on = at + pt(r.x * angle.cos(), r.y * angle.sin()) * 0.72;
        let small = r.x.min(r.y) * if i % 2 == 0 { 0.42 } else { 0.32 };
        pieces.push(facets(on, pt(small, small), 5));
    }
    pieces
}

/// A tree three to six metres high, as architects draw them: a thin trunk that forks, under a
/// crown of a few angular clumps, of which those in front hide the others.
pub fn tree(number: u64) -> Grown {
    let mut chance = Chance::new(number);
    let c = &mut chance;
    let mut wood = Vec::new();
    // From the back to the front, each with its middle, half its size and its sides.
    let mut crown: Vec<Vec<Vec<Pt>>> = Vec::new();
    let mut inside: Vec<Vec<Pt>> = Vec::new();
    let lean = c.between(-8.0, 8.0);
    match grows(number) {
        Grows::Round => {
            let fork = pt(lean, c.between(120.0, 150.0));
            let up = c.between(278.0, 305.0);
            let wide = c.between(92.0, 108.0);
            crown.push(clump(pt(lean, up), pt(wide, 98.0), c));
            let side = if c.between(0.0, 1.0) > 0.5 { 1.0 } else { -1.0 };
            for (way, low) in [
                (side, c.between(215.0, 240.0)),
                (-side, c.between(205.0, 230.0)),
            ] {
                let out = lean + way * c.between(66.0, 86.0);
                crown.push(clump(pt(out, low), pt(c.between(62.0, 74.0), 56.0), c));
            }
            let front = pt(lean + side * c.between(8.0, 24.0), c.between(228.0, 246.0));
            crown.push(clump(front, pt(62.0, 48.0), c));
            let tips = [
                fork + pt(side * c.between(34.0, 46.0), c.between(62.0, 78.0)),
                fork + pt(-side * c.between(40.0, 54.0), c.between(54.0, 70.0)),
                fork + pt(-side * 6.0, c.between(96.0, 120.0)),
            ];
            trunk(&mut wood, fork, 15.0, &tips);
            inside.push(vec![
                tips[2],
                tips[2] + pt(side * 7.0, c.between(50.0, 70.0)),
            ]);
            for tip in [tips[0], tips[1]] {
                let out = (tip - fork) * c.between(0.5, 0.7);
                inside.push(vec![tip, tip + pt(out.x * 0.6, out.y)]);
            }
        }
        Grows::Wide => {
            let fork = pt(lean, c.between(105.0, 130.0));
            let up = c.between(255.0, 280.0);
            crown.push(clump(
                pt(lean + 25.0, up),
                pt(c.between(112.0, 126.0), 84.0),
                c,
            ));
            crown.push(clump(pt(lean - 88.0, up - 40.0), pt(76.0, 48.0), c));
            crown.push(clump(pt(lean + 105.0, up - 45.0), pt(66.0, 50.0), c));
            crown.push(clump(pt(lean + 28.0, up - 52.0), pt(80.0, 46.0), c));
            let tips = [
                fork + pt(c.between(62.0, 76.0), c.between(66.0, 80.0)),
                fork + pt(-c.between(66.0, 82.0), c.between(66.0, 82.0)),
                fork + pt(c.between(10.0, 20.0), c.between(96.0, 112.0)),
                fork + pt(-c.between(18.0, 28.0), c.between(90.0, 108.0)),
            ];
            trunk(&mut wood, fork, 18.0, &tips);
            for tip in tips {
                let on = (tip - fork) * c.between(0.4, 0.6);
                inside.push(vec![tip, tip + on]);
            }
        }
        Grows::Narrow => {
            let tall = c.between(500.0, 545.0);
            for (i, (up, wide)) in [(0.36, 44.0), (0.82, 28.0), (0.52, 50.0), (0.68, 40.0)]
                .into_iter()
                .enumerate()
            {
                let aside = (f64::from(i as u32 % 2) - 0.5) * c.between(14.0, 26.0);
                let at = pt(lean * 0.5 + aside, tall * up);
                let high = tall * c.between(0.15, 0.18);
                crown.push(clump(at, pt(wide, high), c));
            }
            let tip = pt(lean * 0.5, tall * 0.42);
            trunk(&mut wood, tip, 13.0, &[]);
            inside.push(vec![tip, pt(lean, tall * 0.88)]);
            for (part, way) in [(0.45, 1.0), (0.55, -1.0), (0.66, 1.0), (0.75, -1.0)] {
                let from = pt(lean * (0.5 + part * 0.4), tall * part);
                inside.push(vec![
                    from,
                    from + pt(way * c.between(18.0, 28.0), c.between(26.0, 40.0)),
                ]);
            }
        }
        Grows::Pointed => {
            let tall = c.between(400.0, 440.0);
            let mut up = 0.86;
            for wide in [44.0, 66.0, 84.0, 96.0] {
                let at = pt(c.between(-8.0, 8.0), tall * up);
                // Pointed above, blunt below.
                let half = wide * c.between(0.94, 1.06);
                let high = tall * 0.14;
                crown.push(vec![hull(&[
                    at + pt(c.between(-9.0, 9.0), high),
                    at + pt(half * 0.62, high * 0.2),
                    at + pt(half, -high * c.between(0.6, 0.8)),
                    at + pt(half * 0.5, -high * 1.05),
                    at + pt(-half * 0.45, -high),
                    at + pt(-half, -high * c.between(0.5, 0.75)),
                    at + pt(-half * 0.6, high * 0.25),
                ])]);
                up -= 0.17;
            }
            let tip = pt(0.0, tall * 0.34);
            trunk(&mut wood, tip, 14.0, &[]);
            inside.push(vec![tip, pt(0.0, tall * 0.9)]);
            for (part, way) in [(0.42, 1.0), (0.5, -1.0), (0.6, 1.0), (0.7, -1.0)] {
                let far = (1.0 - part) * c.between(80.0, 100.0);
                inside.push(vec![
                    pt(0.0, tall * part),
                    pt(way * far, tall * part + far * 0.7),
                ]);
            }
        }
    }
    let mut layers = crown;
    layers.push(wood);
    let mut grown = Grown::of(&layers);
    grown.lines.retain(|l| !is_speck(l, 6.0));
    grown.lines.extend(inside);
    grown
}

/// A trunk up to its fork, and boughs from there to their tips.
fn trunk(wood: &mut Vec<Vec<Pt>>, fork: Pt, thick: f64, tips: &[Pt]) {
    let half = thick / 2.0;
    wood.push(hull(&[
        pt(-half * 1.5, 0.0),
        pt(half * 1.5, 0.0),
        pt(half, 14.0),
        pt(-half, 14.0),
    ]));
    let bend = pt(fork.x * 0.3, fork.y * 0.5);
    let top = if tips.is_empty() {
        thick * 0.4
    } else {
        thick * 0.8
    };
    wood.push(limb(pt(0.0, 10.0), bend, [thick, thick * 0.86]));
    wood.push(limb(bend, fork, [thick * 0.86, top]));
    for tip in tips {
        wood.push(limb(fork, *tip, [thick * 0.6, thick * 0.26]));
    }
}

/// Whether a line is no longer than `most`: what's left where clumps nearly meet.
fn is_speck(line: &[Pt], most: f64) -> bool {
    line.windows(2).map(|w| (w[1] - w[0]).len()).sum::<f64>() <= most
}

/// The same tree from above: its clumps about the trunk, and the boughs under them.
pub fn tree_above(number: u64) -> Grown {
    let mut chance = Chance::new(number);
    let c = &mut chance;
    let (reach, clumps) = match grows(number) {
        Grows::Round => (78.0, 6),
        Grows::Wide => (110.0, 8),
        Grows::Narrow => (26.0, 4),
        Grows::Pointed => (50.0, 7),
    };
    let start = c.between(0.0, TAU);
    let mut layers = Vec::new();
    let mut lines = Vec::new();
    // Every second one is on top of its neighbours.
    for i in (0..clumps).step_by(2).chain((1..clumps).step_by(2)) {
        let angle = start + (f64::from(i) + c.between(-0.15, 0.15)) * TAU / f64::from(clumps);
        let way = pt(angle.cos(), angle.sin());
        let r = reach * c.between(0.5, 0.8);
        layers.push(clump(way * (reach * c.between(0.85, 1.05)), pt(r, r), c));
    }
    let r = reach * 0.66;
    let middle = pt(c.between(-0.2, 0.2), c.between(-0.2, 0.2)) * reach;
    layers.push(clump(middle, pt(r, r), c));
    // Three loose strokes where the boughs show through the leaves; they don't meet.
    let first = c.between(0.0, TAU);
    for turn in [0.0, 1.7, 3.6] {
        let angle = first + turn + c.between(-0.4, 0.4);
        let way = pt(angle.cos(), angle.sin());
        let aside = pt(-way.y, way.x) * (reach * c.between(-0.14, 0.14));
        let (from, to) = (c.between(0.1, 0.2), c.between(0.32, 0.46));
        let knee = way * (reach * f64::midpoint(from, to)) + aside;
        lines.push(vec![way * (reach * from), knee, way * (reach * to) + aside]);
    }
    let mut grown = Grown::of(&layers);
    grown.lines.retain(|l| !is_speck(l, 6.0));
    grown.lines.extend(lines);
    grown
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
    let to = sway(shape.bounds(), is_above, wind, quake, time);
    shape.flat().map(to)
}

/// Where a point of a tree goes that fills `b` when it's still, as [`swaying`] has it.
pub fn sway(
    b: Bounds,
    is_above: bool,
    wind: f64,
    quake: f64,
    time: f64,
) -> impl Fn(Pt) -> Pt + use<> {
    let (wind, quake) = (wind.min(3.0), quake.min(3.0));
    let size = b.width().max(b.height()).max(1.0);
    // No two trees in step.
    let own = b.center().x * 0.0013;
    let gust = 0.55 + 0.3 * (time * 1.3 + own).sin() + 0.15 * (time * 2.9 + own * 3.0).sin();
    let shake = (time * 31.0 + own).sin() + 0.6 * (time * 47.0).sin();
    let sway = size * (0.045 * wind * gust + 0.012 * quake * shake);
    let rustle = size * (0.0035 * wind + 0.004 * quake);
    let middle = b.center();
    move |p| {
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
    }
}

/// Someone standing, as the person seen from the front: each part is as far to the left and
/// right as it is there. One arm hangs, and the hand of the other is up beside the head.
pub fn person_above() -> Grown {
    let feet = vec![
        part((-11.0, 3.0), (-23.0, -7.0), [9.0, 8.0]),
        part((35.0, 3.0), (47.0, -6.0), [9.0, 8.0]),
        part((4.0, 3.0), (30.0, 1.0), [16.0, 12.0]),
    ];
    let body = vec![
        round((0.0, 0.0), (28.0, 11.0)),
        round((-26.0, 0.0), (8.0, 7.5)),
        part((-27.0, 0.0), (-38.0, -1.0), [11.0, 8.0]),
        part((-38.0, -1.0), (-36.0, -9.0), [8.0, 7.0]),
        round((25.0, 0.0), (7.5, 7.5)),
    ];
    let nose = part((0.0, -8.0), (0.0, -11.5), [5.0, 2.5]);
    let head = vec![round((0.0, -1.0), (8.5, 9.5)), nose];
    let hand = vec![
        part((25.0, -2.0), (28.0, -5.0), [10.0, 9.0]),
        round((28.0, -6.0), (7.0, 4.5)),
    ];
    Grown::of(&[feet, body, head, hand])
}

/// A child as it's seen from the front, with one hand up.
pub fn child_above() -> Grown {
    let feet = vec![
        part((-8.0, 2.0), (-14.5, -7.0), [7.0, 7.0]),
        part((14.0, 2.0), (24.5, -5.0), [7.0, 7.0]),
    ];
    let body = vec![
        round((0.5, 0.0), (20.0, 8.0)),
        part((-17.0, 0.0), (-23.5, -2.0), [9.0, 7.0]),
        part((-23.5, -2.0), (-22.0, -8.0), [7.0, 6.0]),
        part((18.0, 0.0), (32.0, -2.0), [9.0, 8.0]),
    ];
    let nose = part((0.0, -9.0), (0.0, -12.5), [4.5, 2.5]);
    let head = vec![round((0.0, -0.5), (11.0, 10.5)), nose];
    let hand = vec![
        part((33.0, -2.0), (35.5, -5.0), [7.0, 6.0]),
        round((35.5, -5.5), (4.5, 4.0)),
    ];
    Grown::of(&[feet, body, head, hand])
}

/// Someone on the catalog's chair, looking right as they do from the side.
pub fn sitting_above() -> Grown {
    let rect = |x: f64, y: f64, w: f64, h: f64| {
        hull(&[pt(x, y), pt(x + w, y), pt(x + w, y + h), pt(x, y + h)])
    };
    let chair = vec![rect(0.0, -25.0, 52.0, 50.0)];
    let mut shoes = Vec::new();
    let mut legs = Vec::new();
    // As far from the back of the chair as from the side.
    let mut body = vec![round((20.5, 0.0), (12.5, 21.0))];
    for side in [-1.0, 1.0] {
        shoes.push(part((66.0, 11.0 * side), (81.5, 13.0 * side), [9.0, 8.0]));
        legs.push(part((30.0, 9.0 * side), (70.0, 11.0 * side), [17.0, 12.0]));
        body.push(part((21.0, 20.0 * side), (42.0, 23.0 * side), [12.0, 9.0]));
        body.push(part((42.0, 23.0 * side), (70.0, 13.0 * side), [9.0, 6.0]));
    }
    let nose = part((33.0, 0.0), (36.5, 0.0), [5.0, 2.5]);
    let head = vec![round((26.0, 0.0), (9.0, 7.8)), nose];
    Grown::of(&[chair, shoes, legs, body, head])
}

/// A cat looking right.
pub fn cat_above() -> Grown {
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
    Grown::of(&[body, head])
}

/// A dog looking right.
pub fn dog_above() -> Grown {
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
    Grown::of(&[body, head])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_trees_are_the_same_but_each_is_a_tree() {
        for draw in [tree, tree_above] {
            assert_eq!(draw(5), draw(5));
            for number in 0..300 {
                let lines = draw(number).lines;
                assert_ne!(lines, draw(number + 1).lines);
                let b = Bounds::around(lines.iter().flatten().copied()).unwrap();
                assert!((65.0..460.0).contains(&b.width()), "{number}: {b:?}");
                assert!((65.0..640.0).contains(&b.height()), "{number}: {b:?}");
            }
        }
    }

    #[test]
    fn a_tree_sways_on_its_foot() {
        let shape = Shape::Figure {
            lines: tree(1).lines,
        };
        let upside = shape.map(|p| pt(p.x * 10.0, p.y * -10.0));
        let sways = swaying(&upside, false, 1.0, 1.0, 2.0);
        let (was, is) = (upside.bounds(), sways.bounds());
        assert!((was.max.y - is.max.y).abs() < 1.0);
        assert!(was.max.x != is.max.x && (was.max.x - is.max.x).abs() < 400.0);
        assert_eq!(swaying(&upside, false, 0.0, 0.0, 2.0), upside);
    }
}
