//! What a word makes happen over the drawing: rain, snow, an earthquake. Nothing in the drawing
//! changes, and nothing of it is saved.
//!
//! Everything is worked out from a seed and the time since the start, so any moment can be
//! drawn, and tested, on its own.

use crate::drawing::Rgb;
use crate::geom::{Pt, pt};
use crate::hand::hash;

/// How long one goes on, seconds, the last of them fading.
pub const LASTS: f64 = 8.0;
const FADES: f64 = 1.5;
/// Lightning strikes this often at most, seconds: never near three flashes a second, which can
/// cause seizures.
const STRIKES: f64 = 2.2;
/// How long it's seen, seconds.
const STRUCK: f64 = 0.35;
/// The brightest a flash gets, of 1.
const FLASH: f64 = 0.18;
/// The most of it: a heavy storm on a wide projection is some thousand marks.
const MOST: f64 = 3.0;
/// From how strong on rain, snow and wind scare people: the usual ones don't, heavy ones do.
const SCARES: f64 = 2.0;
/// How far an earthquake moves the picture, of its height.
const SHAKE: f64 = 0.012;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Earthquake,
    Rain,
    Thunderstorm,
    Snow,
    Wind,
    Fog,
    Night,
    Fireworks,
    Flood,
    ZeroGravity,
    Confetti,
    Bubbles,
    Stars,
    /// Worked out in [`crate::fire`], as it depends on what's there.
    Fire,
    /// Worked out in [`crate::sweep`], as they take things along.
    Tsunami,
    Tornado,
}

/// Something that's happening.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Event {
    pub kind: Kind,
    pub seed: u64,
    /// 1 is the usual; `heavy` is more.
    pub strength: f64,
    /// It goes on until it's stopped.
    pub stays: bool,
    /// Seconds since it started.
    pub age: f64,
    /// The age at which it's gone.
    ends: f64,
}

/// The canvas it happens on. Places are pixels from the top left.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub size: Pt,
    /// The upper sides of what's drawn, left end first, for rain and snow to land on.
    pub tops: Vec<(Pt, Pt)>,
    pub pointer: Option<Pt>,
    /// Lightning and shaking are left out.
    pub calm: bool,
}

/// Something to paint over the drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    Line {
        a: Pt,
        b: Pt,
        width: f64,
        color: Rgb,
        light: f64,
    },
    Dot {
        at: Pt,
        radius: f64,
        color: Rgb,
        light: f64,
    },
    Ring {
        at: Pt,
        radius: f64,
        color: Rgb,
        light: f64,
    },
    /// A light over all of it.
    Veil { color: Rgb, light: f64 },
    /// A light over a band of it, from `top` to `bottom`.
    Band {
        top: f64,
        bottom: f64,
        color: Rgb,
        light: f64,
    },
    /// Darkness but for a circle around here.
    Torch { at: Pt, radius: f64, dark: f64 },
}

const WATER: Rgb = Rgb([90, 160, 255]);
const RAIN: Rgb = Rgb([190, 205, 220]);

impl Event {
    pub fn new(kind: Kind, seed: u64, strength: f64, stays: bool) -> Self {
        Self {
            kind,
            seed,
            strength: strength.clamp(0.1, MOST),
            stays,
            age: 0.0,
            ends: if stays { f64::INFINITY } else { LASTS },
        }
    }

    pub fn is_over(&self) -> bool {
        self.age >= self.ends
    }

    /// The age at which it's gone: endless until it's stopped, for one that stays.
    pub fn ends(&self) -> f64 {
        self.ends
    }

    /// Whether it's on its way out: asked for again, it comes anew.
    pub fn is_fading(&self) -> bool {
        self.ends - self.age <= FADES
    }

    /// Lets it fade from now.
    pub fn stop(&mut self) {
        self.ends = self.ends.min(self.age + FADES);
    }

