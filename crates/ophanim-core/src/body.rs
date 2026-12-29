//! How the figure that's walked about holds itself: walking, running, in the air, crouching
//! and coming to rest. Drawn as an outline with straight edges, as the standing person is.
//!
//! Lengths are parts of its height. The body has a depth as well as a width, so it turns
//! around as people do. Angles are in degrees.

use crate::build::{Build, DRAWN};
use crate::fear::Fear;
use crate::figure::RIG;
use crate::front::{self, Gesture, Numbered};
use crate::geom::{Pt, pt};
use crate::hand::hash;
use crate::outline::{between, hull, is_in, joined, limb, outline};
use crate::sight::Sight;
use crate::still::{self, Still};

const THIGH: f64 = 0.245;
const CALF: f64 = 0.235;
const UPPER_ARM: f64 = 0.165;
const FOREARM: f64 = 0.145;
/// From the hip to the neck, as the standing person is drawn.
const SPINE: f64 = 0.333;
/// The height of the hip of someone standing.
const HIP: f64 = THIGH + CALF + 0.038;
/// How far someone goes in two steps: as far as the feet do.
const STRIDE: f64 = 0.84;
const RUN_STRIDE: f64 = 1.35;
/// How far around the shoulder the nearer arm runs into the body, without a line.
const OPENING: f64 = 0.042;
/// How far apart the hips and the shoulders are from the middle.
const HIPS: f64 = 0.071;
const SHOULDERS: f64 = 0.122;
/// The same as the drawn person's, whose shape is measured in their drawing.
const DRAWN_HIPS: f64 = 0.062;
const DRAWN_SHOULDERS: f64 = 0.126;
/// How wide a shoulder is.
const ROUND: f64 = 0.062;
/// How far out the arms hang by themselves, degrees, above and below the elbow: off the hips,
/// and farther on who's wider.
const HANG: [f64; 2] = [10.0, 4.0];
/// How high up the back the arms are, and how much of its leaning they go against.
const SHOULDER: f64 = 0.273;
const ALONG: f64 = 0.4;
/// How long someone who stopped still looks where they went, seconds.
const HOLD: f64 = 1.2;
/// How long they take to turn to the front, seconds, and back.
const TO_FRONT: f64 = 1.1;
const FROM_FRONT: f64 = 0.16;
/// The part of that they turn in; in the rest they become the person as it's drawn.
const TURNED: f64 = 0.5;
/// How thick they are to each side: the body while they move, and as it's drawn.
const THICK: [f64; 2] = [0.085, 0.07];
/// The part of a crouching stride that a foot is on the floor.
const ON_FLOOR: f64 = 0.55;
/// A crouching stride, of a walking one.
const SHORT: f64 = 0.6;

/// The body and the head at some heights, from below: how high, how far back and forward,
/// how far to each side.
const PELVIS: [[f64; 4]; 3] = [
    [-0.045, -0.035, 0.035, 0.07],
    [0.02, -0.066, 0.052, 0.11],
    [0.12, -0.044, 0.044, 0.068],
];
const CHEST: [[f64; 4]; 4] = [
    [0.1, -0.044, 0.046, 0.068],
    [0.2, -0.06, 0.066, 0.104],
    [0.27, -0.05, 0.042, 0.105],
    // Under the neck: from here it slopes to the shoulders.
    [0.304, -0.03, 0.024, 0.034],
];
/// How far forward a breast is, at the second slice of the chest.
const BREAST: f64 = 0.03;
const HEAD: [[f64; 4]; 4] = [
    [0.004, -0.022, 0.036, 0.022],
    [0.034, -0.045, 0.05, 0.044],
    [0.092, -0.05, 0.045, 0.047],
    [0.124, -0.022, 0.018, 0.022],
];

/// How much wider those of the head are that's a wedge.
const WEDGE: [f64; 4] = [0.6, 0.2, -0.05, 0.55];
/// And those of a child's.
const ROUND_HEAD: [f64; 4] = [0.45, 0.15, 0.18, 0.3];
/// Hair down to the neck, as the head's slices, and how large a bun is.
const LONG_HAIR: [[f64; 4]; 4] = [
    [-0.022, -0.062, 0.0, 0.066],
    [0.045, -0.064, 0.02, 0.063],
    [0.092, -0.058, 0.054, 0.058],
    [0.134, -0.03, 0.022, 0.032],
];
const BUN: f64 = 0.036;

/// How much of their side one sees before their arms and legs are told apart, of 1.
pub(crate) const APART: f64 = 0.35;
/// To which side their right and their left are, from the front.
const WAYS: [f64; 2] = [-1.0, 1.0];

/// Someone's limbs as they're seen, in pieces without hollows. The right one of two is the
/// first.
#[derive(Debug, Clone)]
pub(crate) struct Limbs {
    /// The pelvis, the chest and the throat.
    pub(crate) trunk: Vec<Vec<Pt>>,
    /// With the hair.
    pub(crate) head: Vec<Vec<Pt>>,
    pub(crate) legs: [Vec<Vec<Pt>>; 2],
    pub(crate) arms: [Vec<Vec<Pt>>; 2],
    pub(crate) shoulders: [Pt; 2],
    /// How thick the limbs are, of the usual person's.
    pub(crate) thick: f64,
}

/// A length of 1 that goes so many degrees forward of straight down, and so many out to the
/// side.
fn toward(sight: Sight, ahead: f64, aside: f64, way: f64) -> Pt {
    let (sin, cos) = ahead.to_radians().sin_cos();
    let (out, down) = aside.to_radians().sin_cos();
    sight.at(cos * out * way, -cos * down, sin)
}

/// A limb from `a` to `b`, so wide at its start, where its muscle is, and at its end: with a
/// corner at that, as the standing person has them.
fn swelling(a: Pt, b: Pt, [start, muscle, end]: [f64; 3]) -> Vec<Pt> {
    /// Where that is, of its length.
    const AT: f64 = 0.3;
    // Blunt where it begins, so that no corner sticks out of the shoulder or the knee.
    let mut points: Vec<Pt> = round_about(a, start).collect();
    points.extend(across(a, b, AT, muscle));
    points.extend(limb(a.lerp(b, 0.9), b, [end; 2]).into_iter().filter(|p| {
        // Only its far end.
        (*p - b).dot(b - a) > -1e-9
    }));
    hull(&points)
}

/// A hand from the wrist to its tip: widest between them, with straight edges.
fn hand(wrist: Pt, tip: Pt, wide: f64) -> Vec<Pt> {
    const WRIST: f64 = 0.032;
    const TIP: f64 = 0.45;
    let points = [(0.0, WRIST), (0.45, wide), (1.0, wide * TIP)];
    let points = points.map(|(at, wide)| across(wrist, tip, at, wide));
    hull(&points.concat())
}

/// Both sides of what's so wide, at a part of the way from `a` to `b`.
fn across(a: Pt, b: Pt, at: f64, wide: f64) -> [Pt; 2] {
    let along = (b - a) * (1.0 / (b - a).len().max(1e-9));
    let aside = pt(-along.y, along.x) * (wide / 2.0);
    let middle = a.lerp(b, at);
    [middle - aside, middle + aside]
}

/// The corners of what's so wide there: few, with straight edges between them, as the standing
/// person is drawn.
fn round_about(at: Pt, wide: f64) -> impl Iterator<Item = Pt> {
    const CORNERS: u8 = 8;
    (0..CORNERS).map(move |i| {
        let turn = (f64::from(i) + 0.5) / f64::from(CORNERS) * std::f64::consts::TAU;
        let (sin, cos) = turn.sin_cos();
        at + pt(cos, sin) * (wide / 2.0)
    })
}

/// How someone holds themselves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pose {
    /// Forward, of the back.
    lean: f64,
    /// Forward, of the head.
    nod: f64,
    /// Taller, by breathing in.
    breath: f64,
    /// For the near and the far leg: the hip forward, the knee bent, the toes up.
    legs: [[f64; 3]; 2],
    /// For the near and the far arm: the shoulder forward, the elbow bent.
    arms: [[f64; 2]; 2],
    /// How far each part of them is out to its side: the thigh and the calf, the upper arm
    /// and the forearm.
    aside: [[[f64; 2]; 2]; 2],
}

const STANDING: Pose = Pose {
    lean: 1.0,
    nod: 0.0,
    breath: 0.0,
    legs: [[-3.0, 2.0, 0.0], [6.0, 5.0, 0.0]],
    arms: [[-4.0, 14.0], [6.0, 16.0]],
    aside: [[[0.0; 2]; 2]; 2],
};

/// Going up, with a knee raised and the arms thrown up.
const RISING: Pose = Pose {
    lean: 6.0,
    nod: -12.0,
    breath: 0.01,
    legs: [[-14.0, 22.0, -48.0], [62.0, 84.0, -20.0]],
    arms: [[128.0, 34.0], [-42.0, 38.0]],
    ..STANDING
};

/// Coming down, with the feet towards the ground and the arms out.
const FALLING: Pose = Pose {
    lean: 10.0,
    nod: 8.0,
    breath: 0.0,
    legs: [[8.0, 30.0, -20.0], [34.0, 36.0, -6.0]],
    arms: [[74.0, 22.0], [-52.0, 26.0]],
    ..STANDING
};

/// Just landed: the knees give.
const LANDED: Pose = Pose {
    lean: 24.0,
    nod: -6.0,
    breath: 0.0,
    legs: [[44.0, 74.0, 0.0], [54.0, 70.0, 0.0]],
    arms: [[-26.0, 34.0], [22.0, 44.0]],
    ..STANDING
};

/// Carrying something before them, with both arms.
const CARRYING: [[f64; 2]; 2] = [[34.0, 48.0], [42.0, 44.0]];
/// How far to each side someone who's scared looks, degrees: who stands, a child, and who
/// sits there seen from the front.
const LOOKS_ABOUT: [f64; 3] = [62.0, 42.0, 18.0];
/// Their arms over their head, and how far aside the upper arms and the forearms are.
const COVERING: [[f64; 2]; 2] = [[146.0, 74.0], [132.0, 88.0]];
const INWARDS: [f64; 2] = [0.0, 24.0];
/// Pushing something that's in the way.
const PUSHING: [[f64; 2]; 2] = [[78.0, 12.0], [88.0, 8.0]];
/// How long someone takes to bend down and come up again, when their hands are down there, and
/// the hands' place then, ahead of the feet. Seconds, and parts of their height.
pub(crate) const BENDS: f64 = 1.15;
pub(crate) const GRASPS: f64 = 0.5;
pub(crate) const REACHES: f64 = 0.3;
/// How long a throw, a kick and a push at a door take, seconds.
const THROWS: f64 = 0.55;
const KICKS: f64 = 0.45;
const OPENS: f64 = 0.7;
/// The hip of someone climbing above their feet.
pub(crate) const CLIMBS: f64 = 0.4;
/// How long two take to slap hands, and to stroke a cat, seconds.
const GREETS: f64 = 1.1;
const STROKES: f64 = 1.5;
/// How long one of two talks before the other does, when their words come, and how long each
/// is seen, seconds.
const TALKS: f64 = 2.8;
const SAID: [f64; 2] = [0.1, 1.0];
pub(crate) const HEARD: f64 = 1.4;
/// Who lies this long sleeps, seconds.
const SLEEPS: f64 = 3.0;
/// How long someone takes to take out a brush and hold it to a canvas, and when it's in their
/// hand, seconds.
pub(crate) const TAKES_OUT: f64 = 1.0;
const IN_HAND: f64 = 0.45;
/// How far the middle of a hand that rests on a leg is from the middle of that.
const ABOVE_LEG: f64 = 0.046;
/// The hand, and the brush ahead of it, of which the hairs are the last part.
const HAND: f64 = 0.04;
/// From the wrist to the tip of the drawn person's hand.
const HAND_DRAWN: f64 = 0.062;
/// How wide the drawn person's knee and elbow are, where they bend.
const KNEE: f64 = 0.052;
const ELBOW: f64 = 0.042;
const WRIST: f64 = 0.024;
const BRUSH: f64 = 0.085;
const HAIRS: f64 = 0.024;

/// How far down the head goes to someone short, and up to someone tall, degrees.
const DOWN: f64 = 15.0;
const UP: f64 = -17.0;
/// How long someone sits there quietly before they take out their phone, how long they have it, and
/// how long they do without it then, seconds.
const QUIET: f64 = 3.5;
const SITS_WITH_IT: f64 = 27.0;
const PAUSES: f64 = 11.0;
/// When the phone is in their hand and before them; and before the end the other way round.
const TAKEN: f64 = 0.5;
const HELD: f64 = 1.2;
/// How often a finger goes over it, seconds, and how wide, high and thick it is.
const SCROLLS: f64 = 1.7;
const PHONE: [f64; 3] = [0.046, 0.088, 0.007];
/// How often they fall asleep there instead, of 1, and how long it takes until they do, seconds.
const NAPS: f64 = 0.16;
const NODS_OFF: f64 = 3.0;
/// How long someone takes a picture with their phone, and when it's taken, seconds.
const SNAPS: f64 = 3.4;
const SNAPPED: [f64; 2] = [1.7, 2.5];

