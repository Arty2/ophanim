//! What sweeps everything off the canvas: a tsunami, and a tornado.
//!
//! Nothing in the drawing changes: whoever shows it asks where each object is, and in the end all
//! of them are back.
//!
//! Lengths are parts of the canvas's height, from its left top corner, y downward.

use std::collections::HashMap;
use std::f64::consts::PI;

use crate::drawing::ObjectId;
use crate::events::Kind;
use crate::geom::{Bounds, Pt, pt};
use crate::hand::hash;
use crate::water::Water;

/// Cells of the picture in all: as many as a PC works out easily sixty times a second.
const CELLS: f64 = 100_000.0;
/// The most threads that work on it at once.
const HANDS: usize = 4;
/// The longest step, seconds.
const STEP: f64 = 1.0 / 30.0;

/// How long nothing is there once it's over, and how long everything takes to come back,
/// seconds.
const EMPTY: f64 = 1.2;
const RETURNS: f64 = 1.5;
/// How long it takes to go once it's stopped.
const FADES: f64 = 1.0;

/// How fast things fall and what's under water is lifted, canvas heights a second squared.
const FALLS: f64 = 1.7;
/// How fast the water takes things along at least, canvas heights a second.
const TAKES_ALONG: f64 = 0.55;
/// What was held up is torn away once the water below it is this deep.
const TEARS: f64 = 0.12;
/// How long before the end what's still there goes, seconds.
const LAST: (f64, f64) = (2.2, 1.2);

/// How long the tornado takes across, seconds, and from how far outside it comes.
const CROSSES: f64 = 13.0;
const OUTSIDE: f64 = 0.35;
/// How far from its middle it takes hold of things.
const TAKES: f64 = 0.24;
/// How fast it turns, radians a second.
const TURNS: f64 = 5.5;

const DUST: usize = 320;
/// Where an object is that was swept off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swept {
    /// How far it went.
    pub by: Pt,
    /// By how much it turned about its middle, degrees.
    pub turn: f64,
    /// How much of it is seen, from 0 to 1.
    pub seen: f64,
}

#[derive(Debug, Clone, Copy)]
struct Thing {
    home: Pt,
    half: Pt,
    at: Pt,
    speed: Pt,
    turn: f64,
    spins: f64,
    /// Around the tornado: how far from its middle, and at which angle.
    around: Option<(f64, f64)>,
    is_gone: bool,
    /// From 0 to 1, for what's by chance.
    luck: f64,
}

/// A drop of water, or a bit of dust.
#[derive(Debug, Clone, Copy)]
pub struct Bit {
    pub at: Pt,
    /// Where it was a moment ago.
    pub from: Pt,
    /// From 1 to 0.
    pub light: f64,
    speed: Pt,
    /// Of a bit of dust: its distance and its angle around the tornado.
    around: (f64, f64),
}

#[derive(Debug, Clone)]
pub struct Sweep {
    /// Of a tsunami.
    water: Option<Water>,
    seed: u64,
    strength: f64,
    /// The canvas's width.
    wide: f64,
    /// Where the ground is.
    ground: f64,
    time: f64,
    /// When it was stopped.
    stopped: Option<f64>,
    things: HashMap<ObjectId, Thing>,
    bits: Vec<Bit>,
    /// How many bits there were so far.
    count: u64,
}