    /// Whether people and animals are scared of it now.
    pub fn is_scary(&self) -> bool {
        let is_kind = match self.kind {
            Kind::Earthquake
            | Kind::Thunderstorm
            | Kind::Flood
            | Kind::Fire
            | Kind::Tsunami
            | Kind::Tornado => true,
            Kind::Rain | Kind::Snow | Kind::Wind => self.strength >= SCARES,
            Kind::Fog
            | Kind::Night
            | Kind::Fireworks
            | Kind::ZeroGravity
            | Kind::Confetti
            | Kind::Bubbles
            | Kind::Stars => false,
        };
        is_kind && !self.is_fading()
    }

    /// How much of it there is now, of 1: it comes quickly, and fades.
    pub fn presence(&self) -> f64 {
        let coming = (self.age / 0.5).min(1.0);
        let going = ((self.ends - self.age) / FADES).clamp(0.0, 1.0);
        coming * going
    }

    /// How far the whole picture is off its place, pixels.
    pub fn shake(&self, scene: &Scene) -> Pt {
        if self.kind != Kind::Earthquake || scene.calm {
            return Pt::default();
        }
        // Strongly, then less.
        let left = if self.stays {
            1.0
        } else {
            (1.0 - self.age / LASTS).max(0.0)
        };
        let far = scene.size.y * SHAKE * self.strength * left * self.presence();
        let wave = |k: f64, p: f64| {
            (self.age * k + p).sin() * 0.6 + (self.age * k * 2.3 + p * 1.7).sin() * 0.4
        };
        pt(wave(41.0, 0.0) * far, wave(53.0, 1.0) * far * 0.6)
    }

    /// What to paint now.
    pub fn marks(&self, scene: &Scene) -> Vec<Mark> {
        let mut marks = Vec::new();
        let here = self.presence();
        if here <= 0.0 || scene.size.x <= 0.0 || scene.size.y <= 0.0 {
            return marks;
        }
        // The same thing on a laptop and on a wall.
        let unit = scene.size.y / 800.0;
        let wide = scene.size.x / scene.size.y;
        let many = |n: f64| (n * wide * self.strength).clamp(1.0, 3000.0) as u64;
        match self.kind {
            Kind::Earthquake | Kind::ZeroGravity | Kind::Fire | Kind::Tsunami | Kind::Tornado => {}
            Kind::Rain => self.rain(scene, unit, many(160.0), here, &mut marks),
            Kind::Thunderstorm => {
                self.rain(scene, unit, many(260.0), here, &mut marks);
                self.lightning(scene, unit, here, &mut marks);
            }
            Kind::Snow => self.snow(scene, unit, many(220.0), here, &mut marks),
            Kind::Wind => self.wind(scene, unit, many(22.0), here, &mut marks),
            Kind::Fog => {
                for i in 0..5u64 {
                    let r = |k| self.random(i, k);
                    let drift = (self.age * (0.05 + 0.05 * r(1)) + r(0) * 6.0).sin();
                    let middle = scene.size.y * (0.2 + 0.7 * r(2) + 0.08 * drift);
                    let half = scene.size.y * (0.15 + 0.15 * r(3));
                    marks.push(Mark::Band {
                        top: middle - half,
                        bottom: middle + half,
                        color: Rgb([170, 175, 180]),
                        light: 0.16 * here * self.strength.min(2.0),
                    });
                }
            }
            Kind::Night => {
                let at = scene.pointer.unwrap_or(scene.size * 0.5);
                marks.push(Mark::Torch {
                    at,
                    radius: 130.0 * unit,
                    dark: 0.9 * here,
                });
            }
            Kind::Fireworks => self.fireworks(scene, unit, here, &mut marks),
            Kind::Flood => self.flood(scene, unit, &mut marks),
            Kind::Confetti => self.falling(scene, unit, many(120.0), here, &mut marks),
            Kind::Bubbles => {
                for i in 0..many(28.0) {
                    let r = |k| self.random(i, k);
                    let rises = 0.12 + 0.1 * r(1);
                    let part = (self.age * rises + r(0)).fract();
                    let sway = (self.age * 1.5 + r(2) * 6.0).sin() * 14.0 * unit;
                    let at = pt(
                        r(3) * scene.size.x + sway,
                        scene.size.y * (1.05 - 1.1 * part),
                    );
                    marks.push(Mark::Ring {
                        at,
                        radius: (6.0 + 22.0 * r(4)) * unit,
                        color: Rgb([200, 225, 255]),
                        light: 0.7 * here * (1.0 - part * part),
                    });
                }
            }
            Kind::Stars => {
                for i in 0..many(150.0) {
                    let r = |k| self.random(i, k);
                    let glow = 0.55 + 0.45 * (self.age * (0.6 + 1.2 * r(1)) + r(0) * 6.0).sin();
                    marks.push(Mark::Dot {
                        at: pt(r(2) * scene.size.x, r(3) * scene.size.y),
                        radius: (0.7 + 1.6 * r(4)) * unit,
                        color: Rgb::WHITE,
                        light: glow * here,
                    });
                }
            }
        }
        marks
    }

