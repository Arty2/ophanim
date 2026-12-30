//! A fire that burns what's drawn: hot gas that rises, swirls and cools, worked out on a coarse
//! grid of the canvas, and how far each part of each object has burned.
//!
//! Places are pixels of the canvas from its top left. Inside, the gas has its own unit, a cell.
//! Nothing in the drawing changes: whoever shows it asks how much is left.

use std::collections::{BTreeMap, HashMap};

use crate::drawing::ObjectId;
use crate::geom::{Bounds, Pt, pt};
use crate::hand::hash;

/// Cells in all: as fine as a PC does easily sixty times a second.
const CELLS: f64 = 40_000.0;
/// The speeds and times below suit a canvas this many cells high.
const USUAL: f32 = 200.0;
/// The longest step, seconds: after a hitch the fire goes on, rather than leaps.
const STEP: f64 = 1.0 / 30.0;

/// How strongly heat rises, and how fast it cools.
const RISES: f32 = 400.0;
const COOLS: f32 = 1.75;
/// A small fire's flames are short: until this many spots burn, they cool up to so much faster.
const LARGE: f32 = 260.0;
const SMALL: f32 = 3.2;
/// What makes it curl.
const CURLS: f32 = 13.0;
/// And what makes it tremble, cells a second in a second.
const TREMBLES: f32 = 900.0;
/// How often the pressure is evened out in a step.
const EVENS: usize = 10;

/// Between two places on an object that burn, cells, and the most of them on one.
const APART: f64 = 1.7;
const MOST: usize = 480;
/// How near is touching, cells.
const TOUCHES: f64 = 4.0;
/// How long something takes to catch fire from what burns beside it, and to burn away, seconds.
const CATCHES: f32 = 0.24;
const BURNS: f32 = 8.0;
/// Something this wet, or covered in this much dust, goes out; it dries, or it's blown off, at
/// this part a second.
const OUT: f32 = 0.6;
const DRIES: f32 = 0.05;
/// How long what's left is seen once it's out, and how long everything takes to come back,
/// seconds.
const REMAINS: f64 = 3.0;
const RETURNS: f64 = 1.5;
/// How long it takes to be put out by a heavy rain at the usual strength, and by dust.
const RAINS: f32 = 0.32;
const DUSTS: f32 = 5.0;

/// How high an extinguisher is, and where its nozzle is from where it aims, millimetres: right
/// at the pointer.
pub const EXTINGUISHER: f64 = 400.0;
pub const NOZZLE: Pt = Pt { x: 60.0, y: 30.0 };

const SPARKS: usize = 260;
/// The glow around it has a cell for so many of the gas's, each way.
const GLOWS: usize = 8;

/// An object as it is now.
#[derive(Debug, Clone)]
pub struct Thing {
    pub id: ObjectId,
    pub lines: Vec<Vec<Pt>>,
    /// It burns within its outline too, as a picture does.
    pub is_full: bool,
}

/// What else goes on around the fire.
#[derive(Debug, Clone, Copy, Default)]
pub struct Around {
    /// To the right, 1 being a wind.
    pub wind: f64,
    /// 1 is rain.
    pub rain: f64,
    /// What's below this is under water.
    pub water: Option<f64>,
    /// Where an extinguisher aims.
    pub sprayed: Option<Pt>,
    /// Where its nozzle is from there.
    pub nozzle: Pt,
    /// It's to end now.
    pub stops: bool,
}

/// A place on an object.
#[derive(Debug, Clone, Copy)]
struct Spot {
    at: Pt,
    /// What's left to burn, from 1 to 0.
    left: f32,
    /// How near it is to burning, from 0 to 1.
    heat: f32,
    is_lit: bool,
    /// Seconds since it's lit.
    since: f32,
    wet: f32,
}

#[derive(Debug, Clone)]
struct Burning {
    spots: Vec<Spot>,
    /// The spots from left to right, to find the nearest of them quickly.
    order: Vec<u32>,
    is_here: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Spark {
    pub at: Pt,
    /// Where it was a moment ago.
    pub from: Pt,
    /// From 1 to 0.
    pub light: f64,
}

/// How a burned object looks.
#[derive(Debug, Clone, Copy)]
pub struct Burned<'a> {
    spots: &'a [Spot],
    order: &'a [u32],
    /// How far it has come back, once the fire is over.
    back: f64,
}

/// What's left at one place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Left {
    /// From 1, as it was, to 0, gone.
    pub part: f64,
    /// How much of what it's made of is there: something charred is, until it falls apart.
    pub there: f64,
    /// How much it glows.
    pub glows: f64,
}

