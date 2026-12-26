//! The tsunami's water, worked out rather than drawn, so that it breaks and splashes as water does.
//!
//! Thousands of parcels carry their speed along, and on a grid it's evened out until no water is
//! squeezed or lost (a "FLIP" fluid).
//!
//! Lengths are parts of the canvas's height, from its left bottom corner, and here y is up.

use crate::hand::hash;
use crate::sweep::{hills, noise, puffs, smooth};

/// Cells of the grid in all, for as many as a PC works out sixty times a second, and the
/// finest there are to the canvas's height.
const CELLS: f32 = 11_500.0;
const FINEST: f32 = 60.0;
/// How far the water goes beyond the canvas, at its left and right, and above it.
const BEFORE: f32 = 0.35;
const BEYOND: f32 = 0.35;
const ABOVE: f32 = 0.45;
/// The longest step, seconds: more would have it leap over cells. A PC that's slower than that
/// shows it slower.
const STEP: f32 = 1.0 / 30.0;

/// How fast it falls, canvas heights a second squared. Slow, as something far larger does.
const FALLS: f32 = 0.85;
/// How much faster while it runs off: nobody waits for that.
const HURRIES: f32 = 2.2;
/// How deep the sea that comes in is, how fast, and how much faster at its top: so it breaks.
const DEEP: f32 = 0.66;
const FLOWS: f32 = 1.15;
const LEANS: f32 = 0.85;
/// How long it goes on once the front is across, and takes to run off, seconds.
const STAYS: f32 = 2.2;
const DRAINS: f32 = 5.0;
/// The water that runs ahead of the wave: how deep, and for how long, seconds. The wave
/// breaks over it.
const SHALLOW: f32 = 0.045;
const AHEAD: f32 = 0.9;

/// How hard it's stirred, canvas heights a second squared, and how much more where it's white.
const STIRS: f32 = 1.5;
const BOILS: f32 = 4.0;

/// How often the grid is evened out in a step, and how much each time.
const EVENS: usize = 28;
const EAGER: f32 = 1.88;
/// How much of its own speed a parcel keeps, the rest being the grid's.
const LIVELY: f32 = 0.96;
/// How much water thicker than at first pushes itself apart.
const SPREADS: f32 = 1.0;
/// Half the distance that parcels keep, of a cell.
const RADIUS: f32 = 0.27;
const PARCELS: usize = 40_000;

/// Cells of the finer grid that the surface is found on, to each of the coarse one's.
const FINER: f32 = 2.0;
/// Pixels of the picture in all.
const PIXELS: f32 = 125_000.0;
/// Bits of foam, spray and bubbles.
const FOAM: usize = 14_000;
/// The most threads that paint at once.
const HANDS: usize = 4;

#[derive(Debug, Clone, Copy)]
struct Parcel {
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    /// How light its water is, which shows the currents.
    tone: f32,
    /// How white with air, from 0 to 1.
    air: f32,
    /// Where it was in the sea it came from: what's drawn on the water goes along with it.
    from: [f32; 2],
}

#[derive(Debug, Clone, Copy)]
struct Fleck {
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    /// Seconds.
    left: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct Water {
    wide: f32,
    deep: f32,
    seed: u64,
    time: f32,
    count: u64,
    /// A cell's side, and how many there are across and up.
    cell: f32,
    nx: usize,
    ny: usize,
    /// Speeds through the cells' left and lower sides.
    u: Vec<f32>,
    v: Vec<f32>,
    /// How many parcels' worth of water is in each cell.
    fill: Vec<f32>,
    is_wet: Vec<bool>,
    /// How white the water is in each cell.
    air: Vec<f32>,
    parcels: Vec<Parcel>,
    flecks: Vec<Fleck>,
}

fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}

fn step(from: f32, to: f32, v: f32) -> f32 {
    smooth(from.into(), to.into(), v.into()) as f32
}

