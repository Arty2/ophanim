//! People as they're drawn by hand, turned about: each part of the drawing goes with a bone
//! that's somewhere in the room, and is as thick across as it says. Seen as it was drawn it's
//! the drawing itself, and from everywhere else it's the same person.
//!
//! Centimetres, y up from the floor, and the third to who looks at the drawing.

use crate::body::mix;
use crate::build::{Build, CHILD, DRAWN};
use crate::front::{HEAD_PART, Numbered};
use crate::geom::{Bounds, Pt, pt};
use crate::outline::hull;
use crate::sight::Sight;

/// What a part of a drawing goes along, and how thick it is there: half of that, at both ends.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bone {
    ends: [[f64; 3]; 2],
    thick: [f64; 2],
    /// Whether it's no thicker anywhere than it's wide there, as an arm and a head are.
    is_round: bool,
}

const fn bone(a: [f64; 3], b: [f64; 3], thick: [f64; 2]) -> Bone {
    Bone {
        ends: [a, b],
        thick,
        is_round: true,
    }
}

const fn flat(a: [f64; 3], b: [f64; 3], thick: [f64; 2]) -> Bone {
    Bone {
        is_round: false,
        ..bone(a, b, thick)
    }
}

/// How much the parts lap over each other where they meet, once they're turned.
const LAPS: f64 = 2.0;

/// Where the arms, legs and the rest of someone are among the numbers of their parts, as
/// `front.rs` has them: the leg and the arm at the left of the drawing come first here.
pub(crate) const LEGS: [std::ops::RangeInclusive<usize>; 2] = [4..=6, 7..=9];
pub(crate) const ARMS: [std::ops::RangeInclusive<usize>; 2] = [13..=15, 10..=12];

/// The bones of the standing person, by the number of the part.
const PERSON: [Bone; 16] = [
    flat([0.0, 86.0, 0.0], [0.0, 113.0, 0.0], [10.0, 9.0]),
    flat([0.0, 113.0, 0.0], [0.0, 157.0, 0.0], [9.0, 5.5]),
    bone([0.0, 156.0, 0.0], [0.0, 165.0, 0.0], [5.5, 6.0]),
    bone([0.0, 163.0, 1.0], [0.0, 183.0, 1.0], [8.0, 8.5]),
    bone([-8.0, 87.0, 0.0], [-8.0, 50.0, 1.5], [9.5, 6.5]),
    bone([-8.0, 50.0, 1.5], [-11.0, 10.0, -2.0], [6.5, 3.6]),
    flat([-10.0, 5.0, -3.0], [-26.0, 1.5, 15.0], [4.0, 4.0]),
    bone([10.0, 87.0, 0.0], [21.0, 52.0, 1.5], [9.5, 6.5]),
    bone([21.0, 52.0, 1.5], [33.5, 10.0, -2.0], [6.5, 3.6]),
    flat([33.0, 5.0, -3.0], [50.0, 1.5, 15.0], [4.0, 4.0]),
    bone([23.0, 145.0, 0.0], [25.5, 180.5, 0.0], [6.0, 4.6]),
    bone([25.5, 180.5, 0.0], [23.5, 202.0, 2.0], [4.6, 3.2]),
    bone([24.0, 202.0, 2.0], [27.0, 226.0, 3.0], [2.6, 2.2]),
    bone([-27.0, 146.0, 0.0], [-32.5, 118.0, -1.0], [6.0, 4.6]),
    bone([-32.5, 118.0, -1.0], [-36.5, 97.0, 3.0], [4.6, 3.2]),
    bone([-36.5, 97.0, 3.0], [-35.0, 77.0, 5.0], [2.6, 2.2]),
];