impl Burned<'_> {
    pub fn at(&self, p: Pt) -> Left {
        self.nearest(p).map_or(
            Left {
                part: 1.0,
                there: 1.0,
                glows: 0.0,
            },
            |s| self.left(s),
        )
    }

    /// The spot nearest to `p`, looked for outwards from where `p` is from left to right.
    fn nearest(&self, p: Pt) -> Option<&Spot> {
        let spot = |i: &u32| &self.spots[*i as usize];
        let split = self.order.partition_point(|i| spot(i).at.x < p.x);
        let mut best: Option<(f64, &Spot)> = None;
        let mut look = |i: &u32| {
            let s = spot(i);
            let aside = (s.at.x - p.x).powi(2);
            if best.is_some_and(|(far, _)| aside >= far) {
                return false;
            }
            let far = aside + (s.at.y - p.y).powi(2);
            if best.is_none_or(|(best, _)| far < best) {
                best = Some((far, s));
            }
            true
        };
        for i in &self.order[split..] {
            if !look(i) {
                break;
            }
        }
        for i in self.order[..split].iter().rev() {
            if !look(i) {
                break;
            }
        }
        best.map(|(_, s)| s)
    }

    /// All of it, evened out.
    pub fn whole(&self) -> Left {
        let many = self.spots.len().max(1) as f64;
        let mean =
            |of: fn(Left) -> f64| self.spots.iter().map(|s| of(self.left(s))).sum::<f64>() / many;
        Left {
            part: mean(|l| l.part),
            there: mean(|l| l.there),
            glows: mean(|l| l.glows),
        }
    }

    fn left(&self, s: &Spot) -> Left {
        /// It falls apart once less than this is left to burn.
        const FALLS: f64 = 0.45;
        let left = f64::from(s.left);
        // What has begun to burn is black already.
        let charred = if left < 1.0 { 0.25 + 0.3 * left } else { 1.0 };
        let part = if left <= 0.0 { 0.0 } else { charred };
        let there = (left / FALLS).min(1.0);
        let glows = if s.is_lit {
            f64::from((s.since * 3.0).min(1.0)) * (left * 4.0).min(1.0)
        } else {
            0.0
        };
        Left {
            part: part + (1.0 - part) * self.back,
            there: there + (1.0 - there) * self.back,
            glows,
        }
    }
}

/// The air of the canvas: in each cell which way it goes, how hot it is, and its dust.
#[derive(Debug, Clone)]
struct Gas {
    wide: usize,
    high: usize,
    /// Pixels a cell.
    cell: f64,
    /// Right, down, heat, dust.
    air: Vec<[f32; 4]>,
    next: Vec<[f32; 4]>,
    push: Vec<f32>,
    /// How much more goes out of a cell than into it.
    out: Vec<f32>,
    turns: Vec<f32>,
}

impl Gas {
    fn new(size: Pt) -> Self {
        let size = pt(size.x.max(8.0), size.y.max(8.0));
        let cell = (size.x * size.y / CELLS).sqrt().max(1.0);
        let wide = (size.x / cell).ceil() as usize + 1;
        let high = (size.y / cell).ceil() as usize + 1;
        let many = wide * high;
        Self {
            wide,
            high,
            cell,
            air: vec![[0.0; 4]; many],
            next: vec![[0.0; 4]; many],
            push: vec![0.0; many],
            out: vec![0.0; many],
            turns: vec![0.0; many],
        }
    }

    /// How much faster and larger all is than on the usual canvas.
    fn scale(&self) -> f32 {
        self.high as f32 / USUAL
    }

    /// The cell a place is in, if it's on the canvas.
    fn index(&self, p: Pt) -> Option<usize> {
        let (x, y) = (p.x / self.cell, p.y / self.cell);
        let is_in = (0.0..self.wide as f64).contains(&x) && (0.0..self.high as f64).contains(&y);
        is_in.then(|| y as usize * self.wide + x as usize)
    }

    fn at(&self, p: Pt) -> [f32; 4] {
        self.index(p).map_or([0.0; 4], |i| self.air[i])
    }

    /// Does `f` to the cells around a place, with how near they are, from 0 to 1.
    fn around(&mut self, p: Pt, reach: f64, mut f: impl FnMut(&mut [f32; 4], f32, Pt)) {
        let (cx, cy) = (p.x / self.cell - 0.5, p.y / self.cell - 0.5);
        let to = |v: f64, most: usize| (v.max(0.0) as usize).min(most);
        let (x0, x1) = (to(cx - reach, self.wide), to(cx + reach + 2.0, self.wide));
        let (y0, y1) = (to(cy - reach, self.high), to(cy + reach + 2.0, self.high));
        for y in y0..y1 {
            for x in x0..x1 {
                let by = pt(x as f64 - cx, y as f64 - cy);
                let near = 1.0 - by.len() / reach;
                if near > 0.0 {
                    f(&mut self.air[y * self.wide + x], near as f32, by);
                }
            }
        }
    }

