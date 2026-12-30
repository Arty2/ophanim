//! Cats and dogs from the side, and from the front while they turn round: a skeleton in the
//! room, seen from wherever they look. Standing still it's how the catalog draws them.
//!
//! Centimetres: ahead from their back end, up from the floor, and to their right side, which
//! is the near one while they look right. Angles are in degrees.

use crate::body::{eased, mix};
use crate::geom::{Bounds, Pt, pt};
use crate::grown::{Grown, ring};
use crate::model::Kind;
use crate::outline::{flowing, hull, is_in, limb, opened, softened};
use crate::sight::Sight;

/// The part of a step that a paw is on the floor.
const ON_FLOOR: f64 = 0.62;
/// How far on each leg is when they walk, in parts of a step: hind and front, near and far.
const GAIT: [[f64; 2]; 2] = [[0.0, 0.5], [0.72, 0.22]];
/// In how many pieces a tail bends.
const BENDS: u32 = 9;
/// In how many the back and the neck do.
const CURVES: u32 = 5;
/// How far the head is turned to who looks, of a quarter turn: both ears show.
const GLANCES: f64 = 0.38;

/// How far the snout hangs from the front, in parts of the skull's height.
const SNOUT: f64 = 0.7;

/// How round a cat's ears are at the tip: more, and they look folded.
const EAR_TIP: f64 = 1.3;
/// Half how wide a cat's chin is: a point makes a narrow face, and much more a square one.
const CHIN: f64 = 1.4;
/// How far before a corner of a cat's outline it begins to curve, centimetres: more, and its
/// legs lose their joints.
const SUPPLE: f64 = 3.0;
/// This near the middle of a paw, centimetres, its corners stay.
const PAW: f64 = 3.5;
/// A sitting cat's near hind leg from its pelvis: where its profile starts on the thigh, the
/// knee it goes up to, and the heel.
const HAUNCH_LINE: [Pt; 3] = [pt(-0.5, 5.5), pt(5.6, 8.0), pt(4.2, -2.4)];
/// That leg's paw, on from the heel: over its top, round the toes and back along the floor.
const HIND_PAW: [Pt; 8] = [
    pt(4.2, -2.4),
    pt(4.9, -3.6),
    pt(7.9, -3.7),
    pt(8.9, -4.4),
    pt(8.9, -5.6),
    pt(7.7, -6.2),
    pt(3.5, -6.2),
    pt(0.2, -6.3),
];
/// How high a sitting cat's front leg shows before its body.
const ELBOW: f64 = 17.0;
/// By this far into sitting down, a cat's hind paws are where they stay.
const UNDER: f64 = 0.3;
/// How far a sitting cat's haunch bulges out behind a line from its rump to its hock.
const HAUNCH_OUT: f64 = 1.2;
/// Where a standing cat's front legs meet, seen from the front, from its chest.
const CROTCH: [Pt; 2] = [pt(-1.1, -5.8), pt(1.3, -5.8)];
/// How far around the root of a standing cat's tail its back and rump run on into it: more,
/// and the tail grows thick there.
const HAUNCH: f64 = 6.0;
/// From the root of the tail to the crook between it and the back.
const CROOK: Pt = pt(0.5, 2.6);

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
    /// How far the back is arched.
    arch: f64,
    /// Which way the tail goes where it begins, in its middle and where it ends: 90 is up,
    /// 180 behind them.
    tail: [f64; 3],
}

/// How large their parts are.
#[derive(Debug, Clone, Copy)]
struct Beast {
    stands: Pose,
    sits: Pose,
    /// Lying with the head up, and with it on the paws.
    lies: [Pose; 2],
    /// Glad to be stroked.
    glad: Pose,
    /// Jumping: at which part of the time, from and to `stands`, and how high it jumps where
    /// it stands.
    leaps: [(f64, Pose); 5],
    hops: f64,
    /// Running, once round, each at its part of [`RUNS`], and how far that gets them.
    runs: [Pose; 6],
    stride: f64,
    /// Before another they can't stand, and how much more of that with each bark.
    angry: Pose,
    /// Scared: as low as it gets on its four paws, with the tail under it.
    scared: Pose,
    barks: Pt,
    /// How high they are, and how long their body is when it hangs from someone's hands.
    high: f64,
    trunk: f64,
    /// Around the pelvis and the chest.
    round: [f64; 2],
    /// The neck at the head.
    neck: f64,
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
    /// Angular, with the ears as its upper corners, and turned a little to its left of who
    /// looks, so that neither side is the other's mirror image: from its middle, seen from the side and
    /// from the front, the cheek, the middle of an ear's round tip, beside it, then the same
    /// on the other side, and the middle of the chin.
    Cat([[Pt; 7]; 2]),
    /// Around the skull; from its middle to the end of the muzzle, and how thick the face is
    /// at both.
    Dog {
        skull: Pt,
        muzzle: Pt,
        snout: [f64; 2],
    },
}

const CAT_STANDS: Pose = Pose {
    chest: pt(31.5, 23.5),
    pelvis: pt(12.5, 23.8),
    head: pt(41.0, 32.0),
    heels: [pt(8.6, 1.4), pt(33.0, 1.4)],
    apart: [7.0, -6.6],
    ankles: [pt(-2.2, 5.6), pt(-0.6, 3.0)],
    toes: [0.0, 0.0],
    arch: 0.6,
    tail: [150.0, 112.0, 70.0],
};

