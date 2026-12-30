//! The standing person, from the front, moving: waiting and yawning. It's the outline of
//! `symbol.rs` with its corners carried along, so at rest it's exactly as it's drawn.
//!
//! Centimetres, y up from the floor. Angles are in degrees.

use std::sync::LazyLock;

use crate::body::{during, eased, mix};
use crate::build::{Build, CHILD, DRAWN};
use crate::furniture::CHILD as DRAWN_CHILD;
use crate::geom::{Pt, pt};
use crate::hand::hash;
use crate::outline::{hull, triangles};
use crate::symbol::STANDING;

/// The person's height, to the top of the head.
pub const TALL: f64 = 183.0;
/// How long a yawn takes, seconds.
pub const YAWN: f64 = 4.6;
/// How long someone who comes waves, seconds.
pub const WAVE: f64 = 2.4;
/// How long the idle movements take until they start again, seconds.
const IDLE: f64 = 15.0;
/// How long after they came to rest they begin with them at most, seconds.
const BEGINS: f64 = 4.0;
/// From hanging down to raised, as the arms are drawn.
const RAISED: f64 = 165.0;
/// The raised arm hanging down, as a [`Gesture`] has it: out as far as the other one, with the
/// elbow a little bent.
const LOWERED: [f64; 2] = [-151.0, -20.0];
/// How much lower the upper arm is halfway down, and how much higher the forearm, degrees: the
/// elbow comes down first, with the hand still up, and the forearm follows.
const FOLDS: [f64; 2] = [-20.0, 80.0];

/// The raised arm by a part of the way down.
fn lowered(part: f64) -> [f64; 2] {
    let [turn, bend] = LOWERED;
    let [leads, follows] = folded(part);
    [turn * part + leads, bend * part + follows - leads]
}

/// How much further up the upper arm and the forearm are of an arm that's by a part of the way up
/// or down, degrees.
pub(crate) fn folded(part: f64) -> [f64; 2] {
    FOLDS.map(|by| by * (part.clamp(0.0, 1.0) * std::f64::consts::PI).sin())
}

/// The corners of `STANDING`: the arm that hangs, the head, the arm that's raised.
const ARMPIT: usize = 15;
const HANGING: std::ops::RangeInclusive<usize> = 16..=23;
const NECK: std::ops::RangeInclusive<usize> = 26..=35;
const HEAD: std::ops::RangeInclusive<usize> = 28..=33;
const LIFTED: std::ops::RangeInclusive<usize> = 37..=47;
/// The hand of the raised arm, from wrist to wrist.
const HAND: std::ops::RangeInclusive<usize> = 38..=46;
/// The height of the waist: what's above it breathes and stretches.
const WAIST: f64 = 113.0;

/// How far someone is from how they're drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Gesture {
    /// For the hanging arm and the raised one: how much further out and up it is, and the
    /// forearm on top of that.
    pub arms: [[f64; 2]; 2],
    /// Taller above the waist, by this part.
    stretch: f64,
    /// Of the head, to its raised arm.
    tilt: f64,
    /// The weight to one side, centimetres at the shoulders.
    sway: f64,
}

impl Gesture {
    /// Waiting for so many seconds: they breathe, and do one thing after the other, each time
    /// by chance, before they raise the arm again as they're drawn. `own` sets them apart from
    /// others who wait.
    pub fn waiting(seconds: f64, own: u64) -> Self {
        let any = |which: u64| hash(own ^ which << 48);
        // From nothing, so that it starts as it's drawn.
        let every = mix(3.2, 4.3, any(1));
        let breath = (1.0 - (seconds * std::f64::consts::TAU / every).cos()) / 2.0;
        let breathes = Self {
            arms: [[1.5 * breath, 0.0], [-2.0 * breath, 0.0]],
            stretch: 0.012 * breath,
            sway: 0.4 * breath,
            ..Self::default()
        };
        // Some begin sooner, and some are slower.
        let since = (seconds - BEGINS * any(2)) * mix(0.85, 1.2, any(3));
        if since < 0.0 {
            return breathes;
        }
        let count = (since / IDLE) as u64;
        let any = |which: u64| any(8 + which + count * 8);
        let way = if any(0) < 0.5 { 1.0 } else { -1.0 };
        let does = Self::does(since.rem_euclid(IDLE), any(1), way);
        Self {
            arms: std::array::from_fn(|i| {
                std::array::from_fn(|k| does.arms[i][k] + breathes.arms[i][k])
            }),
            stretch: does.stretch + breathes.stretch,
            tilt: does.tilt,
            sway: does.sway + breathes.sway,
        }
    }