    /// Dust comes out of the nozzle, spreads where it's aimed at, and settles.
    fn spray(&mut self, at: Pt, nozzle: Pt, dt: f32, mut random: impl FnMut() -> f32) {
        let from = at + nozzle;
        let (cell, k) = (self.cell, self.scale());
        let long = from.dist(at).max(1.0);
        let way = (at - from) * (1.0 / long);
        let speed = 260.0 * k;
        let steps = 14;
        for i in 0..=steps {
            let part = f64::from(i) / f64::from(steps);
            let sways = f64::from(random() - 0.5) * 2.0;
            let wide = (1.0 + 7.0 * part * part) * f64::from(k);
            let aside = pt(-way.y, way.x) * (sways * wide * 0.7 * cell);
            let more = 0.5 + random();
            self.around(from.lerp(at, part) + aside, wide + 1.2, |c, near, by| {
                let pull = (near * dt * 30.0).min(1.0);
                // At the end it goes every way.
                let out = by * (1.0 / by.len().max(0.5) * 0.9 * part * part);
                let (x, y) = (way.x + out.x, way.y + out.y);
                let slows = 1.0 - 0.6 * part as f32;
                c[0] += (x as f32 * speed * slows - c[0]) * pull;
                c[1] += (y as f32 * speed * slows - c[1]) * pull;
                c[3] = (c[3] + 11.0 * more * near * dt).min(1.1);
            });
        }
    }

    fn pictures(&self) -> Pictures {
        let (w, h) = (self.wide, self.high);
        let mut flames = Vec::with_capacity(w * h);
        let (gw, gh) = (w.div_ceil(GLOWS) + 1, h.div_ceil(GLOWS) + 1);
        let mut glow = vec![[0.0_f32; 3]; gw * gh];
        for (i, [_, _, heat, dust]) in self.air.iter().enumerate() {
            let light = shine(*heat);
            if light[0] > 0.0 {
                let of = &mut glow[(i / w / GLOWS) * gw + i % w / GLOWS];
                for (sum, v) in of.iter_mut().zip(light) {
                    *sum += v / (GLOWS * GLOWS) as f32;
                }
            }
            let dust = (dust * 1.1).clamp(0.0, 0.92);
            let of = |v: f32| ((v * (1.0 - dust) + 0.86 * dust).clamp(0.0, 1.0) * 255.0) as u8;
            // Bright flames hide some of what's behind them.
            let hides = dust.max(0.55 * light[1]);
            flames.push([
                of(light[0]),
                of(light[1]),
                of(light[2]),
                (hides * 255.0) as u8,
            ]);
        }
        for _ in 0..3 {
            glow = softened(&glow, gw, gh);
        }
        let of = |v: f32| ((v * 0.75).clamp(0.0, 1.0) * 255.0) as u8;
        let glow = glow
            .into_iter()
            .map(|[r, g, b]| [of(r), of(g * 0.8), of(b * 0.7), 0]);
        [([w, h], flames), ([gw, gh], glow.collect())]
    }

    fn cells(&self) -> [f64; 2] {
        [self.cell, self.cell * GLOWS as f64]
    }

    fn step(&mut self, dt: f32, wind: f32, time: f64, cools: f32) {
        self.lift(dt, wind, time);
        self.even_out();
        self.flow(dt, cools);
    }