/// A leg in one stride, from when its heel comes down: at which part, the hip, the knee, the
/// toes. As people's are measured to be.
const WALKING_LEG: [(f64, [f64; 3]); 8] = [
    (0.0, [26.0, 4.0, 16.0]),
    (0.1, [22.0, 15.0, 0.0]),
    (0.3, [3.0, 6.0, 0.0]),
    (0.48, [-14.0, 6.0, -10.0]),
    (0.6, [-9.0, 36.0, -48.0]),
    (0.73, [14.0, 60.0, -38.0]),
    (0.86, [28.0, 34.0, 2.0]),
    (0.95, [28.0, 6.0, 16.0]),
];
const RUNNING_LEG: [(f64, [f64; 3]); 8] = [
    (0.0, [36.0, 24.0, 4.0]),
    (0.12, [20.0, 38.0, 0.0]),
    (0.28, [-14.0, 18.0, -28.0]),
    (0.38, [-24.0, 24.0, -62.0]),
    (0.52, [-6.0, 88.0, -88.0]),
    (0.68, [38.0, 108.0, -60.0]),
    (0.82, [58.0, 74.0, -14.0]),
    (0.93, [48.0, 34.0, 6.0]),
];

pub(crate) fn mix(a: f64, b: f64, part: f64) -> f64 {
    a + (b - a) * part
}

/// Slow at both ends.
pub(crate) fn eased(part: f64) -> f64 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Up from 0 to 1 between `from` and `full`, and down again until `to`.
pub(crate) fn during(at: f64, from: f64, full: f64, ends: f64, to: f64) -> f64 {
    eased((at - from) / (full - from)) * eased((to - at) / (to - ends))
}

fn leg(steps: &[(f64, [f64; 3])], at: f64) -> [f64; 3] {
    let at = at.rem_euclid(1.0);
    let next = steps.iter().position(|(p, _)| *p > at).unwrap_or(0);
    let last = (next + steps.len() - 1) % steps.len();
    let (from, a) = steps[last];
    let (to, b) = steps[next];
    let part = (at - from) / (to - from).rem_euclid(1.0);
    std::array::from_fn(|i| mix(a[i], b[i], eased(part)))
}

impl Pose {
    fn mixed(self, other: Self, part: f64) -> Self {
        Self {
            lean: mix(self.lean, other.lean, part),
            nod: mix(self.nod, other.nod, part),
            breath: mix(self.breath, other.breath, part),
            legs: std::array::from_fn(|i| {
                std::array::from_fn(|k| mix(self.legs[i][k], other.legs[i][k], part))
            }),
            arms: std::array::from_fn(|i| {
                std::array::from_fn(|k| mix(self.arms[i][k], other.arms[i][k], part))
            }),
            aside: std::array::from_fn(|i| {
                std::array::from_fn(|k| {
                    std::array::from_fn(|n| mix(self.aside[i][k][n], other.aside[i][k][n], part))
                })
            }),
        }
    }

    /// At a part of a stride, from the near heel coming down.
    fn walking(at: f64, runs: f64) -> Self {
        let turn = at * std::f64::consts::TAU;
        let legs = [0.0, 0.5].map(|by| {
            let walks = leg(&WALKING_LEG, at + by);
            let run = leg(&RUNNING_LEG, at + by);
            std::array::from_fn(|i| mix(walks[i], run[i], runs))
        });
        // The arms go against the legs.
        let arms = [-1.0, 1.0].map(|way| {
            let swing = turn.cos() * way;
            [
                mix(2.0 + 22.0 * swing, 4.0 + 44.0 * swing, runs),
                mix(18.0 + 9.0 * swing, 88.0 + 12.0 * swing, runs),
            ]
        });
        Self {
            lean: mix(3.0, 13.0, runs) + (2.0 * turn).cos(),
            nod: mix(0.0, -7.0, runs) - (2.0 * turn).cos(),
            legs,
            arms,
            ..STANDING
        }
    }

    /// Standing for so many seconds, breathing.
    fn standing(seconds: f64) -> Self {
        let breath = (seconds * std::f64::consts::TAU / 3.6).sin();
        let mut pose = STANDING;
        pose.breath = 0.004 * breath;
        for arm in &mut pose.arms {
            arm[0] += 1.5 * breath;
        }
        pose
    }

    /// As the standing person is drawn, from the front.
    fn front(gesture: Gesture) -> Self {
        let [right, left] = gesture.arms;
        Self {
            lean: 0.0,
            nod: 0.0,
            breath: 0.0,
            legs: [[0.0; 3]; 2],
            arms: [[0.0; 2]; 2],
            aside: [
                [[-6.0, 5.0], [9.0, 13.0]],
                [
                    [9.0 + right[0], 5.0 + right[0] + right[1]],
                    [176.0 + left[0], 186.0 + left[0] + left[1]],
                ],
            ],
        }
    }

    /// Crouching at a part of a stride, going by a part from 0 to 1. The feet are put under
    /// the weight of the body, and the knees follow.
    fn crouching(at: f64, moves: f64) -> Self {
        let step = STRIDE * SHORT * ON_FLOOR;
        let legs = [(0.0, 0.02, 0.03, -20.0), (0.5, 0.11, 0.0, 0.0)].map(|(by, x, up, toes)| {
            let at = (at + by).rem_euclid(1.0);
            let (goes, lift) = if at < ON_FLOOR {
                (0.5 - at / ON_FLOOR, 0.0)
            } else {
                let part = (at - ON_FLOOR) / (1.0 - ON_FLOOR);
                (eased(part) - 0.5, (part * std::f64::consts::PI).sin())
            };
            let ankle = pt(
                mix(x, 0.065 + goes * step, moves),
                mix(up, 0.05 * lift, moves) - 0.235,
            );
            let [hip, knee] = reach(ankle);
            [hip, knee, mix(toes, -14.0 * lift, moves)]
        });
        let swing = (at * std::f64::consts::TAU).cos() * moves;
        Self {
            lean: 42.0,
            nod: -32.0,
            legs,
            arms: [[34.0 - 12.0 * swing, 50.0], [46.0 + 12.0 * swing, 44.0]],
            ..STANDING
        }
    }

    /// With the hands on something: on the floor if `low` is 1, or at the height of a table.
    fn bending(low: f64) -> Self {
        let mut down = Self::crouching(0.0, 0.0);
        down.lean = 58.0;
        down.nod = -22.0;
        down.arms = [[37.0, 2.0], [43.0, 6.0]];
        let reaches = Self {
            lean: 22.0,
            nod: 4.0,
            arms: [[58.0, 14.0], [64.0, 10.0]],
            ..STANDING
        };
        reaches.mixed(down, low)
    }

    /// Ducking with the arms over the head, drawing up one leg and then the other, and so far
    /// off by trembling.
    fn scared(fear: &Fear) -> Self {
        /// A leg that's drawn up, and how long each is, seconds.
        const UP: [f64; 3] = [92.0, 112.0, -14.0];
        const LONG: f64 = 2.1;
        let trembles = fear.trembles();
        let hunched = Self {
            lean: 16.0,
            legs: [[14.0, 27.0, 0.0], [24.0, 33.0, 0.0]],
            ..STANDING
        };
        let low = mix(0.4, 0.8, fear.any(4));
        let mut pose = hunched.mixed(Self::crouching(0.0, 0.0), low);
        // Everyone covers themselves a little differently.
        let higher = mix(-14.0, 10.0, fear.any(5));
        let shakes = [1.0, -0.8].map(|way| 3.0 * trembles * way);
        pose.arms = std::array::from_fn(|i| {
            let [upper, bent] = COVERING[i];
            [upper + higher + shakes[i], bent - shakes[i]]
        });
        pose.aside = [[[0.0; 2]; 2], [INWARDS; 2]];
        pose.lean += mix(-4.0, 6.0, fear.any(6)) + 1.2 * trembles;
        pose.nod = 14.0 - 2.0 * trembles;
        pose.lift_legs(UP, fear.lifts(LONG));
        pose
    }

    /// A child that cries: upright, with the arms bent close to the body and the hands at the
    /// face, shivering and stamping its feet.
    fn crying(fear: &Fear) -> Self {
        /// A leg before it comes down, and how long each takes, seconds.
        const UP: [f64; 3] = [62.0, 88.0, -8.0];
        const LONG: f64 = 0.42;
        // The shoulders and the head go up with each sob.
        let sobs = (fear.sobs(SOBS) * std::f64::consts::TAU).sin().max(0.0);
        let shivers = fear.trembles();
        let higher = mix(-5.0, 6.0, fear.any(5)) + 5.0 * sobs;
        let mut pose = Self {
            lean: 7.0 - 4.0 * sobs + 1.6 * shivers,
            nod: 14.0 - 8.0 * sobs - 2.5 * shivers,
            breath: 0.014 * sobs,
            arms: [
                [55.0 + higher + 3.0 * shivers, 116.0 - 4.0 * shivers],
                [63.0 + higher - 3.0 * shivers, 112.0 + 4.0 * shivers],
            ],
            // The elbows at the ribs, and the hands together.
            aside: [[[4.0, 2.0]; 2], [[-4.0, 34.0]; 2]],
            ..STANDING
        };
        pose.lift_legs(UP, fear.lifts(LONG));
        pose
    }

    /// Draws up each leg so far, from 0 to 1.
    fn lift_legs(&mut self, up: [f64; 3], lifts: [f64; 2]) {
        for (leg, lifts) in self.legs.iter_mut().zip(lifts) {
            *leg = std::array::from_fn(|i| mix(leg[i], up[i], lifts));
        }
    }

    /// Down to someone so much of their height: on one knee, or leaning on their thighs.
    fn stooping(level: f64, how: Stoop) -> Self {
        match how {
            Stoop::Kneels => {
                /// Where their head is on one knee, with a straight back, and how much lower
                /// each degree of leaning brings it.
                const UPRIGHT: f64 = 0.74;
                const LOWERS: f64 = 0.0035;
                let [hip, knee] = reach(pt(0.24, -0.245));
                Self {
                    lean: ((UPRIGHT - level) / LOWERS).clamp(6.0, 22.0),
                    nod: -10.0,
                    // The far foot stands before them, and the near knee is on the floor.
                    legs: [[-6.0, 100.0, -70.0], [hip, knee, 0.0]],
                    arms: [[24.0, 38.0], [30.0, 32.0]],
                    ..STANDING
                }
            }
            Stoop::Leans => {
                let leans = Self {
                    lean: 50.0,
                    nod: -36.0,
                    legs: [[28.0, 24.0, 0.0], [34.0, 32.0, 0.0]],
                    arms: [[-8.0, 26.0], [-2.0, 22.0]],
                    ..STANDING
                };
                // Less for someone who's nearly as tall.
                STANDING.mixed(leans, ((1.0 - level) / 0.3).clamp(0.4, 1.0))
            }
        }
    }

    /// Up or down a trunk before them, at a part of a stride, or sitting in the tree if
    /// `sits` is 1.
    fn climbing(at: f64, sits: f64) -> Self {
        let turn = (at * std::f64::consts::TAU).sin();
        let limbs = [turn, -turn];
        let climbs = Self {
            lean: 6.0,
            nod: -16.0,
            legs: limbs.map(|by| {
                let [hip, knee] = reach(pt(0.1, -0.27 + 0.085 * by));
                [hip, knee, 14.0]
            }),
            arms: limbs.map(|by| [98.0 - 30.0 * by, 62.0 + 24.0 * by]),
            ..STANDING
        };
        let dangles = Self {
            lean: 2.0,
            nod: 6.0,
            legs: [[74.0, 78.0, -14.0], [82.0, 70.0, -18.0]],
            arms: [[-16.0, 10.0], [30.0, 40.0]],
            ..STANDING
        };
        climbs.mixed(dangles, sits)
    }

    /// Its parts, the nearest last as [`outline`] takes them, with its feet on the floor, or
    /// in the air by a part from 0 to 1. It looks to the right at 90 degrees, to the front at
    /// 0 and to the left at -90. With them, where the shoulder of the nearest arm is, if that
    /// arm is before the body.
    fn layers(
        &self,
        angle: f64,
        in_air: f64,
        rest: Option<(Rest, f64)>,
        build: &Build,
    ) -> (Vec<Vec<Vec<Pt>>>, Option<Pt>) {
        let limbs = self.limbs(Sight::level(-angle), in_air, rest, build);
        let Limbs {
            trunk,
            head,
            legs: [right_leg, left_leg],
            arms: [right_arm, left_arm],
            shoulders,
            ..
        } = limbs;
        let side = angle.to_radians().sin();
        // Looking to the right, their right side is the nearer one.
        let (near, far) = if side >= 0.0 {
            ((right_leg, right_arm), (left_leg, left_arm))
        } else {
            ((left_leg, left_arm), (right_leg, right_arm))
        };
        let mut body = trunk;
        body.extend(head);
        body.extend(near.0);
        if side.abs() < APART {
            body.extend(far.0);
            body.extend(far.1);
            body.extend(near.1);
            return (vec![body], None);
        }
        let nearest = shoulders[usize::from(side < 0.0)];
        (vec![far.1, far.0, body, near.1], Some(nearest))
    }

