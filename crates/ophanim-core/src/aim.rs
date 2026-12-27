//! Where the remote points: from the dots its camera sees to a place on the canvas.

use serde::{Deserialize, Serialize};

use crate::calibrate::Warp;
use crate::geom::{Pt, pt};
use crate::remote::{CAMERA, Input};

/// Where the four targets are, as parts of the canvas from its top left: slightly in from the
/// corners, top left first, clockwise.
pub const TARGETS: [Pt; 4] = [pt(0.1, 0.12), pt(0.9, 0.12), pt(0.9, 0.88), pt(0.1, 0.88)];
/// The fifth, which shows how far off it is.
pub const CHECK: Pt = pt(0.5, 0.5);

/// Two dots nearer than this are one, seen twice.
const APART: f64 = 4.0;
/// The one dot left is the one of the two that's nearest to where they were, if it's within
/// this many camera steps.
const SAME: f64 = 150.0;

/// Four aimed-at points, in the camera's steps, for [`TARGETS`] on one display.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Aim {
    pub display: String,
    pub seen: [Pt; 4],
}

impl Aim {
    /// From the camera to parts of the canvas. `None` if the points make no sense.
    pub fn warp(&self) -> Option<Warp> {
        let good = self.seen.iter().all(|p| p.is_within(4.0 * CAMERA[0]));
        // In parts of the camera's view, as the map divides by numbers near one.
        let scaled = self.seen.map(|p| p * (1.0 / CAMERA[0]));
        good.then(|| Warp::between(scaled, TARGETS)).flatten()
    }
}

/// Where a point the camera saw is on the canvas, as parts of it from the top left. Without a
/// calibration the camera's middle is the canvas's.
pub fn on_canvas(warp: Option<&Warp>, seen: Pt) -> Pt {
    match warp {
        Some(warp) => warp.apply(seen * (1.0 / CAMERA[0])),
        // It sees the bar go left when it's turned right.
        None => pt(1.0 - seen.x / CAMERA[0], seen.y / CAMERA[1]),
    }
}

/// Follows the sensor bar's two dots.
#[derive(Debug, Default)]
pub struct Bar {
    last: Option<[Pt; 2]>,
}

impl Bar {
    /// How far apart its dots are in the camera's view, when they were seen last.
    pub fn apart(&self) -> Option<f64> {
        self.last.map(|[left, right]| left.dist(right))
    }

    /// The bar's middle in the camera's view, as if the remote was held level: rolling the
    /// hand doesn't move the pointer. With one dot in sight, the other is where it was
    /// beside it. `None` when none is.
    pub fn middle(&mut self, input: &Input) -> Option<Pt> {
        let mut dots = input.dots.iter().flatten().map(|[x, y]| pt(*x, *y));
        let first = dots.next()?;
        // The farthest from it: a lamp's reflection is nearer than the bar's other end.
        let second = dots
            .filter(|d| d.dist(first) >= APART)
            .max_by(|a, b| a.dist(first).total_cmp(&b.dist(first)));
        let pair = match (second, self.last) {
            (Some(second), _) if first.x <= second.x => [first, second],
            (Some(second), _) => [second, first],
            (None, Some([left, right])) => {
                let (to_left, to_right) = (first.dist(left), first.dist(right));
                if to_left.min(to_right) > SAME {
                    self.last = None;
                    return None;
                }
                if to_left <= to_right {
                    [first, first + (right - left)]
                } else {
                    [first - (right - left), first]
                }
            }
            // The first time around, nothing says which one it is.
            (None, None) => return None,
        };
        self.last = Some(pair);
        let [left, right] = pair;
        let roll = (right.y - left.y).atan2(right.x - left.x).to_degrees();
        let center = pt(CAMERA[0] / 2.0, CAMERA[1] / 2.0);
        Some(left.lerp(right, 0.5).turned(-roll, center))
    }
}

/// The One Euro filter (Casiez et al., 2012): steady when slow, quick when fast.
#[derive(Debug, Default)]
pub struct Smooth {
    at: Option<Pt>,
    speed: Pt,
}

/// The steadiness at rest, Hz: lower is steadier, and lags more.
const AT_REST: f64 = 1.0;
/// How much quicker it follows for each canvas width a second.
const WITH_SPEED: f64 = 12.0;
/// How smooth its own idea of the speed is, Hz.
const SPEED: f64 = 1.0;