impl Water {
    pub(crate) fn new(wide: f64, seed: u64, strength: f64) -> Self {
        let wide = wide as f32;
        let (across, up) = (wide + BEFORE + BEYOND, 1.0 + ABOVE);
        let cell = (across * up / CELLS).sqrt().max(1.0 / FINEST);
        let (nx, ny) = (
            (across / cell).ceil() as usize + 2,
            (up / cell).ceil() as usize + 2,
        );
        let all = nx * ny;
        Self {
            wide,
            deep: DEEP * (strength as f32).powf(0.4),
            seed,
            time: 0.0,
            count: 0,
            cell,
            nx,
            ny,
            u: vec![0.0; all],
            v: vec![0.0; all],
            fill: vec![0.0; all],
            is_wet: vec![false; all],
            air: vec![0.0; all],
            parcels: Vec::new(),
            flecks: Vec::new(),
        }
    }

    /// How long water comes in, seconds.
    fn comes(&self) -> f32 {
        AHEAD + (self.wide + BEFORE) / FLOWS + STAYS
    }

    /// How long all of it takes.
    pub(crate) fn lasts(&self) -> f64 {
        f64::from(self.comes() + DRAINS)
    }

    fn chance(&mut self) -> f32 {
        self.count += 1;
        hash(self.seed ^ self.count.wrapping_mul(0x0001_0000_01b3)) as f32
    }

    pub(crate) fn advance(&mut self, dt: f64) {
        let dt = (dt as f32).min(STEP);
        // Nothing happens in no time, and it's divided by.
        if dt > 1e-4 {
            self.go(dt);
        }
    }

    fn go(&mut self, dt: f32) {
        self.time += dt;
        self.pour();
        let (right, top) = (
            (self.nx - 1) as f32 * self.cell,
            (self.ny - 1) as f32 * self.cell,
        );
        let low = self.cell * 1.01;
        let falls = self.falls();
        for p in &mut self.parcels {
            p.v -= falls * dt;
            p.x += p.u * dt;
            p.y += p.v * dt;
        }
        self.part();
        for p in &mut self.parcels {
            if p.y < low {
                p.y = low;
                p.v = p.v.max(0.0);
            }
        }
        let left = if self.is_coming() { self.cell } else { 0.0 };
        self.parcels
            .retain(|p| p.x < right && p.x > left && p.y < top);
        self.gather();
        let (u, v) = (self.u.clone(), self.v.clone());
        self.stir(dt);
        self.even_out();
        self.hand_back(&u, &v, dt);
        self.froth(dt);
    }

    fn is_coming(&self) -> bool {
        self.time < self.comes()
    }

    /// How high it stands where it comes in, and how fast it does at a height.
    fn source(&self) -> f32 {
        let t = self.time - AHEAD;
        let swell = 1.0 + 0.22 * (t * 2.6 + 0.6).sin() + 0.08 * (t * 4.7).sin();
        let ends = step(0.0, 1.2, self.comes() - self.time).max(0.1);
        SHALLOW.max(self.deep * swell * step(-0.25, 0.3, t) * ends)
    }

    fn falls(&self) -> f32 {
        let runs_off = step(0.0, 1.5, self.time - self.comes());
        FALLS * mix(1.0, HURRIES, runs_off)
    }

    fn pours(&self, up: f32) -> f32 {
        let surge = 1.0 + 0.14 * (self.time * 2.9).sin();
        surge * (FLOWS + LEANS * (up / self.deep).powi(2).min(1.4))
    }