    /// Heat rises, and what turns goes on turning.
    fn lift(&mut self, dt: f32, wind: f32, time: f64) {
        let (w, h, k) = (self.wide, self.high, self.scale());
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let i = y * w + x;
                let across = self.air[i + 1][1] - self.air[i - 1][1];
                let down = self.air[i + w][0] - self.air[i - w][0];
                self.turns[i] = 0.5 * (across - down);
            }
        }
        for y in 2..h - 2 {
            // Gusts, higher up more than at the ground.
            let gust = 1.0 + 0.4 * ((time * 1.7).sin() * (time * 0.6 + 1.0).sin()) as f32;
            let wind = wind * gust * 70.0 * k * (1.0 - 0.5 * y as f32 / h as f32);
            for x in 2..w - 2 {
                let i = y * w + x;
                let [_, _, heat, dust] = self.air[i];
                let gx = self.turns[i + 1].abs() - self.turns[i - 1].abs();
                let gy = self.turns[i + w].abs() - self.turns[i - w].abs();
                let long = (gx * gx + gy * gy).sqrt() + 1e-3;
                let turn = CURLS * self.turns[i] * dt * (heat * 3.0).min(1.0);
                let cell = &mut self.air[i];
                cell[0] += gy / long * turn;
                cell[1] -= gx / long * turn;
                cell[1] += (6.0 * dust - RISES * heat) * k * dt;
                if heat > 0.05 {
                    // Eddies as wide as a few cells, that rise with it.
                    let up = time as f32 * 90.0 * k;
                    let (a, b) = (x as f32 * 0.42, (y as f32 + up) * 0.33);
                    let eddy =
                        (a + 1.7 * (b * 0.61).sin()).sin() * (b + 2.1 * (a * 0.53).sin()).cos();
                    cell[0] += eddy * TREMBLES * k * dt * heat.min(1.0);
                }
                if wind != 0.0 {
                    cell[0] += (wind - cell[0]) * (dt * 2.5).min(1.0);
                }
            }
        }
    }

    /// Gas isn't pressed together: what comes in goes out.
    fn even_out(&mut self) {
        let (w, h) = (self.wide, self.high);
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let i = y * w + x;
                let a = &self.air;
                self.out[i] = 0.5 * (a[i + 1][0] - a[i - 1][0] + a[i + w][1] - a[i - w][1]);
            }
        }
        for _ in 0..EVENS {
            for odd in 0..2 {
                for y in 1..h - 1 {
                    let mut i = y * w + 1 + (y + odd) % 2;
                    while i < y * w + w - 1 {
                        let p = &self.push;
                        // The floor lets nothing through; the other edges are open.
                        let below = if y == h - 2 { p[i] } else { p[i + w] };
                        let to = 0.25 * (p[i - 1] + p[i + 1] + p[i - w] + below - self.out[i]);
                        self.push[i] += 1.7 * (to - self.push[i]);
                        i += 2;
                    }
                }
            }
        }
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let i = y * w + x;
                let p = &self.push;
                let below = if y == h - 2 { p[i] } else { p[i + w] };
                self.air[i][0] -= 0.5 * (p[i + 1] - p[i - 1]);
                self.air[i][1] -= 0.5 * (below - p[i - w]);
            }
        }
    }

    /// Everything goes along with the air, and cools.
    fn flow(&mut self, dt: f32, cools: f32) {
        let (w, h) = (self.wide, self.high);
        let (most_x, most_y) = (w as f32 - 1.01, h as f32 - 1.01);
        let slows = (-0.35 * dt).exp();
        let settles = (-0.55 * dt).exp();
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let [u, v, ..] = self.air[i];
                let fx = (x as f32 - u * dt).clamp(0.0, most_x);
                let fy = (y as f32 - v * dt).clamp(0.0, most_y);
                let (x0, y0) = (fx as usize, fy as usize);
                let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
                let j = y0 * w + x0;
                let [a, b, c, d] = [j, j + 1, j + w, j + w + 1].map(|j| self.air[j]);
                let of = |k: usize| {
                    let top = a[k] + (b[k] - a[k]) * tx;
                    let low = c[k] + (d[k] - c[k]) * tx;
                    top + (low - top) * ty
                };
                let (heat, dust) = (of(2), of(3));
                // What's hot shines its heat away, and the last of it goes evenly.
                let cools = COOLS * cools * (0.55 + heat * heat) + 7.0 * dust;
                let heat = heat * (-cools * dt).exp() - 0.12 * dt;
                self.next[i] = [of(0) * slows, of(1) * slows, heat.max(0.0), dust * settles];
            }
        }
        std::mem::swap(&mut self.air, &mut self.next);
    }
}

#[derive(Debug, Clone)]
pub struct Fire {
    gas: Gas,
    size: Pt,
    /// In order, so that the same fire always burns the same way.
    burning: BTreeMap<ObjectId, Burning>,
    start: Option<ObjectId>,
    sparks: Vec<(Pt, Pt, f32)>,
    seed: u64,
    count: u64,
    time: f64,
    /// Seconds since nothing burns.
    out: f64,
    is_strong: f32,
}

impl Fire {
    /// Sets fire to an object, once it's there. `strength` 1 is the usual.
    pub fn new(size: Pt, start: ObjectId, seed: u64, strength: f64) -> Self {
        Self {
            gas: Gas::new(size),
            size,
            burning: BTreeMap::new(),
            start: Some(start),
            sparks: Vec::new(),
            seed,
            count: 0,
            time: 0.0,
            out: 0.0,
            is_strong: strength.clamp(0.4, 2.5).sqrt() as f32,
        }
    }

    fn random(&mut self) -> f32 {
        self.count += 1;
        hash(self.seed ^ self.count.wrapping_mul(0x9e37)) as f32
    }

    /// The parts of the canvas where something may catch fire now: what's elsewhere needn't be
    /// told of.
    pub fn reach(&self) -> Vec<Bounds> {
        let far = pt(1.0, 1.0) * (self.gas.cell * (TOUCHES + 1.0));
        let around = self.burning.values().filter_map(|b| {
            let lit = b.spots.iter().filter(|s| s.is_lit).map(|s| s.at);
            Bounds::around(lit).map(|b| Bounds::of(b.min - far, b.max + far))
        });
        around.collect()
    }

    /// Whether an object is to be told of, wherever it is.
    pub fn knows(&self, id: ObjectId) -> bool {
        self.start == Some(id) || self.burning.contains_key(&id)
    }

