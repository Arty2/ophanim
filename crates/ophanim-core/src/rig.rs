//! The person as they're drawn from the front, with joints: what moves is the same body, cut
//! into slices in that drawing, whose arms and legs turn about their joints. So nobody gets
//! thinner, shorter or another head when they walk off.
//!
//! Centimetres of the drawing: to their left, up, and before them.

use crate::body::{eased, mix};
use crate::build::Build;
use crate::figure::{Figure, Limb, Part, Seen};
use crate::flesh::Spot;
use crate::front::{self, Region};
use crate::geom::{Pt, pt};

/// Where the joints of the leg and of the arm at the left of the drawing are.
const LEG: [Pt; 3] = [pt(-9.5, HIP), pt(-8.0, 49.95), pt(-11.5, 6.95)];
const ARM: [Pt; 3] = [pt(-27.0, 146.0), pt(-32.5, 118.0), pt(-36.5, 97.0)];
/// How high the hips are, and what the head nods about.
const HIP: f64 = 94.8;
const THROAT: f64 = 158.0;
/// How much farther apart the legs begin than that one does, for them to be as wide together as
/// the two that are drawn.
const APART: f64 = 3.5;
/// How far a foot points outwards while they move, degrees.
const OUTWARDS: f64 = 22.0;
/// The first slices of an arm and of a leg that are in the body, and those at the joints.
const IN_BODY: [usize; 2] = [2, 1];
const BENDS: [usize; 2] = [4, 6];
/// The slice at the wrist: half as far turned as the hand beyond it.
const WRIST: usize = 5;
/// How far above the hip the slice is that stays with the body, for a leg that goes back to have
/// no ledge there.
const ABOVE_HIP: f64 = 3.0;
/// The slices of a leg above its foot.
const ABOVE_FOOT: usize = 9;
/// How many slices of an arm or a leg are one with the body.
const JOINTS: [usize; 2] = [2, 5];
/// How far on from one bone to the next each slice is that's at a hip or a knee, for those to
/// be round however far they bend.
const ROUND: [f64; 3] = [0.2, 0.5, 0.8];
/// How far in and up a shoulder goes with an arm that's right up.
const SHRUGS: Pt = pt(3.5, 3.0);
/// How much higher the top of a shoulder gets at most, for it to go straight on into an arm
/// that's up.
const RISES: f64 = 7.0;
/// How far in and down an armpit goes under an arm that's right up, to the side of the body.
const OPENS: Pt = pt(2.5, 4.0);
/// How much the lowest slices of the body go along when it leans.
const PELVIS: [f64; 3] = [0.5, 0.7, 0.9];
/// How much less far back those go, of how far they do, to be within the legs: with the legs
/// down, and how much less still with both thighs up, for the bottom to be round.
const TUCKED: [[f64; 2]; 2] = [[0.16, 0.34], [0.1, 0.05]];
/// The first slice of the body that goes up with a breath, that in the throat, and the head's.
const BREATHES: usize = 4;
const NECK: usize = 8;

/// A slice: the corners around it.
type Ring = Vec<Spot>;

/// How far forward of straight down something is, and how far out it is from how it hangs in the
/// drawing, degrees.
pub(crate) type Turn = [f64; 2];

/// How someone holds themselves.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stance {
    /// How far forward the back leans, and the head.
    pub(crate) lean: f64,
    pub(crate) tilt: f64,
    /// Taller by so much, from the ribs up.
    pub(crate) breath: f64,
    /// The thigh and the calf, and the upper arm and the forearm, their right ones first.
    pub(crate) legs: [[Turn; 2]; 2],
    pub(crate) arms: [[Turn; 2]; 2],
    /// How far up the toes are, and how much they are so with the heel on the floor.
    pub(crate) toes: [f64; 2],
    pub(crate) sits: f64,
    /// How far each palm is turned from how it hangs in the drawing, in quarters: at 1 it's along
    /// the way they go, with a straight forearm, and at 2 the thumb of a raised arm is inwards.
    pub(crate) palms: [f64; 2],
    /// How much they stand as they're drawn, from 0 to 1.
    pub(crate) drawn: f64,
}

/// Someone's slices, from the middle between their hips.
pub(crate) struct Posed {
    body: Vec<Ring>,
    /// Their hair, a bun and tails.
    more: Vec<Vec<Ring>>,
    pub(crate) legs: [Vec<Ring>; 2],
    arms: [Vec<Ring>; 2],
}