    /// One of the things they do while they wait, by a number from 0 to 1, at a moment of
    /// [`IDLE`]. `way` is 1 or -1: to which side they look and lean first.
    fn does(at: f64, which: f64, way: f64) -> Self {
        /// An arm with its hand on the hip, from hanging down: the one that hangs, and the
        /// raised one.
        const ON_HIP: [[f64; 2]; 2] = [[34.0, -88.0], [22.0, -76.0]];
        let down = during(at, 3.0, 4.2, 12.6, 14.0);
        let there = during(at, 5.6, 6.6, 10.8, 11.8);
        let looks = during(at, 7.2, 7.8, 8.6, 9.2) - during(at, 9.0, 9.6, 10.4, 11.0);
        let hangs = lowered(down);
        let rests = Self {
            arms: [[0.0; 2], hangs],
            tilt: 7.0 * looks * way,
            ..Self::default()
        };
        let [on_hip, other] = ON_HIP.map(|arm| arm.map(|by| by * there));
        match (which * 5.0) as u32 {
            // A hand on the hip.
            0 => Self {
                arms: [on_hip, hangs],
                sway: -3.0 * there,
                ..rests
            },
            // Both of them.
            1 => Self {
                arms: [on_hip, [hangs[0] + other[0], hangs[1] + other[1]]],
                ..rests
            },
            // They scratch their head.
            2 => {
                let up = during(at, 2.4, 3.4, 6.4, 7.4);
                let down = during(at, 6.4, 7.8, 12.6, 14.0);
                let hangs = lowered(down);
                let scratches = 7.0 * (at * std::f64::consts::TAU * 2.6).sin();
                Self {
                    arms: [
                        [0.0; 2],
                        [-40.0 * up + hangs[0], (116.0 + scratches) * up + hangs[1]],
                    ],
                    tilt: 6.0 * up + 7.0 * way * during(at, 9.0, 9.6, 10.8, 11.6),
                    ..Self::default()
                }
            }
            // The weight goes from one leg to the other.
            3 => Self {
                sway: 4.5
                    * way
                    * (during(at, 4.4, 5.6, 7.4, 8.8) - during(at, 7.6, 9.0, 11.2, 12.4)),
                ..rests
            },
            // The arms swing out a little, and they stand up straight.
            _ => {
                let swings = 9.0 * there * (at * std::f64::consts::TAU * 0.7).sin().abs();
                Self {
                    arms: [[swings, 0.0], [hangs[0] + swings, hangs[1]]],
                    stretch: 0.015 * there,
                    ..rests
                }
            }
        }
    }

    /// The same with the raised arm only a part of the way up, from 0 to 1.
    pub(crate) fn risen(mut self, part: f64) -> Self {
        let [turn, bend] = &mut self.arms[1];
        let [leads, follows] = folded(part);
        *turn = mix(LOWERED[0], *turn, part) + leads;
        *bend = mix(LOWERED[1], *bend, part) + follows - leads;
        self
    }

    /// How far up the raised arm is, from 0 to 1.
    pub(crate) fn raised(&self) -> f64 {
        (1.0 - self.arms[1][0] / LOWERED[0]).clamp(0.0, 1.0)
    }

    /// So many seconds into waving with the raised arm.
    pub fn waving(seconds: f64) -> Self {
        let waves = during(seconds, 0.2, 0.5, 1.9, WAVE);
        let way = ((seconds - 0.2) * std::f64::consts::TAU * 1.7).sin();
        Self {
            arms: [[0.0; 2], [(3.0 * way - 5.0) * waves, 24.0 * way * waves]],
            tilt: 3.0 * way * waves,
            ..Self::default()
        }
    }

    /// So many seconds into a yawn: a deep breath, both arms up, and a long way out.
    pub fn yawning(seconds: f64) -> Self {
        let up = during(seconds, 0.2, 1.7, 2.9, 4.4);
        let wide = during(seconds, 1.2, 2.1, 2.6, 3.6);
        let back = during(seconds, 0.7, 1.5, 2.7, 3.4);
        // Muscles shake a little at full stretch.
        let shakes = wide * (seconds * 40.0).sin();
        Self {
            arms: [
                [(RAISED - 22.0) * up - 10.0 * wide + 0.7 * shakes, 26.0 * up],
                [-20.0 * wide + 0.7 * shakes, 22.0 * wide],
            ],
            stretch: 0.05 * eased(up),
            tilt: -11.0 * back,
            sway: -2.0 * wide,
        }
    }
}

/// How high the widest part of the hips is, and the knees.
const HIPS: f64 = 90.0;
const KNEES: f64 = 50.0;
/// How large the bun is, centimetres.
const BUN: f64 = 5.5;

/// A point of a head and its neck, if they're a wedge: a flat top, straight sides that go out
/// to the jaw, and a neck nearly as wide.
fn wedge(is_child: bool, p: Pt, build: &Build) -> Pt {
    /// At these heights: the middle, how much wider, and how much higher.
    type Rows = [[f64; 4]; 5];
    const SMALL: Rows = [
        [97.0, 0.0, 1.7, 0.0],
        [100.0, 0.0, 1.8, 0.0],
        [104.0, 0.0, 1.36, -0.3],
        [112.0, 0.2, 1.08, 0.0],
        [119.0, 0.5, 0.95, 0.3],
    ];
    const LARGE: Rows = [
        [156.0, 0.0, 1.45, 0.0],
        [161.0, 0.0, 1.75, 0.0],
        [165.0, 0.0, 1.3, -0.5],
        [176.0, -0.5, 1.03, 0.0],
        [182.0, -1.5, 2.0, 0.5],
    ];
    let rows = if is_child { SMALL } else { LARGE };
    let mut at = rows[0];
    for [from, to] in rows.array_windows() {
        let part = ((p.y - from[0]) / (to[0] - from[0])).clamp(0.0, 1.0);
        if part > 0.0 {
            at = std::array::from_fn(|k| mix(from[k], to[k], part));
        }
    }
    let [_, middle, wider, higher] = at;
    p.lerp(pt((p.x - middle) * wider, p.y + higher), build.wedge)
}

