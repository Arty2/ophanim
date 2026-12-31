//! The cat's body: a skin on bones from `assets/models/cat.glb`, which the poses of
//! `beast.rs` bend. Its lines are those of the bent skin from where it's seen.
//!
//! As there: centimetres ahead from its back end, up from the floor, and to its right.

use std::sync::{LazyLock, Mutex};

use crate::beast::{Part, Seen};
use crate::form::glb::Skinned;
use crate::geom::{Bounds, Pt, pt};
use crate::mesh::{Mesh, Spot, View, joined};
use crate::outline::hull;
use crate::sight::Sight;

/// In how many bones the tail is.
pub(crate) const TAIL: usize = 9;
/// Centimetres in a metre of the file, and how far ahead of the cat's back end it's zero.
const UNIT: f64 = 100.0;
const ORIGIN: f64 = 22.0;
/// How much of a corner a bone has at least to be around it: so that a piece goes a little
/// into the next, with no gap between them. The tail's go farther into each other, as they're
/// thin and bent the most.
const AROUND: f64 = 0.25;
const AROUND_TAIL: f64 = 0.1;
/// How far to each side of a line within the outline it's looked at what's there, and how much
/// nearer one side is at least for that to be a line: else the skin only goes over from a leg
/// into the body. Centimetres.
const BESIDE: f64 = 0.35;
const STEP_UP: f64 = 1.3;
/// How many of what was last seen are kept, as the same is asked for several times a frame.
const KEPT: usize = 16;

/// The bones by the names they have in the file, in the order [`Pose::bones`] gives them.
const NAMES: [&str; 32] = [
    "hips",
    "spine",
    "chest",
    "neck",
    "head",
    "leftEar",
    "rightEar",
    "leftUpperLeg",
    "leftLowerLeg",
    "leftFoot",
    "leftToes",
    "leftUpperArm",
    "leftLowerArm",
    "leftHand",
    "leftFingers",
    "rightUpperLeg",
    "rightLowerLeg",
    "rightFoot",
    "rightToes",
    "rightUpperArm",
    "rightLowerArm",
    "rightHand",
    "rightFingers",
    "tail1",
    "tail2",
    "tail3",
    "tail4",
    "tail5",
    "tail6",
    "tail7",
    "tail8",
    "tail9",
];
const HIPS: usize = 0;
const CHEST: usize = 2;
const NECK: usize = 3;
const HEAD: usize = 4;
const EARS: [usize; 2] = [5, 6];
/// The first bone of the left legs and of the right ones, the hind leg before the front one.
const LEGS: [usize; 2] = [7, 15];
const TAILS: usize = 23;

/// Where its joints are, seen from its side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pose {
    /// Along the back: at the hips, the spine, the chest and where the neck begins.
    pub(crate) back: [Pt; 4],
    /// The middle of the head, and how far that's turned towards its right, degrees.
    pub(crate) head: Pt,
    pub(crate) turn: f64,
    /// The left hind and front leg and then the right ones, from the hip or shoulder to the
    /// tip of the paw.
    pub(crate) legs: [[[Pt; 5]; 2]; 2],
    /// How far to each side the hind and the front legs are.
    pub(crate) aside: [f64; 2],
    /// The tail from its root, with how far to the right each joint is.
    pub(crate) tail: [(Pt, f64); TAIL + 1],
    /// How much thicker than usual the tail is.
    pub(crate) bristles: f64,
}

/// Where the neck meets the head, from its middle.
const NAPE: Pt = pt(-1.4, -1.8);

impl Pose {
    /// For each bone the two joints it goes between.
    fn bones(&self) -> [[Pt; 2]; NAMES.len()] {
        let mut all = [[Pt::default(); 2]; NAMES.len()];
        let [hips, spine, chest, neck] = self.back;
        all[HIPS] = [hips, spine];
        all[HIPS + 1] = [spine, chest];
        all[CHEST] = [chest, neck];
        all[NECK] = [neck, self.head + NAPE];
        for (side, legs) in self.legs.iter().enumerate() {
            for (leg, joints) in legs.iter().enumerate() {
                for (i, w) in joints.windows(2).enumerate() {
                    all[LEGS[side] + 4 * leg + i] = [w[0], w[1]];
                }
            }
        }
        for (i, w) in self.tail.windows(2).enumerate() {
            all[TAILS + i] = [w[0].0, w[1].0];
        }
        all
    }
}

/// The file's skin, once it's read.
struct Skin {
    spots: Vec<Spot>,
    sides: Vec<[u32; 3]>,
    /// The bones each corner follows, and how much.
    holds: Vec<[(usize, f64); 4]>,
}