/// Those of the child.
const KID: [Bone; 16] = [
    flat([0.0, 45.0, 0.0], [0.0, 70.0, 0.0], [7.5, 8.0]),
    flat([0.0, 70.0, 0.0], [0.0, 97.0, 0.0], [8.0, 4.0]),
    bone([0.0, 96.0, 0.0], [0.0, 101.0, 0.0], [4.0, 4.5]),
    bone([0.0, 102.0, 0.5], [0.5, 122.0, 0.5], [9.5, 10.0]),
    bone([-6.0, 50.0, 0.0], [-7.0, 29.0, 1.0], [6.5, 5.0]),
    bone([-7.0, 29.0, 1.0], [-8.0, 8.0, -1.0], [5.0, 3.2]),
    flat([-7.0, 4.5, -3.0], [-17.0, 1.5, 10.0], [3.4, 3.4]),
    bone([6.0, 50.0, 0.0], [13.0, 28.0, 1.0], [6.5, 5.0]),
    bone([13.0, 28.0, 1.0], [14.0, 8.5, -1.0], [5.0, 3.2]),
    flat([14.0, 4.5, -3.0], [27.0, 1.5, 10.0], [3.4, 3.4]),
    bone([14.0, 88.0, 0.0], [29.0, 76.0, 1.0], [5.0, 4.0]),
    bone([30.0, 77.0, 1.0], [36.0, 92.0, 4.0], [4.0, 3.0]),
    bone([36.0, 92.0, 4.0], [36.0, 107.0, 5.0], [2.2, 2.0]),
    bone([-17.0, 86.0, 0.0], [-21.0, 73.0, -1.0], [5.0, 4.0]),
    bone([-21.0, 73.0, -1.0], [-23.5, 58.0, 1.5], [4.0, 3.0]),
    bone([-23.5, 58.0, 1.5], [-22.0, 44.0, 3.0], [2.2, 2.0]),
];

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