    /// What's left of an object, if anything of it burns or has.
    pub fn burned(&self, id: ObjectId) -> Option<Burned<'_>> {
        let b = self.burning.get(&id)?;
        let has_begun = b.spots.iter().any(|s| s.left < 1.0);
        has_begun.then_some(Burned {
            spots: &b.spots,
            order: &b.order,
            back: ((self.out - REMAINS) / RETURNS).clamp(0.0, 1.0),
        })
    }

    pub fn is_burning(&self) -> bool {
        self.start.is_some()
            || self
                .burning
                .values()
                .flat_map(|b| &b.spots)
                .any(|s| s.is_lit)
    }

    /// Whether it's out, and everything is back.
    pub fn is_over(&self) -> bool {
        self.out >= REMAINS + RETURNS
    }

    /// Lets time pass. `things` are those it [`knows`](Self::knows) and those in its
    /// [`reach`](Self::reach).
    pub fn advance(&mut self, dt: f64, size: Pt, things: &[Thing], around: &Around) {
        if size != self.size {
            // It's all there again in a moment.
            self.gas = Gas::new(size);
            self.size = size;
        }
        let dt = dt.clamp(0.0, STEP);
        self.time += dt;
        self.place(things);
        self.burn(dt as f32, around);
        let spots = self.burning.values().flat_map(|b| &b.spots);
        let lit = spots.filter(|s| s.is_lit).count() as f32;
        let cools = 1.0 + (SMALL - 1.0) * (1.0 - lit / LARGE).max(0.0);
        if let Some(at) = around.sprayed {
            let (seed, count) = (self.seed, &mut self.count);
            self.gas.spray(at, around.nozzle, dt as f32, || {
                *count += 1;
                hash(seed ^ count.wrapping_mul(0x9e37)) as f32
            });
        }
        self.gas
            .step(dt as f32, around.wind as f32, self.time, cools);
        self.fly(dt as f32);
        self.out = if self.is_burning() {
            0.0
        } else {
            self.out + dt
        };
    }

    /// Puts the spots where their objects are now.
    fn place(&mut self, things: &[Thing]) {
        for b in self.burning.values_mut() {
            b.is_here = false;
        }
        for thing in things {
            let apart = APART * self.gas.cell;
            let its = self.burning.entry(thing.id).or_insert_with(|| {
                let long: f64 = thing
                    .lines
                    .iter()
                    .flat_map(|l| l.windows(2))
                    .map(length)
                    .sum();
                let many = ((long / apart).ceil() as usize).clamp(1, MOST);
                let new = Spot {
                    at: Pt::default(),
                    left: 1.0,
                    heat: 0.0,
                    is_lit: false,
                    since: 0.0,
                    wet: 0.0,
                };
                let within = if thing.is_full { many / 2 } else { 0 };
                Burning {
                    spots: vec![new; many + within],
                    order: Vec::new(),
                    is_here: true,
                }
            });
            its.is_here = true;
            settle(&mut its.spots, thing);
            let spots = &its.spots;
            its.order = (0..spots.len() as u32).collect();
            its.order
                .sort_by(|a, b| spots[*a as usize].at.x.total_cmp(&spots[*b as usize].at.x));
        }
        // What's no longer there doesn't burn.
        for b in self.burning.values_mut().filter(|b| !b.is_here) {
            for s in &mut b.spots {
                (s.is_lit, s.heat) = (false, 0.0);
            }
        }
        if let Some(start) = self.start.take() {
            let picks = [0; 5].map(|_| self.random());
            let Some(b) = self.burning.get_mut(&start) else {
                return;
            };
            // Low down, as fires begin.
            let many = b.spots.len();
            let picks = picks.map(|r| ((r * many as f32) as usize).min(many - 1));
            let low = picks
                .into_iter()
                .max_by(|a, c| b.spots[*a].at.y.total_cmp(&b.spots[*c].at.y));
            if let Some(i) = low {
                b.spots[i].is_lit = true;
            }
        }
    }

    fn burn(&mut self, dt: f32, around: &Around) {
        // Which spots are lit, by squares as wide as touching.
        let wide = TOUCHES * self.gas.cell;
        let square = |p: Pt| ((p.x / wide).floor() as i32, (p.y / wide).floor() as i32);
        let mut lit: HashMap<(i32, i32), Vec<Pt>> = HashMap::new();
        let mut fires = Vec::new();
        for s in self
            .burning
            .values()
            .flat_map(|b| &b.spots)
            .filter(|s| s.is_lit)
        {
            lit.entry(square(s.at)).or_default().push(s.at);
        }
        let is_near = |p: Pt| {
            let (x, y) = square(p);
            let squares = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, y + j)));
            squares
                .filter_map(|at| lit.get(&at))
                .flatten()
                .any(|q| q.dist(p) < wide)
        };
        let (seed, time, strong) = (self.seed, self.time, self.is_strong);
        let mut steams = Vec::new();
        for (id, b) in self.burning.iter_mut().filter(|(_, b)| b.is_here) {
            let began = b.spots.iter().any(|s| s.left < 1.0);
            for (i, s) in b.spots.iter_mut().enumerate() {
                let own = hash(seed ^ id.0 << 20 ^ i as u64) as f32;
                let [_, _, heat, dust] = self.gas.at(s.at);
                let is_under = around.water.is_some_and(|y| s.at.y > y);
                let wets = around.rain as f32 * RAINS * (0.4 + 1.2 * own)
                    + dust * DUSTS
                    + f32::from(u8::from(around.stops)) * 1.5
                    + f32::from(u8::from(is_under)) * 5.0;
                s.wet = (s.wet + (wets - DRIES) * dt).clamp(0.0, 1.5);
                if s.wet > OUT {
                    if s.is_lit {
                        steams.push(s.at);
                    }
                    (s.is_lit, s.heat, s.since) = (false, 0.0, 0.0);
                } else if s.is_lit {
                    s.since += dt;
                    s.left -= dt / (BURNS * (0.6 + 0.8 * own));
                    if s.left <= 0.0 {
                        (s.left, s.is_lit) = (0.0, false);
                    } else {
                        fires.push((s.at, s.since, s.left, own));
                    }
                } else if s.left > 0.0 {
                    let is_near = is_near(s.at);
                    // Flames lick up what already burns below.
                    let licked = if began { heat * 0.5 } else { 0.0 };
                    let more = if is_near { 1.0 } else { licked };
                    let takes = CATCHES * (0.5 + own);
                    s.heat += (more * strong / takes - 0.3) * dt;
                    s.heat = s.heat.max(0.0);
                    s.is_lit = s.heat >= 1.0;
                }
            }
        }
        for at in steams {
            self.gas.around(at, 2.5, |c, near, _| c[3] += 0.25 * near);
        }
        // Many near each other don't add up: it's as hot as it gets.
        for (at, since, left, own) in fires {
            let comes = (since * 2.0).min(1.0) * (left * 5.0).min(1.0);
            let beat = time * (5.0 + 6.0 * f64::from(own)) + f64::from(own) * 50.0;
            // Tongues of flame wander along what burns, with little between them.
            let (x, y) = (at.x / self.gas.cell, at.y / self.gas.cell);
            let along = (x * 0.21 + time * 2.3).sin() + (x * 0.093 - time * 1.4 + y * 0.17).sin();
            let along = along
                + (y * 0.24 - time * 3.1).sin() * 0.7
                + (beat.sin() + (beat * 1.9).cos()) * 0.35;
            let flickers = (0.66 + 0.3 * along as f32).clamp(0.2, 1.2);
            let hot = 1.3 * comes * flickers * (0.8 + 0.2 * strong);
            let rolls = (hash(seed ^ (time * 12.0) as u64 ^ (own * 1e6) as u64) - 0.5) as f32;
            let k = self.gas.scale();
            self.gas.around(at, 1.9, |c, near, _| {
                let to = hot * (near * 1.6).min(1.0);
                c[2] = c[2].max(c[2] + (to - c[2]) * (dt * 22.0).min(1.0));
                c[0] += rolls * 260.0 * k * near * dt;
            });
            if self.sparks.len() < SPARKS && self.random() < dt * 0.2 {
                self.sparks.push((at, at, 1.0));
            }
        }
    }

    fn fly(&mut self, dt: f32) {
        let mut sparks = std::mem::take(&mut self.sparks);
        for (at, from, light) in &mut sparks {
            let [u, v, ..] = self.gas.at(*at);
            let sways = f64::from(self.random() - 0.5) * 40.0;
            let k = f64::from(self.gas.scale());
            // They rise a little by themselves.
            let by = pt(f64::from(u) + sways * k, f64::from(v) - 14.0 * k);
            *from = *at;
            *at = *at + by * (self.gas.cell * f64::from(dt));
            *light -= dt * (0.5 + 0.7 * self.random());
        }
        let all = Bounds::of(Pt::default(), self.size);
        sparks.retain(|(at, _, light)| *light > 0.0 && all.contains(&Bounds::of(*at, *at)));
        self.sparks = sparks;
    }

    pub fn sparks(&self) -> impl Iterator<Item = Spark> {
        self.sparks.iter().map(|(at, from, light)| Spark {
            at: *at,
            from: *from,
            light: f64::from(*light),
        })
    }

    /// The picture of the flames and dust, and the light around them: each its size, and its
    /// pixels from the left top, whose colors are added to what's behind them as far as their
    /// alpha lets that through. One pixel is [`Self::cell`] pixels of the canvas.
    pub fn pictures(&self) -> Pictures {
        self.gas.pictures()
    }

    /// The side of a pixel of the flames, and of the glow, pixels of the canvas.
    pub fn cells(&self) -> [f64; 2] {
        self.gas.cells()
    }
}

