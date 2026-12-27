//! Cats and dogs from the side, and from the front while they turn round: a skeleton in the
//! room, seen from wherever they look. Standing still it's how the catalog draws them.
//!
//! Centimetres: ahead from their back end, up from the floor, and to their right side, which
//! is the near one while they look right. Angles are in degrees.

use crate::body::{eased, mix};
use crate::geom::{Pt, pt};
use crate::grown::{Grown, ring};
use crate::model::Kind;
use crate::outline::{hull, limb};

/// The part of a step that a paw is on the floor.
const ON_FLOOR: f64 = 0.62;
/// How far on each leg is when they walk, in parts of a step: hind and front, near and far.
const GAIT: [[f64; 2]; 2] = [[0.0, 0.5], [0.72, 0.22]];
/// In how many pieces a tail bends.
const BENDS: u32 = 9;
/// How far the head is turned to who looks, of a quarter turn: both ears show.
const GLANCES: f64 = 0.38;

/// How they hold themselves.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pose {
    chest: Pt,
    pelvis: Pt,
    /// The middle of the head.
    head: Pt,
    /// The heels, of the near hind and front leg, and how far ahead the far ones are.
    heels: [Pt; 2],
    apart: [f64; 2],
    /// From there to the hock and the wrist.
    ankles: [Pt; 2],
    /// Which way the toes go: 0 is ahead.
    toes: [f64; 2],
    /// Which way the tail goes where it begins, in its middle and where it ends: 90 is up,
    /// 180 behind them.
    tail: [f64; 3],
}

/// How large their parts are.
#[derive(Debug, Clone, Copy)]
struct Beast {
    stands: Pose,
    sits: Pose,
    /// How high they are, and how long their body is when it hangs from someone's hands.
    high: f64,
    trunk: f64,
    /// Around the pelvis and the chest.
    round: [f64; 2],
    neck: [f64; 2],
    /// From the pelvis to the hip and from the chest to the shoulder.
    joints: [Pt; 2],
    /// How far apart the legs are, to each side.
    aside: [f64; 2],
    /// Thigh and shin, upper arm and forearm: how long, and how thick at each joint.
    bones: [[f64; 2]; 2],
    thick: [[f64; 3]; 2],
    paw: f64,
    /// From the pelvis to where the tail begins, how long that is, and how thick at its ends.
    root: Pt,
    tail: f64,
    thin: [f64; 2],
    face: Face,
}

/// What their head is like.
#[derive(Debug, Clone, Copy)]
enum Face {
    /// Angular, with the ears as its upper corners: from its middle, seen from the side and
    /// from the front, the cheek, an ear's tip, beside it, then the same on the other side,
    /// and the chin.
    Cat([[Pt; 7]; 2]),
    /// Around the skull; from its middle to the end of the muzzle, and how thick that is.
    Dog {
        skull: Pt,
        muzzle: Pt,
        snout: [f64; 2],
    },
}

const CAT: Beast = Beast {
    stands: Pose {
        chest: pt(31.5, 23.5),
        pelvis: pt(12.5, 23.8),
        head: pt(41.0, 32.0),
        heels: [pt(8.6, 1.4), pt(33.0, 1.4)],
        apart: [7.0, -6.6],
        ankles: [pt(-2.2, 5.6), pt(-0.6, 3.0)],
        toes: [0.0, 0.0],
        tail: [150.0, 112.0, 70.0],
    },
    sits: Pose {
        chest: pt(27.0, 22.5),
        pelvis: pt(15.5, 6.4),
        head: pt(33.0, 34.0),
        heels: [pt(21.0, 1.4), pt(30.0, 1.4)],
        apart: [2.2, 2.6],
        ankles: [pt(-4.0, 0.8), pt(-0.4, 3.0)],
        toes: [0.0, 0.0],
        tail: [186.0, 180.0, 158.0],
    },
    high: 46.0,
    trunk: 20.0,
    round: [5.2, 5.6],
    neck: [8.4, 5.6],
    joints: [pt(-0.6, -1.0), pt(0.4, -2.0)],
    aside: [2.9, 2.5],
    bones: [[9.6, 9.8], [9.4, 10.2]],
    thick: [[7.6, 4.4, 2.6], [5.0, 3.6, 2.7]],
    paw: 3.4,
    root: pt(-3.6, 2.6),
    tail: 22.0,
    thin: [2.8, 1.9],
    face: Face::Cat([
        [
            pt(-4.0, -2.0),
            pt(-5.0, 6.0),
            pt(-2.0, 3.0),
            pt(5.0, -3.0),
            pt(5.0, 6.0),
            pt(2.0, 3.0),
            pt(1.0, -7.0),
        ],
        [
            pt(-5.0, -2.0),
            pt(-5.2, 6.0),
            pt(-2.0, 3.0),
            pt(5.0, -2.0),
            pt(5.2, 6.0),
            pt(2.0, 3.0),
            pt(0.0, -6.4),
        ],
    ]),
};

