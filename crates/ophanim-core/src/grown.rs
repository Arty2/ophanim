//! Things made by rule instead of point by point: a tree, that's never the same twice, and
//! people and animals from above. Centimetres, y up.

use std::f64::consts::{PI, TAU};

use crate::drawing::{Object, Shape, Use};
use crate::geom::{Bounds, Pt, pt};
use crate::hand::hash;
use crate::mesh::View;
use crate::model::Kind;
use crate::outline::{hull, limb, outline};
use crate::sight::Sight;

/// Numbers that look random, the same for the same tree or plant.
pub(crate) struct Chance(u64);

impl Chance {
    pub(crate) fn new(tree: u64) -> Self {
        Self(tree.wrapping_mul(0x1_0000).wrapping_add(17))
    }

    pub(crate) fn between(&mut self, from: f64, to: f64) -> f64 {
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
    pub(crate) fn of(layers: &[Vec<Vec<Pt>>]) -> Self {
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
    tree_from(number, Sight::level(0.0))
}

/// The same tree from any side. From its front it's turned by nothing.
pub(crate) fn tree_from(number: u64, sight: Sight) -> Grown {
    let mut chance = Chance::new(number);
    let c = &mut chance;
    // From the back to the front.
    let mut crown: Vec<Clump> = Vec::new();
    // Each with how far it is before the trunk.
    let mut inside: Vec<([Pt; 2], f64)> = Vec::new();
    let mut boughs: Vec<(Pt, f64)> = Vec::new();
    let (fork, thick);
    let lean = c.between(-8.0, 8.0);
    match grows(number) {
        Grows::Round => {
            fork = pt(lean, c.between(120.0, 150.0));
            let up = c.between(278.0, 305.0);
            let wide = c.between(92.0, 108.0);
            crown.push(Clump::new(pt(lean, up), 0.0, pt(wide, 98.0), c));
            let side = if c.between(0.0, 1.0) > 0.5 { 1.0 } else { -1.0 };
            for (way, low, before) in [
                (side, c.between(215.0, 240.0), -52.0),
                (-side, c.between(205.0, 230.0), 38.0),
            ] {
                let out = lean + way * c.between(66.0, 86.0);
                let wide = c.between(62.0, 74.0);
                crown.push(Clump::new(pt(out, low), before, pt(wide, 56.0), c));
            }
            let front = pt(lean + side * c.between(8.0, 24.0), c.between(228.0, 246.0));
            crown.push(Clump::new(front, 62.0, pt(62.0, 48.0), c));
            let tips = [
                fork + pt(side * c.between(34.0, 46.0), c.between(62.0, 78.0)),
                fork + pt(-side * c.between(40.0, 54.0), c.between(54.0, 70.0)),
                fork + pt(-side * 6.0, c.between(96.0, 120.0)),
            ];
            thick = 15.0;
            boughs = tips.into_iter().zip([-30.0, 24.0, 4.0]).collect();
            let up = tips[2] + pt(side * 7.0, c.between(50.0, 70.0));
            inside.push(([tips[2], up], 4.0));
            for (tip, before) in [(tips[0], -30.0), (tips[1], 24.0)] {
                let out = (tip - fork) * c.between(0.5, 0.7);
                inside.push(([tip, tip + pt(out.x * 0.6, out.y)], before));
            }
        }
        Grows::Wide => {
            fork = pt(lean, c.between(105.0, 130.0));
            let up = c.between(255.0, 280.0);
            let wide = c.between(112.0, 126.0);
            for (x, y, before, size) in [
                (25.0, 0.0, 0.0, pt(wide, 84.0)),
                (-88.0, -40.0, -50.0, pt(76.0, 48.0)),
                (105.0, -45.0, 30.0, pt(66.0, 50.0)),
                (28.0, -52.0, 78.0, pt(80.0, 46.0)),
            ] {
                crown.push(Clump::new(pt(lean + x, up + y), before, size, c));
            }
            let tips = [
                fork + pt(c.between(62.0, 76.0), c.between(66.0, 80.0)),
                fork + pt(-c.between(66.0, 82.0), c.between(66.0, 82.0)),
                fork + pt(c.between(10.0, 20.0), c.between(96.0, 112.0)),
                fork + pt(-c.between(18.0, 28.0), c.between(90.0, 108.0)),
            ];
            thick = 18.0;
            boughs = tips.into_iter().zip([26.0, -40.0, 34.0, -16.0]).collect();
            for (tip, before) in &boughs {
                let tip = *tip;
                let on = (tip - fork) * c.between(0.4, 0.6);
                inside.push(([tip, tip + on], *before));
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
                let before = [-8.0, 10.0, -6.0, 9.0][i];
                crown.push(Clump::new(at, before, pt(wide, high), c));
            }
            fork = pt(lean * 0.5, tall * 0.42);
            thick = 13.0;
            inside.push(([fork, pt(lean, tall * 0.88)], 0.0));
            for (part, way) in [(0.45, 1.0), (0.55, -1.0), (0.66, 1.0), (0.75, -1.0)] {
                let from = pt(lean * (0.5 + part * 0.4), tall * part);
                let to = from + pt(way * c.between(18.0, 28.0), c.between(26.0, 40.0));
                inside.push(([from, to], 0.0));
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
                let pieces = vec![hull(&[
                    at + pt(c.between(-9.0, 9.0), high),
                    at + pt(half * 0.62, high * 0.2),
                    at + pt(half, -high * c.between(0.6, 0.8)),
                    at + pt(half * 0.5, -high * 1.05),
                    at + pt(-half * 0.45, -high),
                    at + pt(-half, -high * c.between(0.5, 0.75)),
                    at + pt(-half * 0.6, high * 0.25),
                ])];
                crown.push(Clump {
                    at,
                    before: 0.0,
                    pieces,
                });
                up -= 0.17;
            }
            fork = pt(0.0, tall * 0.34);
            thick = 14.0;
            inside.push(([fork, pt(0.0, tall * 0.9)], 0.0));
            for (part, way) in [(0.42, 1.0), (0.5, -1.0), (0.6, 1.0), (0.7, -1.0)] {
                let far = (1.0 - part) * c.between(80.0, 100.0);
                let to = pt(way * far, tall * part + far * 0.7);
                inside.push(([pt(0.0, tall * part), to], 0.0));
            }
        }
    }
    let place = |p: Pt, before: f64| sight.at(p.x, p.y, before);
    let mut wood = Vec::new();
    let tips: Vec<Pt> = boughs.iter().map(|(tip, far)| place(*tip, *far)).collect();
    trunk(&mut wood, place(fork, 0.0), thick, &tips);
    // The nearest last. Those drawn later are told to be a little nearer, so that hardly any
    // two change places as it's turned.
    let mut layers: Vec<(f64, Vec<Vec<Pt>>)> = crown
        .into_iter()
        .zip(0_u32..)
        .map(|(clump, i)| clump.seen(sight, i))
        .collect();
    layers.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut layers: Vec<_> = layers.into_iter().map(|(_, pieces)| pieces).collect();
    layers.push(wood);
    let mut grown = Grown::of(&layers);
    grown.lines.retain(|l| !is_speck(l, 6.0));
    let inside = inside.into_iter();
    let inside = inside.map(|(ends, before)| ends.map(|p| place(p, before)).to_vec());
    grown.lines.extend(inside);
    grown
}

/// A clump of a tree's crown, which looks the same from every side.
struct Clump {
    at: Pt,
    /// How far before the trunk its middle is.
    before: f64,
    pieces: Vec<Vec<Pt>>,
}

impl Clump {
    fn new(at: Pt, before: f64, r: Pt, chance: &mut Chance) -> Self {
        Self {
            at,
            before,
            pieces: clump(at, r, chance),
        }
    }

    /// Where it's seen, and how near it counts as.
    fn seen(self, sight: Sight, number: u32) -> (f64, Vec<Vec<Pt>>) {
        /// How much nearer each counts as than the one drawn before it.
        const NEARER: f64 = 55.0;
        let (at, near) = sight.see(self.at.x, self.at.y, self.before);
        let around = Bounds::around(self.pieces.iter().flatten().copied());
        let wide = around.map_or(0.0, |b| b.width());
        let high = around.map_or(1.0, |b| b.height());
        let k = sight.round(wide, high).y / high;
        let mut pieces = self.pieces;
        if at == self.at && k == 1.0 {
            // As it's drawn, to the last digit.
            return (near + NEARER * f64::from(number), pieces);
        }
        for p in pieces.iter_mut().flatten() {
            let off = *p - self.at;
            *p = at + pt(off.x, off.y * k);
        }
        (near + NEARER * f64::from(number), pieces)
    }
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

pub(crate) fn ring(at: Pt, r: Pt, sides: i32) -> Vec<Pt> {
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

/// The leaves of a tree or a plant: where they are, and whether they're seen from above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leaves {
    /// Down to where the wind bends it: the foot of a trunk, or a pot's edge.
    pub bounds: Bounds,
    pub is_above: bool,
}

impl Leaves {
    pub fn of(o: &Object) -> Option<Self> {
        let role = o.traits.role.filter(|r| r.what == Use::Tree);
        let model = o.shape.model();
        let pot = model.and_then(crate::model::Model::pot);
        if role.is_none() && pot.is_none() {
            return None;
        }
        let is_above = match model {
            Some(model) => model.view() == View::Above,
            None => role.is_some_and(|r| r.from != r.to),
        };
        let mut bounds = o.shape.bounds();
        if !is_above {
            bounds.max.y -= pot.unwrap_or(0.0).min(bounds.height() * 0.9);
        }
        Some(Self { bounds, is_above })
    }

    /// Where a point of it goes in the wind, as [`sway`] has it.
    pub fn sway(&self, wind: f64, quake: f64, time: f64) -> impl Fn(Pt) -> Pt + use<> {
        sway(self.bounds, self.is_above, wind, quake, time)
    }

    /// Where its leaves grow from.
    fn stem(&self) -> Stem {
        let b = self.bounds;
        Stem {
            at: if self.is_above {
                b.center()
            } else {
                pt(b.center().x, b.max.y)
            },
            size: b.width().max(b.height()).max(1.0),
            is_above: self.is_above,
        }
    }

    /// Where a point of it goes while a fan blows at it so strongly, of 1, and to the left if
    /// that's less than 0: it leans a little, and each leaf swings slowly for itself.
    pub fn flutter(&self, blown: f64, time: f64) -> impl Fn(Pt) -> Pt + use<> {
        /// How far the tips lean, of the whole, and how far they swing, degrees.
        const LEANS: f64 = 0.035;
        const SWINGS: f64 = 1.9;
        /// How quickly, radians a second.
        const QUICK: f64 = 1.9;
        let stem = self.stem();
        let blown = blown.clamp(-1.0, 1.0);
        let lean = stem.size * LEANS * blown;
        // Even a little air moves leaves.
        let much = SWINGS * blown.abs().sqrt() * blown.abs().min(0.1) * 10.0;
        move |p| {
            let (far, angle) = stem.place(p);
            let to = p.turned(much * far * swing(angle, time * QUICK), stem.at);
            to + pt(lean * far.powf(1.5), 0.0)
        }
    }

    /// Where a point of it goes in a breeze that only stirs a few leaves now and then; `None`
    /// while it's still. `own` tells one plant from another.
    pub fn stir(&self, own: u64, time: f64) -> Option<impl Fn(Pt) -> Pt + use<>> {
        /// How many leaves move at a time, and how wide each is as seen from where it grows,
        /// radians.
        const LEAVES: u64 = 3;
        const WIDE: f64 = 0.28;
        /// How far a leaf swings at most, degrees.
        const SWINGS: f64 = 2.0;
        /// The part of them that a breeze leaves alone.
        const SPARED: f64 = 0.35;
        let (number, since) = breeze(time);
        let random = |k: u64| hash(own.wrapping_mul(31) ^ number.wrapping_mul(977) ^ k << 40);
        // It doesn't reach all of them at once.
        let at = since - (STIRS - STIR) * random(0);
        if random(1) < SPARED || !(0.0..STIR).contains(&at) {
            return None;
        }
        let much = SWINGS * (at / STIR * PI).sin().powi(2);
        let stem = self.stem();
        // From the side they grow up, and from above all around.
        let around = if self.is_above { TAU } else { 2.0 };
        let leaves: [(f64, f64); LEAVES as usize] = std::array::from_fn(|i| {
            let i = i as u64;
            let swings = (at * (2.6 + 0.5 * i as f64) + TAU * random(20 + i)).sin();
            (around * (random(10 + i) - 0.5), much * swings)
        });
        Some(move |p: Pt| {
            let (far, angle) = stem.place(p);
            let turns = leaves.iter().map(|(leaf, swings)| {
                let off = (angle - leaf + PI).rem_euclid(TAU) - PI;
                swings * (-(off / WIDE).powi(2)).exp()
            });
            // Where two meet it's no more than one.
            let turn = turns.sum::<f64>().clamp(-SWINGS, SWINGS);
            p.turned(far * turn, stem.at)
        })
    }
}

/// What leaves grow from: they swing about it, each as a whole and the more the farther out.
#[derive(Debug, Clone, Copy)]
struct Stem {
    at: Pt,
    size: f64,
    is_above: bool,
}

impl Stem {
    /// How far out a point is, of the whole, and which way, radians from straight up.
    fn place(&self, p: Pt) -> (f64, f64) {
        let off = (p - self.at) * (1.0 / self.size);
        let angle = off.x.atan2(-off.y);
        if self.is_above {
            return (off.len(), angle);
        }
        // What hangs beside the pot moves less, and the pot not at all.
        (off.len() * (-off.y * 4.0).clamp(0.0, 1.0), angle)
    }
}

/// How the leaf that grows this way swings, from about -1 to 1: its neighbours a little later.
fn swing(angle: f64, turn: f64) -> f64 {
    // Whole numbers, so that it meets itself all around.
    0.7 * (turn - 3.0 * angle).sin() + 0.3 * (turn * 1.62 + 5.0 * angle).sin()
}

/// How often a breeze comes, how long it is until it's over everywhere, and how long one plant
/// stirs in it, seconds.
const EVERY: f64 = 7.5;
const STIRS: f64 = 4.6;
const STIR: f64 = 3.6;

/// Which breeze it is, and how long ago it began.
fn breeze(time: f64) -> (u64, f64) {
    let time = time.max(0.0);
    ((time / EVERY) as u64, time.rem_euclid(EVERY))
}

/// How long until a breeze comes, seconds: 0 while there's one.
pub fn until_breeze(time: f64) -> f64 {
    let (_, since) = breeze(time);
    if since < STIRS { 0.0 } else { EVERY - since }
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
    let rustle = size * 0.004 * quake;
    let middle = b.center();
    let stem = Leaves {
        bounds: b,
        is_above,
    }
    .stem();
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
        let (out, angle) = stem.place(p);
        let to = p.turned(1.1 * wind * out * swing(angle, time * 3.2 + own), stem.at);
        to + pt(sway * far.powf(1.7), 0.0) + flutter * (rustle * far)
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
    let head = vec![round((0.0, -1.0), (8.5, 9.5))];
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
    let head = vec![round((0.0, -0.5), (11.0, 10.5))];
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
    let head = vec![round((26.0, 0.0), (9.0, 7.8))];
    Grown::of(&[chair, shoes, legs, body, head])
}

/// The outline of the head of someone, or of an animal, as it's drawn from above.
pub(crate) fn head_above(kind: Kind) -> Option<Vec<Pt>> {
    let mut head = match kind {
        Kind::Person => round((0.0, -1.0), (8.5, 9.5)),
        Kind::Child => round((0.0, -0.5), (11.0, 10.5)),
        Kind::Sitting => round((26.0, 0.0), (9.0, 7.8)),
        Kind::Cat => round((37.0, 0.0), (5.2, 5.0)),
        Kind::Dog => round((69.0, 0.0), (8.5, 7.4)),
        _ => return None,
    };
    head.push(*head.first()?);
    Some(head)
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
    use crate::model::Model;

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
    fn no_two_plants_are_the_same_but_each_is_a_plant() {
        for (kind, high) in [
            (Kind::Strelitzia, 1500.0..2800.0),
            (Kind::Monstera, 1100.0..2200.0),
        ] {
            let lines = |number| {
                let model = Model::new(kind, View::Front, Pt::default(), number);
                (model.pot(), model.size(), Shape::Model(model).lines())
            };
            for number in 0..60 {
                let (pot, [wide, deep, tall], drawn) = lines(number);
                assert_eq!(drawn, lines(number).2);
                assert_ne!(drawn, lines(number + 1).2);
                assert!((pot.unwrap() - 450.0).abs() < 1.0);
                assert!(high.contains(&tall), "{kind:?} {number}: {tall}");
                assert!((700.0..2700.0).contains(&wide), "{kind:?} {number}: {wide}");
                assert!((500.0..2700.0).contains(&deep), "{kind:?} {number}: {deep}");
            }
        }
    }

    #[test]
    fn a_breeze_stirs_a_few_leaves_now_and_then() {
        let mut d = crate::drawing::Drawing::default();
        for (i, kind) in [Kind::Tree, Kind::Strelitzia, Kind::Monstera]
            .into_iter()
            .enumerate()
        {
            for view in [View::Front, View::Above] {
                let model = Model::new(kind, view, pt(3000.0 * i as f64, 0.0), 1);
                let id = d.add(style(), Shape::Model(model));
                let o = d.get(id).unwrap();
                let leaves = Leaves::of(o).unwrap();
                assert_eq!(leaves.is_above, view == View::Above);
                let (mut still, mut moving) = (0, 0);
                for step in 0..2000 {
                    let time = f64::from(step) * 0.1;
                    let Some(to) = leaves.stir(o.id.0, time) else {
                        still += 1;
                        continue;
                    };
                    assert_eq!(until_breeze(time), 0.0);
                    let points = o.shape.lines().concat();
                    let far = points.iter().map(|p| to(*p).dist(*p));
                    let far = far.fold(0.0, f64::max);
                    let size = leaves.stem().size;
                    assert!(far < 0.045 * size, "{kind:?}: {far} of {size}");
                    moving += usize::from(far > 5.0);
                    if view == View::Front {
                        // Its foot stays.
                        let foot = pt(o.shape.bounds().center().x, 0.0);
                        assert!(to(foot).dist(foot) < 2.0, "{kind:?}");
                    }
                }
                assert!(still > 1000 && moving > 100, "{kind:?}: {still} {moving}");
            }
        }
        // What isn't a plant has no leaves.
        let id = d.add(
            style(),
            Shape::Model(Model::new(Kind::Fan, View::Front, pt(0.0, 0.0), 0)),
        );
        assert!(Leaves::of(d.get(id).unwrap()).is_none());
    }

    #[test]
    fn a_pot_stands_still_in_the_wind() {
        let mut d = crate::drawing::Drawing::default();
        let model = Model::new(Kind::Strelitzia, View::Front, pt(0.0, 0.0), 0);
        let id = d.add(style(), Shape::Model(model));
        let to = Leaves::of(d.get(id).unwrap()).unwrap().sway(-1.0, 0.0, 2.0);
        assert_eq!(to(pt(250.0, -449.0)), pt(250.0, -449.0));
        assert!(to(pt(0.0, -2000.0)).x < -10.0);
        // Before a fan its leaves flutter, gently, and as long as it blows.
        let leaves = Leaves::of(d.get(id).unwrap()).unwrap();
        let tip = pt(200.0, -1900.0);
        assert_eq!(leaves.flutter(0.0, 2.0)(tip), tip);
        let at = |i: i32| leaves.flutter(0.5, f64::from(i) * 0.05)(tip);
        assert_eq!(
            leaves.flutter(0.5, 2.0)(pt(250.0, -449.0)),
            pt(250.0, -449.0)
        );
        let (mut least, mut most) = (f64::MAX, f64::MIN);
        for i in 0..200 {
            assert!(at(i).dist(tip) < 170.0 && at(i).dist(at(i + 1)) < 20.0);
            (least, most) = (least.min(at(i).x), most.max(at(i).x));
        }
        assert!(most - least > 30.0, "{least} {most}");
    }

    fn style() -> crate::drawing::Style {
        crate::drawing::Style {
            color: crate::drawing::Rgb::WHITE,
            width: 5.0,
            dash: crate::dash::Dash::Solid,
            heads: crate::heads::Heads::None,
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