    fn random(&self, i: u64, k: u64) -> f64 {
        hash(self.seed ^ i.wrapping_mul(0x0001_0000_01b3) ^ (k << 56))
    }

    fn rain(&self, scene: &Scene, unit: f64, n: u64, here: f64, marks: &mut Vec<Mark>) {
        let slant = 0.18;
        for i in 0..n {
            let r = |k| self.random(i, k);
            let speed = 1.3 + 0.6 * r(1);
            let turn = self.age * speed + r(0);
            // Somewhere else each time it falls.
            let x = hash(self.seed ^ i ^ ((turn as u64) << 32)) * scene.size.x * 1.2;
            let part = turn.fract();
            let lands = landing(scene, x - slant * scene.size.y * 0.5);
            let y = part * scene.size.y;
            let at = |y: f64| pt(x - slant * y, y);
            let color = RAIN;
            if y < lands {
                // Drops are longer and shorter.
                let long = (5.0 + 17.0 * r(2)) * unit * speed;
                marks.push(Mark::Line {
                    a: at((y - long).max(0.0)),
                    b: at(y),
                    width: 1.2 * unit,
                    color,
                    light: 0.5 * here,
                });
            } else if y < lands + 60.0 * unit {
                let part = (y - lands) / (60.0 * unit);
                for side in [-1.0, 1.0] {
                    let from = at(lands) + pt(side * 7.0 * part * unit, -6.0 * part * unit);
                    marks.push(Mark::Line {
                        a: from,
                        b: from + pt(side * 4.0 * unit, -3.0 * unit),
                        width: unit,
                        color,
                        light: 0.4 * here * (1.0 - part),
                    });
                }
            }
        }
    }

    /// When its strike `i` comes, seconds since the start.
    fn strikes_at(&self, i: u64) -> f64 {
        i as f64 * STRIKES + 0.4 * self.random(i, 1)
    }

    /// Which one's there now, and since when.
    fn struck(&self, age: f64) -> Option<(u64, f64)> {
        let strike = (age / STRIKES) as u64;
        let since = age - self.strikes_at(strike);
        (0.0..STRUCK).contains(&since).then_some((strike, since))
    }

    /// How long ago lightning last struck at an age, seconds, whether or not it's still seen.
    pub(crate) fn since_strike(&self, age: f64) -> f64 {
        let strike = (age / STRIKES) as u64;
        let since = age - self.strikes_at(strike);
        match strike.checked_sub(1) {
            Some(last) if since < 0.0 => age - self.strikes_at(last),
            _ => since,
        }
    }

    /// Where lightning strikes now, as a part of the canvas from the left, and which strike
    /// that is.
    pub fn strike(&self) -> Option<(u64, f64)> {
        let storms = self.kind == Kind::Thunderstorm && self.presence() > 0.0;
        let (strike, _) = self.struck(self.age).filter(|_| storms)?;
        Some((strike, 0.1 + 0.8 * self.random(strike, 2)))
    }