pub(crate) fn smooth(from: f64, to: f64, v: f64) -> f64 {
    let part = ((v - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

fn mix(a: f64, b: f64, part: f64) -> f64 {
    a + (b - a) * part
}

/// Lays something over the rest: how much of it, and how light.
type Add<'a> = dyn FnMut(f64, f64) + 'a;

/// Smooth noise from 0 to 1, about one hill to a unit.
pub(crate) fn noise(x: f64, y: f64) -> f64 {
    let (fx, fy) = (x.floor(), y.floor());
    let (cx, cy) = (fx as i64 as u32, fy as i64 as u32);
    let corner = |dx: u32, dy: u32| {
        let mut n = cx.wrapping_add(dx).wrapping_mul(0x9e37_79b1)
            ^ cy.wrapping_add(dy).wrapping_mul(0x85eb_ca77);
        n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
        n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
        f64::from(n ^ (n >> 15)) / f64::from(u32::MAX)
    };
    let ease = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v) = (ease(x - fx), ease(y - fy));
    let above = mix(corner(0, 0), corner(1, 0), u);
    let below = mix(corner(0, 1), corner(1, 1), u);
    mix(above, below, v)
}

/// Hills with smaller ones on them.
pub(crate) fn hills(x: f64, y: f64, layers: u32) -> f64 {
    let (mut sum, mut all, mut much, mut k) = (0.0, 0.0, 1.0, 1.0);
    for i in 0..layers {
        // Turned a little each time, so that no grid is seen.
        let (a, b) = (0.8 * x + 0.6 * y, 0.8 * y - 0.6 * x);
        let (a, b) = if i % 2 == 0 { (x, y) } else { (a, b) };
        sum += much * noise(a * k + f64::from(i) * 17.3, b * k);
        all += much;
        much *= 0.5;
        k *= 2.07;
    }
    sum / all
}

/// Round and puffy, as clouds and dust are.
pub(crate) fn puffs(x: f64, y: f64, layers: u32) -> f64 {
    let (mut sum, mut all, mut much, mut k) = (0.0, 0.0, 1.0, 1.0);
    for i in 0..layers {
        let n = noise(x * k + f64::from(i) * 31.7, y * k - f64::from(i) * 11.3);
        sum += much * (1.0 - (2.0 * n - 1.0).abs());
        all += much;
        much *= 0.52;
        k *= 2.13;
    }
    1.0 - sum / all
}

impl Sweep {
    /// `size` is the canvas's in any unit, `ground` the floor's place on it, of its height.
    /// `None` for what doesn't sweep.
    pub fn new(kind: Kind, size: Pt, ground: f64, seed: u64, strength: f64) -> Option<Self> {
        let is_wave = match kind {
            Kind::Tsunami => true,
            Kind::Tornado => false,
            _ => return None,
        };
        let strength = strength.clamp(0.5, 1.6);
        let wide = (size.x / size.y.max(1.0)).clamp(0.2, 12.0);
        Some(Self {
            water: is_wave.then(|| Water::new(wide, seed, strength)),
            seed,
            strength,
            wide,
            ground: ground.clamp(0.2, 1.0),
            time: 0.0,
            stopped: None,
            things: HashMap::new(),
            bits: Vec::new(),
            count: 0,
        })
    }

    /// When it has swept all, seconds.
    fn ends(&self) -> f64 {
        let whole = self.water.as_ref().map_or(CROSSES, Water::lasts);
        self.stopped.map_or(whole, |at| whole.min(at + FADES))
    }

    /// How much of it there is, from 0 to 1.
    fn presence(&self) -> f64 {
        smooth(0.0, 0.7, self.ends() - self.time)
    }

    pub fn stop(&mut self) {
        self.stopped.get_or_insert(self.time);
    }

    /// Whether it's still going on, rather than everything coming back.
    pub fn is_on(&self) -> bool {
        self.time < self.ends()
    }

    pub fn is_over(&self) -> bool {
        self.time >= self.ends() + EMPTY + RETURNS
    }

    /// Where an object is now: nowhere else if it's `None`.
    pub fn swept(&self, id: ObjectId) -> Option<Swept> {
        let t = self.things.get(&id)?;
        let since = self.time - self.ends();
        if since >= 0.0 {
            return Some(Swept {
                by: Pt::default(),
                turn: 0.0,
                seen: smooth(EMPTY, EMPTY + RETURNS, since),
            });
        }
        // What's behind the tornado is seen through it.
        let behind = t.around.map_or(1.0, |(far, angle)| {
            let deep = smooth(0.1, -0.5, angle.sin()) * smooth(0.0, 0.05, far);
            1.0 - 0.7 * deep
        });
        Some(Swept {
            by: t.at - t.home,
            turn: t.turn,
            seen: if t.is_gone {
                0.0
            } else {
                behind * self.presence() * smooth(LAST.1, LAST.0, self.ends() - self.time)
            },
        })
    }

    pub fn bits(&self) -> &[Bit] {
        &self.bits
    }

    /// Lets time pass, with everything there is at its own place.
    pub fn advance(&mut self, dt: f64, things: &[(ObjectId, Bounds)]) {
        let dt = dt.clamp(0.0, STEP);
        self.time += dt;
        if !self.is_on() {
            self.bits.clear();
            return;
        }
        if let Some(water) = &mut self.water {
            water.advance(dt);
        }
        for (id, bounds) in things {
            let (home, half) = (bounds.center(), pt(bounds.width(), bounds.height()) * 0.5);
            let mut thing = self.things.get(id).copied();
            if let Some(t) = &mut thing {
                // It may play meanwhile.
                t.at = t.at + home - t.home;
                t.home = home;
            } else if self.takes(home, half) {
                let luck = hash(self.seed ^ id.0.wrapping_mul(0x9e37_79b9));
                thing = Some(Thing {
                    home,
                    half,
                    at: home,
                    speed: Pt::default(),
                    turn: 0.0,
                    spins: 0.0,
                    around: None,
                    is_gone: false,
                    luck,
                });
            }
            if let Some(mut t) = thing {
                if !t.is_gone {
                    match &self.water {
                        Some(water) => self.wash(water, &mut t, dt),
                        None => self.whirl(&mut t, dt),
                    }
                }
                self.things.insert(*id, t);
            }
        }
        if self.water.is_none() {
            self.dust(dt);
        }
    }

    /// Whether something is reached now.
    fn takes(&self, home: Pt, half: Pt) -> bool {
        if let Some(water) = &self.water {
            // It's hit itself, or what holds it up is torn away.
            let reached = [-0.8, 0.0, 0.8].iter().any(|part| {
                let y = home.y + part * half.y;
                water.flow(home.x - 0.7 * half.x, y).1 > 0.5
            });
            reached || water.flow(home.x, 1.0 - TEARS).1 > 0.5
        } else {
            let size = half.x.max(half.y);
            // What's large holds on longer.
            let reach = TAKES * self.strength.sqrt() - 0.1 * size.min(1.0);
            (home.x - self.spine(home.y)).abs() < reach
        }
    }

    fn wash(&self, water: &Water, t: &mut Thing, dt: f64) {
        let high = t.half.y.max(0.01);
        // How much of it is under water, and how that flows there.
        let (mut under, mut flow) = (0.0, Pt::default());
        for part in [-0.75, -0.25, 0.25, 0.75] {
            let ([x, y], wet) = water.flow(t.at.x, t.at.y + part * high);
            under += wet / 4.0;
            flow = flow + pt(x, y) * (wet / 4.0);
        }
        flow = flow * (1.0 / f64::max(under, 1e-6));
        flow.x = flow.x.max(TAKES_ALONG);
        // It floats a little below the surface.
        let size = (4.0 * t.half.x * t.half.y).sqrt();
        let holds = (3.2 * under / (0.5 + size)).min(8.0);
        let swirl = hills(t.at.x * 4.0 + self.time, t.at.y * 4.0, 2) - 0.5;
        t.speed = t.speed + (flow - t.speed) * (holds * dt).min(1.0);
        t.speed.y += FALLS * (1.0 - 1.45 * under) * dt;
        let way = if t.luck > 0.5 { 1.0 } else { -1.0 };
        let turns = way * (40.0 + 110.0 * t.luck) + 160.0 * swirl;
        t.spins += (turns / (0.4 + 2.0 * size) - t.spins) * (holds * 0.7 * dt).min(1.0);
        t.at = t.at + t.speed * dt;
        t.turn += t.spins * dt;
        // The ground of the canvas.
        let lowest = 1.0 - high.min(0.12);
        if t.at.y > lowest && t.home.y < lowest {
            t.at.y = lowest;
            t.speed.y *= -0.2;
        }
        t.is_gone = t.at.x - t.half.x.max(t.half.y) > self.wide;
    }

    // The tornado.

    /// Where its middle is on the ground.
    fn middle(&self) -> f64 {
        let part = self.time / CROSSES;
        let along = mix(-OUTSIDE, self.wide + OUTSIDE, part);
        let along = along + 0.05 * (self.time * 1.1).sin() + 0.025 * (self.time * 2.7).sin();
        if self.seed.is_multiple_of(2) {
            along
        } else {
            self.wide - along
        }
    }

    /// And at a height.
    fn spine(&self, y: f64) -> f64 {
        let up = self.ground - y;
        let t = self.time;
        self.middle()
            + 0.05 * up.min(1.0) * (up * 3.4 - t * 1.6).sin()
            + 0.09 * up * (t * 0.55).sin()
    }

    /// How far its wall is from its middle.
    fn radius(&self, y: f64) -> f64 {
        let up = (self.ground - y).max(0.0);
        let rope = 0.05 + 0.09 * up + 0.17 * up.powf(2.6);
        rope * self.strength.sqrt()
    }

    fn whirl(&self, t: &mut Thing, dt: f64) {
        let size = t.half.x.max(t.half.y);
        let spine = self.spine(t.at.y);
        let (mut far, mut angle) = t.around.unwrap_or_else(|| {
            let by = t.at.x - spine;
            (by.abs(), if by < 0.0 { PI } else { 0.0 })
        });
        // Quicker and quicker.
        let had = t.speed.x.min(1.0);
        t.speed.x += dt * (0.9 + 0.5 * t.luck) / (1.0 + size);
        let to = self.radius(t.at.y) * (1.15 + 0.7 * t.luck) + 0.3 * size.min(0.5);
        far += (to - far) * (1.8 * had * dt).min(1.0);
        angle = (angle + dt * had * 4.2 / (1.0 + 1.5 * size)).rem_euclid(2.0 * PI);
        t.around = Some((far, angle));
        t.speed.y += dt * (0.32 + 0.2 * t.luck) / (1.0 + size);
        t.at.y -= t.speed.y.min(0.5) * had * dt;
        let x = self.spine(t.at.y) + far * angle.cos();
        // Drawn in at first, not leaping.
        t.at.x += (x - t.at.x) * (had * 9.0 * dt + had * had).min(1.0);
        let way = if t.luck > 0.5 { 1.0 } else { -1.0 };
        t.turn += dt * had * way * (90.0 + 200.0 * t.luck) / (1.0 + 3.0 * size);
        t.is_gone = t.at.y + size * 1.5 < 0.0;
    }

    // What flies about.

    fn chance(&mut self) -> f64 {
        self.count += 1;
        hash(self.seed ^ self.count.wrapping_mul(0x0001_0000_01b3))
    }

    fn dust(&mut self, dt: f64) {
        while self.bits.len() < DUST {
            let up = self.chance().powi(2) * self.ground;
            let bit = Bit {
                at: pt(0.0, self.ground - up),
                from: Pt::default(),
                light: 0.0,
                speed: pt(0.4 + 0.6 * self.chance(), 0.12 + 0.3 * self.chance()),
                around: (1.0 + 1.6 * self.chance(), self.chance() * 2.0 * PI),
            };
            self.bits.push(bit);
        }
        let (ground, presence) = (self.ground, self.presence());
        let mut bits = std::mem::take(&mut self.bits);
        for bit in &mut bits {
            let (far, angle) = &mut bit.around;
            *angle = (*angle + bit.speed.x * TURNS * dt) % (2.0 * PI);
            let mut y = bit.at.y - bit.speed.y * dt;
            if y < -0.02 {
                y = ground;
            }
            let r = (self.radius(y) + 0.03) * *far;
            let was = bit.at;
            bit.at = pt(
                self.spine(y) + r * angle.cos(),
                (y - 0.12 * r * angle.sin()).min(ground),
            );
            // A new one, or one that starts again, has no trail yet.
            bit.from = if was.dist(bit.at) < 0.12 { was } else { bit.at };
            bit.light = presence * if angle.sin() > 0.0 { 0.85 } else { 0.3 };
        }
        self.bits = bits;
    }

    /// The water, or the whirling dust: its size in cells, and their colors, which are
    /// multiplied by how much each hides already.
    pub fn picture(&self) -> ([usize; 2], Vec<[u8; 4]>) {
        if let Some(water) = &self.water {
            let size = water.size();
            let mut pixels = vec![[0; 4]; size[0] * size[1]];
            if self.is_on() {
                water.paint(self.presence(), &mut pixels);
            }
            return (size, pixels);
        }
        let cell = (self.wide / CELLS).sqrt();
        let (wide, high) = (
            (self.wide / cell).ceil() as usize,
            (1.0 / cell).ceil() as usize,
        );
        let mut pixels = vec![[0; 4]; wide * high];
        if self.is_on() {
            let shown = self.presence();
            let place = |i: usize, many: usize, to: f64| (i as f64 + 0.5) / many as f64 * to;
            let paint = |first: usize, part: &mut [[u8; 4]]| {
                for (i, pixel) in part.iter_mut().enumerate() {
                    let (x, y) = (i % wide, first + i / wide);
                    let at = pt(place(x, wide, self.wide), place(y, high, 1.0));
                    let (color, hides) = self.funnel(at);
                    let hides = (hides * shown).clamp(0.0, 1.0);
                    if hides > 0.002 {
                        let c = color.map(|c| (c.clamp(0.0, 1.0) * hides * 255.0) as u8);
                        *pixel = [c[0], c[1], c[2], (hides * 255.0) as u8];
                    }
                }
            };
            let hands = std::thread::available_parallelism().map_or(1, usize::from);
            let rows = high.div_ceil(hands.min(HANDS));
            std::thread::scope(|all| {
                for (i, part) in pixels.chunks_mut(rows * wide).enumerate() {
                    let paint = &paint;
                    all.spawn(move || paint(i * rows, part));
                }
            });
        }
        ([wide, high], pixels)
    }

    fn funnel(&self, at: Pt) -> ([f64; 3], f64) {
        let t = self.time;
        let up = self.ground - at.y;
        let by = at.x - self.spine(at.y);
        let mut hides = 0.0;
        let mut color = [0.0; 3];
        let mut add = |much: f64, light: f64| {
            let much = much.clamp(0.0, 1.0);
            let light = light.clamp(0.0, 1.0);
            if much <= 0.0 {
                return;
            }
            let all = much + hides * (1.0 - much);
            for (c, gray) in color.iter_mut().zip([0.81, 0.83, 0.86]) {
                *c = mix(*c, 0.03 + light * gray, much / all);
            }
            hides = all;
        };
        // The storm that it hangs from, turning slowly.
        let hangs = smooth(0.55, 0.0, by.abs()) * 0.16;
        let cloud = smooth(0.24 + hangs, 0.02, at.y) * smooth(1.5, 0.5, by.abs());
        if cloud > 0.0 {
            let turned = by * 2.2 - t * 0.35 + 1.5 * at.y;
            let v = puffs(turned, at.y * 5.0 + 0.12 * t, 5);
            let much = smooth(0.95, 0.35, v + 0.9 * (1.0 - cloud)) * smooth(0.0, 0.25, cloud);
            add(much, 0.08 + 0.7 * smooth(0.75, 0.2, v) * (0.4 + 2.2 * at.y));
        }
        // Dust far around it on the ground, and close by.
        let strong = self.strength.sqrt();
        let dust = |wide: f64, high: f64, way: f64, thick: f64, add: &mut Add<'_>| {
            let (low, side) = ((up / high).max(0.0), by / (wide * strong));
            let far = (low * low + side * side).sqrt();
            if far > 1.5 || up < -0.015 {
                return;
            }
            let turned = by * 5.5 - way * t * 2.1;
            let fold = hills(turned * 0.6, up * 4.0 - t * 0.5, 2) - 0.5;
            let v = puffs(turned + 1.4 * fold, up * 7.0 - t * 1.1 + 1.4 * fold, 5);
            let much = smooth(1.15, 0.45, far + 1.1 * (v - 0.4)) * thick;
            // Lit from the left and above.
            let light = 0.08 + 0.85 * smooth(0.7, 0.1, v) - 0.2 * side + 0.15 * low;
            let light = light * 0.85;
            add(much * smooth(-0.015, 0.0, up), light);
        };
        dust(0.46, 0.12, -1.0, 0.6, &mut add);
        let r = self.radius(at.y);
        // As many turns of the cloud to a height as it's narrow there.
        let winds = (0.034 + 0.11 * up.max(0.0)).ln() / 0.11;
        let ragged = puffs(by * 6.0 - t * 1.5, winds * 0.8 + t * 1.3, 3) - 0.4;
        let s = by / (r * (1.0 + 0.5 * ragged));
        if up > -0.01 && s.abs() < 1.0 {
            // On the near side of it the cloud goes one way, on the far side the other.
            let angle = s.asin();
            let wall = |angle: f64, k: f64| {
                let along = angle * 0.8 - t * TURNS * 0.5;
                let climbs = winds * 0.75 - along * 0.55 + t * 0.4;
                let fold = noise(along * 0.9 + k, climbs * 0.7) - 0.5;
                puffs(along + fold + k, climbs + fold, 5)
            };
            let near = wall(angle, 0.0);
            let edge = smooth(1.0, 0.45, s.abs());
            let thick = 1.0 - (1.0 - edge).powi(2);
            // Round: light from the left, dark at the right.
            let round = 0.6 - 0.38 * s - 0.22 * s * s;
            let much = thick * (0.72 + 0.28 * smooth(0.7, 0.3, near));
            add(much, round * (0.22 + 1.05 * smooth(0.78, 0.18, near)));
        }
        dust(0.25, 0.19, 1.0, 0.85, &mut add);
        (color, hides)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn things() -> Vec<(ObjectId, Bounds)> {
        (0..12)
            .map(|i| {
                let at = pt(0.1 + 0.14 * i as f64, 0.15 + 0.07 * i as f64);
                let half = pt(0.02, 0.03) * (1.0 + i as f64 * 0.6);
                (ObjectId(i), Bounds::of(at - half, at + half))
            })
            .collect()
    }

    #[test]
    fn everything_is_swept_off_and_comes_back() {
        for kind in [Kind::Tsunami, Kind::Tornado] {
            for seed in 0..2 {
                let mut sweep = Sweep::new(kind, pt(1600.0, 900.0), 1.0, seed, 1.0).unwrap();
                let things = things();
                let mut were: HashMap<ObjectId, Pt> = HashMap::new();
                while sweep.time < sweep.ends() - LAST.1 {
                    sweep.advance(1.0 / 60.0, &things);
                    for (id, _) in &things {
                        let Some(now) = sweep.swept(*id) else {
                            continue;
                        };
                        // It moves, and never leaps.
                        let was = were.insert(*id, now.by).unwrap_or_default();
                        assert!(was.dist(now.by) < 0.05, "{kind:?} {id:?} {was:?} {now:?}");
                    }
                }
                for (id, _) in &things {
                    let now = sweep.swept(*id).unwrap();
                    assert!(now.seen == 0.0, "{kind:?} {seed} {id:?} {now:?}");
                }
                while !sweep.is_over() {
                    sweep.advance(1.0 / 60.0, &things);
                }
                let back = sweep.swept(ObjectId(3)).unwrap();
                assert_eq!((back.by, back.seen), (Pt::default(), 1.0));
            }
        }
    }

    #[test]
    fn stopped_it_goes_soon() {
        let mut sweep = Sweep::new(Kind::Tornado, pt(1600.0, 900.0), 0.6, 1, 1.0).unwrap();
        for _ in 0..200 {
            sweep.advance(1.0 / 60.0, &things());
        }
        sweep.stop();
        for _ in 0..70 {
            sweep.advance(1.0 / 60.0, &things());
        }
        assert!(!sweep.is_on());
        assert!(sweep.picture().1.iter().all(|p| *p == [0; 4]));
    }

    #[test]
    fn a_note_is_carried_off() {
        let note = crate::drawing::Shape::Note {
            text: String::new(),
            at: pt(0.8, 0.7),
            on: None,
            side: crate::notes::Side(0.05),
        };
        for kind in [Kind::Tsunami, Kind::Tornado] {
            let mut sweep = Sweep::new(kind, pt(1600.0, 900.0), 1.0, 1, 1.0).unwrap();
            while sweep.time < sweep.ends() - LAST.1 {
                sweep.advance(1.0 / 60.0, &[(ObjectId(1), note.bounds())]);
            }
            assert!(sweep.swept(ObjectId(1)).unwrap().seen == 0.0, "{kind:?}");
        }
    }
}