    /// Lets the sea in at the left.
    fn pour(&mut self) {
        if !self.is_coming() || self.parcels.len() > PARCELS {
            return;
        }
        let (cell, high) = (self.cell, self.source());
        // As many columns as the fastest crosses in a step.
        let columns = 6;
        let mut many = vec![0u8; self.ny * columns];
        for p in &self.parcels {
            let (i, j) = ((p.x / cell) as usize, (p.y / cell) as usize);
            if (1..=columns).contains(&i) && j < self.ny {
                let many = &mut many[(i - 1) * self.ny + j];
                *many = many.saturating_add(1);
            }
        }
        for (n, many) in many.into_iter().enumerate() {
            let (i, j) = (n / self.ny + 1, n % self.ny);
            let up = (j as f32 - 1.0) * cell;
            if j == 0 || j + 1 >= self.ny || up > high {
                continue;
            }
            for _ in many..4 {
                let (a, b) = (self.chance(), self.chance());
                let y = up + b * cell;
                let from = [a * cell - self.time * FLOWS, y];
                let tone = hills(f64::from(from[0]) * 4.0, f64::from(y) * 7.0, 3) as f32;
                self.parcels.push(Parcel {
                    x: (i as f32 + a) * cell,
                    y: y + cell,
                    u: self.pours(up),
                    v: 0.0,
                    tone,
                    air: 0.0,
                    from,
                });
            }
        }
    }

    /// Pushes apart parcels that are too close, so that they don't clump.
    fn part(&mut self) {
        let least = 2.0 * RADIUS * self.cell;
        let size = least * 1.05;
        let (nx, ny) = (
            (self.nx as f32 * self.cell / size) as usize + 2,
            (self.ny as f32 * self.cell / size) as usize + 2,
        );
        let at = |p: &Parcel| {
            let (i, j) = (
                (p.x / size).max(0.0) as usize,
                (p.y / size).max(0.0) as usize,
            );
            i.min(nx - 1) * ny + j.min(ny - 1)
        };
        // Which parcels are in each cell, one cell after the other.
        let mut first = vec![0u32; nx * ny + 1];
        for p in &self.parcels {
            first[at(p)] += 1;
        }
        let mut sum = 0;
        for n in &mut first {
            sum += *n;
            *n = sum;
        }
        let mut order = vec![0u32; self.parcels.len()];
        for (i, p) in self.parcels.iter().enumerate() {
            let n = &mut first[at(p)];
            *n -= 1;
            order[*n as usize] = i as u32;
        }
        for i in 0..self.parcels.len() {
            let p = self.parcels[i];
            let (cx, cy) = (
                (p.x / size).max(0.0) as usize,
                (p.y / size).max(0.0) as usize,
            );
            for x in cx.saturating_sub(1)..(cx + 2).min(nx) {
                let row = x * ny;
                let from = first[row + cy.saturating_sub(1).min(ny - 1)] as usize;
                let to = first[row + (cy + 2).min(ny)] as usize;
                for &k in &order[from..to] {
                    let k = k as usize;
                    if k <= i {
                        continue;
                    }
                    let (a, b) = (self.parcels[i], self.parcels[k]);
                    let (dx, dy) = (b.x - a.x, b.y - a.y);
                    let far = dx * dx + dy * dy;
                    if far >= least * least || far == 0.0 {
                        continue;
                    }
                    let far = far.sqrt();
                    let push = 0.5 * (least - far) / far;
                    let (dx, dy) = (dx * push, dy * push);
                    self.parcels[i].x -= dx;
                    self.parcels[i].y -= dy;
                    self.parcels[k].x += dx;
                    self.parcels[k].y += dy;
                }
            }
        }
    }

    /// The four grid points around, by how much each counts. `dx` and `dy` are where they are
    /// in their cells.
    fn around(&self, x: f32, y: f32, dx: f32, dy: f32) -> ([usize; 4], [f32; 4]) {
        let (x, y) = ((x / self.cell - dx).max(0.0), (y / self.cell - dy).max(0.0));
        let (i, j) = ((x as usize).min(self.nx - 2), (y as usize).min(self.ny - 2));
        let (tx, ty) = ((x - i as f32).min(1.0), (y - j as f32).min(1.0));
        let n = i * self.ny + j;
        (
            [n, n + self.ny, n + self.ny + 1, n + 1],
            [
                (1.0 - tx) * (1.0 - ty),
                tx * (1.0 - ty),
                tx * ty,
                (1.0 - tx) * ty,
            ],
        )
    }