type Drawn = (Bone, &'static [(f64, f64)]);

/// The one who sits, from their right side: the pelvis, the chest, the shoulders, the throat and
/// the head.
const TRUNK: [Drawn; 5] = [
    (
        flat([13.0, 44.7, 0.0], [13.5, 66.0, 0.0], [17.0, 14.0]),
        &[
            (4.0, 66.0),
            (3.0, 54.0),
            (5.0, 44.7),
            (24.0, 45.8),
            (24.0, 66.0),
        ],
    ),
    (
        flat([13.5, 66.0, 0.0], [12.5, 99.0, 0.0], [14.0, 18.5]),
        &[
            (3.0, 99.0),
            (0.0, 84.0),
            (4.0, 66.0),
            (24.0, 66.0),
            (23.0, 84.0),
            (21.0, 99.0),
        ],
    ),
    (
        flat([12.5, 99.0, 0.0], [14.5, 108.0, 0.0], [18.5, 5.5]),
        &[(11.0, 108.0), (3.0, 99.0), (21.0, 99.0), (18.0, 108.0)],
    ),
    (
        flat([14.5, 107.0, 0.0], [18.5, 113.0, 0.0], [5.5, 5.5]),
        &[
            (13.0, 113.0),
            (11.0, 108.0),
            (18.0, 108.0),
            (19.0, 112.0),
            (24.0, 113.0),
        ],
    ),
    (
        bone([17.5, 113.0, 0.0], [17.5, 135.0, 0.0], [7.0, 8.0]),
        &[
            (24.0, 113.0),
            (27.0, 118.0),
            (26.0, 129.0),
            (21.0, 135.0),
            (14.0, 134.0),
            (9.0, 128.0),
            (10.0, 118.0),
            (13.0, 113.0),
        ],
    ),
];

/// Their right leg and their left one: the thigh, the calf and the foot.
const SAT: [[Drawn; 3]; 2] = [
    [
        (
            flat([14.0, 53.5, 9.0], [59.0, 55.0, 11.0], [8.5, 6.8]),
            &[
                (12.0, 45.2),
                (39.6, 47.3),
                (54.8, 48.7),
                (64.5, 46.0),
                (65.0, 55.0),
                (58.0, 62.0),
                (14.0, 62.0),
            ],
        ),
        (
            bone([60.0, 52.0, 11.0], [67.5, 9.0, 12.0], [6.4, 3.4]),
            &[
                (54.8, 48.7),
                (55.5, 37.0),
                (57.5, 24.0),
                (64.5, 9.0),
                (70.5, 9.0),
                (67.5, 26.0),
                (64.5, 46.0),
                (64.0, 55.0),
                (57.0, 57.0),
            ],
        ),
        (
            flat([65.0, 4.0, 12.0], [77.5, 1.5, 14.5], [4.0, 4.4]),
            &[
                (64.5, 9.0),
                (61.5, 3.0),
                (61.5, 0.0),
                (77.5, 0.0),
                (77.5, 3.0),
                (70.5, 9.0),
            ],
        ),
    ],
    [
        (
            flat([14.0, 53.5, -9.0], [48.0, 54.0, -11.0], [8.5, 6.8]),
            &[
                (12.0, 45.2),
                (40.5, 46.8),
                (46.5, 41.0),
                (55.5, 45.0),
                (55.0, 57.0),
                (48.0, 62.0),
                (14.0, 62.0),
            ],
        ),
        (
            bone([50.0, 50.0, -11.0], [50.0, 9.0, -12.0], [6.4, 3.4]),
            &[
                (46.5, 41.0),
                (44.5, 28.0),
                (47.5, 10.0),
                (52.5, 9.0),
                (52.5, 24.0),
                (55.5, 37.0),
                (55.0, 55.0),
                (46.0, 55.0),
            ],
        ),
        (
            flat([46.0, 4.0, -12.0], [58.5, 1.5, -14.5], [4.0, 4.4]),
            &[
                (47.5, 10.0),
                (42.5, 3.0),
                (42.5, 0.0),
                (58.5, 0.0),
                (58.5, 3.0),
                (52.5, 9.0),
            ],
        ),
    ],
];

/// Their arm, to who looks: the upper one, the forearm, and the hand on the knee.
const RESTS: [Drawn; 3] = [
    (
        bone([15.5, 99.0, 21.5], [25.0, 73.0, 23.0], [5.4, 4.6]),
        &[
            (11.0, 97.0),
            (13.0, 103.5),
            (18.5, 103.5),
            (22.0, 96.0),
            (28.0, 80.0),
            (34.2, 64.0),
            (18.0, 72.0),
        ],
    ),
    (
        bone([25.0, 73.0, 23.0], [52.0, 63.0, 14.0], [4.6, 3.2]),
        &[
            (18.0, 72.0),
            (34.2, 64.0),
            (52.5, 60.0),
            (51.5, 66.0),
            (36.8, 72.0),
            (28.0, 80.0),
        ],
    ),
    (
        bone([52.0, 63.0, 14.0], [66.0, 57.0, 11.0], [3.2, 3.6]),
        &[
            (52.5, 60.0),
            (61.5, 57.0),
            (66.5, 54.0),
            (65.5, 60.0),
            (58.5, 65.0),
            (51.5, 66.0),
        ],
    ),
];

/// Where the arm begins.
const SHOULDER: [f64; 3] = [15.5, 99.0, 21.5];

impl Bone {
    /// The place along it that's nearest to one of the drawing, and how thick it is there.
    fn beside(&self, p: Pt) -> ([f64; 3], f64) {
        let [a, b] = self.ends;
        let along = pt(b[0] - a[0], b[1] - a[1]);
        let off = p - pt(a[0], a[1]);
        let long = (along.x * along.x + along.y * along.y).max(1e-9);
        let part = ((off.x * along.x + off.y * along.y) / long).clamp(0.0, 1.0);
        let at = std::array::from_fn(|i| mix(a[i], b[i], part));
        let thick = mix(self.thick[0], self.thick[1], part);
        let off = (off.x * along.y - off.y * along.x).abs() / long.sqrt();
        (at, if self.is_round { thick.min(off) } else { thick })
    }

    /// The same on the other side of them.
    fn other_side(mut self) -> Self {
        for end in &mut self.ends {
            end[2] = -end[2];
        }
        self
    }

    fn thicker(mut self, by: f64) -> Self {
        self.thick = self.thick.map(|v| v * by);
        self
    }

    /// A piece of the drawing without hollows, as it's seen from there.
    pub(crate) fn turn(&self, piece: &[Pt], sight: Sight) -> Vec<Pt> {
        let (sin, cos) = sight.turn().to_radians().sin_cos();
        // How much of what's thick towards them one sees who looks down.
        let down = sight.round(1.0, 0.0).y;
        let mut points = Vec::with_capacity(piece.len() * 4);
        for p in piece {
            let ([x, up, near], thick) = self.beside(*p);
            let off = *p - pt(x, up);
            let across = off.x * cos;
            // As something oval is as wide as it's seen from there.
            let more = across.hypot(thick * sin) - across.abs() + (LAPS * sin * cos).abs();
            let at = sight.at(x, up + off.y, near) + pt(across, 0.0);
            points.extend([at - pt(more, 0.0), at + pt(more, 0.0)]);
            if down > 0.0 {
                points.extend([-1.0, 1.0].map(|way| at + pt(0.0, way * thick * down)));
            }
        }
        hull(&points)
    }

    /// Where it begins, as it's seen from there.
    pub(crate) fn begins(&self, sight: Sight) -> Pt {
        let [x, up, near] = self.ends[0];
        sight.at(x, up, near)
    }
}

/// The bones of someone standing, for this build.
fn built(bones: &[Bone; 16], build: &Build, usual: &Build) -> [Bone; 16] {
    let belly = mix(1.0, build.waist / usual.waist, 0.6);
    let limbs = build.limbs / usual.limbs;
    let mut bones = *bones;
    for (i, bone) in bones.iter_mut().enumerate() {
        *bone = bone.thicker(match i {
            0 => 1.0,
            1 => belly,
            2 | 3 => build.head() / usual.head(),
            _ => limbs,
        });
    }
    // The belly is over the hips, and those are as thick as the legs.
    bones[0].thick[0] *= limbs;
    bones[0].thick[1] *= belly;
    bones
}

/// The parts of someone who stands, `drawn` with their numbers, as they're seen from there.
pub(crate) fn standing(
    drawn: Vec<Numbered>,
    is_child: bool,
    build: &Build,
    sight: Sight,
) -> (Vec<Numbered>, [Bone; 16]) {
    let (bones, usual) = if is_child {
        (&KID, &CHILD)
    } else {
        (&PERSON, &DRAWN)
    };
    let bones = built(bones, build, usual);
    // The head is one piece, with no dents between its triangles; a bun is another.
    let (mut head, mut drawn): (Vec<_>, Vec<_>) = drawn
        .into_iter()
        .partition(|(i, piece)| *i == HEAD_PART && piece.len() == 3);
    let around: Vec<Pt> = head.drain(..).flat_map(|(_, piece)| piece).collect();
    drawn.push((HEAD_PART, hull(&around)));
    let turned = drawn.into_iter().filter_map(|(i, piece)| {
        let bone = bones.get(i)?;
        Some((i, bone.turn(&piece, sight)))
    });
    (turned.collect(), bones)
}

/// Someone who sits, as they're seen from there, `middle` being that of their drawing.
#[derive(Debug)]
pub(crate) struct Sat {
    pub(crate) trunk: Vec<Vec<Pt>>,
    pub(crate) head: Vec<Vec<Pt>>,
    /// Their right leg and their left one: the thigh, and the calf with the foot.
    pub(crate) legs: [[Vec<Vec<Pt>>; 2]; 2],
    pub(crate) arms: [Vec<Vec<Pt>>; 2],
    pub(crate) shoulders: [Pt; 2],
}

pub(crate) fn sitting(middle: f64, sight: Sight) -> Sat {
    let turn = |(bone, drawn): &Drawn, is_left: bool| {
        let mut bone = if is_left { bone.other_side() } else { *bone };
        for end in &mut bone.ends {
            end[0] -= middle;
        }
        let piece: Vec<Pt> = drawn.iter().map(|(x, y)| pt(*x - middle, *y)).collect();
        bone.turn(&piece, sight)
    };
    let [trunk @ .., head] = &TRUNK;
    let [x, up, near] = SHOULDER;
    Sat {
        trunk: trunk.iter().map(|part| turn(part, false)).collect(),
        head: vec![turn(head, false)],
        legs: SAT.each_ref().map(|[thigh, calf, foot]| {
            [
                vec![turn(thigh, false)],
                vec![turn(calf, false), turn(foot, false)],
            ]
        }),
        arms: [false, true].map(|is_left| RESTS.iter().map(|p| turn(p, is_left)).collect()),
        shoulders: [near, -near].map(|near| sight.at(x - middle, up, near)),
    }
}