/// The corners of someone's hair, the way `STANDING` goes round: on the bald head.
const BALD: [Pt; 8] = [
    pt(-8.5, 170.0),
    pt(-8.7, 172.0),
    pt(-9.0, 175.0),
    pt(-5.0, 182.0),
    pt(2.0, 183.0),
    pt(8.0, 178.0),
    pt(8.0, 174.0),
    pt(8.0, 171.5),
];
/// Cropped hair, which is full above the ears.
const CROP: [Pt; 8] = [
    pt(-8.5, 170.0),
    pt(-10.8, 171.4),
    pt(-10.6, 178.0),
    pt(-5.2, 183.0),
    pt(4.6, 183.8),
    pt(9.8, 179.4),
    pt(10.2, 173.0),
    pt(8.0, 171.5),
];
/// Long hair, whose ends flick outwards.
const LONG: [Pt; 8] = [
    pt(-14.6, 161.8),
    pt(-11.4, 166.6),
    pt(-8.8, 178.6),
    pt(-6.6, 182.6),
    pt(2.7, 184.5),
    pt(8.8, 178.6),
    pt(10.2, 169.0),
    pt(14.6, 165.0),
];
/// The thumb of the hand that hangs, after [`KNUCKLE`]: its tip, and where it's back at the hand.
const THUMB: [Pt; 3] = [pt(-23.4, 86.2), pt(-26.6, 82.6), pt(-29.3, 86.0)];
const KNUCKLE: usize = 18;

/// The corners of `STANDING` that are under it.
const CROPPED: std::ops::RangeInclusive<usize> = 29..=32;

/// Whether someone has cropped hair to be seen.
pub(crate) fn is_cropped(build: &Build) -> bool {
    build.cropped > 0.02
}

/// Whether their hair has corners of its own.
fn has_hair(build: &Build) -> bool {
    is_cropped(build) || build.long_hair > 0.02
}

/// The tails of someone's hair, the right one of the drawing first.
fn tails(is_child: bool, build: &Build) -> Vec<Vec<Pt>> {
    // Tied at the side of the head, and full before it falls to a tip.
    const CHILD: [(f64, f64); 7] = [
        (8.5, 114.5),
        (12.5, 118.0),
        (18.0, 117.0),
        (22.0, 110.5),
        (22.0, 103.5),
        (18.5, 97.5),
        (12.0, 104.5),
    ];
    // On the head of the person who's drawn.
    const PERSON: [(f64, f64); 7] = [
        (8.5, 175.7),
        (12.3, 179.0),
        (17.6, 178.1),
        (21.5, 172.0),
        (21.5, 165.5),
        (18.1, 159.9),
        (11.9, 166.4),
    ];
    if build.tails < 0.02 {
        return Vec::new();
    }
    let corners = if is_child { CHILD } else { PERSON };
    let root = pt(corners[0].0, corners[0].1);
    let tail = |way: f64| {
        let corners = corners.iter().map(|(x, y)| {
            let p = root.lerp(pt(*x, *y), build.tails);
            let p = pt(p.x * way, p.y);
            if is_child { p } else { on_head(p, build) }
        });
        corners.collect()
    };
    vec![tail(1.0), tail(-1.0)]
}

/// How far a corner of the head is from the drawn one, by its place in [`Build::skull`].
pub(crate) fn skull(corner: usize, build: &Build) -> Pt {
    let [x, y] = build.skull[corner];
    pt(x, y)
}

/// The same for a corner of the child's head, which has one more at the top.
fn child_skull(corner: usize, build: &Build) -> Pt {
    match corner {
        0..=3 => skull(corner, build),
        4 => skull(3, build).lerp(skull(4, build), 0.5),
        _ => skull(corner - 1, build),
    }
}

/// The drawn person's corner number `i` for someone of another build.
fn built(i: usize, p: Pt, build: &Build) -> Pt {
    let round = |axis: f64, thick: f64| axis + (p.x - axis) * thick;
    if HANGING.contains(&i) {
        // The arms go out with the shoulders, and get thicker about their middle.
        return pt(round(-34.0, build.limbs) + out(LEFT, build), p.y);
    }
    if LIFTED.contains(&i) {
        // The edge of the hand beyond the thumb.
        let slim = if p.x > 26.0 {
            1.0 - 0.28 * build.ease * eased((p.y - 202.0) / 6.0)
        } else {
            1.0
        };
        return pt(round(26.0, build.limbs * slim) + out(RIGHT, build), p.y);
    }
    if HEAD.contains(&i) {
        let hair = [
            // The underside of its ends; those between are under [`LONG`].
            (-7.0, 158.8),
            (-9.0, 175.0),
            (-6.6, 182.6),
            (2.7, 184.5),
            (8.8, 178.6),
            (6.0, 160.2),
        ];
        let (x, y) = hair[i - HEAD.start()];
        // As wide at the jaw and as round as the drawn child's.
        let round = [
            (-8.5, 164.0),
            (-10.5, 173.0),
            (-6.0, 181.8),
            (2.5, 183.5),
            (10.0, 176.0),
            (8.5, 164.5),
        ];
        let (to_x, to_y) = round[i - HEAD.start()];
        let p = p.lerp(pt(to_x, to_y), build.round);
        let p = wedge(false, p, build).lerp(pt(x, y), build.long_hair);
        let own = i - HEAD.start();
        return on_head(p + skull(own, build), build);
    }
    if NECK.contains(&i) {
        // Long hair hides the neck, down to just over the shoulders.
        let hidden = pt(p.x, p.y.min(157.5));
        return wedge(false, p, build).lerp(hidden, build.long_hair);
    }
    if p.y >= WAIST {
        let part = (p.y - WAIST) / (139.0 - WAIST);
        return pt(p.x * mix(build.waist, build.shoulders, part.min(1.0)), p.y);
    }
    if p.y >= HIPS {
        let part = (p.y - HIPS) / (WAIST - HIPS);
        // The belly hangs over the hips.
        return pt(p.x * mix(build.hips, build.waist, part), p.y);
    }
    // Each leg about its middle, and the thighs with the hips too.
    let axis = if (1..=13).contains(&i) {
        -9.5
    } else {
        mix(33.0, 16.0, (p.y - 10.0) / 77.0)
    };
    let part = eased((p.y - KNEES) / (HIPS - KNEES));
    let thigh = p.x * build.hips;
    let x = mix(round(axis, build.limbs), thigh, part);
    // Thinner or thicker between the knees and the hips.
    let between = during(p.y, KNEES - 6.0, KNEES + 4.0, HIPS - 14.0, HIPS);
    let x = axis + (x - axis) * mix(1.0, build.thighs, between);
    pt(x + knee(p.x - axis, axis < 0.0, p.y) * build.ease, p.y)
}