const CAT: Beast = Beast {
    stands: CAT_STANDS,
    // Only dogs lie down.
    lies: [CAT_STANDS; 2],
    // The back goes up under the hand, and the tail straight up.
    glad: Pose {
        chest: pt(30.5, 24.6),
        pelvis: pt(13.0, 25.4),
        head: pt(41.0, 33.4),
        arch: 3.4,
        tail: [112.0, 94.0, 66.0],
        ..CAT_STANDS
    },
    // All of it at once: low, off with the hind legs, long, and down on the front paws.
    leaps: [
        (
            0.22,
            Pose {
                chest: pt(31.0, 14.6),
                pelvis: pt(13.0, 15.4),
                head: pt(41.4, 24.6),
                arch: 1.6,
                tail: [176.0, 168.0, 150.0],
                ..CAT_STANDS
            },
        ),
        (
            TAKES_OFF,
            Pose {
                chest: pt(32.0, 31.0),
                pelvis: pt(18.0, 20.0),
                head: pt(39.6, 41.6),
                heels: [pt(7.0, 1.4), pt(40.0, 17.0)],
                apart: [2.0, -3.0],
                ankles: [pt(-1.6, 5.8), pt(-2.0, 2.6)],
                toes: [0.0, -40.0],
                arch: 0.2,
                tail: [206.0, 204.0, 192.0],
            },
        ),
        (
            0.5,
            Pose {
                chest: pt(33.0, 27.6),
                pelvis: pt(14.0, 25.4),
                head: pt(43.0, 34.0),
                heels: [pt(-3.6, 13.0), pt(47.6, 13.0)],
                apart: [3.0, -4.0],
                ankles: [pt(3.8, 4.4), pt(-2.2, 2.4)],
                toes: [-140.0, -30.0],
                arch: 0.0,
                tail: [182.0, 172.0, 156.0],
            },
        ),
        (
            LANDS,
            Pose {
                chest: pt(32.6, 20.6),
                pelvis: pt(15.4, 29.6),
                head: pt(43.0, 27.4),
                heels: [pt(17.4, 13.4), pt(36.0, 1.4)],
                apart: [3.0, -4.6],
                ankles: [pt(-2.4, 5.4), pt(-0.6, 3.0)],
                toes: [-34.0, 0.0],
                arch: 2.6,
                tail: [128.0, 102.0, 80.0],
            },
        ),
        (
            0.78,
            Pose {
                chest: pt(31.0, 16.6),
                pelvis: pt(13.4, 18.0),
                head: pt(41.0, 25.0),
                arch: 2.8,
                tail: [150.0, 122.0, 90.0],
                ..CAT_STANDS
            },
        ),
    ],
    hops: 13.0,
    sits: Pose {
        chest: pt(25.6, 25.7),
        pelvis: pt(15.5, 6.4),
        head: pt(32.0, 37.0),
        heels: [pt(20.0, 1.4), pt(28.0, 1.4)],
        apart: [0.0, 2.4],
        ankles: [pt(-4.0, 0.8), pt(-0.4, 3.0)],
        toes: [0.0, 0.0],
        arch: 6.5,
        tail: [186.0, 180.0, 158.0],
    },
    runs: [
        Pose {
            chest: pt(30.0, 23.0),
            pelvis: pt(14.0, 22.0),
            head: pt(40.0, 31.0),
            heels: [pt(24.0, 6.0), pt(24.0, 7.0)],
            apart: [3.0, -3.0],
            ankles: [pt(-2.6, 5.4), pt(-2.0, 3.0)],
            toes: [-20.0, -50.0],
            arch: 4.4,
            tail: [176.0, 170.0, 150.0],
        },
        Pose {
            chest: pt(31.0, 23.6),
            pelvis: pt(14.0, 20.6),
            head: pt(41.0, 31.6),
            heels: [pt(25.0, 1.4), pt(39.0, 9.0)],
            apart: [3.0, 4.0],
            ankles: [pt(-3.0, 5.0), pt(-2.0, 3.0)],
            toes: [0.0, -40.0],
            arch: 3.4,
            tail: [176.0, 170.0, 150.0],
        },
        Pose {
            chest: pt(34.0, 25.0),
            pelvis: pt(15.0, 20.6),
            head: pt(44.6, 32.0),
            heels: [pt(2.0, 2.4), pt(49.0, 14.0)],
            apart: [4.0, 3.0],
            ankles: [pt(-0.4, 6.0), pt(-3.0, 1.6)],
            toes: [-36.0, -16.0],
            arch: 0.2,
            tail: [176.0, 170.0, 150.0],
        },
        Pose {
            chest: pt(34.0, 24.0),
            pelvis: pt(15.0, 22.6),
            head: pt(45.0, 31.0),
            heels: [pt(-6.0, 9.0), pt(50.0, 8.0)],
            apart: [4.0, -4.0],
            ankles: [pt(3.0, 5.4), pt(-3.0, 1.8)],
            toes: [-120.0, -10.0],
            arch: -0.4,
            tail: [176.0, 170.0, 150.0],
        },
        Pose {
            chest: pt(32.6, 20.6),
            pelvis: pt(14.0, 24.4),
            head: pt(43.0, 28.6),
            heels: [pt(0.0, 14.0), pt(43.0, 1.4)],
            apart: [5.0, -5.0],
            ankles: [pt(1.6, 6.0), pt(-1.6, 2.8)],
            toes: [-100.0, 0.0],
            arch: 0.6,
            tail: [176.0, 170.0, 150.0],
        },
        Pose {
            chest: pt(31.0, 21.6),
            pelvis: pt(13.6, 24.4),
            head: pt(41.0, 29.6),
            heels: [pt(12.0, 10.0), pt(24.0, 2.4)],
            apart: [5.0, -4.0],
            ankles: [pt(-1.0, 6.0), pt(1.0, 3.0)],
            toes: [-50.0, -50.0],
            arch: 3.0,
            tail: [176.0, 170.0, 150.0],
        },
    ],
    stride: 95.0,
    // As high and as large as it gets, on the tips of its toes.
    angry: Pose {
        chest: pt(29.4, 25.4),
        pelvis: pt(14.6, 27.4),
        head: pt(39.4, 29.0),
        heels: [pt(12.4, 1.4), pt(30.4, 1.4)],
        apart: [5.4, -5.0],
        arch: 5.6,
        tail: [104.0, 92.0, 84.0],
        ..CAT_STANDS
    },
    scared: Pose {
        chest: pt(30.4, 13.6),
        pelvis: pt(14.0, 14.0),
        head: pt(39.0, 17.4),
        arch: 3.6,
        tail: [220.0, 280.0, 350.0],
        ..CAT_STANDS
    },
    barks: pt(0.0, 0.0),
    high: 46.0,
    trunk: 20.0,
    round: [5.2, 5.6],
    neck: 5.8,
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
            pt(-5.0, -2.4),
            pt(-4.3, 4.7),
            pt(-1.4, 3.0),
            pt(5.8, -3.1),
            pt(4.1, 4.5),
            pt(2.2, 3.0),
            pt(2.8, -7.8),
        ],
        [
            pt(-6.2, -2.3),
            pt(-4.6, 4.7),
            pt(-1.3, 3.0),
            pt(5.4, -1.7),
            pt(4.2, 4.4),
            pt(2.3, 3.0),
            pt(1.1, -7.5),
        ],
    ]),
};