    /// The pieces of a leg from the hip down: the thigh, the calf and the foot. Their right one
    /// is the first. Who sits lifts their toes with the heel on the floor, by a part.
    fn leg(&self, i: usize, sight: Sight, sits: f64, build: &Build) -> Vec<Vec<Pt>> {
        let way = WAYS[i];
        let seen = |ahead: f64, up: f64, left: f64| sight.at(left, up, ahead);
        let toward = |ahead: f64, aside: f64| toward(sight, ahead, aside, way);
        let thick = |wide: [f64; 3]| wide.map(|w| w * build.limbs);
        let ([forward, bent, toes], [thigh, calf]) = (self.legs[i], self.aside[0][i]);
        let hip = seen(0.0, 0.0, HIPS * build.hips * way);
        let knee = hip + toward(forward, thigh) * THIGH;
        let ankle = knee + toward(forward - bent, calf) * CALF;
        let (sin, cos) = toes.to_radians().sin_cos();
        let foot = [
            (-0.033, -0.038),
            (0.098, -0.038),
            (0.098, -0.022),
            (0.02, 0.012),
            (-0.026, 0.012),
        ];
        let (x, y) = foot[0];
        let heel = (x * sits, y * sits);
        let foot = foot.map(|(x, y)| {
            let (x, y) = (x - heel.0, y - heel.1);
            (heel.0 + x * cos - y * sin, heel.1 + x * sin + y * cos)
        });
        /// How far, for each part ahead: no more, or a foot is longer from there than from the
        /// side.
        const OUTWARDS: f64 = 0.4;
        // The feet point outwards.
        let foot: Vec<Pt> = foot
            .iter()
            .flat_map(|(x, y)| [-0.02, 0.02].map(|w| ankle + seen(*x, *y, x * way * OUTWARDS + w)))
            .collect();
        vec![
            swelling(
                hip,
                knee,
                thick([0.1, 0.108, 0.062]).map(|w| w * build.thighs),
            ),
            swelling(knee, ankle, thick([0.058, 0.072, 0.036])),
            hull(&foot),
        ]
    }

    /// Gives the drawn person's limbs the shape they have in the drawing, about the same
    /// joints: all but the feet. The hip is at the middle, and `neck` is where that is.
    fn shape_as_drawn(&self, limbs: &mut Limbs, sight: Sight, neck: Pt) {
        let rig = &*RIG;
        let hip = pt(0.0, 0.0);
        // What's about a joint that leans so far.
        let upright = |spots: &[[f64; 3]], at: Pt, tilt: f64, more: f64| {
            let (sin, cos) = tilt.to_radians().sin_cos();
            let points = spots.iter().map(|&[left, up, ahead]| {
                let up = up + if up > 0.2 { more } else { 0.0 };
                at + sight.at(left, cos * up - sin * ahead, sin * up + cos * ahead)
            });
            hull(&points.collect::<Vec<_>>())
        };
        let tilt = (self.lean + self.nod) * 0.6;
        limbs.trunk = vec![
            upright(&rig.pelvis, hip, self.lean, 0.0),
            upright(&rig.chest, hip, self.lean, self.breath),
            upright(&rig.throat, neck, self.lean, 0.0),
        ];
        limbs.head = vec![upright(&rig.head, neck, tilt, 0.0)];
        // What's along a bone so long, from `at`, and round about that as far as it's `wide`: so far forward of straight down, and out to
        // its side. It was drawn on the side `from`.
        let bone = |spots: &[[f64; 3]],
                    at: Pt,
                    [ahead, aside]: [f64; 2],
                    [way, from]: [f64; 2],
                    long: f64,
                    wide: f64| {
            let ((fore, down), (out, hangs)) =
                (ahead.to_radians().sin_cos(), aside.to_radians().sin_cos());
            let points = spots.iter().map(|&[side, along, before]| {
                let (side, along) = (side * way * from, along * long);
                at + sight.at(
                    out * way * along + hangs * side,
                    -hangs * down * along + out * way * down * side + fore * before,
                    hangs * fore * along - out * way * fore * side + down * before,
                )
            });
            let joint = round_about(at, wide);
            hull(&points.chain(joint).collect::<Vec<_>>())
        };
        for (i, way) in WAYS.into_iter().enumerate() {
            let [forward, bent, _] = self.legs[i];
            let [thigh, calf] = self.aside[0][i];
            let at = sight.at(DRAWN_HIPS * way, 0.0, 0.0);
            // The leg they stand on is at the left of the drawing.
            let way_from = [way, -1.0];
            let knee = at + toward(sight, forward, thigh, way) * THIGH;
            limbs.legs[i][0] = bone(&rig.leg[0], at, [forward, thigh], way_from, THIGH, 0.0);
            limbs.legs[i][1] = bone(
                &rig.leg[1],
                knee,
                [forward - bent, calf],
                way_from,
                CALF,
                KNEE,
            );
            // As they are in `limbs`.
            let [forward, bent] = self.arms[i];
            let forward = forward - self.lean * ALONG;
            let [upper, lower] = self.aside[1][i];
            let [upper, lower] = [upper + HANG[0], lower + HANG[1]];
            // As far as the arm is over their head it's drawn as the raised one.
            let raised = eased((upper.abs() - 90.0) / 80.0);
            let shoulder = limbs.shoulders[i];
            let elbow = shoulder + toward(sight, forward, upper, way) * UPPER_ARM;
            let wrist = elbow + toward(sight, forward + bent, lower, way) * FOREARM;
            let joints = [
                (shoulder, [forward, upper], UPPER_ARM, ROUND),
                (elbow, [forward + bent, lower], FOREARM, ELBOW),
                (wrist, [forward + bent, lower], HAND_DRAWN, WRIST),
            ];
            for (k, (at, angles, long, wide)) in joints.into_iter().enumerate() {
                let [hangs, up] = [0, 1].map(|drawn| {
                    let from = [-1.0, 1.0][drawn];
                    bone(&rig.arm[drawn][k], at, angles, [way, from], long, wide)
                });
                limbs.arms[i][k] = between(&hangs, &up, raised);
            }
        }
    }

    /// Its limbs as they're seen from anywhere, with its feet on the floor as [`Self::layers`]
    /// has it. Looked at from its front it's turned by nothing.
    pub(crate) fn limbs(
        &self,
        sight: Sight,
        in_air: f64,
        rest: Option<(Rest, f64)>,
        build: &Build,
    ) -> Limbs {
        // Who lies is turned in the drawing where they're seen right from their side.
        let lies = rest.filter(|(r, _)| r.how == How::Lies);
        let lies = lies.map_or(0.0, |(_, part)| 90.0 * part);
        let (room, across) = (sight, -sight.turn().to_radians().sin());
        let is_beside = sight.is_level() && across.abs() > 0.99;
        let sight = if lies == 0.0 || is_beside {
            sight
        } else {
            sight.tipped(lies)
        };
        // What's so far forward, up and to their left, as it's seen.
        let seen = |ahead: f64, up: f64, left: f64| sight.at(left, up, ahead);
        let toward = |ahead: f64, aside: f64, way: f64| toward(sight, ahead, aside, way);
        let turn = sight.turn().to_radians();
        let (side, front) = (-turn.sin(), turn.cos());
        let around = |at: Pt, tilt: f64, [up, back, ahead, wide]: [f64; 4]| {
            let (sin, cos) = tilt.to_radians().sin_cos();
            (0..12).map(move |i| {
                let (across, along) = (f64::from(i) * std::f64::consts::TAU / 12.0).sin_cos();
                let along = (ahead + back) / 2.0 + (ahead - back) / 2.0 * along;
                at + seen(
                    sin * up + cos * along,
                    cos * up - sin * along,
                    wide * across,
                )
            })
        };
        let piece = |at: Pt, tilt: f64, slices: &[[f64; 4]]| {
            let points: Vec<Pt> = slices.iter().flat_map(|s| around(at, tilt, *s)).collect();
            hull(&points)
        };
        // Rounder in the middle than above and below it.
        let round = |[up, back, ahead, wide]: [f64; 4]| {
            let (sides, ahead_by, back_by) = if up < 0.06 {
                (build.hips, mix(1.0, build.waist, 0.9), build.hips)
            } else if up < 0.2 {
                let by = mix(1.0, build.waist, 1.5);
                (build.waist, by, mix(1.0, build.waist, 0.3))
            } else {
                let by = mix(1.0, build.waist, 0.5);
                (build.shoulders, by, mix(1.0, build.waist, 0.15))
            };
            [up, back * back_by, ahead * ahead_by, wide * sides]
        };
        let thick = |wide: [f64; 3]| wide.map(|w| w * build.limbs);
        let hip = pt(0.0, 0.0);
        // Who sits lifts their toes with the heel on the floor.
        let sits = rest.filter(|(r, _)| matches!(r.how, How::Sits | How::SitsFront));
        let sits = sits.map_or(0.0, |(_, part)| part);
        let legs = [0, 1].map(|i| self.leg(i, sight, sits, build));
        let grown = |slices: [[f64; 4]; 4]| {
            let mut slices = slices.map(|[up, back, ahead, wide]| {
                let by = if up > 0.2 { self.breath } else { 0.0 };
                round([up + by, back, ahead + by, wide])
            });
            slices[1][2] += BREAST * build.breast;
            slices
        };
        let spine = toward(180.0 - self.lean, 0.0, 1.0);
        let neck = hip + spine * (SPINE + self.breath);
        let tilt = (self.lean + self.nod) * 0.6;
        let head_up = toward(180.0 - tilt, 0.0, 1.0);
        let base = neck + head_up * 0.022;
        let throat = [0.05, 0.047].map(|w| w * (1.0 + 0.35 * build.wedge));
        let throat = limb(neck - spine * 0.02, base + head_up * 0.02, throat);
        let wide = if *build == DRAWN {
            DRAWN_SHOULDERS
        } else {
            SHOULDERS * build.shoulders
        };
        let shoulder =
            |i: usize| hip + spine * (SHOULDER + self.breath) + seen(0.0, 0.0, wide * WAYS[i]);
        let arms = [0, 1].map(|i| {
            let ([forward, bent], [upper, lower]) = (self.arms[i], self.aside[1][i]);
            let forward = forward - self.lean * ALONG;
            let [upper, lower] = [upper + HANG[0] * build.waist, lower + HANG[1]];
            let shoulder = shoulder(i);
            let elbow = shoulder + toward(forward, upper, WAYS[i]) * UPPER_ARM;
            let along = toward(forward + bent, lower, WAYS[i]);
            let wrist = elbow + along * FOREARM;
            let long = mix(0.05, 0.075, front.abs());
            vec![
                swelling(shoulder, elbow, thick([ROUND, 0.066, 0.044])),
                swelling(elbow, wrist, thick([0.044, 0.05, 0.03])),
                hand(
                    wrist,
                    wrist + along * long,
                    mix(0.036, 0.062, front.abs()) * build.limbs.sqrt(),
                ),
            ]
        });
        // Looked down on, what's lowest in the drawing is only the nearest.
        let level = [0, 1].map(|i| self.leg(i, Sight::level(sight.turn()), sits, build));
        let lowest = level.iter().flatten().flatten();
        let lowest = lowest.map(|p| p.y).fold(0.0, f64::min);
        let mut lift = mix(-lowest, HIP, in_air);
        let lies = if is_beside { lies * side.signum() } else { 0.0 };
        if let Some((rest, part)) = rest {
            lift = mix(lift, rest.up, part);
            if matches!(rest.how, How::Sits | How::SitsFront) {
                // The feet never go into the floor.
                lift = lift.max(-lowest);
            }
        }
        // With their face, as those have it who stand.
        let skull: Vec<Pt> = (0..HEAD.len())
            .flat_map(|i| {
                let [up, _, _, wide] = HEAD[i].map(|v| v * build.head());
                let wide = wide * (1.0 + WEDGE[i] * build.wedge + ROUND_HEAD[i] * build.round);
                let (sin, cos) = tilt.to_radians().sin_cos();
                (0..12).map(move |k| {
                    let (across, along) = (f64::from(k) * std::f64::consts::TAU / 12.0).sin_cos();
                    let [ahead, lower] = build.face.at(i, along).map(|v| v * wide);
                    let up = up - lower;
                    base + seen(
                        sin * up + cos * ahead,
                        cos * up - sin * ahead,
                        wide * across,
                    )
                })
            })
            .collect();
        // The shoulders are a part of it, so that it goes over into the arms without a notch.
        let mut chest = piece(hip, self.lean, &grown(CHEST));
        chest.extend(
            [0, 1]
                .into_iter()
                .flat_map(|i| round_about(shoulder(i), ROUND * build.limbs)),
        );
        let chest = hull(&chest);
        let mut limbs = Limbs {
            trunk: vec![piece(hip, self.lean, &PELVIS.map(round)), chest, throat],
            head: vec![hull(&skull)],
            legs,
            arms,
            shoulders: [0, 1].map(shoulder),
            thick: build.limbs,
        };
        if *build == DRAWN {
            self.shape_as_drawn(&mut limbs, sight, neck);
        }
        if build.long_hair > 0.02 {
            // Out of the head, as far as it's grown.
            let hair: [[f64; 4]; 4] = std::array::from_fn(|i| {
                std::array::from_fn(|k| {
                    // As thick on a large head as on a small one.
                    HEAD[i][k] * build.head() + (LONG_HAIR[i][k] - HEAD[i][k]) * build.long_hair
                })
            });
            limbs.head.push(piece(base, tilt, &hair));
        }
        if build.bun > 0.02 {
            let r = BUN * build.bun;
            let up = 0.118 * build.head();
            let slices = [-1.0, -0.4, 0.4, 1.0].map(|at: f64| {
                let wide = r * (1.0 - at * at * 0.8).sqrt();
                [up + r * at, -0.034 - wide, -0.034 + wide, wide]
            });
            limbs.head.push(piece(base, tilt, &slices));
        }
        if build.tails > 0.02 {
            for way in [WAYS[1], WAYS[0]] {
                let at = |up: f64, back: f64, left: f64| {
                    let k = build.head();
                    base + head_up * (up * k) + seen(-back * k, 0.0, left * way * k)
                };
                let root = at(0.08, 0.034, 0.044);
                let tip = root.lerp(at(0.0, 0.086, 0.088), build.tails);
                limbs.head.push(swelling(
                    root,
                    tip,
                    [0.02, 0.062, 0.02].map(|w| w * build.head()),
                ));
            }
        }
        let lift = room.at(0.0, lift, 0.0);
        let placed = |p: Pt| p.turned(lies, hip) + lift;
        let Limbs {
            trunk,
            head,
            legs,
            arms,
            shoulders,
            ..
        } = &mut limbs;
        let parts = [trunk, head].into_iter().chain(legs).chain(arms);
        for p in parts.flatten().flatten().chain(shoulders) {
            *p = placed(*p);
        }
        limbs
    }

