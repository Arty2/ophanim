//! The standing person, from the front, moving: waiting and yawning. It's the outline of
//! `symbol.rs` with its corners carried along, so at rest it's exactly as it's drawn.
//!
//! Centimetres, y up from the floor. Angles are in degrees.

use crate::body::{during, eased, mix};
use crate::geom::{Pt, pt};
use crate::symbol::STANDING;

/// The person's height, to the top of the head.
pub const TALL: f64 = 183.0;
/// How long a yawn takes, seconds.
pub const YAWN: f64 = 4.6;
/// How long someone who comes waves, seconds.
pub const WAVE: f64 = 2.4;
/// How long the idle movements take until they start again, seconds.
const IDLE: f64 = 15.0;
/// From hanging down to raised, as the arms are drawn.
const RAISED: f64 = 165.0;

/// The corners of `STANDING`: the arm that hangs, the head, the arm that's raised.
const ARMPIT: usize = 15;
const HANGING: std::ops::RangeInclusive<usize> = 16..=23;
const NECK: std::ops::RangeInclusive<usize> = 26..=35;
const HEAD: std::ops::RangeInclusive<usize> = 28..=33;
const LIFTED: std::ops::RangeInclusive<usize> = 37..=47;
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
    /// How far the mouth is open, from 0 to 1.
    mouth: f64,
}

impl Gesture {
    /// Waiting for so many seconds: they breathe, let the arm down, rest a hand on the hip,
    /// look about and raise the arm again.
    pub fn waiting(seconds: f64) -> Self {
        // From nothing, so that it starts as it's drawn.
        let breath = (1.0 - (seconds * std::f64::consts::TAU / 3.6).cos()) / 2.0;
        let at = seconds.rem_euclid(IDLE);
        let down = during(at, 3.0, 4.2, 12.6, 14.0);
        let hip = during(at, 5.6, 6.6, 10.8, 11.8);
        let looks = during(at, 7.2, 7.8, 8.6, 9.2) - during(at, 9.0, 9.6, 10.4, 11.0);
        Self {
            arms: [
                [34.0 * hip + 1.5 * breath, -88.0 * hip],
                [-(RAISED - 2.0) * down - 2.0 * breath, -8.0 * down],
            ],
            stretch: 0.012 * breath,
            tilt: 7.0 * looks,
            sway: -3.0 * hip + 0.4 * breath,
            mouth: 0.0,
        }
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
        let mouth = during(seconds, 0.7, 1.5, 2.7, 3.4);
        // Muscles shake a little at full stretch.
        let shakes = wide * (seconds * 40.0).sin();
        Self {
            arms: [
                [(RAISED - 22.0) * up - 10.0 * wide + 0.7 * shakes, 26.0 * up],
                [-20.0 * wide + 0.7 * shakes, 22.0 * wide],
            ],
            stretch: 0.05 * eased(up),
            tilt: -11.0 * mouth,
            sway: -2.0 * wide,
            mouth,
        }
    }
}

/// The person's lines.
pub fn lines(gesture: Gesture) -> Vec<Vec<Pt>> {
    let Gesture {
        arms: [hanging, lifted],
        stretch,
        tilt,
        sway,
        mouth,
    } = gesture;
    let on_neck = |p: Pt| p.turned(-tilt, pt(0.0, 158.0));
    // An arm turns as a whole; the corners at the shoulder go between how they are around a
    // hanging arm and a raised one.
    let arm = |p: Pt, shoulder: Pt, elbow: Pt, [turn, bend]: [f64; 2], way: f64| {
        let off = (p - elbow).len();
        let is_below = (elbow - shoulder).len() * 1.03 < (p - shoulder).len();
        let bend = if is_below || off < 9.0 { bend } else { 0.0 };
        let bend = if off < 9.0 { bend / 2.0 } else { bend };
        let p = p.turned(bend * way, elbow);
        p.turned(turn * way, shoulder)
    };
    let (left, right) = (pt(-27.0, 146.0), pt(25.0, 149.0));
    let (up, down) = (hanging[0] / RAISED, -lifted[0] / RAISED);
    let toward = |a: Pt, b: Pt, part: f64| a.lerp(b, part.clamp(-0.1, 1.0));
    let mut points = Vec::with_capacity(STANDING.len() + 1);
    for (i, (x, y)) in STANDING.iter().enumerate() {
        let p = pt(*x, *y);
        let p = match i {
            ARMPIT => toward(p, pt(-22.0, 137.0), up),
            24 => toward(p, pt(-20.0, 158.0), up),
            25 => toward(p, pt(-13.0, 157.0), up),
            36 => toward(p, pt(25.0, 152.0), down),
            48 => toward(p, pt(25.0, 131.0), down),
            _ if HANGING.contains(&i) => arm(p, left, pt(-32.5, 118.0), hanging, -1.0),
            _ if LIFTED.contains(&i) => arm(p, right, pt(25.5, 180.5), lifted, 1.0),
            _ if HEAD.contains(&i) => on_neck(p),
            _ if NECK.contains(&i) => p.lerp(on_neck(p), 0.5),
            _ => p,
        };
        points.push(p);
        if i == 36 {
            // On the line to the elbow; the shoulder's other corner once the arm hangs.
            let next = pt(STANDING[37].0, STANDING[37].1);
            let there = pt(*x, *y).lerp(next, 0.2);
            points.push(toward(there, pt(32.0, 144.0), down));
        }
    }
    let mut lines = vec![points];
    if mouth > 0.02 {
        let around = |i: u8| {
            let (sin, cos) = (f64::from(i) * std::f64::consts::TAU / 8.0).sin_cos();
            let at = pt(-0.5, 169.5 - 1.2 * mouth);
            on_neck(at + pt(2.6 * cos * mix(0.6, 1.0, mouth), 3.6 * sin * mouth))
        };
        lines.push((0..=8).map(around).collect());
    }
    for p in lines.iter_mut().flatten() {
        let above = (p.y - WAIST).max(0.0);
        p.x += sway * eased(p.y / 145.0);
        p.y += above * stretch;
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yawn_and_waiting_begin_as_the_person_is_drawn() {
        for gesture in [
            Gesture::waiting(0.0),
            Gesture::yawning(0.0),
            Gesture::waving(0.0),
            Gesture::waving(WAVE),
            Gesture::yawning(YAWN),
        ] {
            let lines = lines(gesture);
            assert_eq!(lines.len(), 1);
            for (x, y) in STANDING {
                let there = lines[0].iter().any(|p| (*p - pt(*x, *y)).len() < 1e-6);
                assert!(there, "{x} {y}");
            }
        }
        assert_eq!(lines(Gesture::yawning(2.2)).len(), 2);
    }
}