    fn lightning(&self, scene: &Scene, unit: f64, here: f64, marks: &mut Vec<Mark>) {
        if scene.calm {
            return;
        }
        let Some((strike, since)) = self.struck(self.age) else {
            return;
        };
        let light = (1.0 - since / STRUCK) * here;
        marks.push(Mark::Veil {
            color: Rgb([200, 215, 255]),
            light: FLASH * light,
        });
        let mut bolt = |from: Pt, to: f64, k: u64, width: f64| {
            let mut at = from;
            let steps = 14;
            let mut branch = None;
            for i in 0..steps {
                let next = pt(
                    at.x + (self.random(strike, k + i) - 0.5) * 70.0 * unit,
                    from.y + (to - from.y) * (i + 1) as f64 / steps as f64,
                );
                marks.push(Mark::Line {
                    a: at,
                    b: next,
                    width: width * unit,
                    color: Rgb([225, 235, 255]),
                    light,
                });
                at = next;
                if i == 5 {
                    branch = Some(at);
                }
            }
            branch
        };
        let x = (0.1 + 0.8 * self.random(strike, 2)) * scene.size.x;
        let ground = landing(scene, x);
        if let Some(branch) = bolt(pt(x, 0.0), ground, 10, 3.0) {
            bolt(branch, branch.y + (ground - branch.y) * 0.6, 40, 1.5);
        }
    }

    fn snow(&self, scene: &Scene, unit: f64, n: u64, here: f64, marks: &mut Vec<Mark>) {
        for i in 0..n {
            let r = |k| self.random(i, k);
            let speed = 0.09 + 0.07 * r(1);
            // It starts above the canvas, not in the middle of it.
            let turn = self.age * speed - r(0) * 0.6 + 0.35;
            if turn < 0.0 {
                continue;
            }
            let sway = (self.age * (0.8 + r(2)) + r(3) * 6.0).sin() * 16.0 * unit;
            let round = turn as u64;
            let x = hash(self.seed ^ i ^ (round << 32)) * scene.size.x;
            let lands = landing(scene, x);
            let y = turn.fract() * scene.size.y * 1.3;
            // What has landed lies there until it falls anew.
            let at = if y < lands {
                pt(x + sway * (1.0 - y / lands), y)
            } else {
                pt(x, lands - unit)
            };
            marks.push(Mark::Dot {
                at,
                radius: (1.2 + 1.8 * r(4)) * unit,
                color: Rgb::WHITE,
                light: 0.85 * here,
            });
        }
    }

    fn wind(&self, scene: &Scene, unit: f64, n: u64, here: f64, marks: &mut Vec<Mark>) {
        for i in 0..n {
            let r = |k| self.random(i, k);
            let part = (self.age * (0.45 + 0.35 * r(1)) + r(0)).fract();
            let x = (part * 1.4 - 0.2) * scene.size.x;
            let y = r(2) * scene.size.y;
            let wave = |x: f64| y + (x / (90.0 * unit) + r(3) * 6.0).sin() * 9.0 * unit;
            if i % 4 == 0 {
                // A leaf, tumbling.
                let turn = self.age * 7.0 + r(4) * 6.0;
                let half = pt(turn.cos(), turn.sin()) * (6.0 * unit);
                let at = pt(x, wave(x));
                marks.push(Mark::Line {
                    a: at - half,
                    b: at + half,
                    width: 4.0 * unit,
                    color: Rgb([150, 190, 90]),
                    light: 0.8 * here,
                });
                continue;
            }
            let long = 160.0 * unit;
            for k in 0..8 {
                let at = |k: i32| {
                    let x = x - long * f64::from(k) / 8.0;
                    pt(x, wave(x))
                };
                marks.push(Mark::Line {
                    a: at(k),
                    b: at(k + 1),
                    width: 1.5 * unit,
                    color: RAIN,
                    light: 0.5 * here * (1.0 - f64::from(k) / 8.0),
                });
            }
        }
    }