    /// The parcels' speeds and how many there are, onto the grid.
    fn gather(&mut self) {
        let all = self.nx * self.ny;
        let (mut u, mut v) = (vec![0.0f32; all], vec![0.0f32; all]);
        let (mut nu, mut nv) = (vec![0.0f32; all], vec![0.0f32; all]);
        self.fill.fill(0.0);
        self.is_wet.fill(false);
        self.air.fill(0.0);
        for p in &self.parcels {
            let (at, much) = self.around(p.x, p.y, 0.0, 0.5);
            for (n, w) in at.into_iter().zip(much) {
                u[n] += w * p.u;
                nu[n] += w;
            }
            let (at, much) = self.around(p.x, p.y, 0.5, 0.0);
            for (n, w) in at.into_iter().zip(much) {
                v[n] += w * p.v;
                nv[n] += w;
            }
            let (at, much) = self.around(p.x, p.y, 0.5, 0.5);
            for (n, w) in at.into_iter().zip(much) {
                self.fill[n] += w;
            }
            let (i, j) = ((p.x / self.cell) as usize, (p.y / self.cell) as usize);
            let n = i.min(self.nx - 1) * self.ny + j.min(self.ny - 1);
            self.is_wet[n] = true;
            self.air[n] = self.air[n].max(p.air);
        }
        for (speed, much) in u.iter_mut().zip(&nu).chain(v.iter_mut().zip(&nv)) {
            if *much > 0.0 {
                *speed /= much;
            }
        }
        (self.u, self.v) = (u, v);
        let (is_coming, high) = (self.is_coming(), self.source());
        for j in 0..self.ny {
            let up = (j as f32 - 0.5) * self.cell;
            if is_coming {
                self.u[self.ny + j] = if up < high { self.pours(up) } else { 0.0 };
            }
        }
        for i in 0..self.nx {
            // The ground: nothing goes through, and it holds the water back a little.
            self.v[i * self.ny + 1] = 0.0;
            self.u[i * self.ny + 1] *= 0.985;
        }
    }

    /// Whirls and gusts that are too small to come about by themselves on so coarse a grid.
    fn stir(&mut self, dt: f32) {
        let t = f64::from(self.time);
        // It calms down as it runs off.
        let dt = dt * step(1.0, -0.5, self.time - self.comes());
        for i in 2..self.nx - 1 {
            for j in 2..self.ny - 1 {
                let n = i * self.ny + j;
                if !self.is_wet[n] {
                    continue;
                }
                let (x, y) = (
                    f64::from(i as f32 * self.cell),
                    f64::from(j as f32 * self.cell),
                );
                let x = x - t * f64::from(FLOWS) * 0.8;
                let much = (STIRS + BOILS * self.air[n]) * dt;
                let large = noise(x * 5.0, y * 5.0 + t * 0.8) - 0.5;
                let small = noise(x * 15.0 + 7.3, y * 15.0 - t * 1.7) - 0.5;
                let other = noise(x * 11.0 - 3.1, y * 11.0 + t * 1.3) - 0.5;
                self.v[n] += much * (large + 0.8 * small) as f32;
                self.u[n] += much * other as f32;
            }
        }
    }

    /// Has as much water go into each cell as comes out.
    fn even_out(&mut self) {
        let ny = self.ny;
        let first = if self.is_coming() { 1 } else { 0 };
        let wet: Vec<usize> = (0..self.nx - 1)
            .flat_map(|i| (1..ny - 1).map(move |j| i * ny + j))
            .filter(|n| self.is_wet[*n])
            .collect();
        for _ in 0..EVENS {
            for &n in &wet {
                let (i, j) = (n / ny, n % ny);
                // What comes in at the left is given, and so is the ground.
                let is_left = i != first || first == 0;
                let is_low = j != 1;
                let sides = 2.0 + f32::from(u8::from(is_left)) + f32::from(u8::from(is_low));
                let mut out = self.u[n + ny] - self.u[n] + self.v[n + 1] - self.v[n];
                let more = self.fill[n] - 4.0;
                if more > 0.0 {
                    out -= SPREADS * more * 0.25 * self.cell * FAST;
                }
                let push = -out / sides * EAGER;
                if is_left {
                    self.u[n] -= push;
                }
                self.u[n + ny] += push;
                if is_low {
                    self.v[n] -= push;
                }
                self.v[n + 1] += push;
            }
        }
    }