const DOG_STANDS: Pose = Pose {
    chest: pt(53.0, 41.0),
    pelvis: pt(18.0, 42.0),
    head: pt(71.0, 59.5),
    heels: [pt(11.6, 2.0), pt(55.0, 2.0)],
    apart: [11.0, -10.0],
    ankles: [pt(-3.4, 10.5), pt(-1.0, 6.0)],
    toes: [0.0, 0.0],
    arch: 0.8,
    tail: [152.0, 128.0, 98.0],
};

/// The front paws before it, and the hind ones under it.
const DOG_LIES: Pose = Pose {
    chest: pt(50.0, 13.6),
    pelvis: pt(19.0, 10.0),
    head: pt(64.0, 34.0),
    heels: [pt(42.0, 2.0), pt(68.0, 2.0)],
    apart: [0.0, 4.0],
    ankles: [pt(-9.0, 1.2), pt(-6.0, 0.6)],
    toes: [0.0, 0.0],
    arch: 1.6,
    tail: [186.0, 180.0, 170.0],
};

const DOG: Beast = Beast {
    stands: DOG_STANDS,
    lies: [
        DOG_LIES,
        Pose {
            head: pt(70.0, 11.6),
            ..DOG_LIES
        },
    ],
    glad: DOG_STANDS,
    // The front goes down first, then up on the hind legs with the paws before the chest,
    // down on the front, and a little up again.
    leaps: [
        (
            0.17,
            Pose {
                chest: pt(50.0, 23.0),
                pelvis: pt(17.0, 43.0),
                head: pt(66.0, 35.0),
                heels: [pt(11.6, 2.0), pt(64.0, 2.0)],
                ankles: [pt(-3.4, 10.5), pt(-3.0, 5.0)],
                arch: -0.6,
                tail: [120.0, 100.0, 82.0],
                ..DOG_STANDS
            },
        ),
        (
            TAKES_OFF,
            Pose {
                chest: pt(41.0, 63.0),
                pelvis: pt(22.0, 36.0),
                head: pt(54.0, 84.0),
                heels: [pt(15.0, 2.0), pt(60.0, 52.0)],
                apart: [7.0, -5.0],
                ankles: [pt(-3.4, 10.5), pt(-4.0, 5.0)],
                toes: [0.0, -60.0],
                arch: 1.6,
                tail: [206.0, 196.0, 176.0],
            },
        ),
        (
            0.5,
            Pose {
                chest: pt(43.0, 62.0),
                pelvis: pt(22.0, 38.0),
                head: pt(58.0, 81.0),
                heels: [pt(12.0, 5.0), pt(64.0, 56.0)],
                apart: [7.0, 4.0],
                ankles: [pt(-1.6, 10.8), pt(-5.0, 4.0)],
                toes: [-46.0, -50.0],
                arch: 0.8,
                tail: [186.0, 170.0, 146.0],
            },
        ),
        (
            LANDS,
            Pose {
                chest: pt(53.0, 35.0),
                pelvis: pt(19.0, 43.0),
                head: pt(70.0, 50.0),
                heels: [pt(13.0, 2.0), pt(58.0, 2.0)],
                arch: 1.0,
                tail: [146.0, 124.0, 104.0],
                ..DOG_STANDS
            },
        ),
        (
            0.8,
            Pose {
                chest: pt(50.0, 50.0),
                pelvis: pt(18.6, 41.0),
                head: pt(66.0, 69.0),
                heels: [pt(12.0, 2.0), pt(60.0, 19.0)],
                ankles: [pt(-3.4, 10.5), pt(-3.0, 5.4)],
                toes: [0.0, -40.0],
                tail: [160.0, 140.0, 116.0],
                ..DOG_STANDS
            },
        ),
    ],
    hops: 8.0,
    sits: Pose {
        chest: pt(42.5, 45.2),
        pelvis: pt(23.0, 10.5),
        head: pt(56.0, 67.0),
        heels: [pt(34.0, 2.0), pt(47.0, 2.0)],
        apart: [0.0, 4.0],
        ankles: [pt(-9.0, 1.4), pt(-0.8, 6.0)],
        toes: [0.0, 0.0],
        arch: 5.0,
        tail: [186.0, 178.0, 160.0],
    },
    runs: [
        Pose {
            chest: pt(51.0, 40.0),
            pelvis: pt(20.0, 39.0),
            head: pt(70.0, 56.0),
            heels: [pt(42.0, 11.0), pt(42.0, 12.0)],
            apart: [5.0, -5.0],
            ankles: [pt(-4.6, 10.0), pt(-3.0, 5.4)],
            toes: [-20.0, -50.0],
            arch: 5.6,
            tail: [178.0, 172.0, 150.0],
        },
        Pose {
            chest: pt(52.0, 41.0),
            pelvis: pt(20.0, 37.0),
            head: pt(71.0, 57.0),
            heels: [pt(42.0, 2.0), pt(65.0, 17.0)],
            apart: [5.0, 6.0],
            ankles: [pt(-5.0, 9.4), pt(-3.0, 5.4)],
            toes: [0.0, -40.0],
            arch: 4.4,
            tail: [178.0, 172.0, 150.0],
        },
        Pose {
            chest: pt(56.0, 44.0),
            pelvis: pt(22.0, 36.6),
            head: pt(77.0, 59.0),
            heels: [pt(3.0, 3.6), pt(83.0, 25.0)],
            apart: [6.0, 5.0],
            ankles: [pt(-1.0, 11.0), pt(-5.0, 3.0)],
            toes: [-36.0, -16.0],
            arch: 0.4,
            tail: [178.0, 172.0, 150.0],
        },
        Pose {
            chest: pt(56.4, 42.0),
            pelvis: pt(22.0, 40.0),
            head: pt(78.0, 57.0),
            heels: [pt(-10.0, 15.0), pt(85.0, 14.0)],
            apart: [6.0, -6.0],
            ankles: [pt(5.0, 9.8), pt(-5.0, 3.4)],
            toes: [-120.0, -10.0],
            arch: -0.4,
            tail: [178.0, 172.0, 150.0],
        },
        Pose {
            chest: pt(54.0, 36.0),
            pelvis: pt(20.0, 43.6),
            head: pt(74.0, 52.0),
            heels: [pt(1.0, 24.0), pt(75.0, 2.0)],
            apart: [8.0, -7.0],
            ankles: [pt(3.0, 10.6), pt(-2.6, 5.4)],
            toes: [-100.0, 0.0],
            arch: 0.8,
            tail: [178.0, 172.0, 150.0],
        },
        Pose {
            chest: pt(52.0, 38.0),
            pelvis: pt(20.0, 43.4),
            head: pt(71.0, 54.0),
            heels: [pt(21.0, 18.0), pt(43.0, 3.6)],
            apart: [8.0, -6.0],
            ankles: [pt(-1.6, 10.8), pt(1.4, 6.0)],
            toes: [-50.0, -50.0],
            arch: 4.0,
            tail: [178.0, 172.0, 150.0],
        },
    ],
    stride: 165.0,
    // Leaning towards it, with the front low.
    angry: Pose {
        chest: pt(53.0, 36.4),
        pelvis: pt(17.4, 42.6),
        head: pt(74.0, 51.0),
        heels: [pt(10.6, 2.0), pt(59.0, 2.0)],
        arch: 0.4,
        tail: [140.0, 120.0, 104.0],
        ..DOG_STANDS
    },
    scared: Pose {
        chest: pt(50.6, 26.0),
        pelvis: pt(20.0, 25.0),
        head: pt(66.0, 33.0),
        arch: 4.6,
        tail: [225.0, 285.0, 350.0],
        ..DOG_STANDS
    },
    barks: pt(2.6, 6.4),
    high: 66.0,
    trunk: 34.0,
    round: [8.4, 10.6],
    neck: 10.0,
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
        snout: [12.6, 5.6],
    },
};