/// Which way someone's left, up and ahead go for what's turned so.
struct Frame([Spot; 3]);

impl Frame {
    /// `aside` is to their left, degrees.
    fn turned(ahead: f64, aside: f64) -> Self {
        let (sin, cos) = ahead.to_radians().sin_cos();
        let (out, down) = aside.to_radians().sin_cos();
        Self([
            [down, out, 0.0],
            [-cos * out, cos * down, -sin],
            [-sin * out, sin * down, cos],
        ])
    }

    fn at(&self, from: Spot, off: Spot) -> Spot {
        let Self([left, up, ahead]) = self;
        std::array::from_fn(|i| from[i] + left[i] * off[0] + up[i] * off[1] + ahead[i] * off[2])
    }
}

fn mid(a: f64, b: f64) -> f64 {
    (a + b) / 2.0
}

/// One of the two bones of an arm or a leg: in the drawing, and as it's held.
struct Bone {
    /// Where it begins, and how far to their left of straight down it goes.
    from: Pt,
    hangs: f64,
    at: Spot,
    /// How far ahead and to their left it is now.
    turn: [f64; 2],
    /// How much longer it is than in the drawing.
    longer: f64,
}

impl Bone {
    fn new([from, to]: [Pt; 2], at: Spot, [ahead, out]: Turn, way: f64, long: f64) -> Self {
        let along = to - from;
        let hangs = along.x.atan2(-along.y).to_degrees();
        Self {
            from,
            hangs,
            at,
            turn: [ahead, hangs + out * way],
            longer: long / along.len(),
        }
    }

    fn end(&self, from: Pt, to: Pt) -> Spot {
        let long = (to - from).len() * self.longer;
        let [ahead, aside] = self.turn;
        Frame::turned(ahead, aside).at(self.at, [0.0, -long, 0.0])
    }

    /// A slice that goes along with it.
    fn carry(&self, ring: &Ring) -> Ring {
        self.placed(ring, self.turn, self.hangs)
    }

    /// A slice turned about it, degrees: at 90 to their left, what's at the inside of the left
    /// arm is before it.
    fn rolled(&self, ring: &Ring, turn: f64) -> Ring {
        let (sin, cos) = turn.to_radians().sin_cos();
        let (sin_hangs, cos_hangs) = self.hangs.to_radians().sin_cos();
        let place = |[x, y, before]: &Spot| {
            let off = pt(*x, *y) - self.from;
            // Across the bone and along it.
            let (across, along) = (
                off.x * cos_hangs + off.y * sin_hangs,
                off.y * cos_hangs - off.x * sin_hangs,
            );
            let (across, before) = (across * cos + before * sin, before * cos - across * sin);
            [
                self.from.x + across * cos_hangs - along * sin_hangs,
                self.from.y + along * cos_hangs + across * sin_hangs,
                before,
            ]
        };
        ring.iter().map(place).collect()
    }

    /// The slice where it goes on from something else that's turned so and hangs so in the
    /// drawing, a part of the way from that: halfway it's as thick there.
    fn bend(&self, ring: &Ring, turn: [f64; 2], hangs: f64, part: f64) -> Ring {
        let turn = std::array::from_fn(|i| mix(turn[i], self.turn[i], part));
        self.placed(ring, turn, mix(hangs, self.hangs, part))
    }

    fn placed(&self, ring: &Ring, [ahead, aside]: [f64; 2], hangs: f64) -> Ring {
        let frame = Frame::turned(ahead, aside);
        let place = |[x, y, before]: &Spot| {
            let off = (pt(*x, *y) - self.from).turned(-hangs, Pt::default());
            frame.at(self.at, [off.x, off.y * self.longer, *before])
        };
        ring.iter().map(place).collect()
    }
}

/// How long the thigh, the calf, the upper arm and the forearm are.
pub(crate) type Lengths = [[f64; 2]; 2];

