//! How people hold themselves as turns of their bones, which bend the body in `people.rs`. Where the
//! joints are is measured in the drawing of the person from the front.
//!
//! Centimetres of the drawing: to their left, up, and before them.

use crate::body::mix;
use crate::bones::{Bones, Turn};
use crate::build::Build;
use crate::figure::{Part, Seen};
use crate::flesh::Spot;
use crate::front::{self, Region};
use crate::geom::{Pt, pt};
use crate::people::{self, Lengths, Raised, SIDES};
pub(crate) use crate::people::{Held, Posed};

/// Where the joints of the leg and of the arm at the left of the drawing are.
const LEG: [Pt; 3] = [pt(-9.5, HIP), pt(-8.0, 49.95), pt(-11.5, 6.95)];
const ARM: [Pt; 3] = [pt(-27.0, 146.0), pt(-32.5, 118.0), pt(-36.5, 97.0)];
/// And those of the arm that's raised.
const RAISED_ARM: [Pt; 3] = [pt(25.0, 149.0), pt(25.5, 180.5), pt(23.5, 202.0)];
/// How far out from how it would hang that one's upper arm and its forearm are, degrees.
pub(crate) const RAISED: [f64; 2] = [168.0, 174.5];
/// How high the hips are.
const HIP: f64 = 94.8;
/// How far before them the elbow, the wrist and the fingertips of that one are, and where those
/// are in the drawing.
const RAISED_AHEAD: [f64; 3] = [14.0, 6.4, -1.8];
const RAISED_TIP: Pt = pt(27.0, 224.0);
/// How far a foot points outwards while they move, degrees.
const OUTWARDS: f64 = 22.0;
/// How far outwards it's drawn, degrees.
const FOOT_DRAWN: f64 = 46.85;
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

/// How far an arm at rest is from straight down, degrees: straight out.
const OUT: f64 = 90.0;

/// Where the joints of an arm or a leg are at one of their sides, of someone of this build.
fn joints(of: [Pt; 3], region: Region, way: f64, build: &Build) -> [Pt; 3] {
    of.map(|p| front::moved(region, p, build))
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
            neck: turned(-f64::midpoint(self.tilt, self.lean), self.aside / 2.0),
            head: turned(-self.tilt, self.aside),
            arms,
            legs,
        })
    }
}

/// Someone of this build whose bones are turned so; `None` if there are no bodies.
pub(crate) fn posed(bones: &Bones, held: &Held, build: &Build, lengths: Lengths) -> Option<Posed> {
    let left = SIDES[1];
    let place = |p: Pt| front::moved(Region::Lifted, p, build);
    let [a, b, c] = RAISED_ARM.map(place);
    let [elbow, wrist, tip] = RAISED_AHEAD;
    let way = |from: Pt, to: Pt, ahead: f64| [to.x - from.x, to.y - from.y, ahead];
    let raised = Raised {
        shoulder: [a.x, a.y - HIP, 0.0],
        ways: [
            way(a, b, elbow),
            way(b, c, wrist - elbow),
            way(c, place(RAISED_TIP), tip - wrist),
        ],
        turns: arm_turns(RAISED.map(|out| [0.0, out]), drawn_hangs(left), 2.0, left),
    };
    people::posed(bones, held, build, lengths, &raised)
}

impl Posed {
    /// How far below the hips their feet go.
    pub(crate) fn lowest(&self) -> f64 {
        let ys = self.body.spots.iter().map(|p| p[1]);
        ys.fold(0.0, f64::min)
    }