    /// The brush in the hand of who paints. `side` is 1 if they look to the right.
    fn brush(&self, side: f64) -> Vec<Vec<Pt>> {
        let toward = |angle: f64| {
            let (sin, cos) = angle.to_radians().sin_cos();
            pt(sin, -cos)
        };
        let [forward, bent] = self.arms[1];
        let forward = forward - self.lean * ALONG;
        let elbow = shoulder(self.lean) + toward(forward) * UPPER_ARM;
        let along = toward(forward + bent);
        let aside = pt(-along.y, along.x) * 0.007;
        let at = |far: f64| elbow + along * (FOREARM + HAND + far);
        let (end, tip) = (at(BRUSH - HAIRS), at(BRUSH));
        let mut lines = vec![
            vec![at(-0.01), end],
            vec![end - aside, tip, end + aside, end - aside],
        ];
        for p in lines.iter_mut().flatten() {
            p.x *= side;
        }
        lines
    }

    /// Resting on something, at a part of a turn of the pedals.
    fn resting(rest: Rest, turn: f64) -> Self {
        // The ankles of someone with their feet on the floor, as far as they reach.
        let floor = (0.038 - rest.up).min(-0.09);
        let sits = |x: f64, y: f64| {
            let [hip, knee] = reach(pt(x, y));
            [hip, knee, 0.0]
        };
        let (lean, legs) = (-6.0, [sits(0.25, floor), sits(0.29, floor)]);
        // Each hand is on its thigh, shortly before the knee.
        let on_leg = |i: usize, far: f64| {
            let (sin, cos) = f64::to_radians(legs[i][0]).sin_cos();
            let hand = pt(sin, -cos) * (THIGH * far) + pt(cos, sin) * ABOVE_LEG;
            stretch_leaning(hand + pt(0.0, HIP), lean, HAND)
        };
        let pose = Self {
            lean,
            nod: 5.0,
            legs,
            arms: [on_leg(0, 0.86), on_leg(1, 0.94)],
            ..STANDING
        };
        match rest.how {
            How::Sits => pose,
            How::SitsFront => Self {
                lean: -4.0,
                aside: [[[5.0, 0.0]; 2], [[12.0, -14.0]; 2]],
                ..pose
            },
            How::Drives => Self {
                lean: -14.0,
                nod: 12.0,
                arms: [[52.0, 24.0], [58.0, 22.0]],
                ..pose
            },
            How::Rides => {
                let pedal = |by: f64| {
                    let (sin, cos) = ((turn + by) * std::f64::consts::TAU).sin_cos();
                    let [hip, knee] = reach(rest.pedals + pt(sin, cos) * 0.092);
                    [hip, knee, -8.0 - 10.0 * cos]
                };
                let (lean, arms) = holding(rest.bar);
                Self {
                    lean,
                    nod: 6.0 - lean,
                    legs: [pedal(0.0), pedal(0.5)],
                    arms: [arms; 2],
                    ..STANDING
                }
            }
            How::Lies => Self {
                lean: 0.0,
                nod: 12.0,
                legs: [[2.0, 3.0, 0.0], [34.0, 62.0, 0.0]],
                arms: [[8.0, 30.0], [4.0, 20.0]],
                ..STANDING
            },
            How::Climbs => Self::climbing(turn, rest.sits),
        }
    }
}

/// How someone tall gets down to the level of who they talk with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stoop {
    Kneels,
    Leans,
}

/// How someone is on what they use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Sits,
    SitsFront,
    Drives,
    Rides,
    Lies,
    Climbs,
}

/// On what they use, in parts of their height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rest {
    pub how: How,
    /// The height of the hip above the floor.
    pub up: f64,
    /// Of a bicycle: where the pedals turn about, from the hip.
    pub pedals: Pt,
    /// And its handlebar, where it's held.
    pub bar: Pt,
    /// Of who climbs: how far they've sat down up there, from 0 to 1.
    pub sits: f64,
}

/// The pieces of someone this tall, in parts of that.
fn scaled(
    (mut drawn, mut hair): (Vec<Numbered>, Vec<Vec<Pt>>),
    tall: f64,
) -> (Vec<Numbered>, Vec<Vec<Pt>>) {
    let pieces = drawn.iter_mut().map(|(_, piece)| piece);
    for p in pieces.chain(&mut hair).flatten() {
        *p = *p * (1.0 / tall);
    }
    (drawn, hair)
}

/// The lines of someone this tall without those around the shoulder that's nearer, so that
/// its arm goes over into the body. Where a line is the outline of all the `pieces` it stays.
pub(crate) fn opened_at(
    lines: Vec<Vec<Pt>>,
    pieces: &[Vec<Vec<Pt>>],
    shoulder: Pt,
    tall: f64,
) -> Vec<Vec<Pt>> {
    opened(lines, pieces, shoulder, OPENING * tall)
}

/// `lines` without what's nearer than `r` to `middle` and inside of the `pieces`.
fn opened(lines: Vec<Vec<Pt>>, pieces: &[Vec<Vec<Pt>>], middle: Pt, r: f64) -> Vec<Vec<Pt>> {
    /// In how long steps a line is looked at, of `r`, and how far to both its sides.
    const STEP: f64 = 0.125;
    const BESIDE: f64 = 0.06;
    const SPECK: f64 = 0.3;
    let is_inside = |p: Pt| pieces.iter().flatten().any(|piece| is_in(piece, p));
    let mut left = Vec::with_capacity(lines.len());
    let mut segments = Vec::new();
    for line in lines {
        if line.iter().all(|p| p.dist(middle) > 4.0 * r) {
            left.push(line);
            continue;
        }
        for w in line.windows(2) {
            let along = w[1] - w[0];
            let long = along.len();
            if long <= 0.0 {
                continue;
            }
            let aside = pt(-along.y, along.x) * (BESIDE * r / long);
            let steps = (long / (STEP * r)).ceil().max(1.0);
            let mut from = None;
            for i in 0..steps as u32 {
                let [a, b] = [i, i + 1].map(|k| w[0].lerp(w[1], f64::from(k) / steps));
                let at = a.lerp(b, 0.5);
                let is_shown =
                    at.dist(middle) > r || !is_inside(at + aside) || !is_inside(at - aside);
                match (is_shown, from) {
                    (true, None) => from = Some(a),
                    (false, Some(start)) => {
                        segments.push([start, a]);
                        from = None;
                    }
                    _ => {}
                }
            }
            segments.extend(from.map(|start| [start, w[1]]));
        }
    }
    // What's left of a line just inside of where it goes over is a speck.
    let long = |line: &[Pt]| line.windows(2).map(|w| w[0].dist(w[1])).sum::<f64>();
    let rest = joined(segments).into_iter();
    left.extend(rest.filter(|line| long(line) > SPECK * r));
    left
}

/// How long ago the phone was taken out, as it's held: before it's put away it all goes back.
fn since_taken(read: Option<f64>) -> f64 {
    read.map_or(HELD, |since| since.min(SITS_WITH_IT - since))
}

/// How far who cycles leans forward to hold a handlebar, which is there from the hip, and how
/// both arms are for it: the shoulder forward, the elbow bent.
fn holding(bar: Pt) -> (f64, [f64; 2]) {
    // The bar is in the middle of the hand.
    let lower = FOREARM + 0.02;
    let from_shoulder = |lean: f64| {
        let (sin, cos) = lean.to_radians().sin_cos();
        bar - pt(sin, cos) * SHOULDER
    };
    // Further, until the arms are long enough.
    let leans = (0..=9).map(|i| 32.0 + 4.0 * f64::from(i));
    let lean = leans
        .clone()
        .find(|lean| from_shoulder(*lean).len() < (UPPER_ARM + lower) * 0.97)
        .unwrap_or(32.0);
    let to = from_shoulder(lean);
    let far = to
        .len()
        .clamp(UPPER_ARM - lower + 0.02, (UPPER_ARM + lower) * 0.999);
    let corner = |a: f64, b: f64, across: f64| {
        let cos = (a * a + b * b - across * across) / (2.0 * a * b);
        cos.clamp(-1.0, 1.0).acos().to_degrees()
    };
    let along = to.x.atan2(-to.y).to_degrees();
    let forward = along - corner(UPPER_ARM, far, lower);
    // The arms go along with some of the leaning by themselves.
    let arms = [
        forward + lean * ALONG,
        180.0 - corner(UPPER_ARM, lower, far),
    ];
    (lean, arms)
}

/// How far who paints leans forward for the tip of their brush to be there, from their feet,
/// and how the arm is for it, as [`holding`] has it.
fn stretch(tip: Pt, past_wrist: f64) -> (f64, [f64; 2]) {
    let lean = (0..=9).map(|i| 1.0 + 4.0 * f64::from(i));
    let is_near =
        |lean: &f64| (tip - shoulder(*lean)).len() < (UPPER_ARM + FOREARM + past_wrist) * 0.97;
    let lean = lean.clone().find(is_near).unwrap_or(37.0);
    (lean, stretch_leaning(tip, lean, past_wrist))
}

/// Where the shoulder of someone standing is, from their feet.
fn shoulder(lean: f64) -> Pt {
    let (sin, cos) = lean.to_radians().sin_cos();
    pt(sin * SHOULDER, HIP + cos * SHOULDER)
}

/// How the arm is then, leaning that far.
fn stretch_leaning(tip: Pt, lean: f64, past_wrist: f64) -> [f64; 2] {
    let lower = FOREARM + past_wrist;
    let to = tip - shoulder(lean);
    let far = to
        .len()
        .clamp(lower - UPPER_ARM + 0.02, (UPPER_ARM + lower) * 0.999);
    let corner = |a: f64, b: f64, across: f64| {
        let cos = (a * a + b * b - across * across) / (2.0 * a * b);
        cos.clamp(-1.0, 1.0).acos().to_degrees()
    };
    let along = to.x.atan2(-to.y).to_degrees();
    [
        along - corner(UPPER_ARM, far, lower) + lean * ALONG,
        180.0 - corner(UPPER_ARM, lower, far),
    ]
}

/// The hip forward and the knee bent for a leg from the hip to an ankle.
fn reach(ankle: Pt) -> [f64; 2] {
    let far = ankle.len().clamp(CALF * 0.2, (THIGH + CALF) * 0.999);
    let corner = |a: f64, b: f64, across: f64| {
        let cos = (a * a + b * b - across * across) / (2.0 * a * b);
        cos.clamp(-1.0, 1.0).acos().to_degrees()
    };
    let to = ankle.x.atan2(-ankle.y).to_degrees();
    [
        to + corner(THIGH, far, CALF),
        180.0 - corner(THIGH, CALF, far),
    ]
}

/// A word that's heard, to be written over the drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Said {
    pub text: &'static str,
    /// The middle of the line it stands on.
    pub at: Pt,
    /// How high a tall letter is.
    pub size: f64,
}

/// A word on its way up from whoever says it. All of them go the same way, whoever that is:
/// they come quickly, rise ever slower, and shrink all the while until they're gone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rising {
    pub text: &'static str,
    /// Where it comes from, in parts of their height as they're drawn.
    pub from: Pt,
    /// How far it's on its way, from 0 to 1.
    pub part: f64,
    /// How far to a side, and how much higher than usual it starts, millimetres.
    pub aside: f64,
    pub over: f64,
    /// How large it is, of the usual.
    pub much: f64,
}

impl Rising {
    /// How high the letters are at most, how far over the head they start, and how far they
    /// rise from there, millimetres.
    const HIGH: f64 = 85.0;
    const OVER: f64 = 60.0;
    const RISES: f64 = 330.0;

    /// The word as it is now. `place` tells where a part of the one who says it is.
    pub fn said(&self, place: impl Fn(Pt) -> Pt) -> Option<Said> {
        /// The part of the way in which it comes.
        const COMES: f64 = 0.1;
        let left = 1.0 - self.part;
        if self.part < 0.0 || left <= 0.0 {
            return None;
        }
        let size = Self::HIGH * eased(self.part / COMES) * left.sqrt() * self.much;
        let up = Self::OVER + self.over + Self::RISES * (1.0 - left * left);
        (size > 1.0).then(|| Said {
            text: self.text,
            at: place(self.from) + pt(self.aside, -up),
            size,
        })
    }
}