/// When in a jump they leave the ground and are on it again.
pub(crate) const TAKES_OFF: f64 = 0.36;
pub(crate) const LANDS: f64 = 0.64;

/// When in a stride each of its poses is: gathered, the hind legs on the ground, off with them,
/// stretched out, the front legs on the ground, and off with those.
const RUNS: [f64; 6] = [0.0, 0.16, 0.4, 0.56, 0.7, 0.9];

/// Where they jump: up and down, or along with whoever moves them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Leap {
    Here,
    Away,
}

/// What they do now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stance {
    /// Which way they look: 0 is right, 90 at who looks, and 180 left.
    pub(crate) way: f64,
    /// Steps taken, how much they walk, and how much they only lift their paws, from 0 to 1.
    pub(crate) steps: f64,
    pub(crate) walks: f64,
    pub(crate) treads: f64,
    /// How much of a walk is a run, how angry they are, and how much they bark right now, from
    /// 0 to 1.
    pub(crate) runs: f64,
    pub(crate) angry: f64,
    pub(crate) barks: f64,
    /// How far they duck for fear, from 0 to 1, and how far off by trembling, from -1 to 1.
    pub(crate) scared: f64,
    pub(crate) trembles: f64,
    /// How far they lie, and with the head down too, how glad they are to be stroked, and how
    /// far on they are with a jump, which is where they stand or to somewhere; from 0 to 1.
    pub(crate) lies: [f64; 2],
    pub(crate) glad: f64,
    pub(crate) leaps: Option<(f64, Leap)>,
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
        runs: 0.0,
        angry: 0.0,
        barks: 0.0,
        scared: 0.0,
        trembles: 0.0,
        lies: [0.0; 2],
        glad: 0.0,
        leaps: None,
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
    a + along * on + if is_knee { aside } else { aside * -1.0 }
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
            arch: mix(self.arch, other.arch, part),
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
            arch: 0.05 * k,
            tail: [262.0, 266.0 - swing * 0.9, 250.0 - swing * 1.6],
        }
    }

    /// In a jump, `at` a part of its time from and back to `rest`.
    fn leaping(&self, rest: Pose, at: f64, how: Leap) -> Pose {
        /// So far before and after they're on their way too, so that nothing stops at once.
        const NEAR: f64 = 0.045;
        let posed = |at: f64| {
            let (mut from, mut last) = (0.0, rest);
            for (to, next) in self.leaps.into_iter().chain([(1.0, rest)]) {
                if at < to {
                    return last.mixed(next, ((at - from) / (to - from)).max(0.0));
                }
                (from, last) = (to, next);
            }
            rest
        };
        let mut pose = posed(at - NEAR)
            .mixed(posed(at + NEAR), 0.5)
            .mixed(posed(at), 1.0 / 3.0);
        if how == Leap::Here {
            let part = ((at - TAKES_OFF) / (LANDS - TAKES_OFF)).clamp(0.0, 1.0);
            let up = pt(0.0, self.hops * 4.0 * part * (1.0 - part));
            for p in [&mut pose.chest, &mut pose.pelvis, &mut pose.head] {
                *p = *p + up;
            }
            pose.heels = pose.heels.map(|p| p + up);
        }
        pose
    }

    /// Running, that part of a stride on.
    fn running(&self, at: f64) -> Pose {
        /// It's between what it was and will be so far off, so that nothing stops at once.
        const NEAR: f64 = 0.05;
        let posed = |at: f64| {
            let at = at.rem_euclid(1.0);
            let last = RUNS.iter().rposition(|from| *from <= at).unwrap_or(0);
            let to = RUNS.get(last + 1).copied().unwrap_or(1.0);
            let next = self.runs[(last + 1) % RUNS.len()];
            self.runs[last].mixed(next, (at - RUNS[last]) / (to - RUNS[last]))
        };
        posed(at - NEAR).mixed(posed(at + NEAR), 0.5)
    }

    fn pose(&self, now: &Stance) -> Pose {
        let hangs = eased(now.hangs);
        let mut pose = self.stands.mixed(self.sits, eased(now.sits));
        // A cat sets its hind paws under itself first, and then lets its hips down, so that no
        // hock sticks out behind on the way.
        if matches!(self.face, Face::Cat(_)) {
            let under = ramp(now.sits, 0.0, UNDER);
            pose.heels[0] = self.stands.heels[0].lerp(self.sits.heels[0], under);
            pose.ankles[0] = self.stands.ankles[0].lerp(self.sits.ankles[0], under);
            pose.apart[0] = mix(self.stands.apart[0], self.sits.apart[0], under);
        }
        pose = pose.mixed(self.glad, eased(now.glad));
        pose = pose.mixed(self.angry, eased(now.angry));
        pose.head = pose.head + self.barks * now.barks;
        pose.chest = pose.chest + self.barks * (0.45 * now.barks);
        if now.runs > 0.001 {
            pose = pose.mixed(self.running(now.steps), eased(now.runs));
        }
        let [lies, naps] = now.lies.map(eased);
        pose = pose.mixed(self.lies[0].mixed(self.lies[1], naps), lies);
        if now.scared > 0.001 {
            pose = pose.mixed(self.scared, now.scared);
            // The paws stay where they are.
            let off = 0.014 * self.high * now.trembles;
            pose.head.x += off;
            pose.chest.x += 0.6 * off;
            pose.pelvis.x -= 0.4 * off;
        }
        if let Some((at, how)) = now.leaps {
            pose = self.leaping(pose, at, how);
        }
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
        self.seen_from(now, Sight::level(now.way))
    }

    /// As it's seen from anywhere. Looking right it's turned by nothing.
    fn seen_from(&self, now: &Stance, sight: Sight) -> Seen {
        let way = sight.turn();
        let pose = self.pose(now);
        let standing = (1.0 - eased(now.sits)) * (1.0 - eased(now.hangs)) * (1.0 - now.lies[0]);
        let middle = self.middle();
        // They turn about their middle, which stays where it is.
        let place = |p: Pt, right: f64| {
            let (at, near) = sight.see(p.x - middle, p.y, right);
            (pt(middle + at.x, at.y), near)
        };
        let at = |p: Pt, right: f64| place(p, right).0;
        let (ahead, across) = way.to_radians().sin_cos();
        let is_right_near = across >= 0.0;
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
            let mut knee = joint(from, ankle, self.bones[i], i == 0);
            // Lying, the elbows are on the floor and the knees not above the back.
            let most = pose.pelvis.y + 0.4 * self.round[0];
            let flat = knee
                .y
                .clamp(self.thick[i][1] / 2.0, most.max(self.thick[i][1]));
            knee.y = mix(knee.y, flat, eased(now.lies[0]));
            // What's too far off isn't reached.
            let long: f64 = self.bones[i].iter().sum();
            let ankle = from + (ankle - from) * (long / from.dist(ankle).max(1e-6)).min(1.0);
            let toe = heel + toward(pose.toes[i] - 40.0 * lifted) * self.paw;
            let [top, bend, low] = self.thick[i];
            let up = pt(0.0, (low / 2.0 - toe.y).max(0.0));
            let [from, knee, ankle, heel, toe] =
                [from, knee, ankle, heel, toe + up].map(|p| at(p, right));
            // A cat's joints are round, not its paws.
            let shape = match self.face {
                Face::Cat(_) => rounded,
                Face::Dog { .. } => limb,
            };
            // A cat's paw that points at who looks would come to nothing: it's round then.
            let is_head_on = matches!(self.face, Face::Cat(_)) && heel.dist(toe) < 0.6 * low;
            let sole = if is_head_on { rounded } else { limb };
            Part {
                pieces: vec![
                    shape(from, knee, [top, bend]),
                    shape(knee, ankle, [bend, low]),
                    limb(ankle, heel, [low, low]),
                    sole(heel, toe, [low, low * 0.9]),
                ],
                near: place(pt(from.x, 0.0), right).1,
            }
        };
        let tail = self.tail(&pose, now, &at);
        // The neck goes on where the back ends, so that both are one line.
        let back = pose.chest - pose.pelvis;
        let up = pt(-back.y, back.x) * (1.0 / back.x.hypot(back.y).max(1e-6));
        let arch = pose.pelvis.lerp(pose.chest, 0.5) + up * (2.0 * pose.arch);
        let on = pose.chest - arch;
        let nape = on * (0.4 * pose.chest.dist(pose.head) / on.x.hypot(on.y).max(1e-6));
        let [hips, ribs] = self.round.map(|r| r * 1.96);
        let mut trunk = bent([pose.pelvis, arch, pose.chest], [hips, ribs], &at);
        let neck = [pose.chest, pose.chest + nape, pose.head];
        trunk.extend(bent(neck, [ribs, self.neck], &at));
        // As a cat sits, the hollow between its rump and its hock fills out into one round
        // haunch, a little at a time, so that neither makes a corner on the way.
        let folded = ramp(now.sits, 0.0, 0.55);
        let [far_hind, near_hind] = [leg(0, true), leg(0, false)];
        if matches!(self.face, Face::Cat(_)) && folded > 0.0 {
            let half = CURVES as usize / 2;
            let hip = at(pose.pelvis, 0.0);
            let heel = pose.heels[0];
            let hock = heel + pose.ankles[0];
            let knee = joint(pose.pelvis + self.joints[0], hock, self.bones[0], true);
            let [_, bend, low] = self.thick[0];
            let rump = pose.pelvis - pt(hips / 2.0, 0.0);
            let back = hock - pt(low / 2.0, 0.0);
            let full = rump.lerp(back, 0.5) - pt(HAUNCH_OUT, 0.0);
            let bulge = knee.lerp(full, folded);
            let side = if is_right_near { 1.0 } else { -1.0 };
            let at_side = |p: Pt| at(p, self.aside[0] * side);
            // Both reach down out of the hip, so that they're never there all at once.
            let out = ramp(folded, 0.0, 0.5);
            let [down, bent, bulge] = [hock, knee, bulge].map(|p| hip.lerp(at_side(p), out));
            let thigh = hull(&[hip, at(rump, 0.0), bulge, bent]);
            let mut shank = ring(down, pt(1.0, 1.0) * (low / 2.0 * out), 16);
            shank.extend(ring(bent, pt(1.0, 1.0) * (bend / 2.0 * out), 16));
            shank.push(bulge);
            // And the back is one curve on from it, with no waist.
            let mut low = ring(hip, pt(1.0, 1.0) * (hips / 2.0), 16);
            low.extend(trunk[..=half].iter().flatten());
            let high: Vec<Pt> = trunk[half..CURVES as usize].concat();
            trunk.extend([hull(&low), hull(&high), thigh, hull(&shank)]);
        }
        let head = self.head(at(pose.head, 0.0), way, Self::ears(now));
        let near = |p: Pt| place(p, 0.0).1;
        let parts = vec![
            Part {
                near: near(pose.pelvis),
                pieces: tail,
            },
            far_hind,
            leg(1, true),
            Part {
                near: 0.0,
                pieces: trunk,
            },
            near_hind,
            leg(1, false),
            Part {
                near: near(pose.head),
                pieces: head,
            },
        ];
        let mut flows = None;
        // What's one from the side has a head before its chest from the front.
        let is_apart = across.abs() < 0.7;
        let own = |range: std::ops::Range<usize>| -> Vec<Vec<Pt>> {
            let parts = parts[range].iter();
            parts.flat_map(|p| p.pieces.iter().cloned()).collect()
        };
        let mut layers = vec![own(0..1), own(1..2), own(2..3)];
        if is_apart && ahead < 0.0 {
            // From behind it's the other way round, and the head goes into the neck.
            layers = vec![own(2..3), own(1..2), own(3..7), own(0..1)];
        } else if is_apart {
            layers.extend([own(3..6), own(6..7)]);
        } else {
            layers.push(own(3..7));
            // A standing cat's back goes on into its tail, and its rump down to the knee, with
            // no line of the one across the other. Sitting, the tail stays behind it.
            if matches!(self.face, Face::Cat(_)) && now.sits < 0.5 {
                let tail = layers.remove(0);
                if let Some(body) = layers.last_mut() {
                    body.extend(tail);
                }
                let much = (1.0 - ramp(now.sits, 0.2, 0.5)) * (1.0 - ramp(ahead.abs(), 0.45, 0.7));
                flows = Some((at(self.tail_root(&pose) + CROOK, 0.0), HAUNCH * much));
            }
        }
        let mut lines = Grown::of(&layers).lines;
        if matches!(self.face, Face::Cat(_)) {
            if let Some((root, radius)) = flows.filter(|(_, radius)| *radius > 0.5) {
                lines = flowing(lines, root, radius);
            }
            // All the way open or closed: half open it looks broken.
            let in_front = f64::from(u8::from(ahead > 0.99));
            let sits_to_who_looks = ahead > 0.82 && now.sits > 0.8;
            let jaw = f64::from(u8::from(ahead > 0.99 || sits_to_who_looks));
            if jaw > 0.0 {
                lines = self.blended(lines, &pose, &parts, [jaw, in_front], &at);
            }
            let rest = self.sits.pelvis;
            let sat = ramp(-pose.pelvis.dist(rest), -5.0, -0.3) * ramp(ahead, -0.25, 0.0);
            if sat > 0.0 {
                // The near hind leg's profile in one line, and the front one's edges up to
                // its elbow. They stay where the cat comes to sit.
                let side = if is_right_near { 1.0 } else { -1.0 };
                let on_side = |p: Pt| at(rest + p, self.aside[0] * side);
                let [start, knee, heel] = HAUNCH_LINE;
                let mut haunch = arc(start, knee, pt(-0.8, 1.2)).to_vec();
                haunch.extend(arc(knee, heel, pt(2.2, 0.0)).into_iter().skip(1));
                let haunch: Vec<Pt> = haunch.into_iter().map(on_side).collect();
                if sat > 0.6 {
                    // What's behind the thigh doesn't show through it.
                    let thigh = hull(&haunch);
                    lines = opened(lines, |p| is_in(&thigh, p));
                    // One paw, in place of all that crosses there, and on to the rump.
                    let mut paw: Vec<Pt> = HIND_PAW.into_iter().map(on_side).collect();
                    if let Some(b) = Bounds::around(paw.iter().copied()) {
                        let off = pt(0.8, 0.8);
                        let (min, max) = (b.min - off, b.max + off);
                        lines = opened(lines, |p| {
                            (min.x..max.x).contains(&p.x) && (min.y..max.y).contains(&p.y)
                        });
                    }
                    if let Some(end) = paw.last().copied() {
                        let ends = lines.iter().flat_map(|l| [l.first(), l.last()]);
                        let near = ends.flatten().copied();
                        let near = near.min_by(|a, b| a.dist(end).total_cmp(&b.dist(end)));
                        paw.extend(near.filter(|p| p.dist(end) < 3.0));
                    }
                    lines.push(haunch);
                    lines.push(paw);
                }
                let front = Grown::of(std::slice::from_ref(&parts[5].pieces)).lines;
                lines.extend(opened(front, |p| p.y > ELBOW * sat));
            }
            // The last piece of each leg.
            let paws = [1, 2, 4, 5].map(|leg: usize| {
                let paw = parts[leg].pieces.last().map(Vec::as_slice);
                paw.and_then(|p| Bounds::around(p.iter().copied()))
                    .map(|b| b.min.lerp(b.max, 0.5))
            });
            // Nor do its outermost points move, as what it hides reaches that far.
            let all = Bounds::around(lines.iter().flatten().copied());
            let is_kept = |p: Pt| {
                let is_outermost = all.is_some_and(|b| {
                    let near = (p - b.min).x.min((p - b.min).y);
                    near.min((b.max - p).x).min((b.max - p).y) < 0.01
                });
                is_outermost || paws.iter().flatten().any(|paw| paw.dist(p) < PAW)
            };
            lines = softened(lines, SUPPLE, is_kept);
        }
        Seen { parts, lines }
    }

    /// A cat that looks towards who looks, without the lines that would part what's one: its
    /// jaw on the left from its neck, and standing, its chest on the right from the leg.
    fn blended(
        &self,
        lines: Vec<Vec<Pt>>,
        pose: &Pose,
        parts: &[Part],
        [open, in_front]: [f64; 2],
        at: &impl Fn(Pt, f64) -> Pt,
    ) -> Vec<Vec<Pt>> {
        let is_edge = |of: &Part, p: Pt| {
            let sides = of.pieces.iter().flat_map(|piece| piece.windows(2));
            sides.into_iter().any(|s| off(p, s[0], s[1]) < 0.05)
        };
        let (head, chest) = (at(pose.head, 0.0), at(pose.chest, 0.0));
        let [trunk, own] = [3, 6].map(|i: usize| &parts[i]);
        let is_standing = pose.pelvis.y > 0.8 * self.stands.pelvis.y;
        let mut lines = opened(lines, |p| {
            let jaw = p - head;
            let side = p - chest;
            let is_jaw =
                (mix(-0.8, -6.0, open)..-0.8).contains(&jaw.x) && jaw.y < -5.5 && is_edge(own, p);
            let is_side = side.x > 2.5
                && (mix(-1.6, -4.2, in_front)..mix(-1.6, 1.0, in_front)).contains(&side.y)
                && is_edge(trunk, p);
            let is_under = in_front > 0.5 && side.x > -1.0 && side.y < -4.0 && is_edge(trunk, p);
            is_jaw || (is_standing && ((is_side && in_front > 0.0) || is_under))
        });
        if is_standing && in_front > 0.5 {
            let [from, to] = CROTCH.map(|p| chest + p);
            lines.push(vec![from, to]);
        }
        lines
    }

    /// From its root on, each piece a little further round than the one before, and what it
    /// wags with goes along it as a wave.
    fn tail(&self, pose: &Pose, now: &Stance, at: &impl Fn(Pt, f64) -> Pt) -> Vec<Vec<Pt>> {
        let [first, middle, last] = pose.tail;
        let mut p = self.tail_root(pose);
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
            // Angry, a cat's tail is thick.
            let bristles = if self.barks.y == 0.0 {
                1.1 * now.angry
            } else {
                0.0
            };
            let thick =
                thick.map(|part| mix(self.thin[0], self.thin[1], part.min(1.0)) * (1.0 + bristles));
            let to = if now.hangs < 0.01 {
                pt(to.x, to.y.max(thick[1] / 2.0))
            } else {
                to
            };
            let was = aside;
            aside += 0.35 * long * wave * part * (0.2 + now.wags);
            let shape = match self.face {
                Face::Cat(_) => rounded,
                Face::Dog { .. } => limb,
            };
            pieces.push(shape(at(p, was), at(to, aside), thick));
            p = to;
        }
        pieces
    }

    /// Where the tail begins, which turns with the back.
    fn tail_root(&self, pose: &Pose) -> Pt {
        let back = pose.chest - pose.pelvis;
        let lean = back.y.atan2(back.x).to_degrees();
        let mut p = pose.pelvis + self.root.turned(lean, Pt::default());
        p.y = p.y.max(self.thin[0] / 2.0);
        p
    }

    /// How far a dog's ears are up from where they hang, degrees: they fly when it runs and
    /// as it comes down from a jump, and it pricks them before it barks.
    fn ears(now: &Stance) -> f64 {
        let turn = std::f64::consts::TAU;
        // A little after the head, which goes up and down once in a stride.
        let flaps = 58.0 + 34.0 * (turn * (now.steps - 0.2)).sin();
        let mut up = 42.0 * eased(now.angry) + 40.0 * now.barks + 16.0 * eased(now.glad);
        // Laid down for fear.
        up *= 1.0 - now.scared;
        up = mix(up, flaps, eased(now.runs));
        if let Some((at, _)) = now.leaps {
            // Pressed down on the way up, and up on the way down.
            let part = ((at - TAKES_OFF) / (LANDS - TAKES_OFF)).clamp(-0.4, 1.7);
            up += 74.0 * (-((part - 0.95) / 0.38).powi(2)).exp();
        }
        up + 7.0 * now.wags * (now.wagged * 2.0).sin().max(0.0)
    }

    /// The head around its middle with the ears and the snout, as one.
    fn head(&self, middle: Pt, way: f64, ears: f64) -> Vec<Vec<Pt>> {
        let mut pieces = Vec::new();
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
                // The cheek that is left of the other one, so that the curves bulge out.
                let out = (other.x - cheek.x).signum();
                let jaw = [-CHIN, CHIN].map(|x| chin + pt(x * out, 0.0));
                let mut face = Vec::new();
                for (from, to, bulge) in [
                    (cheek, beside, pt(-0.5 * out, 0.1)),
                    (beside, inner, pt(0.0, 0.2)),
                    (inner, other, pt(0.5 * out, 0.1)),
                    (other, jaw[1], pt(0.3 * out, -1.3)),
                    (jaw[1], jaw[0], pt(0.0, -0.7)),
                    (jaw[0], cheek, pt(-0.3 * out, -1.3)),
                ] {
                    face.extend(arc(from, to, bulge));
                }
                pieces.push(hull(&face));
                // A little into the face, so that no line is between them.
                let into = middle - pt(0.0, 2.0);
                for [low, top, high, side] in [
                    [cheek, tip, beside, pt(-out, 0.0)],
                    [other, end, inner, pt(out, 0.0)],
                ] {
                    let mut ear = ring(top, pt(EAR_TIP, EAR_TIP), 16);
                    // Full on the outside, and nearly straight on the inside.
                    ear.extend(arc(low, top + side * EAR_TIP, side * 0.6));
                    ear.extend(arc(high, top - side * EAR_TIP, side * 0.2));
                    ear.extend([high, into]);
                    pieces.push(hull(&ear));
                }
            }
            Face::Dog {
                skull,
                muzzle,
                snout,
            } => {
                // It looks a little more to who looks than the rest: both ears show.
                // From behind less so, and not at all from right behind it.
                let (ahead, across) = way.to_radians().sin_cos();
                let off = if ahead < 0.0 {
                    90.0 * across
                } else {
                    90.0 - way.rem_euclid(360.0)
                };
                let turned = way + off * GLANCES;
                let (sin, cos) = turned.to_radians().sin_cos();
                let local = |p: Pt, right: f64| middle + pt(p.x * cos - right * sin, p.y);
                pieces.push(hull(&ring(middle, skull, 12)));
                // From the front it's short, and hangs a little under the face. The face runs
                // into it without a corner.
                let low = pt(0.0, -SNOUT * skull.y * sin);
                pieces.push(rounded(middle, local(muzzle + low, 0.0), snout));
                let (out, down) = ears.to_radians().sin_cos();
                for side in [-1.0, 1.0] {
                    // Up they go back and to the side.
                    let long = skull.y * 1.1;
                    let tip = pt(-3.6 - 0.75 * long * out, skull.y * 0.5 - long * down);
                    pieces.push(limb(
                        local(pt(-1.6, skull.y * 0.5), side * skull.x * 0.68),
                        local(tip, side * (skull.x * 1.2 + 0.5 * long * out)),
                        [5.6, 3.8],
                    ));
                }
            }
        }
        pieces
    }
}