impl Skin {
    fn read(data: &[u8]) -> Option<Self> {
        let Skinned { joints, mut skins } = Skinned::read(data).ok()?;
        let skin = skins.pop()?;
        let bone = |joint: usize| {
            let name = &joints.get(joint)?.0;
            NAMES.iter().position(|n| n == name)
        };
        let holds = skin.holds.iter().map(|holds| {
            let mut own = [(HIPS, 0.0); 4];
            for (own, (joint, much)) in own.iter_mut().zip(holds) {
                if *much > 0.0 {
                    *own = (bone(*joint)?, *much);
                }
            }
            Some(own)
        });
        let is_there = |c: &u32| (*c as usize) < skin.spots.len();
        if !skin.sides.iter().flatten().all(is_there) {
            return None;
        }
        // The file has its left, up and ahead.
        let spots = skin.spots.iter();
        let spots = spots.map(|[x, y, z]| [z * UNIT + ORIGIN, y * UNIT, -x * UNIT]);
        Some(Self {
            holds: holds.collect::<Option<_>>()?,
            spots: spots.collect(),
            sides: skin.sides,
        })
    }
}

/// `None` if the file isn't what it has to be.
static SKIN: LazyLock<Option<Skin>> =
    LazyLock::new(|| Skin::read(include_bytes!("../../../assets/models/cat.glb")));

/// The skin's corners as it's held: `rest` is how it's held in the file.
fn bent(skin: &Skin, rest: &Pose, now: &Pose) -> Vec<Spot> {
    let (from, to) = (rest.bones(), now.bones());
    let angle = |[a, b]: [Pt; 2]| (b.y - a.y).atan2(b.x - a.x);
    // Each bone turns and moves in the plane of its side, and the tail's also gets thick.
    let turns: Vec<_> = std::iter::zip(from, to)
        .map(|(from, to)| (angle(to) - angle(from)).sin_cos())
        .collect();
    let (yaw_sin, yaw_cos) = now.turn.to_radians().sin_cos();
    let moved = |bone: usize, [x, y, z]: Spot| -> Spot {
        if bone == HEAD || EARS.contains(&bone) {
            // The head stays level, and turns about its middle.
            let on = x - rest.head.x;
            return [
                now.head.x + on * yaw_cos - z * yaw_sin,
                now.head.y + y - rest.head.y,
                on * yaw_sin + z * yaw_cos,
            ];
        }
        let (sin, cos) = turns[bone];
        let [a, _] = from[bone];
        let mut off = pt(x, y) - a;
        let mut z = z;
        if let Some(i) = bone.checked_sub(TAILS) {
            let along = from[bone][1] - a;
            let along = along * (1.0 / along.len().max(1e-9));
            let on = along * (off.x * along.x + off.y * along.y);
            off = on + (off - on) * now.bristles;
            z = z * now.bristles + (now.tail[i].1 + now.tail[i + 1].1) / 2.0;
        }
        let at = to[bone][0] + pt(off.x * cos - off.y * sin, off.x * sin + off.y * cos);
        [at.x, at.y, z]
    };
    let corner = |(spot, holds): (&Spot, &[(usize, f64); 4])| {
        let mut at = [0.0; 3];
        for (bone, much) in holds.iter().filter(|(_, much)| *much > 0.0) {
            let by = moved(*bone, *spot);
            at = std::array::from_fn(|i| at[i] + by[i] * much);
        }
        at
    };
    skin.spots.iter().zip(&skin.holds).map(corner).collect()
}

/// A triangle of the skin as it's seen, each corner with how near it is.
struct Side {
    corners: [(Pt, f64); 3],
    around: Bounds,
    /// It's of the face, which has no lines within it.
    is_face: bool,
}

/// The one that's nearest at a point, if any is there, and how near it is.
fn nearest(sides: &[Side], p: Pt) -> Option<(f64, &Side)> {
    let cross = |a: Pt, b: Pt| a.x * b.y - a.y * b.x;
    let at = |side: &Side| {
        let is_around = p.x >= side.around.min.x
            && p.x <= side.around.max.x
            && p.y >= side.around.min.y
            && p.y <= side.around.max.y;
        if !is_around {
            return None;
        }
        let [(a, i), (b, j), (c, k)] = side.corners;
        let whole = cross(b - a, c - a);
        if whole.abs() < 1e-9 {
            return None;
        }
        let v = cross(p - a, c - a) / whole;
        let w = cross(b - a, p - a) / whole;
        (v >= 0.0 && w >= 0.0 && v + w <= 1.0).then_some(i + (j - i) * v + (k - i) * w)
    };
    let all = sides.iter().filter_map(|side| Some((at(side)?, side)));
    all.max_by(|a, b| a.0.total_cmp(&b.0))
}

/// The lines without what's within the outline with hardly a step in depth, or within the face.
fn without_folds(lines: Vec<Vec<Pt>>, sides: &[Side]) -> Vec<Vec<Pt>> {
    let is_line = |w: &&[Pt]| {
        let (a, b) = (w[0], w[1]);
        let along = b - a;
        let aside = pt(-along.y, along.x) * (BESIDE / along.len().max(1e-9));
        let middle = a.lerp(b, 0.5);
        match [middle + aside, middle - aside].map(|p| nearest(sides, p)) {
            [Some((one, a)), Some((other, b))] => {
                (one - other).abs() > STEP_UP && !(a.is_face && b.is_face)
            }
            _ => true,
        }
    };
    let segments = lines.iter().flat_map(|line| line.windows(2));
    let left: Vec<_> = segments.filter(is_line).map(|w| [w[0], w[1]]).collect();
    joined(&left)
}