/// Someone of this build who holds themselves so. Their shoulders are so high above the hips.
pub(crate) fn posed(stance: &Stance, build: &Build, lengths: Lengths, shoulder: f64) -> Posed {
    let made = Figure::built(false, build);
    let lean = |part: f64| Frame::turned(-stance.lean * part, 0.0);
    let upper = lean(1.0);
    let on_body = |ring: &Ring, frame: &Frame, up: f64| -> Ring {
        let place = |[x, y, before]: &Spot| frame.at([0.0; 3], [*x, y - HIP + up, *before]);
        ring.iter().map(place).collect()
    };
    let throat = upper.at([0.0; 3], [0.0, THROAT - HIP + stance.breath, 0.0]);
    let on_head = |ring: &Ring, tilt: f64| -> Ring {
        let frame = Frame::turned(-tilt, 0.0);
        let place = |[x, y, before]: &Spot| frame.at(throat, [*x, y - THROAT, *before]);
        ring.iter().map(place).collect()
    };
    let [mut rings, _] = made.body().chains();
    let up = stance
        .legs
        .map(|[[ahead, _], _]| eased((ahead + stance.lean) / 90.0));
    let up = mid(up[0], up[1]);
    for (ring, [down, more]) in rings.iter_mut().zip(TUCKED) {
        for [_, _, before] in ring {
            *before -= before.min(0.0) * (down + more * up);
        }
    }
    let body = rings.iter().enumerate().map(|(i, ring)| {
        if i > NECK {
            on_head(ring, stance.tilt)
        } else if i == NECK {
            on_head(ring, mid(stance.tilt, stance.lean))
        } else {
            let up = if i < BREATHES { 0.0 } else { stance.breath };
            let part = PELVIS.get(i).copied().unwrap_or(1.0);
            on_body(ring, &lean(part), up)
        }
    });
    let body = body.collect();
    let more = made.hair().map(|hair| {
        let [rings, _] = hair.chains();
        rings.iter().map(|r| on_head(r, stance.tilt)).collect()
    });
    let more = more.collect();
    let [[mut leg, _], [mut arm, thumb]] = made.leg_and_arm().map(Limb::chains);
    // The thumb goes on from the fingers, through the hand.
    arm.extend(thumb);
    // The hip once more, which stays with the body: so it's round when the leg goes up.
    leg.insert(IN_BODY[1], leg[IN_BODY[1]].clone());
    let sides = [-1.0, 1.0];
    // The other side is the same one in a mirror.
    let mirrored = |rings: &[Ring], way: f64| -> Vec<Ring> {
        let turned = |[x, y, before]: &Spot| [-x * way, *y, *before];
        let rings = rings.iter().map(|ring| ring.iter().map(turned).collect());
        rings.collect()
    };
    let joints = |of: [Pt; 3], region: Region, way: f64| {
        of.map(|p| front::moved(false, region, p, build))
            .map(|p| pt(-p.x * way, p.y))
    };
    // From the body into two bones.
    let limb = |rings: &[Ring], which: usize, [a, b, c]: [Pt; 3], at: Spot, i: usize| {
        // Only the legs begin elsewhere than in the drawing.
        let out = if which == 0 { 0.0 } else { at[0] - a.x };
        let turns = [&stance.arms, &stance.legs][which][i];
        let long = lengths[which];
        let first = Bone::new([a, b], at, turns[0], sides[i], long[0]);
        let mut second = Bone::new([b, c], first.end(a, b), turns[1], sides[i], long[1]);
        let palms = if which == 0 { stance.palms[i] } else { 0.0 };
        second.turn[1] -= second.hangs * (1.0 - (1.0 - palms).abs());
        // The leg has its hip twice.
        let (inner, goes, bends) = (IN_BODY[which], IN_BODY[which] + which, BENDS[which]);
        let up = if which == 0 { stance.breath } else { 0.0 };
        let round: &[f64] = if which == 0 { &[0.5] } else { &ROUND };
        let rings = rings.iter().enumerate().flat_map(|(n, ring)| {
            // As far out as the hip, or that would end in a ledge.
            let beside = |ring: &Ring| -> Ring {
                let aside = |[x, y, before]: &Spot| [x + out, *y, *before];
                ring.iter().map(aside).collect()
            };
            if n == goes {
                let turn = [-stance.lean, first.hangs];
                let bent = round
                    .iter()
                    .map(|part| first.bend(ring, turn, first.hangs, *part));
                return bent.collect();
            }
            if n == bends {
                let bent = round.iter();
                let bent = bent.map(|part| second.bend(ring, first.turn, first.hangs, *part));
                return bent.collect();
            }
            vec![if n < inner {
                on_body(&beside(ring), &upper, up)
            } else if n < goes {
                on_body(&beside(ring), &lean(PELVIS[1]), ABOVE_HIP)
            } else if n < bends {
                first.carry(ring)
            } else {
                let part = if n == WRIST { 0.5 } else { 1.0 };
                second.carry(&second.rolled(ring, 90.0 * palms * part * sides[i]))
            }]
        });
        (rings.collect::<Vec<Ring>>(), second.end(b, c))
    };
    let arms = [0, 1].map(|i| {
        let joints = joints(ARM, Region::Hanging, sides[i]);
        let [ahead, out] = stance.arms[i][0];
        let up = -ahead.to_radians().cos() * out.to_radians().cos();
        let shrugs = SHRUGS * up.max(0.0);
        let at = [
            joints[0].x - shrugs.x * sides[i],
            shoulder + stance.breath + shrugs.y,
            0.0,
        ];
        let at = upper.at([0.0; 3], at);
        let mut rings = limb(&mirrored(&arm, sides[i]), 0, joints, at, i).0;
        fill_shoulder(
            &mut rings,
            RISES * eased((up + 0.5) / 0.6),
            pt(-sides[i] * OPENS.x, -OPENS.y) * eased((up - 0.2) / 0.6),
        );
        // Straight out, the arm has no dent where it leaves the shoulder.
        let is_out = eased((up + 1.0) / 0.4) * (1.0 - eased((up - 0.3) / 0.4));
        fill_dent(&mut rings[IN_BODY[0] - 1..=IN_BODY[0] + 1], is_out);
        rings
    });
    let legs = [0, 1].map(|i| {
        let way = sides[i];
        let joints = joints(LEG, Region::LeftLeg, way);
        let rings = mirrored(&leg, way);
        let apart = APART * build.hips * (1.0 - stance.drawn) * way;
        let hip = [joints[0].x + apart, 0.0, 0.0];
        let (above, foot) = rings.split_at(ABOVE_FOOT);
        let (mut leg, ankle) = limb(above, 1, joints, hip, i);
        let foot = foot.iter().map(|r| {
            let [ankle_was, up] = [joints[2], pt(stance.toes[i], stance.sits)];
            self::foot(r, ankle_was, ankle, up, way, stance.drawn)
        });
        leg.extend(foot);
        leg
    });
    Posed {
        body,
        more,
        legs,
        arms,
    }
}