/// How much further out a leg is at the knee so high up for it to be straight from the thigh to
/// the calf, centimetres: more at its outer side. `off` is how far right of its middle.
fn knee(off: f64, is_left: bool, y: f64) -> f64 {
    /// In the middle, and how much more or less at the sides.
    const OUT: [[f64; 2]; 2] = [[2.25, 2.25], [3.25, 1.25]];
    let way = if is_left { -1.0 } else { 1.0 };
    let [middle, aside] = OUT[usize::from(is_left)];
    let there = during(y, 37.0, 48.0, 56.0, 72.0);
    way * there * (middle + aside * (off * way / 4.0).clamp(-1.0, 1.0))
}

/// A part of someone who's drawn: their body with the head, a leg or an arm, by the side of the
/// drawing it's at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Region {
    Body,
    LeftLeg,
    RightLeg,
    Hanging,
    Lifted,
}

/// Where a point of the drawn person, or of the child, is for one of another build: as the
/// corners beside it. Without their hair.
pub(crate) fn moved(is_child: bool, region: Region, p: Pt, build: &Build) -> Pt {
    // Under long hair the head is as it's drawn.
    let bald = Build {
        long_hair: 0.0,
        skull: build.skull.map(|p| p.map(|v| v * (1.0 - build.long_hair))),
        ..*build
    };
    // A corner of the drawing in that part, and how low the body goes over into the legs.
    let (corner, low) = match (is_child, region) {
        (false, Region::Hanging) => (*HANGING.start(), 0.0),
        (false, Region::Lifted) => (*LIFTED.start(), 0.0),
        (false, Region::Body) if p.y > 164.0 => (nearest(STANDING, HEAD, p), 0.0),
        (false, Region::Body) if p.y > 155.0 => (*NECK.start(), 0.0),
        (false, Region::Body) => (0, HIPS),
        (false, Region::LeftLeg) => (1, 0.0),
        (false, Region::RightLeg) => (0, 0.0),
        (true, Region::Hanging) => (*CHILD_HANGING.start(), 0.0),
        (true, Region::Lifted) => (*CHILD_LIFTED.start(), 0.0),
        (true, Region::Body) if p.y > 101.0 => (nearest(DRAWN_CHILD, CHILD_HEAD, p), 0.0),
        // With the neck, which is the same for all.
        (true, Region::Body) => (0, CHILD_HIPS),
        (true, Region::LeftLeg) => (1, 0.0),
        (true, Region::RightLeg) => (0, 0.0),
    };
    let from = pt(p.x, p.y.max(low));
    if is_child {
        return child_built(corner, from, &bald) + (p - from);
    }
    let at = built(corner, from, &bald) + (p - from);
    if region == Region::Hanging {
        return arm(at, hanging_from(build), hangs(build), -1.0);
    }
    at
}

/// The corner among those of a drawing that's the nearest: those of a head go each their own way.
fn nearest(drawing: &[(f64, f64)], among: std::ops::RangeInclusive<usize>, p: Pt) -> usize {
    let first = *among.start();
    let far = |i: &usize| {
        drawing
            .get(*i)
            .map_or(f64::MAX, |(x, y)| pt(*x, *y).dist(p))
    };
    let nearest = among.min_by(|a, b| far(a).total_cmp(&far(b)));
    nearest.unwrap_or(first)
}

/// How far out an arm hangs, around a belly, and how far its forearm is out from that, degrees.
fn hangs(build: &Build) -> [f64; 2] {
    [27.0 * (build.hips - 1.0).max(0.0), -9.0 * build.ease]
}

/// The shoulder and the elbow of the arm that hangs.
fn hanging_from(build: &Build) -> [Pt; 2] {
    [LEFT, pt(-32.5, 118.0)].map(|p| p + pt(out(LEFT, build), 0.0))
}

/// A point of an arm that's turned out about its shoulder, and bent at its elbow. An arm turns
/// as a whole. `way` is to which side out is.
fn arm(p: Pt, [shoulder, elbow]: [Pt; 2], [turn, bend]: [f64; 2], way: f64) -> Pt {
    let off = (p - elbow).len();
    let is_below = (elbow - shoulder).len() * 1.03 < (p - shoulder).len();
    let bend = if is_below || off < 9.0 { bend } else { 0.0 };
    let bend = if off < 9.0 { bend / 2.0 } else { bend };
    p.turned(bend * way, elbow).turned(turn * way, shoulder)
}

/// The middle of a bun of this build and how large it is.
pub(crate) fn bun(is_child: bool, build: &Build) -> Option<(Pt, f64)> {
    let r = BUN * build.bun;
    let middle = if is_child {
        pt(0.0, CHILD_TOP + r * CHILD_BUN)
    } else {
        pt(-1.0, crown(build) + r * 0.85)
    };
    (build.bun > 0.02).then_some((middle, r))
}