const DOG: Beast = Beast {
    stands: Pose {
        chest: pt(53.0, 41.0),
        pelvis: pt(18.0, 42.0),
        head: pt(71.0, 59.5),
        heels: [pt(11.6, 2.0), pt(55.0, 2.0)],
        apart: [11.0, -10.0],
        ankles: [pt(-3.4, 10.5), pt(-1.0, 6.0)],
        toes: [0.0, 0.0],
        tail: [152.0, 128.0, 98.0],
    },
    sits: Pose {
        chest: pt(46.0, 39.0),
        pelvis: pt(23.0, 10.5),
        head: pt(60.0, 62.0),
        heels: [pt(35.0, 2.0), pt(51.0, 2.0)],
        apart: [3.4, 4.2],
        ankles: [pt(-9.0, 1.4), pt(-0.8, 6.0)],
        toes: [0.0, 0.0],
        tail: [186.0, 178.0, 160.0],
    },
    high: 66.0,
    trunk: 34.0,
    round: [8.4, 10.6],
    neck: [14.0, 10.4],
    joints: [pt(-1.4, -2.0), pt(1.0, -4.0)],
    aside: [4.6, 4.4],
    bones: [[16.0, 16.4], [16.0, 17.6]],
    thick: [[12.4, 6.6, 3.8], [8.4, 5.6, 4.2]],
    paw: 5.4,
    root: pt(-6.2, 4.4),
    tail: 24.0,
    thin: [4.6, 2.2],
    face: Face::Dog {
        skull: pt(7.4, 6.8),
        muzzle: pt(14.6, -3.2),
        snout: [9.2, 5.6],
    },
};

/// What they do now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stance {
    /// Which way they look: 0 is right, 90 at who looks, and 180 left.
    pub(crate) way: f64,
    /// Steps taken, how much they walk, and how much they only lift their paws, from 0 to 1.
    pub(crate) steps: f64,
    pub(crate) walks: f64,
    pub(crate) treads: f64,
    /// How far they sit, and hang in someone's hands, from 0 to 1.
    pub(crate) sits: f64,
    pub(crate) hangs: f64,
    /// Where the hands are then, ahead of their back end.
    pub(crate) hands: f64,
    /// How far what hangs swings back.
    pub(crate) swing: f64,
    /// How much they wag their tail, from 0 to 1, and how far on that is, radians.
    pub(crate) wags: f64,
    pub(crate) wagged: f64,
}

impl Stance {
    pub(crate) const STILL: Self = Self {
        way: 0.0,
        steps: 0.0,
        walks: 0.0,
        treads: 0.0,
        sits: 0.0,
        hangs: 0.0,
        hands: 0.0,
        swing: 0.0,
        wags: 0.0,
        wagged: 0.0,
    };
}

/// A part of one, which swells on its own.
#[derive(Debug, Clone)]
pub(crate) struct Part {
    pub(crate) pieces: Vec<Vec<Pt>>,
    /// How near its middle is.
    pub(crate) near: f64,
}

/// Its parts, the farthest first, and its lines.
pub(crate) struct Seen {
    pub(crate) parts: Vec<Part>,
    pub(crate) lines: Vec<Vec<Pt>>,
}

fn toward(degrees: f64) -> Pt {
    let (sin, cos) = degrees.to_radians().sin_cos();
    pt(cos, sin)
}