    /// The speed at a place, from the grid's water alone.
    fn speed(&self, u: &[f32], v: &[f32], x: f32, y: f32) -> (f32, f32) {
        let of = |field: &[f32], (at, much): ([usize; 4], [f32; 4]), back: usize| {
            let (mut sum, mut all) = (0.0, 0.0);
            for (n, w) in at.into_iter().zip(much) {
                // A side counts if there's water at either side of it.
                if self.is_wet[n] || n >= back && self.is_wet[n - back] {
                    sum += w * field[n];
                    all += w;
                }
            }
            if all > 0.0 { sum / all } else { 0.0 }
        };
        (
            of(u, self.around(x, y, 0.0, 0.5), self.ny),
            of(v, self.around(x, y, 0.5, 0.0), 1),
        )
    }

    /// How much water there is, about 4 where it's full.
    fn fill_at(&self, x: f32, y: f32) -> f32 {
        let (at, much) = self.around(x, y, 0.5, 0.5);
        at.iter().zip(much).map(|(n, w)| self.fill[*n] * w).sum()
    }

    fn hand_back(&mut self, u: &[f32], v: &[f32], dt: f32) {
        let mut parcels = std::mem::take(&mut self.parcels);
        let mut born = Vec::new();
        let is_room = self.flecks.len() < FOAM;
        for (k, p) in parcels.iter_mut().enumerate() {
            let (was, now) = (
                self.speed(u, v, p.x, p.y),
                self.speed(&self.u, &self.v, p.x, p.y),
            );
            let kept = (p.u + now.0 - was.0, p.v + now.1 - was.1);
            let old = (p.u, p.v);
            (p.u, p.v) = (
                mix(now.0, kept.0, LIVELY).clamp(-4.0, 4.0),
                mix(now.1, kept.1, LIVELY).clamp(-4.0, 4.0),
            );
            // Air is beaten into it where it falls over its own front, and where it's torn.
            let fast = p.u.hypot(p.v);
            let ahead = 2.5 * self.cell / fast.max(0.01);
            let open = step(2.2, 0.4, self.fill_at(p.x + p.u * ahead, p.y + p.v * ahead));
            let hit = (p.u - old.0).hypot(p.v - old.1) / dt;
            let torn = step(0.35, 1.1, (p.u - now.0).hypot(p.v - now.1));
            let much = open * step(0.7, 1.5, fast) + 0.8 * torn + 0.6 * step(10.0, 35.0, hit);
            p.air = (p.air + much * dt * 9.0).min(1.0) * (1.0 - dt * 0.3);
            // And it spreads.
            let (at, w) = self.around(p.x, p.y, 0.5, 0.5);
            let white: f32 = at.iter().zip(w).map(|(n, w)| self.air[*n] * w).sum();
            p.air += (0.93 * white - p.air).max(0.0) * 6.0 * dt;
            let many = open * step(0.8, 1.7, fast) * 1.5 + torn;
            let luck = hash(self.seed ^ ((k as u64) << 32 | u64::from(self.time.to_bits()))) as f32;
            if is_room && luck < many * dt * 14.0 {
                born.push((*p, luck));
            }
        }
        self.parcels = parcels;
        for (p, _) in born {
            for _ in 0..3 {
                let [a, b, c, d] = std::array::from_fn(|_| self.chance() - 0.5);
                self.flecks.push(Fleck {
                    x: p.x + a * self.cell * 1.6,
                    y: p.y + b * self.cell * 1.6,
                    u: p.u * (1.0 + 0.35 * c) + 0.3 * d,
                    // Some of it is thrown high.
                    v: p.v.max(0.0) + 1.0 * (c + 0.5).powi(3) + 0.3 * d,
                    left: 0.5 + 2.0 * (b + 0.5),
                });
            }
        }
        self.flecks.truncate(FOAM);
    }