/// How far a point is from a straight line between two.
fn off(p: Pt, a: Pt, b: Pt) -> f64 {
    let along = b - a;
    let long = (along.x * along.x + along.y * along.y).max(1e-9);
    let part = ((p.x - a.x) * along.x + (p.y - a.y) * along.y) / long;
    p.dist(a.lerp(b, part.clamp(0.0, 1.0)))
}

/// From 0 at `from` to 1 at `to`, with nothing that starts or stops at once.
fn ramp(x: f64, from: f64, to: f64) -> f64 {
    eased(((x - from) / (to - from)).clamp(0.0, 1.0))
}

/// Points of a curve from one point to another, which is `bulge` off the straight way in its
/// middle.
fn arc(from: Pt, to: Pt, bulge: Pt) -> [Pt; 7] {
    let over = from.lerp(to, 0.5) + bulge * 2.0;
    std::array::from_fn(|i| {
        let part = i as f64 / 6.0;
        from.lerp(over, part).lerp(over.lerp(to, part), part)
    })
}

/// A limb with round ends, so that one that goes on from it has no corner there.
fn rounded(a: Pt, b: Pt, wide: [f64; 2]) -> Vec<Pt> {
    let [mut points, end] =
        [(a, wide[0]), (b, wide[1])].map(|(at, wide)| ring(at, pt(1.0, 1.0) * (wide / 2.0), 16));
    points.extend(end);
    hull(&points)
}

