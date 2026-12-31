//! How someone holds themselves, as the turns of their bones: what every movement becomes, wherever
//! it's from, before a body is bent by it.
//!
//! The bones and how they stand at rest are those of [VRM], a standard for people in GLB files:
//! facing ahead with the arms straight out to the sides, palms down and the feet ahead. To their
//! left, up and ahead of them. So it says nothing of how large or how thick anyone is.
//!
//! [VRM]: https://github.com/vrm-c/vrm-specification

use crate::mesh::Spot;

/// A turn in the room: x, y, z and w, as GLB files have it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Turn(pub [f64; 4]);

impl Turn {
    /// Not turned at all.
    pub(crate) const NONE: Self = Self([0.0, 0.0, 0.0, 1.0]);

    /// About what goes to their left, up or ahead, as 0, 1 or 2, degrees.
    pub(crate) fn about(axis: usize, degrees: f64) -> Self {
        let (sin, cos) = (degrees.to_radians() / 2.0).sin_cos();
        let mut turn = [0.0, 0.0, 0.0, cos];
        turn[axis] = sin;
        Self(turn)
    }

    /// First `inner`, and then this one.
    pub(crate) fn of(self, inner: Self) -> Self {
        let ([x, y, z, w], [a, b, c, d]) = (self.0, inner.0);
        Self([
            w * a + x * d + y * c - z * b,
            w * b - x * c + y * d + z * a,
            w * c + x * b - y * a + z * d,
            w * d - x * a - y * b - z * c,
        ])
    }

    pub(crate) fn back(self) -> Self {
        let [x, y, z, w] = self.0;
        Self([-x, -y, -z, w])
    }

    pub(crate) fn at(self, [a, b, c]: Spot) -> Spot {
        let [x, y, z, w] = self.0;
        let [i, j, k] = [y * c - z * b, z * a - x * c, x * b - y * a].map(|v| v * 2.0);
        [
            a + w * i + y * k - z * j,
            b + w * j + z * i - x * k,
            c + w * k + x * j - y * i,
        ]
    }

    /// The same turn the other way round.
    fn long_way(self) -> Self {
        Self(self.0.map(|v| -v))
    }

    fn alike(self, other: Self) -> f64 {
        self.0.iter().zip(other.0).map(|(a, b)| a * b).sum()
    }

    /// So much of it, from 0 to 1, evenly.
    fn part(self, part: f64) -> Self {
        let [x, y, z, w] = self.0;
        let sin = (x * x + y * y + z * z).sqrt();
        if sin < 1e-9 {
            return Self::NONE;
        }
        let (by, cos) = (sin.atan2(w) * part).sin_cos();
        let k = by / sin;
        Self([x * k, y * k, z * k, cos])
    }

    /// A part of the way to another, the shorter way round.
    pub(crate) fn between(self, to: Self, part: f64) -> Self {
        self.between_by(to, part, Self::NONE)
    }

    /// The same, the way round that's nearer to a turn `by`: for what turns by half a round or more.
    pub(crate) fn between_by(self, to: Self, part: f64, by: Self) -> Self {
        let goes = self.back().of(to);
        let goes = if goes.alike(by) < 0.0 {
            goes.long_way()
        } else {
            goes
        };
        self.of(goes.part(part))
    }
}

/// The turn of each bone, from the one it hangs on; of the hips, in the room. Right before left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bones {
    pub(crate) hips: Turn,
    pub(crate) spine: Turn,
    pub(crate) chest: Turn,
    pub(crate) neck: Turn,
    pub(crate) head: Turn,
    /// The upper arm, the lower arm and the hand.
    pub(crate) arms: [[Turn; 3]; 2],
    /// The upper leg, the lower leg and the foot.
    pub(crate) legs: [[Turn; 3]; 2],
}

impl Bones {
    /// Goes through all of them, each with what became of the one it hangs on.
    fn along(&self, turn: impl Fn(Turn, Turn) -> [Turn; 2]) -> Self {
        let [hips, is_hips] = turn(Turn::NONE, self.hips);
        let [spine, is_spine] = turn(hips, self.spine);
        let [chest, is_chest] = turn(spine, self.chest);
        let [neck, is_neck] = turn(chest, self.neck);
        let [_, is_head] = turn(neck, self.head);
        let limb = |mut on: Turn, limb: [Turn; 3]| {
            limb.map(|own| {
                let [next, is] = turn(on, own);
                on = next;
                is
            })
        };
        Self {
            hips: is_hips,
            spine: is_spine,
            chest: is_chest,
            neck: is_neck,
            head: is_head,
            arms: self.arms.map(|arm| limb(chest, arm)),
            legs: self.legs.map(|leg| limb(hips, leg)),
        }
    }

    /// How each is turned in the room.
    pub(crate) fn in_room(&self) -> Self {
        self.along(|on, own| [on.of(own); 2])
    }

    /// From how each is turned in the room.
    pub(crate) fn from_room(room: &Self) -> Self {
        room.along(|on, is| [is, on.back().of(is)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_near(a: Spot, b: Spot) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
    }

    #[test]
    fn a_turn_goes_the_way_it_says() {
        let [left, up, ahead] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert!(is_near(Turn::about(0, 90.0).at(up), ahead));
        assert!(is_near(Turn::about(1, 90.0).at(ahead), left));
        assert!(is_near(Turn::about(2, 90.0).at(left), up));
        // The inner one first.
        let both = Turn::about(2, 90.0).of(Turn::about(1, 90.0));
        assert!(is_near(both.at(ahead), up));
        assert!(is_near(both.back().at(up), ahead));
    }

    #[test]
    fn between_two_turns_it_goes_evenly_and_the_way_that_is_wanted() {
        let [none, far] = [Turn::NONE, Turn::about(2, 200.0)];
        let up = |turn: Turn| turn.at([0.0, 1.0, 0.0]);
        let shorter = none.between(far, 0.5);
        assert!(is_near(up(shorter), up(Turn::about(2, -80.0))));
        let by = none.between_by(far, 0.5, Turn::about(2, 90.0));
        assert!(is_near(up(by), up(Turn::about(2, 100.0))));
        assert_eq!(none.between(none, 0.3), none);
    }

    #[test]
    fn what_hangs_on_a_bone_turns_with_it_and_back() {
        let turn = |i: usize| Turn::about(i % 3, 10.0 + 7.0 * i as f64);
        let limb = |i: usize| [turn(i), turn(i + 1), turn(i + 2)];
        let bones = Bones {
            hips: turn(0),
            spine: turn(1),
            chest: turn(2),
            neck: turn(3),
            head: turn(4),
            arms: [limb(5), limb(8)],
            legs: [limb(11), limb(14)],
        };
        let room = bones.in_room();
        let foot = turn(0).of(turn(11)).of(turn(12)).of(turn(13));
        assert!(is_near(room.legs[0][2].at([1.0; 3]), foot.at([1.0; 3])));
        let again = Bones::from_room(&room).in_room();
        assert!(is_near(again.head.at([1.0; 3]), room.head.at([1.0; 3])));
        assert!(is_near(
            again.arms[1][2].at([1.0; 3]),
            room.arms[1][2].at([1.0; 3])
        ));
    }
}