/// A slice of a foot at its ankle, with its toes so far up, about the heel by a part. It points
/// as far outwards as it's drawn, or less.
fn foot(ring: &Ring, was: Pt, at: Spot, toes: Pt, way: f64, drawn: f64) -> Ring {
    /// How far outwards it's drawn, degrees.
    const DRAWN: f64 = 46.85;
    let (sin, cos) = (DRAWN * way).to_radians().sin_cos();
    let out = OUTWARDS + (DRAWN - OUTWARDS) * drawn;
    let (aside, ahead) = (out * way).to_radians().sin_cos();
    // Across it, and along it from the ankle.
    let flat = |[x, _, before]: &Spot| {
        let x = x - was.x;
        (x * cos - before * sin, x * sin + before * cos)
    };
    let back = ring.iter().map(|spot| flat(spot).1).fold(0.0, f64::min);
    let heel = pt(back, -was.y) * toes.y;
    let place = |spot: &Spot| {
        let ((across, along), y) = (flat(spot), spot[1]);
        let p = pt(along, y - was.y).turned(toes.x, heel);
        [
            at[0] + across * ahead + p.x * aside,
            at[1] + p.y,
            at[2] - across * aside + p.x * ahead,
        ]
    };
    ring.iter().map(place).collect()
}

/// Has the top of the shoulder go straight on from the neck to an arm that's up, and not dip
/// between them, by raising it so far at most; and has the side of the body go on
/// into it, by moving the armpit so far to their left and up.
fn fill_shoulder(arm: &mut [Ring], most: f64, armpit: Pt) {
    let [from, joints @ .., to] = &mut arm[..=IN_BODY[0] + 1] else {
        return;
    };
    for ring in joints {
        let ys = || ring.iter().map(|p| p[1]);
        let (low, high) = (ys().fold(f64::MAX, f64::min), ys().fold(f64::MIN, f64::max));
        for (p, (a, b)) in ring.iter_mut().zip(from.iter().zip(to.iter())) {
            let level = |to: &Spot| pt(to[0] - a[0], to[2] - a[2]);
            let (along, off) = (level(b), level(p));
            let far = along.x * along.x + along.y * along.y;
            let part = (off.x * along.x + off.y * along.y) / far.max(1.0);
            let line = a[1] + (b[1] - a[1]) * part.clamp(0.0, 1.0);
            // How far up the slice, from -1 to 1.
            let height = (2.0 * p[1] - low - high) / (high - low).max(1.0);
            let low = armpit * (-height).max(0.0);
            p[0] += low.x;
            p[1] += (line - p[1]).clamp(0.0, most) * height.max(0.0) + low.y;
        }
    }
}