/// A curve from the first point to the last, bent towards the one between them, so thick at
/// its ends.
fn bent(
    [from, over, to]: [Pt; 3],
    [thick, thin]: [f64; 2],
    at: &impl Fn(Pt, f64) -> Pt,
) -> Vec<Vec<Pt>> {
    let on = |i: u32| {
        let part = f64::from(i) / f64::from(CURVES);
        let p = from.lerp(over, part).lerp(over.lerp(to, part), part);
        (at(p, 0.0), mix(thick, thin, 1.0 - (1.0 - part).powf(1.4)))
    };
    let piece = |i| {
        let ((a, wide), (b, narrow)) = (on(i), on(i + 1));
        rounded(a, b, [wide, narrow])
    };
    (0..CURVES).map(piece).collect()
}

/// How far they get in a step, in parts of how high they are.
pub(crate) const STEP: f64 = 0.52;

/// How far they get in a stride when they run, in parts of how high they are.
pub(crate) fn stride(kind: Kind) -> Option<f64> {
    Beast::of(kind).map(|b| b.stride / b.high)
}

/// One as it is now; `None` for what isn't an animal.
pub(crate) fn seen(kind: Kind, now: &Stance) -> Option<Seen> {
    Some(Beast::of(kind)?.seen(now))
}

/// The look at one, but never right along its back.
fn beside(sight: Sight) -> Sight {
    /// Seen this nearly along its back, of 1, it's turned a little, degrees: all of it is in
    /// one line there, and no part is beside another.
    const ALONG: f64 = 0.012;
    const ASIDE: f64 = 0.8;
    if sight.turn().to_radians().cos().abs() < ALONG {
        sight.turned(ASIDE)
    } else {
        sight
    }
}

