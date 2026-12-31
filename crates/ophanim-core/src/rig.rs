//! The person as they're drawn from the front, with joints: what moves is the same body, cut
//! into slices in that drawing, whose arms and legs turn about their joints. So nobody gets
//! thinner, shorter or another head when they walk off.
//!
//! Centimetres of the drawing: to their left, up, and before them.

use crate::body::{eased, mix};
use crate::bones::{Bones, Turn};
use crate::build::Build;
use crate::figure::{Figure, Limb, Part, Seen};
use crate::flesh::Spot;
use crate::front::{self, Region};
use crate::geom::{Pt, pt};

/// Where the joints of the leg and of the arm at the left of the drawing are.
const LEG: [Pt; 3] = [pt(-9.5, HIP), pt(-8.0, 49.95), pt(-11.5, 6.95)];
const ARM: [Pt; 3] = [pt(-27.0, 146.0), pt(-32.5, 118.0), pt(-36.5, 97.0)];
/// And those of the arm that's raised.
const RAISED_ARM: [Pt; 3] = [pt(25.0, 149.0), pt(25.5, 180.5), pt(23.5, 202.0)];
/// How far out from how it would hang that one's upper arm and its forearm are, degrees.
pub(crate) const RAISED: [f64; 2] = [168.0, 174.5];
/// How high the hips are, and what the head nods about.
const HIP: f64 = 94.8;
const THROAT: f64 = 158.0;
/// How high the back bends besides at the hips.
const RIBS: f64 = 113.0;
/// How much farther apart the legs begin than that one does, for them to be as wide together as
/// the two that are drawn.
const APART: f64 = 3.5;
/// How far a foot points outwards while they move, degrees.
const OUTWARDS: f64 = 22.0;
/// How far outwards it's drawn, degrees.
const FOOT_DRAWN: f64 = 46.85;
/// The first slices of an arm and of a leg that are in the body, and those at the joints.
const IN_BODY: [usize; 2] = [2, 1];
const BENDS: [usize; 2] = [4, 6];
/// The slice at the wrist: half as far turned as the hand beyond it.
const WRIST: usize = 5;
/// How far above the hip the slice is that stays with the body, for a leg that goes back to have
/// no ledge there.
const ABOVE_HIP: f64 = 3.0;
/// How wide it is there at most, of how wide the body is: with the same side they'd both have a
/// line.
const JUST_IN: f64 = 0.95;
/// The slices of a leg above its foot.
const ABOVE_FOOT: usize = 9;
/// How many slices of an arm or a leg are one with the body.
const JOINTS: [usize; 2] = [2, 5];
/// How far on from one bone to the next each slice is that's at a hip or a knee, for those to
/// be round however far they bend.
const ROUND: [f64; 3] = [0.2, 0.5, 0.8];
/// How far in and up a shoulder goes with an arm that's right up, and how far ahead with one
/// that's straight ahead.
const SHRUGS: Pt = pt(3.5, 3.5);
const GOES_AHEAD: f64 = 3.5;
/// How much of that the slices of an arm that are in the body go along.
const ALONG_CHEST: [f64; 2] = [0.0, 0.9];
/// How far the shoulder of a raised arm goes along as the arm swings, to the side and down,
/// centimetres for each of how far it does; and at most.
const SWINGS: Pt = pt(14.0, 10.0);
const SWINGS_MOST: f64 = 0.1;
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
/// The slices of the body with the armpits at its sides, and with the shoulders.
const ARMPITS: usize = 5;
const SHOULDERS: usize = 6;
/// How high up someone is all the way over to where they sway.
const SWAYS: f64 = 145.0;
/// Which corner of each slice of the raised arm is where the first one of the other arm gets, once
/// that's as far up with its hand turned over.
const GOES_ON: [usize; 11] = [0, 0, 0, 0, 0, 4, 8, 8, 8, 8, 8];

/// A slice: the corners around it.
type Ring = Vec<Spot>;

/// How far forward of straight down something is, and how far out it is from how it hangs in the
/// drawing, degrees.
pub(crate) type Angles = [f64; 2];