/// How high the top of the head is.
fn crown(build: &Build) -> f64 {
    THROAT.y + (TALL - THROAT.y) * build.head()
}

/// Where a point of the head is that's larger, as this build's is.
pub(crate) fn on_head(p: Pt, build: &Build) -> Pt {
    (p - THROAT) * build.head() + THROAT
}

/// Where the arms begin, and the head.
const LEFT: Pt = pt(-27.0, 146.0);
const RIGHT: Pt = pt(25.0, 149.0);
const THROAT: Pt = pt(0.0, 158.0);

/// How much further out an arm begins that begins `at` this in the drawing.
fn out(at: Pt, build: &Build) -> f64 {
    at.x * (build.shoulders - 1.0)
}

/// The person's lines, for someone of this build: as high as the drawn one.
pub fn lines(gesture: Gesture, build: &Build) -> Vec<Vec<Pt>> {
    let Corners {
        mut around,
        thumb,
        crop,
        tied,
    } = corners(gesture, build);
    if !crop.is_empty() {
        around.splice(CROPPED, crop);
    }
    // Before the head, so its corners are where they were.
    let next = KNUCKLE + 1;
    around.splice(next..next, thumb);
    std::iter::once(around).chain(tied).collect()
}

/// What someone's lines go through.
struct Corners {
    /// Those of `STANDING`, with one more at the raised shoulder.
    around: Vec<Pt>,
    /// [`THUMB`].
    thumb: [Pt; 3],
    /// Their cropped or long hair, in the place of [`CROPPED`]; none if they haven't any.
    crop: Vec<Pt>,
    /// A bun and tails, each closed.
    tied: Vec<Vec<Pt>>,
}

fn corners(gesture: Gesture, build: &Build) -> Corners {
    let Gesture {
        arms: [hanging, lifted],
        stretch,
        tilt,
        sway,
    } = gesture;
    let on_neck = |p: Pt| p.turned(-tilt, THROAT);
    let own = hangs(build);
    let hanging = [hanging[0] + own[0], hanging[1] + own[1]];
    // The corners at the shoulder go between how they are around a hanging arm and a raised one.
    let drawn = |i: usize| {
        let (x, y) = STANDING[i];
        built(i, pt(x, y), build)
    };
    // As the raised arm comes down, its hand turns over, so that the thumb stays inwards.
    let over = eased(lifted[0] / LOWERED[0]);
    let place = |i: usize| {
        let p = drawn(i);
        if !HAND.contains(&i) {
            return p;
        }
        let wrists = drawn(*HAND.start()).x + drawn(*HAND.end()).x;
        // The outline goes on the same way round, from the other end.
        let other = drawn(HAND.start() + HAND.end() - i);
        p.lerp(pt(wrists - other.x, other.y), over)
    };
    // A corner beside the shoulder, at its place on it.
    let on_shoulder = |x: f64, y: f64| pt(x * build.shoulders, y);
    let right = [RIGHT, pt(25.5, 180.5)].map(|p| p + pt(out(RIGHT, build), 0.0));
    let (up, down) = (hanging[0] / RAISED, lifted[0] / LOWERED[0]);
    let toward = |a: Pt, b: Pt, part: f64| a.lerp(b, part.clamp(-0.1, 1.0));
    let mut points = Vec::with_capacity(STANDING.len() + 1);
    for i in 0..STANDING.len() {
        let p = place(i);
        let p = match i {
            ARMPIT => toward(p, on_shoulder(-22.0, 137.0), up),
            24 => toward(p, on_shoulder(-20.0, 158.0), up),
            25 => toward(p, pt(-13.0, 157.0), up),
            36 => toward(p, on_shoulder(25.0, 152.0), down),
            48 => toward(p, on_shoulder(25.0, 131.0), down),
            _ if HANGING.contains(&i) => arm(p, hanging_from(build), hanging, -1.0),
            _ if LIFTED.contains(&i) => arm(p, right, lifted, 1.0),
            _ if HEAD.contains(&i) => on_neck(p),
            _ if NECK.contains(&i) => p.lerp(on_neck(p), 0.5),
            _ => p,
        };
        points.push(p);
        if i == 36 {
            // On the line to the elbow; the shoulder's other corner once the arm hangs.
            let there = place(i).lerp(place(37), 0.2);
            points.push(toward(there, on_shoulder(32.0, 144.0), down));
        }
    }
    let mut thumb = THUMB.map(|p| {
        let p = built(KNUCKLE, p, build);
        arm(p, hanging_from(build), hanging, -1.0)
    });
    let mut crop = Vec::new();
    if has_hair(build) {
        crop.extend(BALD.iter().zip(CROP).zip(LONG).map(|((bald, crop), long)| {
            let hair = bald.lerp(crop, build.cropped).lerp(long, build.long_hair);
            on_neck(on_head(hair, build))
        }));
    }
    let mut tied = Vec::new();
    if build.bun > 0.02 {
        let r = BUN * build.bun;
        let top = crown(build);
        let around = |i: u8| {
            let (sin, cos) = (f64::from(i) * std::f64::consts::TAU / 8.0 + 0.3).sin_cos();
            on_neck(pt(-1.0 + r * cos, top + r * (0.85 + sin)))
        };
        let mut bun: Vec<Pt> = (0..8).map(around).collect();
        bun.push(bun[0]);
        tied.push(bun);
    }
    for mut tail in tails(false, build) {
        tail.iter_mut().for_each(|p| *p = on_neck(*p));
        tail.push(tail[0]);
        tied.push(tail);
    }
    let all = points.iter_mut().chain(&mut thumb).chain(&mut crop);
    for p in all.chain(tied.iter_mut().flatten()) {
        let above = (p.y - WAIST).max(0.0);
        p.x += sway * eased(p.y / 145.0);
        p.y += above * stretch;
    }
    Corners {
        around: points,
        thumb,
        crop,
        tied,
    }
}