/// The letters that rise from someone who's slept so many seconds, with their head there.
fn sleeping(seconds: f64, head: Pt) -> Vec<Rising> {
    const EVERY: f64 = 1.1;
    const RISES: f64 = 3.3;
    let letters = (0..3).filter_map(|i| {
        let since = seconds - f64::from(i) * EVERY;
        (since >= 0.0).then(|| Rising {
            text: "Z",
            from: head,
            part: since.rem_euclid(RISES) / RISES,
            aside: 0.0,
            over: 0.0,
            much: 1.0,
        })
    });
    letters.collect()
}

/// What's driven, as its horn or bell sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Horn {
    Car,
    Bicycle,
}

/// How long a child's sob takes, seconds, and how long one cries before it does so again.
const SOBS: f64 = 0.55;
const CRIES: f64 = 2.2;

/// How far to either side two words go that come one after the other, millimetres.
const ASIDE: f64 = 90.0;

/// A word that's said twice, so many seconds after `since`, first to the left.
fn twice(text: &'static str, since: f64, starts: [f64; 2], head: Pt) -> [Rising; 2] {
    let word = |from: f64, aside: f64| Rising {
        text,
        from: head,
        part: (since - from) / HEARD,
        aside,
        over: 0.0,
        much: 1.0,
    };
    [word(starts[0], -ASIDE), word(starts[1], ASIDE)]
}

/// When a horn is seen to sound, seconds, and how long that's seen in all.
const HONKED: [f64; 2] = [0.0, 0.2];
const HONKS: f64 = HONKED[1] + HEARD;

/// What a horn says: twice, one after the other.
fn honking(horn: Horn, since: f64, head: Pt) -> [Rising; 2] {
    let (text, over) = match horn {
        // Above the car's roof.
        Horn::Car => ("HONK", 150.0),
        Horn::Bicycle => ("RING", 0.0),
    };
    twice(text, since, HONKED, head).map(|word| Rising { over, ..word })
}

/// What the figure does at one moment.
#[derive(Debug, Clone, Copy, Default)]
pub struct Doing {
    /// How far it went since the last moment, parts of its height.
    pub gone: f64,
    pub is_moving: bool,
    pub is_running: bool,
    pub is_crouched: bool,
    pub is_grounded: bool,
    pub looks_left: bool,
    /// Upwards, metres a second.
    pub rising: f64,
    /// What they're on.
    pub rest: Option<Rest>,
    /// They carry something before them, or push what's in the way.
    pub is_carrying: bool,
    pub is_pushing: bool,
}

/// How many pieces the legs and arms have together, which come last, and the pelvis, the
/// chest, the throat and the head before them.
const LIMBS: usize = 12;
const TRUNK: usize = 4;

/// The pieces of someone who looks at us, a part of the way to the person as it's drawn: those
/// of the drawing, each with the number of the one it's made of, and a bun or tails.
fn nearly_drawn(
    body: &[Vec<Pt>],
    (drawn, tied): (Vec<Numbered>, Vec<Vec<Pt>>),
    part: f64,
) -> Vec<Vec<Pt>> {
    /// All but there, what's lost in rounding would open the seams between the pieces.
    const MOST: f64 = 0.995;
    let part = part.min(MOST);
    // Hair, and then a bun or tails, come between the head and the legs.
    let more = body.len().saturating_sub(TRUNK + LIMBS);
    let loose = more.saturating_sub(tied.len());
    let mut pieces = Vec::with_capacity(drawn.len() + more);
    for (own, to) in drawn {
        let from = body.get(if own < TRUNK { own } else { own + more });
        pieces.extend(from.map(|from| between(from, &to, part)));
        if own == TRUNK - 1 {
            // The hair goes where the head does.
            let hair = body.iter().skip(TRUNK).take(loose);
            pieces.extend(hair.map(|from| between(from, &to, part)));
        }
    }
    let own = body.iter().skip(TRUNK + loose).take(more - loose);
    pieces.extend(own.zip(&tied).map(|(from, to)| between(from, to, part)));
    pieces
}

/// Someone's parts, the nearest last.
struct Layers {
    parts: Vec<Vec<Vec<Pt>>>,
    /// Which way they look, degrees.
    angle: f64,
    /// How they're on something, and how much.
    rest: Option<(Rest, f64)>,
    brush: Vec<Vec<Pt>>,
    /// The nearer arm's, if that's before the body.
    shoulder: Option<Pt>,
}

/// How someone holds themselves, which way they look, degrees, and how they're on something.
struct Joints {
    pose: Pose,
    angle: f64,
    rest: Option<(Rest, f64)>,
}

/// The figure over time: from one pose into the next, never at once.
#[derive(Debug, Clone, Copy)]
pub struct Body {
    /// Strides taken, as a part of the one they're in.
    stride: f64,
    still: f64,
    moves: f64,
    runs: f64,
    crouches: f64,
    in_air: f64,
    falls: f64,
    /// Since they landed, from 1 to 0.
    landed: f64,
    /// 1 to the right, -1 to the left.
    facing: f64,
    /// How far they turned to the front, from 0 to 1.
    front: f64,
    /// Seconds they stood to the front.
    rested: f64,
    /// Seconds since they began to wave.
    waved: f64,
    /// What they're on, or were last, and how much they are, from 0 to 1.
    rest: Option<Rest>,
    rests: f64,
    /// They're drawn the other way round, as in a mirror.
    is_mirrored: bool,
    carries: f64,
    pushes: f64,
    /// How much they talk with someone, from 0 to 1, for how many seconds, and whether they
    /// began.
    chats: f64,
    chat: Option<(f64, bool)>,
    is_chatting: bool,
    /// How far down to someone short they are, from 0 to 1, and how tall that one is, in parts
    /// of their height.
    stoops: f64,
    stoop: (f64, Stoop),
    is_stooping: bool,
    /// Seconds since they began to slap hands with someone, and to stroke a cat.
    greeted: f64,
    stroked: f64,
    /// Seconds since they began to bend down, and how low.
    bent: f64,
    low: f64,
    /// Seconds since they threw or kicked something, or pushed a door.
    threw: f64,
    kicked: f64,
    opened: f64,
    /// How long ago they took out their phone for a picture.
    snapped: f64,
    /// How far the head is tilted to who they talk with, and is to be, degrees.
    gaze: f64,
    gazes: f64,
    /// How long they've sat there with nothing else to do, seconds, and how much they have a
    /// phone before them, from 0 to 1.
    quiet: f64,
    scrolls: f64,
    /// How much they've nodded off where they sit, from 0 to 1.
    naps: f64,
    /// Where the tip of their brush is, ahead of their feet and up, while they paint or just
    /// did, how much they do, how long they have, seconds, and how far they lean for it. Without
    /// a brush it's the tip of their hand.
    has_brush: bool,
    tip: Pt,
    is_painting: bool,
    paints: f64,
    painted: f64,
    reaches: f64,
    /// What sounds, and since how many seconds.
    horn: Option<(Horn, f64)>,
    /// Seconds they've been on what they use.
    settled: f64,
    fear: Fear,
    /// It's a child, who cries when it's scared.
    pub(crate) is_child: bool,
    /// A number of theirs, and how often they came to rest: how they wait depends on both.
    own: u64,
    times: u64,
    /// How they're built.
    pub build: Build,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            stride: 0.0,
            still: HOLD,
            moves: 0.0,
            runs: 0.0,
            crouches: 0.0,
            in_air: 0.0,
            falls: 0.0,
            landed: 0.0,
            facing: 1.0,
            // As it's drawn.
            front: 1.0,
            rested: 0.0,
            waved: 0.0,
            rest: None,
            rests: 0.0,
            is_mirrored: false,
            carries: 0.0,
            pushes: 0.0,
            chats: 0.0,
            chat: None,
            is_chatting: false,
            stoops: 0.0,
            stoop: (1.0, Stoop::Leans),
            is_stooping: false,
            greeted: GREETS,
            stroked: STROKES,
            bent: BENDS,
            low: 0.0,
            threw: THROWS,
            kicked: KICKS,
            opened: OPENS,
            snapped: SNAPS,
            gaze: 0.0,
            gazes: 0.0,
            quiet: 0.0,
            scrolls: 0.0,
            naps: 0.0,
            has_brush: true,
            tip: Pt::default(),
            is_painting: false,
            paints: 0.0,
            painted: 0.0,
            reaches: 0.0,
            horn: None,
            settled: 0.0,
            fear: Fear::default(),
            is_child: false,
            own: 0,
            times: 0,
            build: DRAWN,
        }
    }
}

impl Body {
    pub fn new(is_mirrored: bool) -> Self {
        Self {
            is_mirrored,
            ..Self::default()
        }
    }

    /// Has them wait and do things in a way of their own, by a number of theirs.
    pub(crate) fn of(self, own: u64) -> Self {
        Self { own, ..self }
    }

    /// They're on something already.
    pub fn settle(&mut self, rest: Rest, looks_left: bool) {
        (self.rest, self.rests) = (Some(rest), 1.0);
        (self.front, self.still) = (0.0, 0.0);
        self.facing = if looks_left { -1.0 } else { 1.0 };
    }

    /// Turns to the front and waves.
    pub fn wave(&mut self) {
        self.waved = 0.0;
        self.face_us();
    }

    /// Has who sits take out their phone now, or nod off.
    pub(crate) fn begin_pastime(&mut self, naps: bool) {
        /// So many times it's one or the other at least once.
        const MOST: u64 = 200;
        let which = (0..MOST).find(|n| self.is_nap(*n) == naps).unwrap_or(0);
        self.quiet = QUIET + which as f64 * (SITS_WITH_IT + PAUSES);
    }

    /// Has them do that only for so many seconds more.
    pub(crate) fn end_pastime(&mut self, left: f64) {
        if let Some((_, since)) = self.pastime() {
            self.quiet += (SITS_WITH_IT - left - since).max(0.0);
        }
    }

    /// Slaps hands with someone before them.
    pub fn greet(&mut self) {
        self.greeted = 0.0;
        self.still = 0.0;
    }

    /// They talk with someone before them since so many seconds, as the first of the two or
    /// as the other; or not any more.
    pub fn chat(&mut self, chat: Option<(f64, bool)>) {
        self.chat = chat.or(self.chat.filter(|_| self.chats > 0.01));
        self.is_chatting = chat.is_some();
    }

    /// They get down to someone so tall, in parts of their height, or up again: on one knee,
    /// the next time leaning, and so on.
    pub(crate) fn stoop(&mut self, to: Option<f64>) {
        if let Some(level) = to {
            let how = match self.stoop.1 {
                now if self.is_stooping || self.stoops > 0.01 => now,
                Stoop::Leans => Stoop::Kneels,
                Stoop::Kneels => Stoop::Leans,
            };
            self.stoop = (level, how);
        }
        self.is_stooping = to.is_some();
    }

    /// How long they've been talking now, if it's their turn.
    fn talks(&self) -> Option<f64> {
        let (since, is_first) = self.chat?;
        let is_their_turn = (since / TALKS).rem_euclid(2.0) < 1.0;
        (is_their_turn == is_first).then(|| since.rem_euclid(TALKS))
    }

    /// Bends down to stroke an animal before them.
    pub fn stroke(&mut self) {
        self.stroked = 0.0;
        self.still = 0.0;
    }

    /// Bends down for something, to the floor if `low` is 1, and comes up again.
    pub fn bend(&mut self, low: f64) {
        self.bent = 0.0;
        self.low = low.clamp(0.0, 1.0);
        // It takes both hands.
        self.waved = front::WAVE;
        self.still = 0.0;
    }

    pub fn throw(&mut self) {
        self.threw = 0.0;
        self.still = 0.0;
    }

    /// Kicks something, unless they still do.
    pub fn kick(&mut self) -> bool {
        let is_free = self.kicked >= KICKS;
        if is_free {
            self.kicked = 0.0;
        }
        is_free
    }

    /// Takes a picture of what's before them.
    pub fn photograph(&mut self) {
        self.snapped = 0.0;
        self.still = 0.0;
    }

    /// Puts a hand to a door.
    pub fn open(&mut self) {
        self.opened = 0.0;
        self.still = 0.0;
    }

    /// They hold a brush to a canvas there, in parts of their height ahead of their feet and
    /// up; or not any more.
    pub fn paint(&mut self, tip: Option<Pt>) {
        self.is_painting = tip.is_some();
        self.has_brush |= tip.is_some();
        self.tip = tip.unwrap_or(self.tip);
    }

    /// They hold their hand there, as [`Self::paint`] has it; or not any more.
    pub fn touch(&mut self, tip: Option<Pt>) {
        self.is_painting = tip.is_some();
        if let Some(tip) = tip {
            self.has_brush = false;
            self.tip = tip;
        }
    }

    /// They look down to someone who's shorter, up to someone who's taller, or neither.
    pub(crate) fn look_at(&mut self, is_shorter: Option<bool>) {
        self.gazes = is_shorter.map_or(0.0, |is| if is { DOWN } else { UP });
    }

    /// Something terrible goes on, or it doesn't any more: while they've nothing to do they
    /// hold their arms before them, look about and tremble.
    pub(crate) fn scare(&mut self, is_on: bool, own: u64) {
        self.fear.set(is_on, own);
    }