impl Smooth {
    /// The next point, `dt` seconds after the last.
    pub fn next(&mut self, p: Pt, dt: f64) -> Pt {
        let Some(last) = self.at else {
            self.at = Some(p);
            return p;
        };
        let dt = dt.clamp(1e-3, 0.1);
        let follow = |hz: f64| {
            let tau = 1.0 / (std::f64::consts::TAU * hz);
            1.0 / (1.0 + tau / dt)
        };
        self.speed = self.speed.lerp((p - last) * (1.0 / dt), follow(SPEED));
        let at = last.lerp(p, follow(AT_REST + WITH_SPEED * self.speed.len()));
        self.at = Some(at);
        at
    }

    /// Forgets where it was, so that it starts anew elsewhere.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// How steady a hand is: the spread of its last points.
#[derive(Debug, Default)]
pub struct Steadiness {
    points: std::collections::VecDeque<Pt>,
}

/// About a second of points.
const LOOKED_AT: usize = 100;

impl Steadiness {
    pub fn add(&mut self, p: Pt) {
        if self.points.len() == LOOKED_AT {
            self.points.pop_front();
        }
        self.points.push_back(p);
    }

    /// The standard distance from their middle; `None` for too few.
    pub fn spread(&self) -> Option<f64> {
        let n = self.points.len() as f64;
        if n < 10.0 {
            return None;
        }
        let sum = self.points.iter().fold(Pt::default(), |a, b| a + *b);
        let middle = sum * (1.0 / n);
        let squares: f64 = self.points.iter().map(|p| p.dist(middle).powi(2)).sum();
        Some((squares / n).sqrt())
    }

    /// Their middle.
    pub fn middle(&self) -> Option<Pt> {
        let n = self.points.len() as f64;
        let sum = self.points.iter().fold(Pt::default(), |a, b| a + *b);
        (n > 0.0).then(|| sum * (1.0 / n))
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(dots: &[Pt]) -> Input {
        let mut input = Input::default();
        for (slot, p) in input.dots.iter_mut().zip(dots) {
            *slot = Some([p.x, p.y]);
        }
        input
    }

    #[test]
    fn rolling_the_hand_or_losing_a_dot_doesnt_move_the_pointer() {
        let (a, b) = (pt(300.0, 200.0), pt(400.0, 200.0));
        let center = pt(512.0, 384.0);
        let mut bar = Bar::default();
        let level = bar.middle(&seen(&[a, b])).unwrap();
        assert!(level.dist(pt(350.0, 200.0)) < 1e-9);
        for roll in [-40.0, 25.0, 60.0] {
            let mut bar = Bar::default();
            let rolled = [b.turned(roll, center), a.turned(roll, center)];
            assert!(bar.middle(&seen(&rolled)).unwrap().dist(level) < 1e-6);
        }
        assert!(bar.middle(&seen(&[b])).unwrap().dist(level) < 1e-9);
        assert!(bar.middle(&seen(&[a])).unwrap().dist(level) < 1e-9);
        assert_eq!(bar.middle(&seen(&[pt(900.0, 700.0)])), None, "a lamp");
        assert_eq!(bar.middle(&seen(&[])), None);
        assert_eq!(Bar::default().middle(&seen(&[a])), None);
    }

    #[test]
    fn aiming_at_the_targets_puts_the_pointer_on_them() {
        let aim = Aim {
            display: String::new(),
            seen: [
                pt(900.0, 150.0),
                pt(130.0, 160.0),
                pt(110.0, 420.0),
                pt(915.0, 400.0),
            ],
        };
        let warp = aim.warp().unwrap();
        for (seen, target) in aim.seen.iter().zip(TARGETS) {
            assert!(on_canvas(Some(&warp), *seen).dist(target) < 1e-9);
        }
        let same = Aim {
            seen: [pt(1.0, 1.0); 4],
            ..aim
        };
        assert!(same.warp().is_none());
    }

    #[test]
    fn a_shaking_hand_is_steadied_and_a_quick_one_followed() {
        let mut smooth = Smooth::default();
        let mut worst: f64 = 0.0;
        for i in 0..300 {
            let shake = if i % 2 == 0 { 0.002 } else { -0.002 };
            let p = smooth.next(pt(0.5 + shake, 0.5), 0.01);
            if i > 50 {
                worst = worst.max((p.x - 0.5).abs());
            }
        }
        assert!(worst < 0.001, "{worst}");
        let mut p = Pt::default();
        for i in 0..=50 {
            p = smooth.next(pt(0.5 + f64::from(i) * 0.008, 0.5), 0.01);
        }
        assert!(p.x > 0.85, "{p:?}");
    }
}