/// Two pictures, each its size and its pixels: the gas, and the light around it.
pub type Pictures = [([usize; 2], Vec<[u8; 4]>); 2];

/// How long a jet's gas stays after nothing blows any more, seconds.
const LINGERS: f64 = 3.0;

/// The gas that rockets throw out under them: the extinguisher's dust.
#[derive(Debug, Clone)]
pub struct Jet {
    gas: Gas,
    size: Pt,
    count: u64,
    time: f64,
    idle: f64,
}

impl Jet {
    pub fn new(size: Pt) -> Self {
        Self {
            gas: Gas::new(size),
            size,
            count: 0,
            time: 0.0,
            idle: 0.0,
        }
    }

    /// Lets time pass, with gas going from the first place of each of `tails` to the second.
    pub fn advance(&mut self, dt: f64, size: Pt, tails: &[[Pt; 2]]) {
        if size != self.size {
            self.gas = Gas::new(size);
            self.size = size;
        }
        let dt = dt.clamp(0.0, STEP);
        self.time += dt;
        self.idle = if tails.is_empty() {
            self.idle + dt
        } else {
            0.0
        };
        for [from, to] in tails {
            let count = &mut self.count;
            self.gas.spray(*to, *from - *to, dt as f32, || {
                *count += 1;
                hash(count.wrapping_mul(0x9e37)) as f32
            });
        }
        self.gas.step(dt as f32, 0.0, self.time, SMALL);
    }