    fn fireworks(&self, scene: &Scene, unit: f64, here: f64, marks: &mut Vec<Mark>) {
        const EACH: f64 = 2.6;
        const RISES: f64 = 0.9;
        for i in 0..6u64 {
            let since = self.age + EACH * i as f64 / 6.0;
            let round = (since / EACH) as u64;
            let t = since - round as f64 * EACH;
            let id = i + (round << 8);
            let r = |k| self.random(id, k);
            let top = pt(
                (0.1 + 0.8 * r(0)) * scene.size.x,
                (0.15 + 0.35 * r(1)) * scene.size.y,
            );
            let color = crate::dial::hue(r(2) * 360.0);
            if t < RISES {
                let part = 1.0 - (1.0 - t / RISES).powi(2);
                let y = |part: f64| scene.size.y + (top.y - scene.size.y) * part;
                marks.push(Mark::Line {
                    a: pt(top.x, y((part - 0.06).max(0.0))),
                    b: pt(top.x, y(part)),
                    width: 2.0 * unit,
                    color: Rgb([255, 220, 160]),
                    light: 0.8 * here,
                });
                continue;
            }
            let t = (t - RISES) / (EACH - RISES);
            for k in 0..40u64 {
                let turn = std::f64::consts::TAU * k as f64 / 40.0;
                let far = (0.55 + 0.45 * self.random(id, 20 + k)) * 150.0 * unit;
                let out = pt(turn.cos(), turn.sin()) * far;
                let at =
                    |t: f64| top + out * (1.0 - (1.0 - t).powi(3)) + pt(0.0, 90.0 * unit * t * t);
                marks.push(Mark::Line {
                    a: at((t - 0.05).max(0.0)),
                    b: at(t),
                    width: 2.0 * unit,
                    color,
                    light: here * (1.0 - t).max(0.0),
                });
            }
        }
    }

    /// How high the flood stands now, of the canvas.
    pub fn water(&self) -> f64 {
        if self.kind != Kind::Flood {
            return 0.0;
        }
        let part = if self.stays {
            // It sinks again once it's stopped.
            (self.age / 3.0).min(1.0) * self.presence()
        } else {
            // By itself it's gone when it ends; sooner only if it's stopped.
            let sinks = ((self.ends - self.age) / FADES).clamp(0.0, 1.0);
            let sinks = if self.ends < LASTS { sinks } else { 1.0 };
            (self.age / LASTS * std::f64::consts::PI).sin().max(0.0) * sinks
        };
        (0.3 * self.strength).min(0.8) * part
    }

    fn flood(&self, scene: &Scene, unit: f64, marks: &mut Vec<Mark>) {
        let top = scene.size.y * (1.0 - self.water());
        marks.push(Mark::Band {
            top,
            // Even all the way down.
            bottom: scene.size.y * 2.0 - top,
            color: WATER,
            light: 0.35,
        });
        let step = 24.0 * unit;
        let wave = |x: f64| top + (x / (70.0 * unit) + self.age * 2.0).sin() * 4.0 * unit;
        for i in 0..(scene.size.x / step).ceil() as u32 {
            let x = f64::from(i) * step;
            marks.push(Mark::Line {
                a: pt(x, wave(x)),
                b: pt(x + step, wave(x + step)),
                width: 2.0 * unit,
                color: WATER,
                light: 0.9,
            });
        }
    }

    fn falling(&self, scene: &Scene, unit: f64, n: u64, here: f64, marks: &mut Vec<Mark>) {
        for i in 0..n {
            let r = |k| self.random(i, k);
            let part = (self.age * (0.16 + 0.12 * r(1)) + r(0)).fract();
            let turn = self.age * (3.0 + 4.0 * r(2)) + r(3) * 6.0;
            let sway = (self.age * 2.0 + r(4) * 6.0).sin() * 20.0 * unit;
            let at = pt(
                r(5) * scene.size.x + sway,
                (part * 1.1 - 0.05) * scene.size.y,
            );
            let half = pt(turn.cos(), turn.sin()) * (5.0 * unit);
            marks.push(Mark::Line {
                a: at - half,
                b: at + half,
                width: 5.0 * unit,
                color: crate::dial::hue(r(6) * 360.0),
                light: here,
            });
        }
    }
}