    /// Foam goes along on the water, bubbles rise in it, and spray flies.
    fn froth(&mut self, dt: f32) {
        let mut flecks = std::mem::take(&mut self.flecks);
        let end = (self.nx - 1) as f32 * self.cell;
        let falls = self.falls();
        for f in &mut flecks {
            let fill = self.fill_at(f.x, f.y);
            if fill < 0.7 {
                f.v -= falls * dt;
                // The air holds fine spray back.
                let slows = 1.0 - 0.9 * dt;
                (f.u, f.v) = (f.u * slows, f.v * slows);
                f.left -= dt * 0.8;
            } else {
                (f.u, f.v) = self.speed(&self.u, &self.v, f.x, f.y);
                f.v += 0.16 * step(1.5, 4.0, fill);
                f.left -= dt;
            }
            f.x += f.u * dt;
            f.y = (f.y + f.v * dt).max(self.cell);
        }
        flecks.retain(|f| f.left > 0.0 && f.x > 0.0 && f.x < end);
        self.flecks = flecks;
    }

    /// The water's speed at a place, y down, and how much of it is there, from 0 to 1.
    pub(crate) fn flow(&self, x: f64, y: f64) -> ([f64; 2], f64) {
        let (x, y) = (x as f32 + BEFORE + self.cell, 1.0 - y as f32 + self.cell);
        let ends = (self.nx as f32 * self.cell, self.ny as f32 * self.cell);
        if x < 0.0 || y < 0.0 || x >= ends.0 || y >= ends.1 {
            return ([0.0; 2], 0.0);
        }
        let fill = self.fill_at(x, y);
        let (u, v) = self.speed(&self.u, &self.v, x, y);
        ([u.into(), (-v).into()], step(0.6, 2.4, fill).into())
    }

    /// How large a picture of it is.
    pub(crate) fn size(&self) -> [usize; 2] {
        let pixel = (self.wide / PIXELS).sqrt();
        [
            (self.wide / pixel).ceil() as usize,
            (1.0 / pixel).ceil() as usize,
        ]
    }