    /// Whether the last of it is gone.
    pub fn is_over(&self) -> bool {
        self.idle >= LINGERS
    }

    pub fn pictures(&self) -> Pictures {
        self.gas.pictures()
    }

    pub fn cells(&self) -> [f64; 2] {
        self.gas.cells()
    }
}

/// The color of something as hot as this: dark red, orange, yellow, nearly white.
fn shine(heat: f32) -> [f32; 3] {
    let t = ((heat - 0.07) * 1.2).max(0.0);
    let rises = |from: f32, to: f32| {
        let v = ((t - from) / (to - from)).clamp(0.0, 1.0);
        v * v * (3.0 - 2.0 * v)
    };
    [
        rises(0.0, 0.42),
        0.86 * rises(0.02, 0.95),
        0.7 * rises(0.3, 1.35),
    ]
}

fn softened(from: &[[f32; 3]], w: usize, h: usize) -> Vec<[f32; 3]> {
    let at = |x: isize, y: isize| {
        let x = x.clamp(0, w as isize - 1) as usize;
        from[y.clamp(0, h as isize - 1) as usize * w + x]
    };
    let mut to = Vec::with_capacity(from.len());
    for y in 0..h as isize {
        for x in 0..w as isize {
            let mut sum = [0.0; 3];
            for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))) {
                for (sum, v) in sum.iter_mut().zip(at(x + i, y + j)) {
                    *sum += v / 9.0;
                }
            }
            to.push(sum);
        }
    }
    to
}

fn length(ends: &[Pt]) -> f64 {
    ends[0].dist(ends[1])
}