/// The parts of the person, as corners of `STANDING`, each with the piece of the body that
/// moves which becomes it: the pelvis, the chest, the throat and the head, then the thigh, the
/// calf and the foot of the leg under the hanging arm and of the other one, and the upper arm,
/// the forearm and the hand of the raised arm and of the hanging one.
/// The raised arm's hand is in pieces that fit however far it's turned over.
const PARTS: [(usize, &[usize]); 24] = [
    (0, &[14, 50, 51, 0, 13]),
    (1, &[14, 15, 49, 50]),
    (ABOVE_ARMPITS, &[15, 25, 26, 35, 36, 49]),
    (2, &[26, 27, 34, 35]),
    (3, &[27, 28, 29, 30, 31, 32, 33, 34]),
    (4, &[13, 0, 1, 2, 11, 12]),
    (5, &[11, 2, 3, 4, 9, 10]),
    (6, &[9, 4, 5, 6, 7, 8]),
    (7, &[0, 51, 52, 53, 62, 63]),
    (8, &[62, 53, 54, 55, 60, 61]),
    (9, &[60, 55, 56, 57, 58, 59]),
    (LIFTED_SHOULDER, &[36, 48, 49]),
    (10, &[36, 37, 47, 48]),
    (11, &[37, 38, 46, 47]),
    (12, &[38, 41, 43, 46]),
    (LIFTED_THUMB, &[38, 39, 41]),
    (LIFTED_THUMB, &[39, 40, 41]),
    (12, &[41, 42, 43]),
    (12, &[43, 44, 45]),
    (12, &[43, 45, 46]),
    (HANGING_SHOULDER, &[15, 24, 25]),
    (13, &[15, 16, 23, 24]),
    (14, &[16, 17, 22, 23]),
    (15, &[17, 18, 19, 20, 21, 22]),
];

/// The same as triangles between the corners of what [`lines`] gives.
static TRIANGLES: LazyLock<Vec<(usize, [usize; 3])>> = LazyLock::new(|| {
    // `lines` has one more, at the raised shoulder.
    let number = |i: usize| i + usize::from(i > 36);
    let all = divided(STANDING, &PARTS);
    all.into_iter()
        .map(|(part, corners)| (part, corners.map(number)))
        .collect()
});

/// A head with cropped hair, and one with long hair, as triangles between the corners of
/// [`cropped_head`].
static CROPPED_TRIANGLES: LazyLock<[Vec<[usize; 3]>; 2]> = LazyLock::new(|| {
    [(CROP, 0.0), (LONG, 1.0)].map(|(hair, long_hair)| {
        let build = Build { long_hair, ..DRAWN };
        head_triangles(&hair, &build)
    })
});

fn head_triangles(hair: &[Pt], build: &Build) -> Vec<[usize; 3]> {
    let at = |i: usize| built(i, pt(STANDING[i].0, STANDING[i].1), build);
    let around = cropped_head(at, hair);
    let number = |p: &Pt| around.iter().position(|c| c == p).unwrap_or_default();
    let all = triangles(&around).into_iter().filter_map(|t| match &*t {
        [a, b, c] => Some([a, b, c].map(number)),
        _ => None,
    });
    all.collect()
}

/// The corners around a head with hair, by those of `STANDING`.
fn cropped_head(at: impl Fn(usize) -> Pt, hair: &[Pt]) -> Vec<Pt> {
    let below = [CROPPED.start() - 2, CROPPED.start() - 1].map(&at);
    let after = [CROPPED.end() + 1, CROPPED.end() + 2].map(&at);
    [&below, hair, &after].concat()
}

/// The parts of a drawing, given by its corners, as triangles between those.
fn divided(drawing: &[(f64, f64)], parts: &[(usize, &[usize])]) -> Vec<(usize, [usize; 3])> {
    let mut all = Vec::new();
    for (part, corners) in parts {
        let around: Vec<Pt> = corners
            .iter()
            .map(|i| pt(drawing[*i].0, drawing[*i].1))
            .collect();
        for t in triangles(&around) {
            let number = |p: &Pt| {
                let i = around.iter().position(|c| c == p).unwrap_or_default();
                corners[i]
            };
            if let [a, b, c] = &*t {
                all.push((*part, [number(a), number(b), number(c)]));
            }
        }
    }
    all
}

/// The parts of the child as it's drawn, as [`PARTS`] has those of the person.
const CHILD_PARTS: [(usize, &[usize]); 16] = [
    (0, &[0, 9, 10, 45, 46]),
    (1, &[10, 11, 12, 21, 22, 32, 33, 43, 44, 45]),
    (2, &[22, 23, 31, 32]),
    (3, &[23, 24, 25, 26, 27, 28, 29, 30, 31]),
    (4, &[0, 1, 8, 9]),
    (5, &[1, 2, 7, 8]),
    (6, &[2, 3, 4, 5, 6, 7]),
    (7, &[0, 46, 47, 53]),
    (8, &[53, 47, 48, 52]),
    (9, &[52, 48, 49, 50, 51]),
    (10, &[33, 34, 35, 42, 43]),
    (11, &[35, 36, 40, 41, 42]),
    (12, &[36, 37, 38, 39, 40]),
    (13, &[21, 12, 13, 19, 20]),
    (14, &[13, 14, 18, 19]),
    (15, &[14, 15, 16, 17, 18]),
];