    pub(crate) fn paint(&self, shown: f64, pixels: &mut [[u8; 4]]) {
        let [wide, high] = self.size();
        let body = Body::of(self);
        let foam = self.foam([wide, high]);
        let mut mist: Vec<f32> = foam.iter().map(|f| f.min(1.5)).collect();
        for _ in 0..2 {
            blur(&mut mist, high, wide, high / 70);
        }
        let shown = shown as f32;
        let (sx, sy) = (self.wide / wide as f32, 1.0 / high as f32);
        let paint = |first: usize, part: &mut [[u8; 4]]| {
            for (i, pixel) in part.iter_mut().enumerate() {
                let (px, py) = (i % wide, first + i / wide);
                let x = (px as f32 + 0.5) * sx + BEFORE + self.cell;
                let y = 1.0 - (py as f32 + 0.5) * sy + self.cell;
                let (color, hides) = body.color(x, y, foam[py * wide + px], mist[py * wide + px]);
                let hides = hides * shown;
                if hides > 0.004 {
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

    /// How much foam and spray is on each pixel.
    fn foam(&self, [wide, high]: [usize; 2]) -> Vec<f32> {
        let mut foam = vec![0.0f32; wide * high];
        let k = high as f32;
        for f in &self.flecks {
            let x = (f.x - BEFORE - self.cell) * k - 0.5;
            let y = (1.0 - f.y + self.cell) * k - 0.5;
            if x < 0.0 || y < 0.0 {
                continue;
            }
            let (i, j) = (x as usize, y as usize);
            if i + 1 >= wide || j + 1 >= high {
                continue;
            }
            let (tx, ty) = (x - i as f32, y - j as f32);
            let much = f.left.min(1.0);
            let n = j * wide + i;
            foam[n] += much * (1.0 - tx) * (1.0 - ty);
            foam[n + 1] += much * tx * (1.0 - ty);
            foam[n + wide] += much * (1.0 - tx) * ty;
            foam[n + wide + 1] += much * tx * ty;
        }
        foam
    }
}

/// How much too full a cell may be before it empties at once, a second.
const FAST: f32 = 12.0;

/// The water as it's seen: on a finer grid, how thick it is, how light, and how deep inside.
struct Body {
    cell: f32,
    nx: usize,
    ny: usize,
    thick: Vec<f32>,
    /// How light and how white it is, and where it's from.
    looks: Vec<[f32; 4]>,
    inside: Vec<f32>,
    /// How mixed up it is, from 0 to 1.
    mixed: Vec<f32>,
}

/// How far around a parcel its water reaches, in the finer grid's cells.
const REACH: f32 = 2.6;

impl Body {
    fn of(water: &Water) -> Self {
        let cell = water.cell / FINER;
        let (nx, ny) = (
            (water.nx as f32 * FINER) as usize,
            (water.ny as f32 * FINER) as usize,
        );
        let (mut thick, mut looks) = (vec![0.0f32; nx * ny], vec![[0.0f32; 4]; nx * ny]);
        for p in &water.parcels {
            let (x, y) = (p.x / cell - 0.5, p.y / cell - 0.5);
            let its = [p.tone, p.air, p.from[0], p.from[1]];
            let from = |v: f32| (v - REACH).ceil().max(0.0) as usize;
            for i in from(x)..((x + REACH) as usize + 1).min(nx) {
                for j in from(y)..((y + REACH) as usize + 1).min(ny) {
                    let (dx, dy) = (i as f32 - x, j as f32 - y);
                    let near = 1.0 - (dx * dx + dy * dy) / (REACH * REACH);
                    if near > 0.0 {
                        let much = near * near;
                        thick[i * ny + j] += much;
                        for (sum, v) in looks[i * ny + j].iter_mut().zip(its) {
                            *sum += much * v;
                        }
                    }
                }
            }
        }
        for (looks, much) in looks.iter_mut().zip(&thick) {
            for v in looks {
                *v /= much.max(1e-6);
            }
        }
        // One parcel to each of these cells: so much is full.
        let full = std::f32::consts::PI * REACH * REACH / 3.0;
        for much in &mut thick {
            *much /= full;
        }
        // Below the ground it goes on.
        let ground = FINER as usize + 2;
        for column in thick.chunks_mut(ny) {
            let above = column[ground + 2].min(column[ground + 4]);
            for much in &mut column[..ground + 2] {
                *much = much.max(above);
            }
        }
        let mut inside: Vec<f32> = thick.iter().map(|t| (t * 1.6).min(1.0)).collect();
        let reach = (0.06 / cell) as usize;
        for _ in 0..2 {
            blur(&mut inside, nx, ny, reach);
        }
        let mut mixed = vec![0.0f32; nx * ny];
        for n in 0..(nx - 1) * ny - 1 {
            if thick[n] > 0.0 {
                let apart = [n + 1, n + ny].map(|m| {
                    let is_there = thick[m] > 0.0;
                    let [p, q] = [&looks[m], &looks[n]];
                    f32::from(u8::from(is_there)) * (p[2] - q[2]).hypot(p[3] - q[3])
                });
                mixed[n] = step(1.5, 6.0, apart[0].max(apart[1]) / cell);
            }
        }
        blur(&mut mixed, nx, ny, 2);
        Self {
            cell,
            nx,
            ny,
            thick,
            looks,
            inside,
            mixed,
        }
    }

    fn color(&self, x: f32, y: f32, foam: f32, mist: f32) -> ([f32; 3], f32) {
        const DEEP: [f32; 3] = [0.0, 0.07, 0.12];
        const MIDDLE: [f32; 3] = [0.02, 0.25, 0.33];
        const LIGHT: [f32; 3] = [0.30, 0.66, 0.66];
        const WHITE: [f32; 3] = [0.9, 0.96, 0.98];
        let (x, y) = (
            (x / self.cell - 0.5).max(0.0),
            (y / self.cell - 0.5).max(0.0),
        );
        let (i, j) = ((x as usize).min(self.nx - 2), (y as usize).min(self.ny - 2));
        let (tx, ty) = (x - i as f32, y - j as f32);
        let n = i * self.ny + j;
        let of = |f: &[f32]| {
            mix(
                mix(f[n], f[n + self.ny], tx),
                mix(f[n + 1], f[n + self.ny + 1], tx),
                ty,
            )
        };
        let thick = of(&self.thick);
        let spray = 1.0 - (-foam * 0.55 - mist * 0.9).exp();
        let is_water = step(0.3, 0.5, thick);
        let inside = of(&self.inside);
        // Pockets of air in it are full of foam.
        let outside = (spray * 0.9).max(0.85 * step(0.52, 0.8, inside));
        if is_water <= 0.0 {
            return (WHITE.map(|c| c * 0.85), outside);
        }
        // Bubbles deep in it are hardly seen.
        let spray = spray * step(1.0, 0.6, inside).max(0.12);
        let [tone, air, a, b]: [f32; 4] = std::array::from_fn(|k| {
            let at = |n: usize| self.looks[n][k];
            mix(
                mix(at(n), at(n + self.ny), tx),
                mix(at(n + 1), at(n + self.ny + 1), tx),
                ty,
            )
        });
        // Foam is torn into threads and holes, which the water draws out.
        let (a, b) = (f64::from(a), f64::from(b));
        let threads = puffs(a * 16.0, b * 16.0, 3) as f32;
        // Where it's all mixed up, nothing's left of them but light and dark.
        let threads = mix(threads, 0.95 - 0.9 * tone, of(&self.mixed));
        let hole = 1.0 - air * 1.25;
        let foamy = step(hole, hole + 0.4, 1.15 - threads) * step(0.02, 0.2, air);
        let white = (foamy * 0.95).max(spray);
        // Heaps and hollows in it.
        let lit = 0.5 + 0.5 * step(0.72, 0.3, threads + 0.35 * (inside - 0.6));
        // Light comes through where it's thin: in crests, and near the surface.
        let light = step(0.97, 0.45, inside);
        let streaks = (0.5 - threads) * 0.75 + (tone - 0.45) * 1.2;
        let depth = (0.85 * light + streaks * (0.45 + 0.45 * light)).clamp(0.0, 1.0);
        let rim = step(0.95, 0.5, thick);
        let k = depth * 2.0;
        let color = std::array::from_fn(|c| {
            let water = if k < 1.0 {
                mix(DEEP[c], MIDDLE[c], k)
            } else {
                mix(MIDDLE[c], LIGHT[c], k - 1.0)
            };
            let water = mix(mix(water, LIGHT[c], rim * 0.4), WHITE[c] * lit, white);
            mix(WHITE[c] * 0.85, water, is_water)
        });
        (color, mix(outside, 0.97, is_water))
    }
}

/// Evens a field out over this many cells each way; beyond its edges it goes on as there.
fn blur(field: &mut [f32], nx: usize, ny: usize, reach: usize) {
    let many = (2 * reach + 1) as f32;
    let mut line = vec![0.0f32; nx.max(ny)];
    for (lines, along, count, aside) in [(nx, 1, ny, ny), (ny, ny, nx, 1)] {
        for l in 0..lines {
            let start = l * aside;
            for (k, v) in line[..count].iter_mut().enumerate() {
                *v = field[start + k * along];
            }
            let at = |k: isize| line[k.clamp(0, count as isize - 1) as usize];
            let r = reach as isize;
            let mut sum: f32 = (-r..=r).map(at).sum();
            for k in 0..count {
                field[start + k * along] = sum / many;
                let k = k as isize;
                sum += at(k + r + 1) - at(k - r);
            }
        }
    }
}