    /// As they're seen: the body, their right leg and the left one, the right arm and the left
    /// one, and their hair.
    pub(crate) fn seen(&self, see: &impl Fn(Spot) -> Seen) -> Vec<Part> {
        let bent = std::iter::once(&self.body).chain(&self.hair);
        bent.flat_map(|bent| {
            let seen: Vec<Seen> = bent.spots.iter().map(|spot| see(*spot)).collect();
            Part::of_skin(&bent.cut, &seen)
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{BUILDS, DRAWN, KIDS};
    use crate::people::Band;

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

    const LENGTHS: Lengths = [[29.28, 21.411], [44.835, 43.005]];

    fn posed_as(bones: &Bones, build: &Build) -> Posed {
        posed(bones, &HELD, build, LENGTHS).unwrap()
    }

    /// The corners of some bands of a region.
    fn corners(
        posed: &Posed,
        region: usize,
        bands: impl std::slice::SliceIndex<[Band], Output = [Band]>,
    ) -> Vec<Spot> {
        let bands = posed.body.cut.regions[region].bands[bands].iter();
        bands
            .flat_map(|band| band.corners.iter().map(|c| posed.body.spots[*c as usize]))
            .collect()
    }

    fn middle(spots: &[Spot]) -> Spot {
        let sum = spots
            .iter()
            .fold([0.0; 3], |at, p| std::array::from_fn(|i| at[i] + p[i]));
        sum.map(|v| v / spots.len() as f64)
    }

    fn far(a: &[Spot], b: &[Spot]) -> f64 {
        let far = a.iter().zip(b).map(|(a, b)| {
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
        for build in BUILDS.iter().chain(&KIDS) {
            let posed = posed_as(&bones, build);
            for (i, way) in SIDES.into_iter().enumerate() {
                let arm = corners(&posed, 3 + i, ..);
                let reach = arm.iter().map(|p| p[0] * way).fold(f64::MIN, f64::max);
                let within = |from: f64, to: f64| -> Vec<Spot> {
                    let is_in = |p: &&Spot| (from..=to).contains(&(p[0] * way / reach));
                    arm.iter().filter(is_in).copied().collect()
                };
                // Up to the wrist: the hand itself hangs a little.
                let (elbow, hand) = (middle(&within(0.45, 0.6)), middle(&within(0.7, 0.8)));
                assert!(hand[0] * way > elbow[0] * way + 15.0, "{hand:?} {elbow:?}");
                assert!((hand[1] - elbow[1]).abs() < 10.0, "{hand:?} {elbow:?}");
            }
        }
    }

    /// Ophanim's own movements have none of these, but a performer does.
    #[test]
    fn what_only_real_people_do_is_done_too() {
        let own = STANDS.bones(&DRAWN, 0.0);
        let was = posed_as(&own, &DRAWN);
        // The back bends at the ribs: the head goes along, and the legs don't.
        let bends = Bones {
            chest: Turn::about(0, 30.0),
            ..own
        };
        let is = posed_as(&bends, &DRAWN);
        let head = |posed: &Posed| {
            let last = posed.body.cut.regions[0].bands.len() - 1;
            middle(&corners(posed, 0, last..))
        };
        assert!(head(&is)[2] > head(&was)[2] + 20.0);
        assert!(far(&corners(&is, 1, ..), &corners(&was, 1, ..)) < 1e-9);
        // They turn at the hips, all of them.
        let turns = Turn::about(1, 70.0);
        let is = posed_as(&Bones { hips: turns, ..own }, &DRAWN);
        let turned: Vec<Spot> = was.body.spots.iter().map(|p| turns.at(*p)).collect();
        assert!(far(&is.body.spots, &turned) < 1e-9);
        // A hand bends at its wrist, and nothing above that moves.
        let mut nods = own;
        nods.arms[1][2] = own.arms[1][2].of(Turn::about(2, 50.0));
        let is = posed_as(&nods, &DRAWN);
        let many = was.body.cut.regions[4].bands.len();
        let (upper, own) = (many / 3, many / 2);
        assert!(far(&corners(&is, 4, own..), &corners(&was, 4, own..)) > 3.0);
        assert!(far(&corners(&is, 4, ..=upper), &corners(&was, 4, ..=upper)) < 1e-9);
    }

    #[test]
    fn a_palm_turns_over_inwards_all_the_way() {
        let palm = |palms: f64| {
            let stance = Stance {
                palms: [palms; 2],
                ..STANDS
            };
            posed_as(&stance.bones(&DRAWN, 0.0), &DRAWN).body.spots
        };
        // No corner jumps on the way, or beyond where it's as far the other way round.
        let mut was = palm(0.0);
        for i in 1..=42 {
            let is = palm(f64::from(i) * 0.05);
            assert!(far(&is, &was) < 2.0, "{i}: {}", far(&is, &was));
            was = is;
        }
    }
}