/// The joint between two bones so long, from `a` to `b`: a knee is ahead and up, an elbow
/// back.
fn joint(a: Pt, b: Pt, [upper, lower]: [f64; 2], is_knee: bool) -> Pt {
    let far = a
        .dist(b)
        .clamp((upper - lower).abs() + 0.1, (upper + lower) * 0.995);
    let along = (b - a) * (1.0 / a.dist(b).max(1e-6));
    let on = (upper * upper - lower * lower + far * far) / (2.0 * far);
    let off = (upper * upper - on * on).max(0.0).sqrt();
    let aside = pt(-along.y, along.x) * off;
    let ahead = if is_knee { aside.x + aside.y } else { -aside.x };
    a + along * on + if ahead < 0.0 { aside * -1.0 } else { aside }
}

impl Pose {
    fn mixed(self, other: Self, part: f64) -> Self {
        let two = |a: [Pt; 2], b: [Pt; 2]| [a[0].lerp(b[0], part), a[1].lerp(b[1], part)];
        let of = |a: [f64; 2], b: [f64; 2]| [mix(a[0], b[0], part), mix(a[1], b[1], part)];
        Self {
            chest: self.chest.lerp(other.chest, part),
            pelvis: self.pelvis.lerp(other.pelvis, part),
            head: self.head.lerp(other.head, part),
            heels: two(self.heels, other.heels),
            apart: of(self.apart, other.apart),
            ankles: two(self.ankles, other.ankles),
            toes: of(self.toes, other.toes),
            tail: std::array::from_fn(|i| mix(self.tail[i], other.tail[i], part)),
        }
    }
}

