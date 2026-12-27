//! How people and animals are scared while something terrible goes on, such as a fire or an
//! earthquake: they tremble, and people look to one side and the other.

use crate::body::{during, eased};
use crate::hand::hash;

/// How long they take to look to both sides, seconds, at least and up to so much more, and when they turn, as parts of that.
const LOOKS: [f64; 2] = [2.3, 1.4];
const TURNS: [f64; 4] = [0.38, 0.5, 0.88, 1.0];
/// How often they tremble, a second: two that don't fit each other, so that it's never even.
const TREMBLES: [f64; 2] = [7.3, 11.9];
/// When a leg is drawn up and put down again, as parts of how long that takes.
const UP: [f64; 4] = [0.2, 0.36, 0.7, 0.86];
/// How quickly they're scared, and calm again, in a second.
const COMES: f64 = 7.0;
const GOES: f64 = 3.0;

/// How scared someone is.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Fear {
    /// Something scares them, and whether trembling is left out.
    is_on: bool,
    is_calm: bool,
    /// From 0 to 1.
    much: f64,
    /// Seconds, from another moment for each of them.
    time: f64,
    /// A number of theirs, which sets them apart from others.
    own: u64,
}

impl Fear {
    /// Something scares them, or nothing does any more. `own` is a number of theirs, so that
    /// they don't all look the same way at once.
    pub(crate) fn set(&mut self, is_on: bool, is_calm: bool, own: u64) {
        if is_on && self.much < 0.01 {
            // Far enough apart for whatever takes longest.
            self.time = hash(own) * 20.0;
            self.own = own;
        }
        (self.is_on, self.is_calm) = (is_on, is_calm);
    }

    /// Lets `dt` seconds pass; `may` is whether they've nothing else to do.
    pub(crate) fn advance(&mut self, dt: f64, may: bool) {
        self.time += dt;
        let (to, rate) = if self.is_on && may {
            (1.0, COMES)
        } else {
            (0.0, GOES)
        };
        self.much += (to - self.much) * (1.0 - (-dt * rate).exp());
        if to == 0.0 && self.much < 0.001 {
            self.much = 0.0;
        }
    }

    pub(crate) fn is_on(&self) -> bool {
        self.is_on
    }

    /// How much it's seen, from 0 to 1.
    pub(crate) fn much(&self) -> f64 {
        eased(self.much)
    }

    /// Which way they look: from -1, to the left, to 1.
    pub(crate) fn looks(&self) -> f64 {
        let [from, there, ends, back] = TURNS;
        let long = LOOKS[0] + LOOKS[1] * self.any(1);
        let at = (self.time / long).rem_euclid(1.0);
        1.0 - 2.0 * during(at, from, there, ends, back)
    }

    /// One of the numbers that are theirs, from 0 to 1.
    pub(crate) fn any(&self, which: u64) -> f64 {
        hash(self.own ^ which << 40)
    }

    /// How far each leg is drawn up, from 0 to 1: one after the other, each for so many seconds.
    pub(crate) fn lifts(&self, long: f64) -> [f64; 2] {
        let turn = self.time / long + self.any(2);
        let [from, up, ends, down] = UP;
        let lifted = during(turn.rem_euclid(1.0), from, up, ends, down);
        if turn.rem_euclid(2.0) < 1.0 {
            [lifted, 0.0]
        } else {
            [0.0, lifted]
        }
    }

    /// How far on they are with a sob that takes so many seconds, from 0 to 1.
    pub(crate) fn sobs(&self, long: f64) -> f64 {
        (self.time / long).rem_euclid(1.0)
    }

    /// How far off they are by trembling, from -1 to 1.
    pub(crate) fn trembles(&self) -> f64 {
        if self.is_calm {
            return 0.0;
        }
        let [a, b] = TREMBLES.map(|often| (self.time * often * std::f64::consts::TAU).sin());
        0.6 * a + 0.4 * b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_scared_looks_both_ways_trembles_and_calms_down() {
        for is_calm in [false, true] {
            let mut fear = Fear::default();
            fear.set(true, is_calm, 5);
            let (mut looks, mut trembles) = (Vec::new(), 0.0_f64);
            for _ in 0..240 {
                fear.advance(1.0 / 60.0, true);
                looks.push(fear.looks());
                trembles = trembles.max(fear.trembles().abs());
            }
            assert!(looks.contains(&1.0) && looks.contains(&-1.0));
            assert!(looks.windows(2).all(|w| (w[0] - w[1]).abs() < 0.2));
            assert_eq!(trembles > 0.5, !is_calm);
            assert!(fear.much() > 0.99);
            fear.set(false, is_calm, 5);
            for _ in 0..240 {
                fear.advance(1.0 / 60.0, true);
            }
            assert_eq!(fear.much(), 0.0);
        }
    }
}