/// What was last seen, by how it was held and looked at.
type Last = Vec<(Pose, Sight, bool, Seen)>;
static LAST: Mutex<Last> = Mutex::new(Vec::new());

/// The cat held as `now`, seen from there. It's turned about `middle`. Nothing of it goes
/// under the floor unless it's `lifted` off it.
pub(crate) fn seen(rest: &Pose, now: &Pose, sight: Sight, middle: f64, lifted: bool) -> Seen {
    let is_this = |(pose, from, up, _): &(Pose, Sight, bool, Seen)| {
        pose == now && *from == sight && *up == lifted
    };
    let kept = LAST.lock().ok().and_then(|last| {
        let found = last.iter().find(|kept| is_this(kept));
        found.map(|kept| kept.3.clone())
    });
    if let Some(seen) = kept {
        return seen;
    }
    let seen = drawn(rest, now, sight, middle, lifted);
    if let Ok(mut last) = LAST.lock() {
        last.truncate(KEPT - 1);
        last.insert(0, (*now, sight, lifted, seen.clone()));
    }
    seen
}

fn drawn(rest: &Pose, now: &Pose, sight: Sight, middle: f64, lifted: bool) -> Seen {
    let Some(skin) = SKIN.as_ref() else {
        return Seen {
            parts: Vec::new(),
            lines: Vec::new(),
        };
    };
    let see = |[x, y, z]: Spot| {
        let y = if lifted { y } else { y.max(0.0) };
        let (at, near) = sight.see(x - middle, y, z);
        (pt(middle + at.x, at.y), near)
    };
    let spots: Vec<_> = bent(skin, rest, now).into_iter().map(see).collect();
    let mut mesh = Mesh::new(0.0);
    let room = spots.iter().map(|(p, near)| [p.x, *near, p.y]);
    // The room's axes go round the other way than the file's.
    let sides = skin.sides.iter().map(|[a, b, c]| [*a, *c, *b]);
    mesh.smooth(room, sides);
    // The page goes down.
    let side = |corners: &[u32; 3]| {
        let is_face = corners.iter().all(|c| {
            let holds = skin.holds[*c as usize].iter();
            holds
                .filter(|(b, _)| *b == HEAD)
                .any(|(_, much)| *much > 0.5)
        });
        let corners = corners.map(|c| {
            let (at, near) = spots[c as usize];
            (pt(at.x, -at.y), near)
        });
        Some(Side {
            around: Bounds::around(corners.iter().map(|(at, _)| *at))?,
            corners,
            is_face,
        })
    };
    let triangles: Vec<_> = skin.sides.iter().filter_map(side).collect();
    let mut lines = without_folds(mesh.seen(View::Front).0, &triangles);
    for p in lines.iter_mut().flatten() {
        p.y = -p.y;
    }

    // Each bone's corners, without hollows, is what it hides.
    let mut around: [Vec<Pt>; NAMES.len()] = std::array::from_fn(|_| Vec::new());
    for ((at, _), holds) in spots.iter().zip(&skin.holds) {
        for &(bone, much) in holds {
            let is_tail = (TAILS..TAILS + TAIL).contains(&bone);
            if much >= if is_tail { AROUND_TAIL } else { AROUND } {
                around[bone].push(*at);
            }
        }
    }
    let part = |bones: &[usize], near: f64| Part {
        pieces: bones.iter().map(|bone| hull(&around[*bone])).collect(),
        near,
    };
    let near = |p: Pt| see([p.x, p.y, 0.0]).1;
    let is_right_near = sight.turn().to_radians().cos() >= 0.0;
    let [far, close] = if is_right_near { [0, 1] } else { [1, 0] };
    let leg = |side: usize, leg: usize| {
        let bones: [usize; 4] = std::array::from_fn(|i| LEGS[side] + 4 * leg + i);
        let aside = now.aside[leg] * if side == 0 { -1.0 } else { 1.0 };
        let hip = now.legs[side][leg][0];
        part(&bones, see([hip.x, hip.y, aside]).1)
    };
    let tail: [usize; TAIL] = std::array::from_fn(|i| TAILS + i);
    let parts = vec![
        part(&tail, near(now.back[0])),
        leg(far, 0),
        leg(far, 1),
        part(&[HIPS, HIPS + 1, CHEST, NECK], 0.0),
        leg(close, 0),
        leg(close, 1),
        part(&[HEAD, EARS[0], EARS[1]], near(now.head)),
    ];
    Seen { parts, lines }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bone_of_the_file_has_some_of_the_skin() {
        let skin = SKIN.as_ref().expect("cat.glb is read");
        for (bone, name) in NAMES.iter().enumerate() {
            let has = |holds: &[(usize, f64); 4]| {
                holds.iter().any(|(b, much)| *b == bone && *much >= AROUND)
            };
            assert!(skin.holds.iter().any(has), "{name}");
        }
    }
}