/// Raises the middle one of three slices by a part of how far its top is below the line from
/// that of the one before it to that of the one after it.
fn fill_dent(rings: &mut [Ring], part: f64) {
    let [before, ring, after] = rings else {
        return;
    };
    let top = |ring: &Ring| ring.iter().copied().max_by(|a, b| a[1].total_cmp(&b[1]));
    let (Some(a), Some(p), Some(b)) = (top(before), top(ring), top(after)) else {
        return;
    };
    let level = |to: Spot| pt(to[0] - a[0], to[2] - a[2]);
    let (along, off) = (level(b), level(p));
    let at = (off.dot(along) / along.dot(along).max(1.0)).clamp(0.0, 1.0);
    let more = (a[1] + (b[1] - a[1]) * at - p[1]).max(0.0) * part;
    let low = ring.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    for spot in ring.iter_mut() {
        spot[1] += more * (spot[1] - low) / (p[1] - low).max(1.0);
    }
}

impl Posed {
    /// How far below the hips their feet go.
    pub(crate) fn lowest(&self) -> f64 {
        let ys = self.legs.iter().flatten().flatten().map(|p| p[1]);
        ys.fold(0.0, f64::min)
    }

    /// As they're seen: the body, their right leg and the left one, the right arm and the left
    /// one, and their hair.
    pub(crate) fn seen(&self, see: &impl Fn(Spot) -> Seen) -> Vec<Part> {
        let body = std::iter::once((&self.body, 0));
        let [arm, leg] = JOINTS;
        let legs = self.legs.iter().map(|l| (l, leg));
        let limbs = legs.chain(self.arms.iter().map(|l| (l, arm)));
        let more = self.more.iter().map(|l| (l, l.len()));
        let all = body.chain(limbs).chain(more);
        all.map(|(rings, joined)| Part::around(rings, joined, see))
            .collect()
    }
}

/// The first piece of a leg that's below its knee.
const KNEE: usize = 9;

/// How many pieces a leg or an arm has down to its knee or elbow, by which part of
/// [`Posed::seen`] it is.
pub(crate) fn upper(part: usize) -> usize {
    if part < 3 { KNEE } else { BENDS[0] }
}

/// The number that [`front::pieces`] gives to what's between two slices, by which part of
/// [`Posed::seen`] it's in: the piece of the drawing it becomes.
pub(crate) fn number(part: usize, piece: usize) -> usize {
    /// The first piece of a leg that's its foot.
    const FOOT: usize = 12;
    let among = |from: usize, ends: [usize; 2]| from + ends.iter().filter(|e| piece >= **e).count();
    /// The piece of an arm that's its thumb.
    const THUMB: usize = 9;
    match part {
        0 => match piece {
            0..=2 => 0,
            3..=4 => 1,
            5..=6 => front::ABOVE_ARMPITS,
            7 => 2,
            _ => front::HEAD_PART,
        },
        1 => among(4, [KNEE, FOOT]),
        2 => among(7, [KNEE, FOOT]),
        3 if piece < IN_BODY[0] => front::HANGING_SHOULDER,
        4 if piece < IN_BODY[0] => front::LIFTED_SHOULDER,
        3 if piece == THUMB => front::HANGING_THUMB,
        4 if piece == THUMB => front::LIFTED_THUMB,
        // The left arm is the one that's raised in the drawing.
        3 => among(13, [4, 5]),
        4 => among(10, [4, 5]),
        _ => front::HEAD_PART,
    }
}