impl Beast {
    fn of(kind: Kind) -> Option<&'static Self> {
        match kind {
            Kind::Cat => Some(&CAT),
            Kind::Dog => Some(&DOG),
            _ => None,
        }
    }

    /// About where they turn round.
    fn middle(&self) -> f64 {
        (self.stands.chest.x + self.stands.pelvis.x) / 2.0
    }

    /// Hanging from hands under its arms.
    fn hanging(&self, hands: f64, swing: f64) -> Pose {
        let k = self.high;
        let chest = pt(hands + 0.04 * k, 0.53 * k);
        let down = |by: f64| toward(-84.0 - swing * by);
        let pelvis = chest + down(0.5) * self.trunk;
        let hip = pelvis + self.joints[0];
        let [upper, lower] = self.bones[0];
        let hock = hip + down(1.0) * ((upper + lower) * 0.86);
        let ankle = pt(-0.02, 0.16) * k;
        Pose {
            chest,
            pelvis,
            head: chest + (self.stands.head - self.stands.chest).turned(18.0, Pt::default()),
            heels: [hock - ankle, chest + pt(0.2, -0.3) * k],
            apart: [0.05 * k, 0.05 * k],
            ankles: [ankle, pt(-0.03, 0.07) * k],
            toes: [-62.0, -58.0],
            tail: [262.0, 266.0 - swing * 0.9, 250.0 - swing * 1.6],
        }
    }

    fn pose(&self, now: &Stance) -> Pose {
        let hangs = eased(now.hangs);
        let mut pose = self.stands.mixed(self.sits, eased(now.sits));
        // Up and down twice a step, and the head goes along a little later.
        let bobs = (now.steps * std::f64::consts::TAU * 2.0).sin() * now.walks * self.high;
        pose.chest.y += 0.008 * bobs;
        pose.pelvis.y -= 0.008 * bobs;
        pose.head = pose.head + pt(0.008, 0.004) * bobs;
        if hangs > 0.001 {
            pose = pose.mixed(self.hanging(now.hands, now.swing), hangs);
        }
        pose
    }

    /// Where a paw goes in a step: ahead and up from where it stands, in parts of how high
    /// they are.
    fn step(now: &Stance, at: f64) -> Pt {
        let at = (now.steps + at).rem_euclid(1.0);
        let (ahead, up) = if at < ON_FLOOR {
            (0.5 - at / ON_FLOOR, 0.0)
        } else {
            let part = (at - ON_FLOOR) / (1.0 - ON_FLOOR);
            (eased(part) - 0.5, (part * std::f64::consts::PI).sin())
        };
        let lifts = now.walks.max(now.treads);
        pt(ahead * STEP * ON_FLOOR * now.walks, 0.1 * up * lifts)
    }

    fn seen(&self, now: &Stance) -> Seen {
        let pose = self.pose(now);
        let standing = (1.0 - eased(now.sits)) * (1.0 - eased(now.hangs));
        let middle = self.middle();
        // They turn about their middle, which stays where it is.
        let look = |way: f64| {
            let (sin, cos) = way.to_radians().sin_cos();
            move |p: Pt, right: f64| {
                let ahead = p.x - middle;
                (
                    pt(middle + ahead * cos - right * sin, p.y),
                    ahead * sin + right * cos,
                )
            }
        };
        let place = look(now.way);
        let at = |p: Pt, right: f64| place(p, right).0;
        let is_right_near = now.way.to_radians().cos() >= 0.0;
        // The hind leg and the front one, on the near side or the far one.
        let leg = |i: usize, is_far: bool| -> Part {
            let is_right = is_far != is_right_near;
            let right = self.aside[i] * if is_right { 1.0 } else { -1.0 };
            let step = Self::step(now, GAIT[i][usize::from(!is_right)]) * (self.high * standing);
            let apart = if is_far { pose.apart[i] } else { 0.0 };
            let heel = pose.heels[i] + pt(apart, 0.0) + step;
            // While a paw is up its toes hang.
            let lifted = (step.y / (0.1 * self.high)).clamp(0.0, 1.0);
            let ankle = heel + pose.ankles[i].turned(-34.0 * lifted, Pt::default());
            let from = [pose.pelvis, pose.chest][i] + self.joints[i];
            let knee = joint(from, ankle, self.bones[i], i == 0);
            // What's too far off isn't reached.
            let long: f64 = self.bones[i].iter().sum();
            let ankle = from + (ankle - from) * (long / from.dist(ankle).max(1e-6)).min(1.0);
            let toe = heel + toward(pose.toes[i] - 40.0 * lifted) * self.paw;
            let [top, bend, low] = self.thick[i];
            let up = pt(0.0, (low / 2.0 - toe.y).max(0.0));
            let [from, knee, ankle, heel, toe] =
                [from, knee, ankle, heel, toe + up].map(|p| at(p, right));
            Part {
                pieces: vec![
                    limb(from, knee, [top, bend]),
                    limb(knee, ankle, [bend, low]),
                    limb(ankle, heel, [low, low]),
                    limb(heel, toe, [low, low * 0.9]),
                ],
                near: place(pt(from.x, 0.0), right).1,
            }
        };
        let tail = self.tail(&pose, now, &at);
        let trunk = vec![
            hull(&ring(
                at(pose.pelvis, 0.0),
                pt(1.0, 1.0) * self.round[0],
                12,
            )),
            hull(&ring(
                at(pose.chest, 0.0),
                pt(1.0, 1.08) * self.round[1],
                12,
            )),
            limb(
                at(pose.pelvis, 0.0),
                at(pose.chest, 0.0),
                self.round.map(|r| r * 1.86),
            ),
        ];
        let head = self.head(&pose, now.way, &at);
        let ahead = |p: Pt| place(p, 0.0).1;
        let parts = vec![
            Part {
                near: ahead(pose.pelvis),
                pieces: tail,
            },
            leg(0, true),
            leg(1, true),
            Part {
                near: 0.0,
                pieces: trunk,
            },
            leg(0, false),
            leg(1, false),
            Part {
                near: ahead(pose.head),
                pieces: head,
            },
        ];
        // What's one from the side has a head before its chest from the front.
        let is_apart = now.way.to_radians().cos().abs() < 0.7;
        let own = |range: std::ops::Range<usize>| -> Vec<Vec<Pt>> {
            let parts = parts[range].iter();
            parts.flat_map(|p| p.pieces.iter().cloned()).collect()
        };
        let mut layers = vec![own(0..1), own(1..2), own(2..3)];
        if is_apart {
            layers.extend([own(3..6), own(6..7)]);
        } else {
            layers.push(own(3..7));
        }
        let lines = Grown::of(&layers).lines;
        Seen { parts, lines }
    }

    /// From its root on, each piece a little further round than the one before, and what it
    /// wags with goes along it as a wave.
    fn tail(&self, pose: &Pose, now: &Stance, at: &impl Fn(Pt, f64) -> Pt) -> Vec<Vec<Pt>> {
        let [first, middle, last] = pose.tail;
        // The root turns with the back.
        let back = pose.chest - pose.pelvis;
        let lean = back.y.atan2(back.x).to_degrees();
        let mut p = pose.pelvis + self.root.turned(lean, Pt::default());
        p.y = p.y.max(self.thin[0] / 2.0);
        let (long, wags) = (self.tail / f64::from(BENDS), 5.0 + 30.0 * now.wags);
        let mut aside = 0.0;
        let mut pieces = Vec::new();
        for i in 0..BENDS {
            let part = (f64::from(i) + 0.5) / f64::from(BENDS);
            let along = (1.0 - part).powi(2) * first
                + 2.0 * part * (1.0 - part) * middle
                + part * part * last;
            let wave = (now.wagged - 2.6 * part).sin();
            let to = p + toward(along + wags * wave * part) * long;
            // On the floor, not in it.
            let thick = [part, part + 1.0 / f64::from(BENDS)];
            let thick = thick.map(|part| mix(self.thin[0], self.thin[1], part.min(1.0)));
            let to = if now.hangs < 0.01 {
                pt(to.x, to.y.max(thick[1] / 2.0))
            } else {
                to
            };
            let was = aside;
            aside += 0.35 * long * wave * part * (0.2 + now.wags);
            pieces.push(limb(at(p, was), at(to, aside), thick));
            p = to;
        }
        pieces
    }

    /// The neck, the head and its ears.
    fn head(&self, pose: &Pose, way: f64, at: &impl Fn(Pt, f64) -> Pt) -> Vec<Vec<Pt>> {
        let nape = pose.chest + (pose.head - pose.chest) * 0.25;
        let middle = at(pose.head, 0.0);
        let mut pieces = vec![limb(at(nape, 0.0), middle, self.neck)];
        match self.face {
            Face::Cat([side, front]) => {
                let cos = way.to_radians().cos();
                let place = |i: usize| {
                    // Mirrored while they look left, with the same corners in the same place.
                    let of = if cos < 0.0 && i < 6 { (i + 3) % 6 } else { i };
                    let side = pt(side[of].x * cos.signum(), side[of].y);
                    middle + front[i].lerp(side, cos.abs())
                };
                let [cheek, tip, beside, other, end, inner, chin] = std::array::from_fn(place);
                pieces.push(hull(&[cheek, beside, inner, other, chin]));
                // A little into the face, so that no line is between them.
                let into = middle - pt(0.0, 2.0);
                pieces.push(hull(&[cheek, tip, beside, into]));
                pieces.push(hull(&[other, end, inner, into]));
            }
            Face::Dog {
                skull,
                muzzle,
                snout,
            } => {
                // It looks a little more to who looks than the rest: both ears show.
                let turned = way + (90.0 - way) * GLANCES;
                let (sin, cos) = turned.to_radians().sin_cos();
                let local = |p: Pt, right: f64| middle + pt(p.x * cos - right * sin, p.y);
                pieces.push(hull(&ring(middle, skull, 12)));
                pieces.push(limb(local(muzzle * 0.3, 0.0), local(muzzle, 0.0), snout));
                for side in [-1.0, 1.0] {
                    pieces.push(limb(
                        local(pt(-1.6, skull.y * 0.72), side * skull.x * 0.72),
                        local(pt(-3.6, -skull.y * 0.6), side * skull.x * 1.2),
                        [5.6, 3.8],
                    ));
                }
            }
        }
        pieces
    }
}