    /// Whether their hands are free and they go nowhere.
    fn has_nothing_to_do(&self, doing: &Doing) -> bool {
        let is_at_rest = doing
            .rest
            .is_none_or(|r| matches!(r.how, How::Sits | How::SitsFront | How::Lies));
        let has_done = self.threw >= THROWS && self.kicked >= KICKS && self.opened >= OPENS;
        is_at_rest
            && has_done
            && doing.is_grounded
            && !(doing.is_moving || doing.is_crouched || doing.is_carrying || doing.is_pushing)
            && !(self.is_busy() || self.is_waving() || self.is_painting)
    }

    /// What they do of their quiet pastimes now, by its number, and for how long, seconds.
    fn pastime(&self) -> Option<(u64, f64)> {
        let quiet = self.quiet - QUIET;
        let long = SITS_WITH_IT + PAUSES;
        let since = quiet.rem_euclid(long);
        (quiet > 0.0 && since < SITS_WITH_IT).then_some(((quiet / long) as u64, since))
    }

    fn is_nap(&self, which: u64) -> bool {
        hash(self.own ^ which << 40 ^ 3 << 56) < NAPS
    }

    /// How long they've had their phone, seconds, if they do.
    fn phone_since(&self) -> Option<f64> {
        let (which, since) = self.pastime()?;
        (!self.is_nap(which)).then_some(since)
    }

    /// How long they've been nodding off, seconds, if they do.
    fn nap(&self) -> Option<f64> {
        let (which, since) = self.pastime()?;
        self.is_nap(which).then_some(since)
    }

    /// How far ahead the hand reaches past the forearm.
    fn past_wrist(&self) -> f64 {
        HAND + if self.has_brush { BRUSH } else { 0.0 }
    }

    /// Lets the arm down that said hello.
    pub fn stop_waving(&mut self) {
        self.waved = front::WAVE;
    }

    /// Whether they wave.
    pub fn is_waving(&self) -> bool {
        self.waved < front::WAVE
    }

    /// Sounds the horn or bell of what they're on.
    pub fn honk(&mut self, horn: Horn) {
        self.horn = Some((horn, 0.0));
    }

    /// How much they walk or climb now, from 0 to 1.
    pub fn moves(&self) -> f64 {
        self.moves
    }

    /// Whether they're busy with that, and don't walk.
    pub fn is_busy(&self) -> bool {
        self.snapped < SNAPS || self.greeted < GREETS || self.stroked < STROKES || self.bent < BENDS
    }

    /// Turns to the front, without waiting first.
    pub fn face_us(&mut self) {
        self.still = self.still.max(HOLD);
    }

    /// How much they're on what they use, from 0 to 1.
    pub fn rests(&self) -> f64 {
        eased(self.rests)
    }

    /// Lets `dt` seconds pass.
    pub fn advance(&mut self, dt: f64, doing: Doing) {
        let to = |now: &mut f64, is: bool, rate: f64| {
            *now += (f64::from(u8::from(is)) - *now) * (1.0 - (-dt * rate).exp());
        };
        if doing.is_grounded && self.in_air > 0.5 && doing.rising <= 0.0 {
            self.landed = 1.0;
        }
        self.landed = (self.landed - dt / 0.35).max(0.0);
        to(&mut self.moves, doing.is_moving, 14.0);
        to(&mut self.runs, doing.is_running && doing.is_moving, 8.0);
        to(&mut self.crouches, doing.is_crouched, 14.0);
        to(&mut self.in_air, !doing.is_grounded, 20.0);
        to(&mut self.falls, doing.rising < 0.0, 9.0);
        let facing = if doing.looks_left { -1.0 } else { 1.0 };
        self.facing += (facing - self.facing) * (1.0 - (-dt * 18.0).exp());
        let far = mix(STRIDE, RUN_STRIDE, self.runs) * mix(1.0, SHORT, self.crouches);
        if doing.is_grounded {
            self.stride = (self.stride + doing.gone / far).rem_euclid(1.0);
        }
        self.still = if doing.is_moving || doing.is_crouched || !doing.is_grounded {
            0.0
        } else {
            self.still + dt
        };
        self.waved += dt;
        self.greeted += dt;
        self.stroked += dt;
        self.bent += dt;
        self.threw += dt;
        self.kicked += dt;
        self.opened += dt;
        self.snapped += dt;
        self.horn = self
            .horn
            .map(|(horn, since)| (horn, since + dt))
            .filter(|(_, since)| *since < HONKS);
        to(&mut self.carries, doing.is_carrying, 12.0);
        to(&mut self.pushes, doing.is_pushing, 9.0);
        to(&mut self.chats, self.is_chatting, 6.0);
        // Nobody walks on their knees.
        let is_down = self.is_stooping && !doing.is_moving && doing.is_grounded;
        to(
            &mut self.stoops,
            is_down,
            if doing.is_moving { 14.0 } else { 4.5 },
        );
        to(&mut self.paints, self.is_painting, 9.0);
        if self.is_painting {
            self.painted += dt;
            let leans = stretch(self.tip, self.past_wrist()).0;
            self.reaches += (leans - self.reaches) * (1.0 - (-dt * 6.0).exp());
        } else if self.paints < 0.01 {
            (self.painted, self.reaches) = (0.0, 0.0);
        }
        self.gaze += (self.gazes - self.gaze) * (1.0 - (-dt * 4.0).exp());
        let sits = doing
            .rest
            .is_some_and(|r| matches!(r.how, How::Sits | How::SitsFront));
        let is_free = self.has_nothing_to_do(&doing);
        self.fear.advance(dt, is_free);
        let is_scared = self.fear.is_on();
        let is_quiet =
            sits && self.rests >= 1.0 && !self.is_waving() && !self.is_chatting && !is_scared;
        if is_quiet {
            self.quiet += dt;
        } else if self.scrolls.max(self.naps) < 0.01 {
            self.quiet = 0.0;
        }
        let has_phone = is_quiet && self.phone_since().is_some();
        to(&mut self.scrolls, has_phone, 7.0);
        let is_asleep = is_quiet && self.nap().is_some();
        to(&mut self.naps, is_asleep, if is_asleep { 0.9 } else { 5.0 });
        if self.is_busy()
            || self.is_chatting
            || self.is_painting
            || doing.is_carrying
            || is_scared && is_free
        {
            // Turned to what they do.
            self.still = 0.0;
        }
        self.settled = if doing.rest.is_some() {
            self.settled + dt
        } else {
            0.0
        };
        if doing.rest.is_some() {
            self.rest = doing.rest;
            self.rests = (self.rests + dt / 0.5).min(1.0);
        } else {
            self.rests = (self.rests - dt / 0.4).max(0.0);
        }
        let is_free = self.rests == 0.0;
        if !is_free {
            self.still = 0.0;
        }
        if self.still < HOLD {
            self.front = (self.front - dt / FROM_FRONT).max(0.0);
        } else if self.front < 1.0 {
            if self.front == 0.0 {
                self.rested = 0.0;
                self.times += 1;
            }
            self.front = (self.front + dt / TO_FRONT).min(1.0);
        } else {
            self.rested += dt;
        }
    }

    /// The phone in the hand that's farther from us, in that pose, `up` being how high their
    /// hip is and `left` how far to their left that hand. It's as deep in the room as it's wide.
    fn phone(pose: &Pose, sight: Sight, up: f64, left: f64) -> Vec<Vec<Pt>> {
        /// How far it leans back from upright, degrees.
        const LEANS: f64 = 28.0;
        let front = sight.turn().to_radians().cos();
        let toward = |angle: f64| {
            let (sin, cos) = angle.to_radians().sin_cos();
            pt(sin, -cos)
        };
        let [forward, bent] = pose.arms[1];
        let forward = forward - pose.lean * ALONG;
        let elbow = shoulder(pose.lean) + toward(forward) * UPPER_ARM;
        let hand = elbow + toward(forward + bent) * (FOREARM + HAND * 0.6);
        let (sin, cos) = LEANS.to_radians().sin_cos();
        let [wide, high, thick] = PHONE;
        // So far up it, aside, and off it away from who looks at it.
        let part = |along: [f64; 2], aside: [f64; 2], off: [f64; 2]| {
            let mut corners = Vec::with_capacity(8);
            for along in along {
                for aside in aside {
                    for off in off {
                        let ahead = hand.x + along * sin + off * cos;
                        let y = hand.y + along * cos - off * sin;
                        corners.push(sight.at(aside + left, y + up - HIP, ahead));
                    }
                }
            }
            hull(&corners)
        };
        let half = wide / 2.0;
        let [bottom, top] = [-0.3 * high, 0.7 * high];
        let mut phone = vec![part([bottom, top], [-half, half], [0.0, thick])];
        if front.abs() > 0.4 {
            // Its lens, on its back.
            let lens = [top - 0.024, top - 0.008];
            phone.push(part(lens, [half - 0.022, half - 0.006], [thick; 2]));
        }
        phone
    }

    /// Its lines: x to the right of its middle, y up from its feet.
    pub fn lines(&self) -> Vec<Vec<Pt>> {
        let (mut lines, beside) = self.own_lines();
        lines.extend(beside);
        lines
    }

    /// The lines of itself, and those of what it has in its hand.
    pub(crate) fn own_lines(&self) -> (Vec<Vec<Pt>>, Vec<Vec<Pt>>) {
        let mirror = self.mirror();
        let Some(Layers {
            parts,
            brush,
            shoulder,
            ..
        }) = self.layers()
        else {
            return (self.facing_us(), Vec::new());
        };
        let mut lines = outline(&parts);
        if let Some(shoulder) = shoulder {
            lines = opened(lines, &parts, shoulder, OPENING * self.build.limbs);
        }
        let own = lines.len();
        lines.extend(brush);
        for p in lines.iter_mut().flatten() {
            p.x *= mirror;
        }
        let beside = lines.split_off(own);
        (lines, beside)
    }

    /// What it says, asleep too, or its horn does: above its head.
    pub(crate) fn says(&self) -> Vec<Rising> {
        let talks = self.talks().filter(|_| self.chats > 0.01);
        let sleeps = self.settled > SLEEPS && !self.fear.is_on();
        let cries = self.is_child && self.fear.much() > 0.01;
        let nap = self.nap().filter(|_| self.naps > 0.5);
        let snaps = self.snapped > SNAPPED[0] && self.snapped < SNAPPED[1];
        let is_silent = nap.is_none() && !snaps && !sleeps && !cries;
        if talks.is_none() && self.horn.is_none() && is_silent {
            return Vec::new();
        }
        let Some(Layers { angle, rest, .. }) = self.layers() else {
            return Vec::new();
        };
        let mut said = Vec::new();
        if let Some((rest, _)) = rest.filter(|(r, _)| r.how == How::Lies) {
            let side = angle.to_radians().sin().signum() * self.mirror();
            let head = pt(-0.4 * side, rest.up + 0.1);
            said.extend(sleeping(self.settled - SLEEPS, head));
        }
        let lines = self.lines();
        let points = lines.iter().flatten().copied();
        let Some(head) = points.max_by(|a, b| a.y.total_cmp(&b.y)) else {
            return said;
        };
        if let Some(since) = nap {
            said.extend(sleeping(since - NODS_OFF, head));
        }
        if snaps {
            said.push(Rising {
                text: "CLICK",
                from: head,
                part: (self.snapped - SNAPPED[0]) / (SNAPPED[1] - SNAPPED[0]),
                aside: 0.0,
                over: 0.0,
                much: 1.0,
            });
        }
        if let Some(since) = talks {
            let words = twice("BLAH", since, SAID, head);
            said.extend(words.map(|word| Rising {
                much: self.chats,
                ..word
            }));
        }
        if cries {
            // Twice in the time it takes to begin again.
            let since = self.fear.sobs(CRIES) * CRIES;
            let words = twice("WAH", since, [0.0, CRIES - HEARD], head);
            said.extend(words.map(|word| Rising {
                much: self.fear.much(),
                ..word
            }));
        }
        if let Some((horn, since)) = self.horn {
            said.extend(honking(horn, since, head));
        }
        said
    }

    /// Its parts for the shaders, each with how near its middle is and how thick it's at
    /// most to each side: first who's farthest.
    pub(crate) fn parts(&self) -> Vec<(Vec<Vec<Pt>>, [f64; 2])> {
        /// The far arm and leg, the body with the leg before it, and the near arm.
        const APART: [[f64; 2]; 4] = [[-0.13, 0.03], [-0.06, 0.05], [0.0, THICK[0]], [0.1, 0.03]];
        const HELD_OUT: [f64; 2] = [0.09, 0.01];
        let Some(Layers { mut parts, .. }) = self.layers() else {
            return vec![(self.pieces(), [0.0, THICK[1]])];
        };
        let mirror = self.mirror();
        for p in parts.iter_mut().flatten().flatten() {
            p.x *= mirror;
        }
        let places: &[[f64; 2]] = match parts.len() {
            1 => &APART[2..3],
            2 => &[APART[2], HELD_OUT],
            4 => &APART,
            _ => &[APART[0], APART[1], APART[2], HELD_OUT, APART[3]],
        };
        let mut parts: Vec<_> = parts.into_iter().zip(places.iter().copied()).collect();
        if let [(_, [_, deep])] = &mut *parts {
            *deep = mix(THICK[0], THICK[1], self.drawn());
        }
        parts
    }