/// How someone holds themselves, in the angles that Ophanim's own movements are made of.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stance {
    /// How far forward the back leans, and the head.
    pub(crate) lean: f64,
    pub(crate) tilt: f64,
    /// How far to their left the head is.
    pub(crate) aside: f64,
    /// The thigh and the calf, and the upper arm and the forearm, their right ones first.
    pub(crate) legs: [[Angles; 2]; 2],
    pub(crate) arms: [[Angles; 2]; 2],
    /// How far up the toes are.
    pub(crate) toes: [f64; 2],
    /// How far each palm is turned from how it hangs in the drawing, in quarters: at 1 it's along
    /// the way they go, with a straight forearm, and at 2 the thumb of a raised arm is inwards.
    pub(crate) palms: [f64; 2],
    /// How far round to before them the left arm is, about what's straight up, degrees.
    pub(crate) forward: f64,
}

/// What's of a body and not of its bones.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Held {
    /// Taller by so much, from the ribs up.
    pub(crate) breath: f64,
    /// How much their toes are up with the heel on the floor.
    pub(crate) sits: f64,
    /// How much they stand as they're drawn, from 0 to 1.
    pub(crate) drawn: f64,
    /// How much their left arm is the one that's raised in the drawing, from 0 to 1.
    pub(crate) raised: f64,
    /// Their weight to their left, at the shoulders.
    pub(crate) sway: f64,
}

/// To which side their right and their left are.
const SIDES: [f64; 2] = [-1.0, 1.0];
/// How far an arm at rest is from straight down, degrees: straight out.
const OUT: f64 = 90.0;

/// Where the joints of an arm or a leg are at one of their sides, of someone of this build.
fn joints(of: [Pt; 3], region: Region, way: f64, build: &Build) -> [Pt; 3] {
    of.map(|p| front::moved(false, region, p, build))
        .map(|p| pt(-p.x * way, p.y))
}

/// How far to their left of straight down a bone goes in the drawing, degrees.
fn hangs(from: Pt, to: Pt) -> f64 {
    let along = to - from;
    along.x.atan2(-along.y).to_degrees()
}

fn turned(ahead: f64, aside: f64) -> Turn {
    Turn::about(2, aside).of(Turn::about(0, -ahead))
}

/// The turns of an arm that hangs so in the drawing, in the room, with its palm turned so far.
fn arm_turns([up, low]: [Angles; 2], [upper, fore]: [f64; 2], palm: f64, way: f64) -> [Turn; 3] {
    let upper = turned(up[0], upper + up[1] * way);
    // A palm that's along the way they go has its forearm so too.
    let still = (1.0 - palm).abs();
    let lower = turned(low[0], fore * still + low[1] * way);
    let hand = lower.of(Turn::about(1, OUT * palm * way));
    [upper, lower, hand].map(|t| t.of(Turn::about(2, -OUT * way)))
}

fn both_hang([a, b, c]: [Pt; 3]) -> [f64; 2] {
    [hangs(a, b), hangs(b, c)]
}

/// How far to their left of straight down the arm of the drawing goes, at one of their sides.
fn drawn_hangs(way: f64) -> [f64; 2] {
    both_hang(ARM.map(|p| pt(-p.x * way, p.y)))
}

impl Stance {
    /// The turns of the bones of someone of this build.
    pub(crate) fn bones(&self, build: &Build, drawn: f64) -> Bones {
        let back = turned(-self.lean, 0.0);
        let arms = [0, 1].map(|i| {
            let way = SIDES[i];
            let palm = self.palms[i];
            let own = both_hang(joints(ARM, Region::Hanging, way, build));
            // Around a belly it hangs farther out, but it's raised as anyone's is.
            let (usual, part) = (drawn_hangs(way), (palm - 1.0).clamp(0.0, 1.0));
            let hangs = [0, 1].map(|k| mix(own[k], usual[k], part));
            let turns = arm_turns(self.arms[i], hangs, palm, way);
            let round = Turn::about(1, -self.forward * way * i as f64);
            turns.map(|turn| round.of(turn))
        });
        let legs = [0, 1].map(|i| {
            let way = SIDES[i];
            let [a, b, c] = joints(LEG, Region::LeftLeg, way, build);
            let [[up, out], [low, low_out]] = self.legs[i];
            let outwards = OUTWARDS + (FOOT_DRAWN - OUTWARDS) * drawn;
            [
                turned(up, hangs(a, b) + out * way),
                turned(low, hangs(b, c) + low_out * way),
                Turn::about(1, outwards * way).of(Turn::about(0, -self.toes[i])),
            ]
        });
        Bones::from_room(&Bones {
            hips: Turn::NONE,
            spine: back,
            chest: back,
            neck: turned(-mid(self.tilt, self.lean), self.aside / 2.0),
            head: turned(-self.tilt, self.aside),
            arms,
            legs,
        })
    }
}