/// How high the child is, and the corners of its head and of its arms.
const CHILD_TOP: f64 = 122.0;
/// How high its bun is over that, of how large it is: at the back of the head, partly behind it.
const CHILD_BUN: f64 = 0.1;
const CHILD_HEAD: std::ops::RangeInclusive<usize> = 24..=30;
const CHILD_HANGING: std::ops::RangeInclusive<usize> = 13..=20;
const CHILD_LIFTED: std::ops::RangeInclusive<usize> = 34..=42;
/// Where its hips are, and its waist.
const CHILD_HIPS: f64 = 50.0;
const CHILD_WAIST: f64 = 70.0;

/// The drawn child's corner number `i` for a child of another build, as [`built`] has those of
/// the person.
fn child_built(i: usize, p: Pt, build: &Build) -> Pt {
    let of = |to: f64, usual: f64| to / usual;
    let limbs = of(build.limbs, CHILD.limbs);
    let shoulders = of(build.shoulders, CHILD.shoulders);
    let hips = of(build.hips, CHILD.hips);
    let round = |axis: f64| axis + (p.x - axis) * limbs;
    if CHILD_HANGING.contains(&i) {
        return pt(round(-21.5) + 17.0 * (1.0 - shoulders), p.y);
    }
    if CHILD_LIFTED.contains(&i) {
        return pt(
            p.x - 14.0 * (1.0 - shoulders),
            88.0 + (p.y - 88.0) * limbs.min(1.05),
        );
    }
    if CHILD_HEAD.contains(&i) {
        let hair = [
            (-8.5, 95.0),
            (-12.0, 111.0),
            (-8.0, 119.8),
            (1.0, 123.0),
            (9.0, 119.8),
            (12.0, 111.0),
            (8.5, 95.0),
        ];
        let (x, y) = hair[i - CHILD_HEAD.start()];
        let p = wedge(true, p, build).lerp(pt(x, y), build.long_hair);
        return p + child_skull(i - CHILD_HEAD.start(), build);
    }
    if p.y > 95.0 {
        return wedge(true, p, build);
    }
    let waist = of(build.waist, CHILD.waist);
    if p.y >= CHILD_WAIST {
        let part = (p.y - CHILD_WAIST) / (86.0 - CHILD_WAIST);
        return pt(p.x * mix(waist, shoulders, part.min(1.0)), p.y);
    }
    if p.y >= 40.0 {
        let part = (p.y - CHILD_HIPS) / (CHILD_WAIST - CHILD_HIPS);
        return pt(p.x * mix(hips, waist, part.max(0.0)), p.y);
    }
    let axis = if (1..=8).contains(&i) { -7.5 } else { 13.0 };
    // The shoes are as large.
    let part = (p.y / 8.0).min(1.0);
    pt(mix(p.x, round(axis), part), p.y)
}

/// The parts of someone as they're drawn, of this build: of the person, or of the child. A bun
/// is a part of the head.
pub(crate) fn drawn_pieces(is_child: bool, build: &Build) -> Vec<Numbered> {
    let (mut all, hair) = if is_child {
        let corner = |i: usize| {
            let (x, y) = DRAWN_CHILD.get(i).copied().unwrap_or_default();
            child_built(i, pt(x, y), build)
        };
        let all = divided(DRAWN_CHILD, &CHILD_PARTS).into_iter();
        let mut hair = tails(is_child, build);
        hair.extend((build.bun > 0.0).then(|| {
            let around = |i: u8| {
                let (sin, cos) = (f64::from(i) * std::f64::consts::TAU / 8.0 + 0.3).sin_cos();
                pt(BUN * cos, CHILD_TOP + BUN * (CHILD_BUN + sin))
            };
            (0..8).map(around).collect()
        }));
        (
            all.map(|(part, t)| (part, t.map(corner).to_vec()))
                .collect(),
            hair,
        )
    } else {
        pieces(Gesture::default(), build)
    };
    all.extend(hair.into_iter().map(|piece| (HEAD_PART, piece)));
    for (_, piece) in &mut all {
        *piece = hull(piece);
    }
    all
}

/// The numbers of the thumbs, which are apart from their hands: of the one that hangs, which isn't
/// in [`PARTS`], and of the raised one.
pub(crate) const HANGING_THUMB: usize = 16;
pub(crate) const LIFTED_THUMB: usize = 17;
/// The numbers of the shoulders in [`PARTS`]: in one piece with the upper arm there would be no
/// armpit on the way to how they move.
pub(crate) const HANGING_SHOULDER: usize = 18;
pub(crate) const LIFTED_SHOULDER: usize = 19;
/// The number of the chest above the armpits in [`PARTS`], for the ribs to stay as they are too.
pub(crate) const ABOVE_ARMPITS: usize = 20;
/// The number of the head in [`PARTS`].
pub(crate) const HEAD_PART: usize = 3;

/// A piece with the number of its part in [`PARTS`].
pub(crate) type Numbered = (usize, Vec<Pt>);