    /// What it hides, in pieces without hollows, where its lines are.
    pub fn pieces(&self) -> Vec<Vec<Pt>> {
        let Some(Layers { parts, .. }) = self.layers() else {
            // The same pieces however they move: with a hand on the hip the outline crosses
            // itself.
            let (drawn, hair) = front::pieces(self.gesture(), &self.build);
            let mirror = self.mirror();
            let place = |p: &Pt| pt(p.x * mirror, p.y) * (1.0 / front::TALL);
            let pieces = drawn.iter().map(|(_, piece)| piece).chain(&hair);
            return pieces
                .map(|piece| hull(&piece.iter().map(place).collect::<Vec<_>>()))
                .filter(|piece| piece.len() > 2)
                .collect();
        };
        let mirror = self.mirror();
        let mut pieces: Vec<_> = parts.into_iter().flatten().collect();
        for p in pieces.iter_mut().flatten() {
            p.x *= mirror;
        }
        pieces
    }

    fn mirror(&self) -> f64 {
        if self.is_mirrored { -1.0 } else { 1.0 }
    }

    fn gesture(&self) -> Gesture {
        if self.waved < front::WAVE {
            Gesture::waving(self.waved)
        } else {
            Gesture::waiting(self.rested, self.own ^ self.times << 32)
        }
    }

    /// How they hold themselves while they're scared.
    fn frightened(&self) -> Pose {
        if self.is_child {
            Pose::crying(&self.fear)
        } else {
            Pose::scared(&self.fear)
        }
    }

    /// How far to each side they look then, degrees: a child less far.
    fn looks_about(&self) -> f64 {
        LOOKS_ABOUT[usize::from(self.is_child)]
    }

    /// How far they are the person as it's drawn, from 0 to 1.
    pub(crate) fn drawn(&self) -> f64 {
        eased((self.front - TURNED) / (1.0 - TURNED))
    }

    /// Its lines as it looks at us.
    fn facing_us(&self) -> Vec<Vec<Pt>> {
        let mirror = self.mirror();
        let mut lines = front::lines(self.gesture(), &self.build);
        for p in lines.iter_mut().flatten() {
            *p = pt(p.x * mirror, p.y) * (1.0 / front::TALL);
        }
        lines
    }

    /// Its parts, not mirrored yet, with the angle it looks at and how it's on something;
    /// `None` if it looks at us.
    fn layers(&self) -> Option<Layers> {
        if self.front >= 1.0 {
            return None;
        }
        let gesture = self.gesture();
        let Joints { pose, angle, rest } = self.joints(gesture);
        let part = self.rests();
        let is_in_hand = self.has_brush && self.painted > IN_HAND && self.paints > 0.3;
        let (mut parts, shoulder) = pose.layers(angle, self.in_air, rest, &self.build);
        if let ([body], true) = (&mut *parts, self.drawn() > 0.0) {
            let gesture = gesture.risen(eased(self.front));
            let to = front::pieces(gesture, &self.build);
            *body = nearly_drawn(body, scaled(to, front::TALL), self.drawn());
        }
        if self.shows_phone(part) {
            // Behind the arm that's nearer to us.
            let last = parts.len() - usize::from(parts.len() > 1);
            let up = rest.map_or(HIP, |(rest, _)| rest.up);
            parts.insert(last, Self::phone(&pose, Sight::level(-angle), up, 0.0));
        }
        Some(Layers {
            parts,
            angle,
            rest,
            shoulder,
            brush: if is_in_hand {
                pose.brush(angle.to_radians().sin())
            } else {
                Vec::new()
            },
        })
    }

    /// Whether they have their phone in their hand, resting by a part.
    fn shows_phone(&self, part: f64) -> bool {
        let since = since_taken(self.phone_since());
        let is_seated = self.scrolls > 0.3 && since > TAKEN && part >= 1.0;
        let is_snapping = self.snapped > 0.35 && self.snapped < SNAPS - 0.35 && part == 0.0;
        is_seated || is_snapping
    }

    /// As they're seen from elsewhere than where they move across: `to` has the look at them,
    /// of how far they're turned for who sees them move. In parts of their height, up from
    /// their feet, with how near each part is.
    pub(crate) fn seen_from(&self, to: impl Fn(f64) -> Sight) -> Still {
        let Joints {
            mut pose,
            angle,
            rest,
        } = self.joints(self.gesture());
        if self.is_mirrored {
            // Their right is their left then.
            pose.legs.swap(0, 1);
            pose.arms.swap(0, 1);
            pose.aside[0].swap(0, 1);
            pose.aside[1].swap(0, 1);
        }
        let sight = to(-angle * self.mirror());
        let limbs = pose.limbs(sight, self.in_air, rest, &self.build);
        let mut still = still::assembled(limbs, sight, 1.0);
        if self.shows_phone(self.rests()) {
            let up = rest.map_or(HIP, |(rest, _)| rest.up);
            if self.is_mirrored {
                pose.arms.swap(0, 1);
            }
            let off = SHOULDERS * self.build.shoulders * WAYS[1] * self.mirror();
            let phone = Self::phone(&pose, sight, up, off);
            still.add_beside(phone, sight.see(0.0, 0.0, 0.2).1);
        }
        still
    }