/// Someone's slices, from the middle between their hips.
pub(crate) struct Posed {
    body: Vec<Ring>,
    /// Their hair, a bun and tails.
    more: Vec<Vec<Ring>>,
    pub(crate) legs: [Vec<Ring>; 2],
    arms: [Vec<Ring>; 2],
}

fn mid(a: f64, b: f64) -> f64 {
    (a + b) / 2.0
}

fn sum(a: Spot, b: Spot) -> Spot {
    std::array::from_fn(|i| a[i] + b[i])
}

/// One of the bones of an arm or a leg: in the drawing, and as it's held.
struct Bone {
    /// Where it begins, and how far to their left of straight down it goes.
    from: Pt,
    hangs: f64,
    at: Spot,
    /// As if it hung straight down in the drawing: so what's between two bones bends in one plane
    /// with them.
    turn: Turn,
    /// How much longer it is than in the drawing.
    longer: f64,
}

impl Bone {
    /// `turn` is from how it's at rest, which is `rest` degrees to their left of straight down.
    fn new([from, to]: [Pt; 2], at: Spot, turn: Turn, rest: f64, long: f64) -> Self {
        let hangs = hangs(from, to);
        Self {
            from,
            hangs,
            at,
            turn: straight(turn, rest, hangs),
            longer: long / (to - from).len(),
        }
    }

    fn end(&self, to: Pt) -> Spot {
        self.put(self.turn, self.hangs, [to.x, to.y, 0.0])
    }

    /// What goes on from its end, turned so.
    fn next(&self, to: Pt, turn: Turn) -> Self {
        Self {
            from: to,
            at: self.end(to),
            turn,
            ..*self
        }
    }

    /// A slice that goes along with it.
    fn carry(&self, ring: &Ring) -> Ring {
        self.placed(ring, self.turn, self.hangs)
    }

    /// The slice where it goes on from something else that's turned so and hangs so in the
    /// drawing, a part of the way from that: halfway it's as thick there. `by` is about how far it
    /// is turned from that.
    fn bend(&self, ring: &Ring, turn: Turn, hangs: f64, part: f64, by: Turn) -> Ring {
        let turn = turn.between_by(self.turn, part, by);
        self.placed(ring, turn, mix(hangs, self.hangs, part))
    }

    fn placed(&self, ring: &Ring, turn: Turn, hangs: f64) -> Ring {
        ring.iter().map(|p| self.put(turn, hangs, *p)).collect()
    }

    fn put(&self, turn: Turn, hangs: f64, [x, y, before]: Spot) -> Spot {
        let aside = Turn::about(2, hangs);
        let [x, y, before] = aside.back().at([x - self.from.x, y - self.from.y, before]);
        sum(self.at, aside.at(turn.at([x, y * self.longer, before])))
    }
}

/// A bone's turn as if it hung straight down in the drawing and at rest.
fn straight(turn: Turn, rest: f64, hangs: f64) -> Turn {
    Turn::about(2, -hangs).of(turn).of(Turn::about(2, rest))
}

/// How long the thigh, the calf, the upper arm and the forearm are.
pub(crate) type Lengths = [[f64; 2]; 2];