/// What [`lines`] go around, in pieces without hollows that are always the same ones, with
/// their number in [`PARTS`]; and the bun and the tails, if there are any.
pub(crate) fn pieces(gesture: Gesture, build: &Build) -> (Vec<Numbered>, Vec<Vec<Pt>>) {
    let Corners {
        around,
        thumb,
        crop,
        tied,
    } = corners(gesture, build);
    let corner = |i: usize| around.get(i).copied().unwrap_or_default();
    let has_hair = !crop.is_empty();
    let pieces = TRIANGLES
        .iter()
        .filter(|(part, _)| !has_hair || *part != HEAD_PART)
        .map(|(part, t)| (*part, t.map(corner).to_vec()));
    let mut pieces: Vec<Numbered> = pieces.collect();
    let [tip, side, back] = thumb;
    pieces.push((HANGING_THUMB, vec![corner(KNUCKLE), tip, side, back]));
    if has_hair {
        let head = cropped_head(corner, &crop);
        let head = CROPPED_TRIANGLES[usize::from(build.long_hair > 0.5)]
            .iter()
            .map(|t| t.map(|i| head[i]).to_vec());
        pieces.extend(head.map(|piece| (HEAD_PART, piece)));
    }
    (pieces, tied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yawn_and_waiting_begin_as_the_person_is_drawn() {
        for gesture in [
            Gesture::waiting(0.0, 1),
            Gesture::waiting(0.0, 2),
            Gesture::yawning(0.0),
            Gesture::waving(0.0),
            Gesture::waving(WAVE),
            Gesture::yawning(YAWN),
        ] {
            let lines = lines(gesture, &DRAWN);
            assert_eq!(lines.len(), 1);
            for (x, y) in STANDING {
                let there = lines[0].iter().any(|p| (*p - pt(*x, *y)).len() < 1e-6);
                assert!(there, "{x} {y}");
            }
        }
        // Nobody has a face, not even at the widest.
        assert_eq!(lines(Gesture::yawning(2.2), &DRAWN).len(), 1);
    }

    #[test]
    fn the_parts_fill_the_whole_person_and_no_more() {
        let area = |around: &[Pt]| {
            let next = around.iter().cycle().skip(1);
            let twice: f64 = around
                .iter()
                .zip(next)
                .map(|(a, b)| a.x * b.y - a.y * b.x)
                .sum();
            twice.abs() / 2.0
        };
        let (all, hair) = pieces(Gesture::default(), &DRAWN);
        assert!(hair.is_empty());
        let sum: f64 = all.iter().map(|(_, t)| area(t)).sum();
        let whole = area(&lines(Gesture::default(), &DRAWN)[0]);
        assert!((sum / whole - 1.0).abs() < 0.001, "{sum} {whole}");
        // Someone's hair grows out of the bald head.
        for (cropped, long_hair) in [(0.1, 0.0), (0.5, 0.0), (1.0, 0.0), (0.0, 0.8), (0.0, 1.0)] {
            let build = Build {
                cropped,
                long_hair,
                ..DRAWN
            };
            let (all, _) = pieces(Gesture::default(), &build);
            let sum: f64 = all.iter().map(|(_, t)| area(t)).sum();
            let whole = area(&lines(Gesture::default(), &build)[0]);
            assert!(
                (sum / whole - 1.0).abs() < 0.001,
                "{cropped} {long_hair}: {sum} {whole}"
            );
        }
        // The hand too, however far it's turned over.
        for part in [0.0, 0.3, 0.5, 0.8, 1.0] {
            let gesture = Gesture::default().risen(part);
            let (all, _) = pieces(gesture, &DRAWN);
            let sum: f64 = all
                .iter()
                .filter(|(p, _)| [12, LIFTED_THUMB].contains(p))
                .map(|(_, t)| area(t))
                .sum();
            // One further on, past the raised shoulder.
            let around = corners(gesture, &DRAWN).around;
            let whole = area(&around[HAND.start() + 1..=HAND.end() + 1]);
            assert!((sum / whole - 1.0).abs() < 0.001, "{part}: {sum} {whole}");
        }
    }

    #[test]
    fn a_child_has_thinner_thighs() {
        // How wide the thigh under the hanging arm is, halfway up.
        let wide = |build: &Build| {
            let around = &lines(Gesture::default(), build)[0];
            let across = |a: usize, b: usize, y: f64| {
                let (a, b) = (around[a], around[b]);
                a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y)
            };
            across(1, 2, 62.0) - across(11, 12, 62.0)
        };
        let part = wide(&crate::build::CHILD) / wide(&DRAWN);
        assert!((0.8..0.95).contains(&part), "{part}");
    }

    #[test]
    fn the_thumb_is_inwards_with_the_arm_up_and_down() {
        // How far the hand goes to each side of the wrist, near it.
        for (part, thumb) in [(1.0, 40), (0.0, 44)] {
            let around = corners(Gesture::default().risen(part), &DRAWN).around;
            let wrist = around[HAND.start() + 1].lerp(around[HAND.end() + 1], 0.5);
            assert!(around[thumb + 1].x < wrist.x - 7.0, "{part}");
        }
    }

    #[test]
    fn people_wait_each_in_their_own_way_and_never_jump() {
        let step = 1.0 / 60.0;
        let mut seen = Vec::new();
        for own in 0..8 {
            let at = |i: u32| Gesture::waiting(f64::from(i) * step, own);
            for i in 0..60 * 60 {
                let (a, b) = (at(i), at(i + 1));
                for (a, b) in a.arms.iter().flatten().zip(b.arms.iter().flatten()) {
                    assert!((a - b).abs() < 6.0, "{own} {i}: {a} {b}");
                }
                assert!((a.tilt - b.tilt).abs() < 1.0 && (a.sway - b.sway).abs() < 0.5);
            }
            seen.push(at(60 * 9));
        }
        for (i, a) in seen.iter().enumerate() {
            assert!(!seen[..i].contains(a), "{i}");
        }
    }
}