    /// How they hold themselves, not mirrored yet, with the angle they look at and how
    /// they're on something.
    fn joints(&self, gesture: Gesture) -> Joints {
        let mirror = self.mirror();
        let walking = Pose::walking(self.stride, self.runs);
        let mut pose = Pose::standing(self.still).mixed(walking, self.moves);
        let low = Pose::crouching(self.stride, self.moves);
        pose = pose.mixed(low, self.crouches);
        if self.stoops > 0.001 {
            let (level, how) = self.stoop;
            pose = pose.mixed(Pose::stooping(level, how), self.stoops);
        }
        let strokes = during(self.stroked, 0.0, 0.35, STROKES - 0.35, STROKES);
        if strokes > 0.0 {
            let mut bends = Pose::crouching(0.0, 0.0);
            // To and fro along its back.
            let along = 14.0 * (self.stroked * std::f64::consts::TAU * 1.8).sin();
            bends.arms[1] = [66.0 + along, 10.0];
            pose = pose.mixed(bends, strokes);
        }
        pose = pose.mixed(LANDED, during(1.0 - self.landed, 0.0, 0.25, 0.3, 1.0));
        let flying = RISING.mixed(FALLING, self.falls);
        pose = pose.mixed(flying, self.in_air);
        for i in 0..2 {
            for k in 0..2 {
                let arm = &mut pose.arms[i][k];
                *arm = mix(*arm, PUSHING[i][k], self.pushes);
                *arm = mix(*arm, CARRYING[i][k], self.carries);
            }
        }
        // With their hands full, or on something, one arm says hello.
        let hello = during(self.waved, 0.0, 0.3, front::WAVE - 0.4, front::WAVE);
        let hello = |pose: &mut Pose, much: f64| {
            let sways = 16.0 * (self.waved * std::f64::consts::TAU * 1.6).sin();
            let much = hello * much;
            pose.arms[1] = [
                mix(pose.arms[1][0], 142.0, much),
                mix(pose.arms[1][1], 24.0 + sways, much),
            ];
        };
        hello(&mut pose, self.carries);
        pose.lean += 9.0 * self.pushes - 4.0 * self.carries;
        if self.chats > 0.0 {
            // Who talks moves a hand along, and who listens nods.
            let time = self.chat.map_or(0.0, |(since, _)| since);
            if let Some(since) = self.talks() {
                let much = self.chats * during(since, 0.0, 0.3, TALKS - 0.5, TALKS);
                let waves = (time * std::f64::consts::TAU * 1.1).sin();
                pose.arms[1] = [
                    mix(pose.arms[1][0], 34.0 + 9.0 * waves, much),
                    mix(pose.arms[1][1], 62.0 + 20.0 * waves, much),
                ];
                pose.nod += 3.0 * waves * much;
            } else {
                let nods = (time * std::f64::consts::TAU * 0.9).sin().max(0.0);
                pose.nod += 9.0 * nods * self.chats;
            }
        }
        let greets = during(self.greeted, 0.0, 0.3, 0.45, GREETS);
        // The arm that's away from us, up and forward.
        pose.arms[1] = [
            mix(pose.arms[1][0], 128.0, greets),
            mix(pose.arms[1][1], 8.0, greets),
        ];
        let bends = during(self.bent, 0.0, GRASPS - 0.04, GRASPS + 0.06, BENDS);
        if bends > 0.0 {
            pose = pose.mixed(Pose::bending(self.low), bends);
        }
        // The arms come over the head and down, and the back goes along.
        let threw = eased(self.threw / 0.08) * (1.0 - eased((self.threw - 0.2) / (THROWS - 0.2)));
        let over = mix(150.0, 62.0, eased(self.threw / 0.28));
        for (arm, by) in pose.arms.iter_mut().zip([-6.0, 6.0]) {
            *arm = [mix(arm[0], over + by, threw), mix(arm[1], 12.0, threw)];
        }
        pose.lean += 12.0 * threw;
        let kicks = during(self.kicked, 0.0, 0.12, 0.2, KICKS);
        pose.legs[0] = std::array::from_fn(|i| mix(pose.legs[0][i], [62.0, 8.0, 6.0][i], kicks));
        pose.lean -= 10.0 * kicks;
        let opens = during(self.opened, 0.0, 0.18, 0.35, OPENS);
        pose.arms[1] = [
            mix(pose.arms[1][0], 76.0, opens),
            mix(pose.arms[1][1], 6.0, opens),
        ];
        // Up before their eyes, and back into the pocket.
        let snaps = during(self.snapped, 0.0, 0.7, SNAPS - 0.7, SNAPS);
        pose.arms[1] = [
            mix(pose.arms[1][0], 58.0, snaps),
            mix(pose.arms[1][1], 44.0, snaps),
        ];
        pose.nod += 5.0 * snaps;
        if self.paints > 0.001 {
            // From the pocket behind them up to the canvas.
            let up = eased((self.painted - IN_HAND) / (TAKES_OUT - IN_HAND));
            let [forward, bent] = stretch_leaning(self.tip, self.reaches, self.past_wrist());
            let (forward, bent, up) = if self.has_brush {
                (mix(-38.0, forward, up), mix(52.0, bent, up), up)
            } else {
                (forward, bent, 1.0)
            };
            pose.lean = mix(pose.lean, self.reaches * up, self.paints);
            pose.nod = mix(pose.nod, -0.4 * self.reaches * up, self.paints);
            pose.arms[1] = [
                mix(pose.arms[1][0], forward, self.paints),
                mix(pose.arms[1][1], bent, self.paints),
            ];
        }
        let (fear, trembles) = (self.fear.much(), self.fear.trembles());
        if fear > 0.0 {
            pose = pose.mixed(self.frightened(), fear);
        }
        pose = pose.mixed(Pose::front(gesture), eased(self.front));
        let ahead = 90.0 * self.facing * mirror * (1.0 - eased(self.front / TURNED));
        let about = self.fear.looks() * mirror;
        let mut angle = mix(ahead, self.looks_about() * about, fear);
        let part = self.rests();
        let rest = self.rest.filter(|_| part > 0.0).map(|r| (r, part));
        if let Some((rest, part)) = rest {
            let mut rests = Pose::resting(rest, self.stride);
            // Not all at the same time, nor to the same side.
            let apart = 13.0 * hash(self.own);
            let nods = if hash(self.own ^ 1 << 50) < 0.5 {
                9.0
            } else {
                -7.0
            };
            // They breathe there too, and look about.
            let breath = (self.settled * std::f64::consts::TAU / 4.2).sin();
            rests.breath += 0.005 * breath;
            if rest.how != How::Lies {
                let at = (self.settled + apart).rem_euclid(9.0);
                rests.nod += 0.8 * breath - nods * during(at, 4.0, 4.6, 5.6, 6.4);
            }
            if matches!(rest.how, How::Sits | How::SitsFront) {
                // Now and then a foot taps.
                let at = (self.settled + apart).rem_euclid(13.0);
                let taps = (at * std::f64::consts::TAU * 2.2).sin().max(0.0);
                rests.legs[1][2] += 9.0 * taps * during(at, 8.0, 8.2, 10.4, 10.8);
            }
            if rest.how == How::Climbs {
                for (leg, by) in rests.legs.iter_mut().zip([0.0, 1.9]) {
                    leg[1] += 13.0 * rest.sits * (self.settled * 2.4 + by).sin();
                }
            }
            hello(
                &mut rests,
                if rest.how == How::Climbs {
                    rest.sits
                } else {
                    1.0
                },
            );
            if self.scrolls > 0.001 {
                // From beside them up before the chest, and a finger goes over it.
                let flicks = (self.settled / SCROLLS).rem_euclid(1.0);
                let flicks = 5.0 * during(flicks, 0.0, 0.12, 0.16, 0.4);
                let up = eased((since_taken(self.phone_since()) - TAKEN) / (HELD - TAKEN));
                rests.arms = [
                    [
                        mix(rests.arms[0][0], 27.0, self.scrolls * up),
                        mix(rests.arms[0][1], 76.0 + flicks, self.scrolls * up),
                    ],
                    [
                        mix(rests.arms[1][0], mix(-34.0, 33.0, up), self.scrolls),
                        mix(rests.arms[1][1], mix(48.0, 72.0, up), self.scrolls),
                    ],
                ];
                rests.nod += 17.0 * self.scrolls * up;
            }
            // The head sinks onto the chest.
            rests.nod += 34.0 * self.naps;
            rests.lean += 5.0 * self.naps;
            if fear > 0.0 {
                let covers = rests.mixed(self.frightened(), fear);
                (rests.arms, rests.aside[1]) = (covers.arms, covers.aside[1]);
                if rest.how != How::Lies && !self.is_child {
                    // Down as far as one gets there.
                    rests.lean += 26.0 * fear;
                }
                rests.nod += (8.0 + 3.0 * trembles) * fear;
            }
            pose = pose.mixed(rests, part);
            // What they're on doesn't turn with them.
            let on_it = match rest.how {
                How::SitsFront => LOOKS_ABOUT[2] * about * fear,
                _ => ahead,
            };
            angle = mix(angle, on_it, part);
        }
        pose.nod += self.gaze * (1.0 - eased(self.front));
        Joints { pose, angle, rest }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::BUILDS;
    use crate::geom::Bounds;

    fn width(lines: &[Vec<Pt>], from: f64) -> f64 {
        let x = lines.iter().flatten().filter(|p| p.y > from).map(|p| p.x);
        x.clone().fold(f64::MIN, f64::max) - x.fold(f64::MAX, f64::min)
    }

    #[test]
    fn who_taps_a_foot_moves_nothing_else() {
        let rest = Rest {
            how: How::Sits,
            up: 0.25,
            pedals: Pt::default(),
            bar: Pt::default(),
            sits: 0.0,
        };
        let mut pose = Pose::resting(rest, 0.0);
        let [still, tapping] = [0.0, 9.0].map(|toes| {
            pose.legs[1][2] = toes;
            pose.layers(90.0, 0.0, Some((rest, 1.0)), &DRAWN).0
        });
        let mut moved = 0;
        for (a, b) in still.iter().flatten().zip(tapping.iter().flatten()) {
            let far = a.iter().zip(b).map(|(a, b)| a.dist(*b));
            moved += usize::from(far.fold(0.0, f64::max) > 1e-9);
        }
        assert_eq!(moved, 1);
        let low = |parts: &[Vec<Vec<Pt>>]| {
            let points = parts.iter().flatten().flatten();
            points.map(|p| p.y).fold(f64::MAX, f64::min)
        };
        assert!((low(&still) - low(&tapping)).abs() < 1e-9);
    }

    #[test]
    fn who_sits_has_their_hands_on_their_legs() {
        for up in [0.2, 0.25, 0.3] {
            let rest = Rest {
                how: How::Sits,
                up,
                pedals: Pt::default(),
                bar: Pt::default(),
                sits: 0.0,
            };
            let pose = Pose::resting(rest, 0.0);
            let (parts, _) = pose.layers(90.0, 0.0, Some((rest, 1.0)), &DRAWN);
            let hand = Bounds::around(parts[3][2].iter().copied()).unwrap();
            let thigh = Bounds::around(parts[2][4].iter().copied()).unwrap();
            let gap = hand.min.y - thigh.max.y;
            assert!((-0.06..0.012).contains(&gap), "{up}: {gap}");
            assert!(hand.center().x > thigh.center().x && hand.max.x < thigh.max.x + 0.05);
        }
    }

    #[test]
    fn who_cycles_holds_the_handlebar() {
        // For someone tall, and someone short.
        for bar in [pt(0.26, -0.01), pt(0.32, 0.0), pt(0.36, 0.01)] {
            let (lean, [forward, bent]) = holding(bar);
            let toward = |angle: f64| pt(angle.to_radians().sin(), -angle.to_radians().cos());
            let forward = forward - lean * ALONG;
            let shoulder = toward(180.0 - lean) * SHOULDER;
            let hand = shoulder + toward(forward) * UPPER_ARM;
            let hand = hand + toward(forward + bent) * (FOREARM + 0.02);
            assert!(hand.dist(bar) < 0.002, "{hand:?} {bar:?}");
        }
    }

    #[test]
    fn the_brush_is_where_the_painting_is() {
        for tip in [pt(0.12, 0.5), pt(0.3, 0.85), pt(0.36, 0.5)] {
            let mut body = Body::default();
            for _ in 0..180 {
                body.paint(Some(tip));
                let stands = Doing {
                    is_grounded: true,
                    ..Doing::default()
                };
                body.advance(1.0 / 60.0, stands);
            }
            let brush = body.layers().unwrap().brush;
            let at = brush[1][1];
            assert!(at.dist(tip) < 0.012, "{tip:?} {at:?}");
        }
    }

    #[test]
    fn someone_crouching_has_their_weight_over_their_feet() {
        for (at, moves) in [(0.0, 0.0), (0.05, 1.0), (0.3, 1.0), (0.55, 1.0), (0.8, 1.0)] {
            let pose = Pose::crouching(at, moves);
            let along = |angle: f64| pt(angle.to_radians().sin(), -angle.to_radians().cos());
            let (mut weight, mut feet) = (0.0, Vec::new());
            for ([hip, knee, _], arm) in pose.legs.iter().zip(pose.arms) {
                let bend = along(*hip) * THIGH;
                let ankle = bend + along(hip - knee) * CALF;
                weight += 0.1 * bend.x / 2.0 + 0.06 * (bend.x + ankle.x) / 2.0;
                weight += 0.05 * (pose.lean.to_radians().sin() * 0.27 + along(arm[0]).x * 0.15);
                feet.push(ankle);
            }
            let lean = pose.lean.to_radians().sin();
            weight += 0.5 * lean * 0.17 + 0.08 * (lean * SPINE + 0.03);
            let lowest = feet.iter().map(|p| p.y).fold(0.0, f64::min);
            let on = feet.iter().filter(|p| p.y < lowest + 0.035);
            let (heel, toe) = on.fold((f64::MAX, f64::MIN), |(a, b), p| {
                (a.min(p.x - 0.033), b.max(p.x + 0.098))
            });
            assert!(
                (heel..toe).contains(&weight),
                "{at}: {weight} on {heel} to {toe}"
            );
        }
    }

    #[test]
    fn someone_tall_gets_down_to_a_child_and_up_again() {
        let stands = Doing {
            is_grounded: true,
            ..Doing::default()
        };
        for looks_left in [false, true] {
            let mut body = Body::default();
            for how in [Stoop::Kneels, Stoop::Leans, Stoop::Kneels] {
                let mut run = |to, seconds: f64| {
                    let mut high = 0.0;
                    for _ in 0..(seconds * 60.0) as u32 {
                        body.chat(Some((1.0, true)));
                        body.stoop(to);
                        body.advance(
                            1.0 / 60.0,
                            Doing {
                                looks_left,
                                ..stands
                            },
                        );
                        let parts = body.pieces();
                        let ys = parts.iter().flatten().map(|p| p.y);
                        let low = ys.clone().fold(f64::MAX, f64::min);
                        assert!(low.abs() < 0.01, "{how:?} {low}");
                        high = ys.fold(f64::MIN, f64::max);
                    }
                    high
                };
                let up = run(None, 2.0);
                let down = run(Some(0.66), 2.0);
                assert!((0.6..0.86).contains(&down), "{how:?} {down}");
                assert!((run(None, 3.0) - up).abs() < 0.02);
                assert_eq!(body.stoop.1, how);
            }
        }
    }

    #[test]
    fn the_head_is_never_flat_while_they_turn() {
        for angle in (-90..=90).step_by(5) {
            let lines = outline(&STANDING.layers(f64::from(angle), 0.0, None, &DRAWN).0);
            assert!(width(&lines, 0.9) > 0.085, "{angle}");
        }
    }

    #[test]
    fn who_walks_is_as_tall_as_the_person_is_drawn() {
        let mut body = Body::default();
        let walks = Doing {
            gone: 0.01,
            is_moving: true,
            is_grounded: true,
            ..Doing::default()
        };
        for step in 0..120 {
            body.advance(1.0 / 60.0, walks);
            let lines = body.lines();
            let high = lines.iter().flatten().map(|p| p.y).fold(0.0, f64::max);
            // The head comes down a little in a stride.
            assert!(step < 30 || (0.97..1.01).contains(&high), "{step}: {high}");
        }
    }

    #[test]
    fn everyone_stands_on_the_floor_as_tall_as_they_are() {
        for (i, build) in BUILDS.iter().enumerate() {
            let mut body = Body {
                build: *build,
                ..Body::default()
            };
            let stands = Doing {
                is_grounded: true,
                ..Doing::default()
            };
            // Past a wave, and turning to the front and side.
            for step in 0..600 {
                let doing = Doing {
                    is_moving: step < 90,
                    gone: if step < 90 { 0.01 } else { 0.0 },
                    ..stands
                };
                body.advance(1.0 / 60.0, doing);
                let lines = body.lines();
                let ys = lines.iter().flatten().map(|p| p.y);
                let low = ys.clone().fold(f64::MAX, f64::min);
                assert!(low.abs() < 0.03, "{i} at {step}: {low}");
                let high = ys.fold(f64::MIN, f64::max);
                assert!((0.93..1.35).contains(&high), "{i} at {step}: {high}");
                assert!(width(&lines, 0.9) > 0.08, "{i} at {step}");
            }
        }
    }

    #[test]
    fn nobody_changes_their_shape_at_once_when_they_stop() {
        /// How much of what's in a grid over them is in one and not in the other.
        fn differs(a: &[Vec<Pt>], b: &[Vec<Pt>]) -> usize {
            let is_in = |of: &[Vec<Pt>], p| of.iter().any(|h| crate::outline::is_in(h, p));
            let grid = (0..125 * 80).map(|i| pt(f64::from(i % 80) - 40.0, f64::from(i / 80)));
            let grid = grid.map(|p| p * 0.01 + pt(0.003, 0.004));
            grid.filter(|p| is_in(a, *p) != is_in(b, *p)).count()
        }
        for (i, build) in BUILDS.iter().enumerate() {
            let mut body = Body {
                build: *build,
                ..Body::default()
            };
            let mut before = Vec::new();
            for step in 0..260 {
                let is_moving = step < 60;
                body.advance(
                    1.0 / 60.0,
                    Doing {
                        gone: if is_moving { 0.01 } else { 0.0 },
                        is_moving,
                        is_grounded: true,
                        ..Doing::default()
                    },
                );
                let pieces = body.pieces();
                if step > 62 {
                    let off = differs(&before, &pieces);
                    // Turning round takes more than becoming the one that's drawn.
                    let most = if body.front > TURNED { 200 } else { 320 };
                    assert!(off < most, "{i} at {step}, {}: {off}", body.front);
                }
                before = pieces;
            }
            assert_eq!(body.front, 1.0);
        }
    }

    #[test]
    fn who_stops_looks_ahead_a_moment_and_then_to_the_front() {
        let mut body = Body::default();
        let walks = Doing {
            gone: 0.01,
            is_moving: true,
            is_grounded: true,
            ..Doing::default()
        };
        for _ in 0..60 {
            body.advance(1.0 / 60.0, walks);
        }
        assert_eq!(body.front, 0.0);
        let stands = Doing {
            is_grounded: true,
            ..Doing::default()
        };
        for _ in 0..60 {
            body.advance(1.0 / 60.0, stands);
        }
        assert_eq!(body.front, 0.0);
        for _ in 0..80 {
            body.advance(1.0 / 60.0, stands);
        }
        assert_eq!(body.front, 1.0);
    }

    #[test]
    fn whoever_turns_and_waits_has_no_holes_and_no_seams() {
        let mut body = Body::default();
        let walks = Doing {
            gone: 0.01,
            is_moving: true,
            is_grounded: true,
            ..Doing::default()
        };
        for _ in 0..60 {
            body.advance(1.0 / 60.0, walks);
        }
        let stands = Doing {
            is_grounded: true,
            ..Doing::default()
        };
        let long = |lines: &[Vec<Pt>]| -> f64 {
            let all = lines.iter().flat_map(|l| l.windows(2));
            all.map(|w| w[0].dist(w[1])).sum()
        };
        // How much of a grid is covered.
        let covers = |pieces: &[Vec<Pt>]| {
            let spots = (0..60).flat_map(|x| (0..110).map(move |y| (x, y)));
            let spots = spots.map(|(x, y)| pt(f64::from(x) - 30.0, f64::from(y)) * 0.0125);
            let is_covered = |p: &Pt| pieces.iter().any(|a| crate::outline::is_in(a, *p));
            spots.filter(is_covered).count() as f64
        };
        let mut had: Option<(f64, f64)> = None;
        for frame in 0..60 * 19 {
            body.advance(1.0 / 60.0, stands);
            // Every frame while they turn, and some after that.
            if body.front == 0.0 || body.front >= 1.0 && frame % 6 != 0 {
                continue;
            }
            let (lines, _) = body.own_lines();
            let now = (long(&lines), covers(&body.pieces()));
            if let Some(had) = had {
                let at = f64::from(frame) / 60.0;
                assert!((now.0 / had.0 - 1.0).abs() < 0.25, "{at}: {now:?} {had:?}");
                assert!((now.1 / had.1 - 1.0).abs() < 0.12, "{at}: {now:?} {had:?}");
            }
            had = Some(now);
        }
    }
}