/// Someone of this build whose bones are turned so. Their shoulders are so high above the hips.
pub(crate) fn posed(
    bones: &Bones,
    held: &Held,
    build: &Build,
    lengths: Lengths,
    shoulder: f64,
) -> Posed {
    let made = Figure::built(false, build);
    // All of it's turned with the hips in the end.
    let hips = bones.hips;
    let bones = Bones {
        hips: Turn::NONE,
        ..*bones
    };
    let bones = bones.in_room();
    let (spine, breath) = (bones.spine, held.breath);
    let all = |ring: &Ring, place: &dyn Fn(Spot) -> Spot| ring.iter().map(|p| place(*p)).collect();
    // From the hips, and from the ribs, which are on the spine.
    let on_hips = |turn: Turn, [x, y, before]: Spot, up: f64| turn.at([x, y - HIP + up, before]);
    let ribs = on_hips(spine, [0.0, RIBS, 0.0], 0.0);
    let on_chest = |[x, y, before]: Spot| sum(ribs, bones.chest.at([x, y - RIBS + breath, before]));
    let throat = on_chest([0.0, THROAT, 0.0]);
    let on_head = |ring: &Ring, turn: Turn| -> Ring {
        all(ring, &|[x, y, before]| {
            sum(throat, turn.at([x, y - THROAT, before]))
        })
    };
    let [mut rings, _] = made.body().chains();
    let up = bones.legs.map(|[thigh, ..]| {
        let [_, down, ahead] = spine.back().of(thigh).at([0.0, -1.0, 0.0]);
        eased(ahead.atan2(-down).to_degrees() / 90.0)
    });
    let up = mid(up[0], up[1]);
    for (ring, [down, more]) in rings.iter_mut().zip(TUCKED) {
        for [_, _, before] in ring {
            *before -= before.min(0.0) * (down + more * up);
        }
    }
    // The corners of the body that the arms go over into, under them and on top.
    let corners = |slice: usize| {
        SIDES.map(|way| {
            let far = rings[slice].iter().copied();
            let far = far.max_by(|a, b| (a[0] * way).total_cmp(&(b[0] * way)));
            far.map_or([0.0; 3], |[x, y, _]| on_chest([x, y, 0.0]))
        })
    };
    let (armpits, shoulders) = (corners(ARMPITS), corners(SHOULDERS));
    let pelvis = |i: usize| match PELVIS.get(i) {
        Some(part) => Turn::NONE.between(spine, *part),
        None => spine,
    };
    let body = rings.iter().enumerate().map(|(i, ring)| {
        if i > NECK {
            on_head(ring, bones.head)
        } else if i == NECK {
            on_head(ring, bones.neck)
        } else if i < BREATHES {
            all(ring, &|p| on_hips(pelvis(i), p, 0.0))
        } else {
            all(ring, &on_chest)
        }
    });
    let body = body.collect();
    let more = made.hair().map(|hair| {
        let [rings, _] = hair.chains();
        rings.iter().map(|r| on_head(r, bones.head)).collect()
    });
    let more = more.collect();
    let [[mut leg, _], [mut arm, thumb]] = made.leg_and_arm().map(Limb::chains);
    // The thumb goes on from the fingers, through the hand.
    arm.extend(thumb);
    // The hip once more, which stays with the body: so it's round when the leg goes up.
    leg.insert(IN_BODY[1], leg[IN_BODY[1]].clone());
    // The other side is the same one in a mirror.
    let mirrored = |rings: &[Ring], way: f64| -> Vec<Ring> {
        let turned = |[x, y, before]: &Spot| [-x * way, *y, *before];
        let rings = rings.iter().map(|ring| ring.iter().map(turned).collect());
        rings.collect()
    };
    let [other_leg, other_arm] = made.other_leg_and_arm().map(Limb::chains);
    let mut arms = [0, 1].map(|i| {
        let (way, [upper, lower, hand]) = (SIDES[i], bones.arms[i]);
        let [a, b, c] = joints(ARM, Region::Hanging, way, build);
        let rest = OUT * way;
        // How far up it goes, from -1 to 1, as it hangs in the drawing.
        let [_, up, _] = straight(upper, rest, hangs(a, b)).at([0.0, -1.0, 0.0]);
        // The shoulder goes along from the start: up, and to where the arm goes.
        let along = eased((up + 1.0) / 1.6);
        let [_, _, ahead] = upper.at([way, 0.0, 0.0]);
        let shrugs = [
            -SHRUGS.x * up.max(0.0) * way,
            SHRUGS.y * along,
            GOES_AHEAD * ahead * along,
        ];
        let at = on_chest(sum([a.x, shoulder + HIP, 0.0], shrugs));
        let [upper_long, lower_long] = lengths[0];
        let first = Bone::new([a, b], at, upper, rest, upper_long);
        let second = Bone::new([b, c], first.end(b), lower, rest, lower_long);
        let hand = second.next(c, straight(hand, rest, second.hangs));
        // A hand turns over inwards by up to half a round, which is as far as outwards.
        let inwards = Turn::about(1, OUT * way);
        let half = second.turn.between_by(hand.turn, 0.5, inwards);
        let wrist = second.next(c, half);
        let rings = mirrored(&arm, way).into_iter().enumerate();
        let rings = rings.map(|(n, ring)| match n {
            _ if n < IN_BODY[0] => {
                let shrugs = shrugs.map(|v| v * ALONG_CHEST[n]);
                all(&ring, &|p| on_chest(sum(p, shrugs)))
            }
            // An arm goes up by the side, and may go on over the head.
            _ if n == IN_BODY[0] => {
                first.bend(&ring, bones.chest, first.hangs, 0.5, Turn::about(2, rest))
            }
            _ if n < BENDS[0] => first.carry(&ring),
            _ if n == BENDS[0] => second.bend(&ring, first.turn, first.hangs, 0.5, Turn::NONE),
            WRIST => wrist.carry(&ring),
            _ => hand.carry(&ring),
        });
        let mut rings: Vec<Ring> = rings.collect();
        let [inner, next, ..] = &mut *rings else {
            return rings;
        };
        rise_past(next, inner, shoulders[i]);
        fill_shoulder(
            &mut rings,
            RISES * eased((up + 0.5) / 0.6),
            pt(-way * OPENS.x, -OPENS.y) * eased((up - 0.2) / 0.6),
        );
        // Straight out, the arm has no dent where it leaves the shoulder.
        let is_out = eased((up + 1.0) / 0.4) * (1.0 - eased((up - 0.3) / 0.4));
        fill_dent(&mut rings[IN_BODY[0] - 1..=IN_BODY[0] + 1], is_out);
        rings
    });
    if held.raised > 0.0 {
        let drawn = raised_arm(other_arm, bones.arms[1], build, &on_chest);
        for ((ring, to), from) in arms[1].iter_mut().zip(&drawn).zip(GOES_ON) {
            become_drawn(ring, to, |i| i + from, held.raised);
        }
    }
    // Under an arm that's out the side of the body goes on into it, without a notch.
    for (i, arm) in arms.iter_mut().enumerate() {
        let hangs = joints(ARM, Region::Hanging, SIDES[i], build);
        let hangs = self::hangs(hangs[0], hangs[1]);
        let turn = straight(bones.arms[i][0], OUT * SIDES[i], hangs);
        let [_, up, _] = turn.at([0.0, -1.0, 0.0]);
        let is_out = eased((up + 0.98) / 0.25);
        let [inner, next, joint, ..] = &mut **arm else {
            continue;
        };
        reach_down(inner, armpits[i], is_out);
        // The one after it is on the way from there to the arm, unless that's right up.
        let low = joint.iter().min_by(|a, b| a[1].total_cmp(&b[1]));
        let on = eased((up + 0.3) / 0.6) * 0.5;
        let mut to = low.map_or(armpits[i], |low| {
            std::array::from_fn(|k| mix(armpits[i][k], low[k], on))
        });
        // Never farther in than the body: someone broad has their armpit beyond the arm's.
        if (to[0] - armpits[i][0]) * SIDES[i] < 0.0 {
            to[0] = armpits[i][0];
        }
        reach_down(next, to, is_out * (1.0 - eased((up - 0.4) / 0.4)));
    }
    // The slice of a leg that's in the body above the hip is never wider than that there, or it
    // would end in a notch.
    let around = [1, 2].map(|n| {
        let ends = |i: usize| {
            let all = rings[n].iter().map(|p| p[i]);
            [
                all.clone().fold(f64::MAX, f64::min),
                all.fold(f64::MIN, f64::max),
            ]
        };
        [ends(0), ends(1), ends(2)]
    });
    let within = |[x, y, before]: Spot| {
        let [low, high] = around.map(|[_, [a, b], _]| mid(a, b));
        let part = ((y + ABOVE_HIP - low) / (high - low)).clamp(0.0, 1.0);
        let [aside, ahead] = [0, 2].map(|i| {
            let [from, to] = [0, 1].map(|end| mix(around[0][i][end], around[1][i][end], part));
            (mid(from, to), (to - from) / 2.0)
        });
        let off = pt((x - aside.0) / aside.1, (before - ahead.0) / ahead.1);
        let off = off * (JUST_IN / off.len().max(JUST_IN));
        [aside.0 + off.x * aside.1, y, ahead.0 + off.y * ahead.1]
    };
    let mut legs: [Vec<Ring>; 2] = [0, 1].map(|i| {
        let (way, [upper, lower, foot]) = (SIDES[i], bones.legs[i]);
        let [a, b, c] = joints(LEG, Region::LeftLeg, way, build);
        let rings = mirrored(&leg, way);
        let apart = APART * build.hips * (1.0 - held.drawn) * way;
        let [upper_long, lower_long] = lengths[1];
        let hip = [a.x + apart, 0.0, 0.0];
        let first = Bone::new([a, b], hip, upper, 0.0, upper_long);
        let second = Bone::new([b, c], first.end(b), lower, 0.0, lower_long);
        let ankle = second.end(c);
        let round = |ring: &Ring, bone: &Bone, turn: Turn| -> Vec<Ring> {
            let bent = |part: &f64| bone.bend(ring, turn, first.hangs, *part, Turn::NONE);
            ROUND.iter().map(bent).collect()
        };
        // As far out as the hip, or that would end in a ledge.
        let beside = |[x, y, before]: Spot| [x + apart, y, before];
        // Who walks has their legs farther apart, and those wider than the body there.
        let as_drawn = |p: Spot| {
            let to = within(p);
            std::array::from_fn(|k| mix(p[k], to[k], held.drawn))
        };
        // It has its hip twice.
        let goes = IN_BODY[1] + 1;
        let (above, below) = rings.split_at(ABOVE_FOOT);
        let above = above.iter().enumerate().flat_map(|(n, ring)| match n {
            _ if n < IN_BODY[1] => vec![all(ring, &|p| on_hips(spine, beside(p), 0.0))],
            _ if n < goes => vec![all(ring, &|p| {
                on_hips(pelvis(1), as_drawn(beside(p)), ABOVE_HIP)
            })],
            _ if n == goes => round(ring, &first, spine),
            _ if n < BENDS[1] => vec![first.carry(ring)],
            _ if n == BENDS[1] => round(ring, &second, first.turn),
            _ => vec![second.carry(ring)],
        });
        let below = below.iter();
        let below = below.map(|ring| self::foot(ring, c, ankle, foot, way, held.sits));
        above.chain(below).collect()
    });
    if held.drawn > 0.0 {
        let [mut rings, _] = other_leg;
        rings.insert(IN_BODY[1], rings[IN_BODY[1]].clone());
        let drawn = rings.iter().enumerate().flat_map(|(n, ring)| {
            let up = if n == IN_BODY[1] { ABOVE_HIP } else { 0.0 };
            let is_joint = n == IN_BODY[1] + 1 || n == BENDS[1];
            let ring: Ring = all(ring, &|p| {
                let [x, y, before] = if up > 0.0 { within(p) } else { p };
                [x, y - HIP + up, before]
            });
            std::iter::repeat_n(ring, if is_joint { ROUND.len() } else { 1 })
        });
        // The other leg is in a mirror, so its corners go round the other way.
        for (ring, to) in legs[1].iter_mut().zip(drawn) {
            become_drawn(ring, &to, |i| to.len() * 3 / 2 - i, held.drawn);
        }
    }
    let mut posed = Posed {
        body,
        more,
        legs,
        arms,
    };
    if hips != Turn::NONE || held.sway != 0.0 {
        let limbs = posed.legs.iter_mut().chain(&mut posed.arms);
        let all = limbs.chain(&mut posed.more).flatten();
        for spot in posed.body.iter_mut().chain(all).flatten() {
            spot[0] += held.sway * eased((spot[1] + HIP) / SWAYS);
            *spot = hips.at(*spot);
        }
    }
    posed
}