/// How far they get in a step, in parts of how high they are.
pub(crate) const STEP: f64 = 0.52;

/// One as it is now; `None` for what isn't an animal.
pub(crate) fn seen(kind: Kind, now: &Stance) -> Option<Seen> {
    Some(Beast::of(kind)?.seen(now))
}

/// About where one turns round, and how high it is.
pub(crate) fn middle(kind: Kind) -> Option<f64> {
    Some(Beast::of(kind)?.middle())
}

pub(crate) fn high(kind: Kind) -> Option<f64> {
    Some(Beast::of(kind)?.high)
}

/// How many pieces each part of one that stands still has, and how near that is, in parts of
/// how high it is.
pub(crate) fn parts(kind: Kind) -> Option<Vec<(usize, f64)>> {
    let high = high(kind)?;
    let parts = seen(kind, &Stance::STILL)?.parts.into_iter();
    Some(parts.map(|p| (p.pieces.len(), p.near / high)).collect())
}

/// One that stands still, looking right.
pub(crate) fn standing(kind: Kind) -> Option<Grown> {
    let Seen { parts, lines } = seen(kind, &Stance::STILL)?;
    Some(Grown {
        lines,
        pieces: parts.into_iter().flat_map(|p| p.pieces).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Bounds;

    fn around(kind: Kind, now: &Stance) -> Bounds {
        let points = seen(kind, now).unwrap().lines.into_iter().flatten();
        Bounds::around(points).unwrap()
    }

    #[test]
    fn four_paws_are_on_the_floor_apart_from_each_other() {
        for kind in [Kind::Cat, Kind::Dog] {
            let parts = seen(kind, &Stance::STILL).unwrap().parts;
            let mut paws: Vec<f64> = Vec::new();
            for part in parts {
                let points = part.pieces.iter().flatten().filter(|p| p.y < 0.4);
                paws.extend(Bounds::around(points.copied()).map(|b| b.center().x));
            }
            paws.sort_by(f64::total_cmp);
            assert_eq!(paws.len(), 4, "{kind:?}: {paws:?}");
            assert!(paws.windows(2).all(|w| w[1] - w[0] > 5.0), "{paws:?}");
        }
    }

    #[test]
    fn nothing_jumps_while_they_walk_turn_sit_and_wag() {
        let still = Stance::STILL;
        let ways: [fn(f64) -> Stance; 5] = [
            |t| Stance {
                walks: 1.0,
                steps: t,
                ..Stance::STILL
            },
            |t| Stance {
                way: t * 180.0,
                treads: 1.0,
                steps: t,
                ..Stance::STILL
            },
            |t| Stance {
                sits: t,
                wags: t,
                wagged: t * 6.0,
                ..Stance::STILL
            },
            |t| Stance {
                sits: 1.0,
                wags: 1.0,
                wagged: t * 7.0,
                ..Stance::STILL
            },
            |t| Stance {
                hangs: t,
                hands: 25.0,
                swing: t * 20.0,
                ..Stance::STILL
            },
        ];
        for kind in [Kind::Cat, Kind::Dog] {
            let high = high(kind).unwrap();
            let tall = around(kind, &still).height();
            assert!((tall / high - 1.0).abs() < 0.03, "{kind:?} {tall}");
            for (n, way) in ways.iter().enumerate() {
                let points = |i: i32| {
                    let parts = seen(kind, &way(f64::from(i) / 100.0)).unwrap().parts;
                    // By where they are, as the near legs come after the far ones.
                    let around = parts
                        .iter()
                        .map(|p| Bounds::around(p.pieces.iter().flatten().copied()).unwrap());
                    around.collect::<Vec<_>>()
                };
                for i in 0..100 {
                    // On the floor, and not in it.
                    let (now, next) = (points(i), points(i + 1));
                    if n < 4 {
                        assert!(
                            now.iter().all(|b| b.min.y > -0.12 * high / 10.0),
                            "{kind:?} {n} {i} {now:?}"
                        );
                    }
                    for (a, b) in now.iter().zip(&next) {
                        let off = a.min.dist(b.min).max(a.max.dist(b.max));
                        // Which side is the near one changes at half a turn.
                        let is_turned = n == 1 && (48..=51).contains(&i);
                        assert!(off < high * 0.07 || is_turned, "{kind:?} {n} {i}: {off}");
                    }
                }
            }
        }
    }

    #[test]
    fn one_that_turned_round_is_its_own_mirror_image() {
        for kind in [Kind::Cat, Kind::Dog] {
            let right = around(kind, &Stance::STILL);
            let left = around(
                kind,
                &Stance {
                    way: 180.0,
                    ..Stance::STILL
                },
            );
            let middle = middle(kind).unwrap();
            assert!((left.min.x - (2.0 * middle - right.max.x)).abs() < 0.01);
            assert!((left.max.x - (2.0 * middle - right.min.x)).abs() < 0.01);
            // Seen from the front it's narrow.
            let front = around(
                kind,
                &Stance {
                    way: 90.0,
                    ..Stance::STILL
                },
            );
            assert!(front.width() < right.width() * 0.4, "{front:?}");
        }
    }
}