/// One as it is now, looked at from where it's turned so much further, clockwise seen from above.
pub(crate) fn seen_from(kind: Kind, now: &Stance, sight: impl Fn(f64) -> Sight) -> Option<Seen> {
    Some(Beast::of(kind)?.seen_from(now, beside(sight(now.way))))
}

/// One that stands still, seen from anywhere.
pub(crate) fn still(kind: Kind, sight: Sight) -> Option<Seen> {
    Some(Beast::of(kind)?.seen_from(&Stance::STILL, beside(sight)))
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
        let ways: [fn(f64) -> Stance; 12] = [
            |t| Stance {
                runs: 1.0,
                steps: t,
                ..Stance::STILL
            },
            |t| Stance {
                angry: t,
                barks: t,
                ..Stance::STILL
            },
            |t| Stance {
                leaps: Some((t, Leap::Here)),
                ..Stance::STILL
            },
            |t| Stance {
                sits: 1.0,
                lies: [t, 0.0],
                ..Stance::STILL
            },
            |t| Stance {
                sits: 1.0,
                lies: [1.0, t],
                ..Stance::STILL
            },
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
            |t| Stance {
                scared: t,
                ..Stance::STILL
            },
            |t| Stance {
                scared: 1.0,
                sits: 1.0 - t,
                trembles: 1.0 - t,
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
                    if n != 9 {
                        assert!(
                            now.iter().all(|b| b.min.y > -0.12 * high / 10.0),
                            "{kind:?} {n} {i} {now:?}"
                        );
                    }
                    for (a, b) in now.iter().zip(&next) {
                        let off = a.min.dist(b.min).max(a.max.dist(b.max));
                        // Which side is the near one changes at half a turn.
                        let is_turned = n == 6 && (48..=51).contains(&i);
                        // A run is quick.
                        let most = high * if n == 0 { 0.13 } else { 0.07 };
                        assert!(off < most || is_turned, "{kind:?} {n} {i}: {off}");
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