/// Moves a slice by a part to that of the drawing, whose corner for each of its own is `which`.
fn become_drawn(ring: &mut Ring, to: &Ring, which: impl Fn(usize) -> usize, part: f64) {
    for (i, spot) in ring.iter_mut().enumerate() {
        let to = to[which(i) % to.len()];
        *spot = std::array::from_fn(|k| mix(spot[k], to[k], part));
    }
}

/// The slices of the arm that's raised in the drawing, as many as the other one has, with its bones
/// turned so.
fn raised_arm(
    [mut rings, mut thumb]: [Vec<Ring>; 2],
    bones: [Turn; 3],
    build: &Build,
    on_chest: &dyn Fn(Spot) -> Spot,
) -> Vec<Ring> {
    let left = SIDES[1];
    let angles = RAISED.map(|out| [0.0, out]);
    let drawn = arm_turns(angles, drawn_hangs(left), 2.0, left);
    // How far each is from how it's drawn.
    let [upper, lower, hand] = [0, 1, 2].map(|i| bones[i].of(drawn[i].back()));
    let [a, b, c] = RAISED_ARM.map(|p| front::moved(false, Region::Lifted, p, build));
    // Between the body and the shoulder it has one less.
    let between = rings[0].iter().zip(&rings[1]);
    let between = between.map(|(a, b)| std::array::from_fn(|i| mid(a[i], b[i])));
    let between = between.collect();
    rings.insert(1, between);
    // It's drawn from its tip.
    thumb.reverse();
    rings.extend(thumb);
    let from = |joint: Pt, at: Spot, turn: Turn, [x, y, before]: Spot| {
        sum(at, turn.at([x - joint.x, y - joint.y, before]))
    };
    // As the arm swings its shoulder goes along a little: inwards it's higher.
    let [aside, ..] = upper.at([0.0, 1.0, 0.0]);
    let aside = aside.clamp(-SWINGS_MOST, SWINGS_MOST);
    let swings = [SWINGS.x * aside, -SWINGS.y * aside, 0.0];
    let shoulder = on_chest(sum([a.x, a.y, 0.0], swings));
    let elbow = from(a, shoulder, upper, [b.x, b.y, 0.0]);
    let wrist = from(b, elbow, lower, [c.x, c.y, 0.0]);
    let place = |(n, ring): (usize, &Ring)| -> Ring {
        let place = |p: &Spot| match n {
            0 => on_chest(*p),
            _ if n < IN_BODY[0] => on_chest(sum(*p, swings.map(|v| v * ALONG_CHEST[n]))),
            _ if n == IN_BODY[0] => from(a, shoulder, Turn::NONE.between(upper, 0.5), *p),
            _ if n < BENDS[0] => from(a, shoulder, upper, *p),
            _ if n == BENDS[0] => from(b, elbow, upper.between(lower, 0.5), *p),
            WRIST => from(c, wrist, lower.between(hand, 0.5), *p),
            _ => from(c, wrist, hand, *p),
        };
        ring.iter().map(place).collect()
    };
    rings.iter().enumerate().map(place).collect()
}