/// How far down something falling at `x` gets: to the highest thing there, or the bottom.
fn landing(scene: &Scene, x: f64) -> f64 {
    scene
        .tops
        .iter()
        .filter(|(a, b)| (a.x..=b.x).contains(&x) && a.x < b.x)
        .map(|(a, b)| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x))
        .filter(|y| *y > 0.0)
        .fold(scene.size.y, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Kind; 16] = [
        Kind::Earthquake,
        Kind::Rain,
        Kind::Thunderstorm,
        Kind::Snow,
        Kind::Wind,
        Kind::Fog,
        Kind::Night,
        Kind::Fireworks,
        Kind::Flood,
        Kind::ZeroGravity,
        Kind::Confetti,
        Kind::Bubbles,
        Kind::Stars,
        Kind::Fire,
        Kind::Tsunami,
        Kind::Tornado,
    ];

    fn scene() -> Scene {
        Scene {
            size: pt(3782.0, 1200.0),
            tops: vec![(pt(1000.0, 700.0), pt(2000.0, 700.0))],
            pointer: None,
            calm: false,
        }
    }

    #[test]
    fn every_event_is_the_same_each_time_and_ends() {
        for kind in ALL {
            let mut e = Event::new(kind, 5, 50.0, false);
            while !e.is_over() {
                let marks = e.marks(&scene());
                assert!(marks.len() < 6000, "{kind:?}: {}", marks.len());
                assert_eq!(marks, e.marks(&scene()));
                e.age += 0.37;
            }
            assert_eq!(e.presence(), 0.0);
        }
    }

    #[test]
    fn one_that_stays_fades_once_it_is_stopped() {
        let mut flood = Event::new(Kind::Flood, 1, 1.0, true);
        flood.age = 100.0;
        assert_eq!(flood.presence(), 1.0);
        let high = flood.water();
        flood.stop();
        flood.age += FADES / 2.0;
        assert!((flood.presence() - 0.5).abs() < 1e-9 && flood.water() < high);
        flood.age += FADES;
        assert!(flood.is_over());
    }

    #[test]
    fn one_that_is_stopped_early_fades_too() {
        let mut flood = Event::new(Kind::Flood, 1, 1.0, false);
        flood.age = 3.0;
        assert!(!flood.is_fading());
        let high = flood.water();
        flood.stop();
        assert!(flood.is_fading() && flood.ends() < LASTS);
        assert!((flood.water() - high).abs() < 1e-9);
        flood.age += FADES * 0.99;
        assert!(flood.water() < high * 0.05);
    }

    #[test]
    fn only_what_is_terrible_scares_and_only_until_it_fades() {
        let is_scary = |kind, strength| Event::new(kind, 1, strength, false).is_scary();
        for kind in [Kind::Fire, Kind::Earthquake, Kind::Tornado] {
            assert!(is_scary(kind, 1.0), "{kind:?}");
        }
        assert!(!is_scary(Kind::Rain, 1.0) && is_scary(Kind::Rain, 2.5));
        assert!(!is_scary(Kind::Confetti, 3.0));
        let mut fire = Event::new(Kind::Fire, 1, 1.0, true);
        fire.age = 60.0;
        assert!(fire.is_scary());
        fire.stop();
        assert!(!fire.is_scary());
    }

    #[test]
    fn rain_lands_on_things() {
        let e = Event {
            age: 3.0,
            ..Event::new(Kind::Rain, 1, 3.0, false)
        };
        for mark in e.marks(&scene()) {
            if let Mark::Line { b, .. } = mark
                && (1200.0..1700.0).contains(&b.x)
            {
                assert!(b.y <= 705.0, "{b:?}");
            }
        }
    }

    #[test]
    fn lightning_is_dim_and_rare_and_can_be_left_out() {
        let mut storm = Event::new(Kind::Thunderstorm, 3, 5.0, true);
        let mut flashes = Vec::new();
        let mut was = false;
        for i in 0..6000 {
            storm.age = f64::from(i) * 0.01;
            let mut lit = false;
            for m in storm.marks(&scene()) {
                if let Mark::Veil { light, .. } = m {
                    assert!(light <= FLASH);
                    lit = true;
                }
            }
            if lit && !was {
                flashes.push(storm.age);
            }
            was = lit;
        }
        assert!(flashes.len() > 10);
        assert!(flashes.windows(2).all(|w| w[1] - w[0] > 1.0));
        let calm = Scene {
            calm: true,
            ..scene()
        };
        storm.age = flashes[1];
        assert!(
            !storm
                .marks(&calm)
                .iter()
                .any(|m| matches!(m, Mark::Veil { .. }))
        );
        let quake = Event {
            age: 1.0,
            ..Event::new(Kind::Earthquake, 1, 1.0, false)
        };
        assert_eq!(quake.shake(&calm), Pt::default());
        assert!(quake.shake(&scene()).len() > 0.1);
    }
}