/// Spreads the spots evenly over an object's lines, the same way each time.
fn settle(spots: &mut [Spot], thing: &Thing) {
    // Those within come after those on the lines: half as many.
    let many = if thing.is_full {
        spots.len() - spots.len() / 3
    } else {
        spots.len()
    };
    let (on, within) = spots.split_at_mut(many);
    let long: f64 = thing
        .lines
        .iter()
        .flat_map(|l| l.windows(2))
        .map(length)
        .sum();
    let apart = long / many as f64;
    let mut on = on.iter_mut();
    let mut next = apart / 2.0;
    let mut gone = 0.0;
    let mut last = thing
        .lines
        .iter()
        .flatten()
        .next()
        .copied()
        .unwrap_or_default();
    for ends in thing.lines.iter().flat_map(|l| l.windows(2)) {
        let along = length(ends);
        while next <= gone + along && along > 0.0 {
            let Some(spot) = on.next() else {
                break;
            };
            spot.at = ends[0].lerp(ends[1], (next - gone) / along);
            next += apart;
        }
        gone += along;
        last = ends[1];
    }
    for spot in on {
        spot.at = last;
    }
    if let [corners, ..] = thing.lines.as_slice()
        && let [a, b, _, d, ..] = corners.as_slice()
    {
        for (i, spot) in within.iter_mut().enumerate() {
            let (u, v) = (hash(i as u64), hash(i as u64 ^ 0xabcd));
            spot.at = *a + (*b - *a) * u + (*d - *a) * v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Pt = Pt { x: 160.0, y: 100.0 };

    fn square(id: u64, x: f64) -> Thing {
        let [a, b, c, d] = Bounds::of(pt(x, 70.0), pt(x + 25.0, 95.0)).corners();
        Thing {
            id: ObjectId(id),
            lines: vec![vec![a, b, c, d, a]],
            is_full: false,
        }
    }

    /// Two that touch and one apart.
    fn things() -> [Thing; 3] {
        [square(1, 20.0), square(2, 46.0), square(3, 110.0)]
    }

    fn burn(fire: &mut Fire, seconds: f64, around: &Around) {
        for _ in 0..(seconds / STEP) as usize {
            fire.advance(STEP, SIZE, &things(), around);
        }
    }

    fn left(fire: &Fire, id: u64) -> f64 {
        fire.burned(ObjectId(id)).map_or(1.0, |b| b.whole().part)
    }

    #[test]
    fn it_spreads_to_what_touches_and_no_further_and_then_all_comes_back() {
        let mut fire = Fire::new(SIZE, ObjectId(1), 7, 1.0);
        assert!(fire.is_burning() && left(&fire, 1) == 1.0);
        burn(&mut fire, 9.0, &Around::default());
        assert!(left(&fire, 1) < 0.9 && left(&fire, 2) < 1.0);
        assert_eq!(left(&fire, 3), 1.0);
        let hot = fire.gas.air.iter().map(|c| c[2]).fold(0.0, f32::max);
        assert!((0.5..2.0).contains(&hot), "{hot}");
        assert!(fire.gas.air.iter().flatten().all(|v| v.is_finite()));
        let mut seconds = 9;
        while fire.is_burning() && seconds < 90 {
            burn(&mut fire, 1.0, &Around::default());
            seconds += 1;
        }
        assert!(seconds < 90 && left(&fire, 1) < 0.1 && left(&fire, 2) < 0.1);
        burn(&mut fire, REMAINS + RETURNS + 0.5, &Around::default());
        assert!(fire.is_over());
        assert_eq!((left(&fire, 1), left(&fire, 2)), (1.0, 1.0));
    }

    #[test]
    fn it_is_black_before_it_falls_apart() {
        let mut fire = Fire::new(SIZE, ObjectId(1), 7, 1.0);
        let mut was_black = false;
        // All is back at the end.
        let mut least = 1.0_f64;
        for _ in 0..60 {
            burn(&mut fire, 0.5, &Around::default());
            let Some(b) = fire.burned(ObjectId(1)) else {
                continue;
            };
            least = least.min(b.whole().there);
            for left in b.spots.iter().map(|s| b.left(s)) {
                assert!(left.there >= left.part - 0.56 && left.there <= 1.0);
                was_black |= left.part < 0.6 && left.there == 1.0;
            }
        }
        assert!(was_black);
        assert!(least < 0.1);
    }

    #[test]
    fn dust_and_rain_and_water_put_it_out() {
        let lit = {
            let mut fire = Fire::new(SIZE, ObjectId(1), 7, 1.0);
            burn(&mut fire, 3.0, &Around::default());
            assert!(fire.is_burning());
            fire
        };
        let rain = Around {
            rain: 1.0,
            ..Around::default()
        };
        let water = Around {
            water: Some(0.0),
            ..Around::default()
        };
        for (around, within) in [(rain, 7.0), (water, 0.5)] {
            let mut fire = lit.clone();
            burn(&mut fire, within, &around);
            assert!(!fire.is_burning(), "{around:?}");
            // Some of it is still there.
            assert!(left(&fire, 1) > 0.1);
        }
        let mut fire = lit;
        // To and fro over it: most take some ten seconds, and none of many took fifteen.
        for i in 0..600 {
            let (x, y) = (f64::from(i % 26) * 2.0, f64::from(i / 26 % 3) * 12.0);
            let sprayed = Some(pt(20.0 + x, 70.0 + y));
            let around = Around {
                sprayed,
                nozzle: pt(6.0, 3.0),
                ..Around::default()
            };
            fire.advance(STEP, SIZE, &things(), &around);
        }
        assert!(!fire.is_burning());
    }

    #[test]
    fn the_same_fire_burns_the_same_way_each_time() {
        let [one, other] = [(); 2].map(|()| {
            let mut fire = Fire::new(SIZE, ObjectId(1), 7, 1.0);
            burn(&mut fire, 6.0, &Around::default());
            // Both burn: the order in which they do counts.
            assert!(left(&fire, 1) < 1.0 && left(&fire, 2) < 1.0);
            fire
        });
        assert_eq!(one.gas.air, other.gas.air);
    }

    #[test]
    fn what_is_taken_away_stops_burning_and_odd_things_do_no_harm() {
        let mut fire = Fire::new(SIZE, ObjectId(1), 7, 1.0);
        burn(&mut fire, 2.0, &Around::default());
        fire.advance(STEP, SIZE, &[], &Around::default());
        assert!(!fire.is_burning());
        let mut none = Fire::new(Pt::default(), ObjectId(1), 7, 1.0);
        let odd = Thing {
            id: ObjectId(1),
            lines: vec![vec![], vec![pt(1e12, f64::NAN)], vec![pt(-1e9, 0.0); 2]],
            is_full: true,
        };
        for _ in 0..20 {
            none.advance(
                STEP,
                pt(3.0, 1.0),
                std::slice::from_ref(&odd),
                &Around::default(),
            );
        }
        assert!(
            none.pictures()
                .iter()
                .all(|(size, p)| size[0] * size[1] == p.len())
        );
    }
}