/// A slice of a foot at its ankle, turned so from pointing ahead, about the heel by a part.
fn foot(ring: &Ring, was: Pt, at: Spot, turn: Turn, way: f64, sits: f64) -> Ring {
    let ahead = Turn::about(1, -FOOT_DRAWN * way);
    let own = |[x, y, before]: &Spot| ahead.at([x - was.x, y - was.y, *before]);
    let back = ring.iter().map(|p| own(p)[2]).fold(0.0, f64::min);
    let heel = [0.0, -was.y * sits, back * sits];
    // Where the heel is with the foot flat on the floor, pointing the same way.
    let [x, _, before] = turn.at([1.0, 0.0, 0.0]);
    let flat = Turn::about(1, (-before).atan2(x).to_degrees());
    let heel_at = sum(at, flat.at(heel));
    let place = |p: &Spot| {
        let own = own(p);
        sum(heel_at, turn.at(std::array::from_fn(|i| own[i] - heel[i])))
    };
    ring.iter().map(place).collect()
}

/// Moves the lowest corner of a slice there by a part, and those above it less.
fn reach_down(ring: &mut Ring, to: Spot, part: f64) {
    let Some(lowest) = ring.iter().copied().min_by(|a, b| a[1].total_cmp(&b[1])) else {
        return;
    };
    let high = ring.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    for p in ring {
        let by = part * (high - p[1]) / (high - lowest[1]).max(1e-6);
        *p = std::array::from_fn(|k| p[k] + (to[k] - lowest[k]) * by);
    }
}

/// Raises the top of a slice for the line to it from the one before it to go past a corner, and not
/// below that.
fn rise_past(ring: &mut Ring, before: &Ring, corner: Spot) {
    let top = |ring: &Ring| ring.iter().copied().max_by(|a, b| a[1].total_cmp(&b[1]));
    let (Some(from), Some(to)) = (top(before), top(ring)) else {
        return;
    };
    let part = (corner[0] - from[0]) / (to[0] - from[0]);
    if !(0.2..1.0).contains(&part) {
        return;
    }
    let more = (from[1] + (corner[1] - from[1]) / part - to[1]).max(0.0);
    let low = ring.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    for p in ring {
        p[1] += more * (p[1] - low) / (to[1] - low).max(1e-6);
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{BUILDS, DRAWN};

    const HELD: Held = Held {
        breath: 0.0,
        sits: 0.0,
        drawn: 0.0,
        raised: 0.0,
        sway: 0.0,
    };
    const STANDS: Stance = Stance {
        lean: 0.0,
        tilt: 0.0,
        aside: 0.0,
        legs: [[[0.0; 2]; 2]; 2],
        arms: [[[0.0; 2]; 2]; 2],
        toes: [0.0; 2],
        palms: [1.0; 2],
        forward: 0.0,
    };

    fn posed_as(bones: &Bones, build: &Build) -> Posed {
        posed(bones, &HELD, build, [[29.3, 21.4], [44.8, 43.0]], 51.2)
    }

    fn middle(ring: &Ring) -> Spot {
        let n = ring.len() as f64;
        ring.iter()
            .fold([0.0; 3], |at, p| sum(at, *p))
            .map(|v| v / n)
    }

    fn far(a: &[Ring], b: &[Ring]) -> f64 {
        let spots = a.iter().flatten().zip(b.iter().flatten());
        let far = spots.map(|(a, b)| {
            let off: Spot = std::array::from_fn(|i| a[i] - b[i]);
            off.iter().map(|v| v * v).sum::<f64>().sqrt()
        });
        far.fold(0.0, f64::max)
    }

    #[test]
    fn at_rest_the_arms_go_straight_out_whoever_it_is() {
        let none = [[Turn::NONE; 3]; 2];
        let bones = Bones {
            hips: Turn::NONE,
            spine: Turn::NONE,
            chest: Turn::NONE,
            neck: Turn::NONE,
            head: Turn::NONE,
            arms: none,
            legs: none,
        };
        for build in &BUILDS {
            let posed = posed_as(&bones, build);
            for (arm, way) in posed.arms.iter().zip(SIDES) {
                let hand = middle(&arm[WRIST + 1]);
                let elbow = middle(&arm[BENDS[0]]);
                assert!(hand[0] * way > elbow[0] * way + 15.0, "{hand:?}");
                assert!((hand[1] - elbow[1]).abs() < 4.0, "{hand:?} {elbow:?}");
            }
        }
    }

    /// Ophanim's own movements have none of these, but a performer does.
    #[test]
    fn what_only_real_people_do_is_done_too() {
        let own = STANDS.bones(&DRAWN, 0.0);
        let was = posed_as(&own, &DRAWN);
        // The back bends at the ribs: the head goes along, and the hips and the legs don't.
        let bends = Bones {
            chest: Turn::about(0, 30.0),
            ..own
        };
        let is = posed_as(&bends, &DRAWN);
        let head = |posed: &Posed| middle(&posed.body[posed.body.len() - 1]);
        assert!(head(&is)[2] > head(&was)[2] + 20.0);
        assert!(far(&is.body[..BREATHES], &was.body[..BREATHES]) < 1e-9);
        assert!(far(&is.legs[0], &was.legs[0]) < 1e-9);
        // They turn at the hips, all of them.
        let turns = Turn::about(1, 70.0);
        let is = posed_as(&Bones { hips: turns, ..own }, &DRAWN);
        for (is, was) in is.arms.iter().zip(&was.arms) {
            let was: Vec<Ring> = was
                .iter()
                .map(|ring| ring.iter().map(|p| turns.at(*p)).collect())
                .collect();
            assert!(far(is, &was) < 1e-9);
        }
        // A hand bends at its wrist, and nothing above that moves.
        let mut nods = own;
        nods.arms[1][2] = own.arms[1][2].of(Turn::about(2, 50.0));
        let is = posed_as(&nods, &DRAWN);
        assert!(far(&is.arms[1][WRIST + 1..], &was.arms[1][WRIST + 1..]) > 3.0);
        assert!(far(&is.arms[1][..WRIST], &was.arms[1][..WRIST]) < 1e-9);
    }

    #[test]
    fn a_palm_turns_over_inwards_all_the_way() {
        let palm = |palms: f64| {
            let stance = Stance {
                palms: [palms; 2],
                ..STANDS
            };
            posed_as(&stance.bones(&DRAWN, 0.0), &DRAWN)
        };
        // No slice jumps on the way, or beyond where it's as far the other way round.
        let mut was = palm(0.0);
        for i in 1..=42 {
            let is = palm(f64::from(i) * 0.05);
            for (is, was) in is.arms.iter().zip(&was.arms) {
                assert!(far(is, was) < 2.0, "{i}: {}", far(is, was));
            }
            was = is;
        }
    }
}
