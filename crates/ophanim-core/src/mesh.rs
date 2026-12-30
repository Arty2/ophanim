//! Solids and wires in the room, and their lines as a camera sees them: without those that
//! are behind their own sides.
//!
//! Centimetres here: x to the right, y towards who looks at the wall, z up.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::form::Form;
use crate::geom::{Bounds, Pt, pt};
use crate::outline::hull;

/// A point in the room: right, towards the viewer of the wall, up.
pub(crate) type Spot = [f64; 3];

/// From where it's looked at.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum View {
    /// As on a wall.
    #[default]
    Front,
    Left,
    Back,
    Right,
    /// As on a floor.
    Above,
    /// From the front left and above, with all lengths along the walls and upright true.
    Isometric,
}

/// In the isometric view, how far a length along the floor's sides goes to the right, of 1:
/// √3/2. Down it goes by a half, and what's upright is as long as it is.
const ASLANT: f64 = 0.866_025_403_784_438_6;

impl View {
    /// What a drawing is, seen from above or not.
    pub fn of(is_plan: bool) -> Self {
        if is_plan { Self::Above } else { Self::Front }
    }

    /// All of them.
    pub const ALL: [Self; 6] = [
        Self::Front,
        Self::Left,
        Self::Back,
        Self::Right,
        Self::Above,
        Self::Isometric,
    ];

    /// Whether it's level with the floor: what's upright is so on the page too.
    pub fn is_level(self) -> bool {
        !matches!(self, Self::Above | Self::Isometric)
    }

    /// Whether what's drawn by hand can be drawn on from there: it's on the wall, or on the
    /// floor.
    pub fn is_drawn_on(self) -> bool {
        matches!(self, Self::Front | Self::Above)
    }

    /// How far round the room it is, degrees from the front by the left.
    pub fn round(self) -> f64 {
        match self {
            Self::Front | Self::Above => 0.0,
            Self::Isometric => 45.0,
            Self::Left => 90.0,
            Self::Back => 180.0,
            Self::Right => 270.0,
        }
    }

    /// How far down it looks, degrees.
    pub fn down(self) -> f64 {
        match self {
            Self::Above => 90.0,
            Self::Isometric => (1.0 / f64::sqrt(2.0)).atan().to_degrees(),
            _ => 0.0,
        }
    }

    /// Where a point is seen, down the page, and how near it is.
    pub fn see(self, [x, y, z]: Spot) -> (Pt, f64) {
        match self {
            Self::Front => (pt(x, -z), y),
            Self::Left => (pt(y, -z), -x),
            Self::Back => (pt(-x, -z), -y),
            Self::Right => (pt(-y, -z), x),
            Self::Above => (pt(x, y), z),
            Self::Isometric => (
                pt((x + y) * ASLANT, (y - x) / 2.0 - z),
                (y - x + z) * std::f64::consts::FRAC_1_SQRT_2,
            ),
        }
    }

    /// The point that's seen there, and so near: the way back from [`Self::see`].
    pub fn unsee(self, p: Pt, near: f64) -> Spot {
        match self {
            Self::Front => [p.x, near, -p.y],
            Self::Left => [-near, p.x, -p.y],
            Self::Back => [-p.x, -near, -p.y],
            Self::Right => [near, -p.x, -p.y],
            Self::Above => [p.x, p.y, near],
            Self::Isometric => {
                let sum = p.x / ASLANT;
                let near = near * std::f64::consts::SQRT_2;
                // Of y - x and z: half the first less the second is down, their sum is near.
                let across = (p.y + near) / 1.5;
                let (x, y) = ((sum - across) / 2.0, f64::midpoint(sum, across));
                [x, y, near - across]
            }
        }
    }

    /// The point that's seen there and has this height: on the floor, where it's looked down
    /// on. Looked at level, it's as near as `was`.
    pub(crate) fn unsee_from(self, p: Pt, was: Spot) -> Spot {
        if self == Self::Isometric {
            let (sum, across) = (p.x / ASLANT, (p.y + was[2]) * 2.0);
            return [(sum - across) / 2.0, f64::midpoint(sum, across), was[2]];
        }
        self.unsee(p, self.see(was).1)
    }
}

/// How far behind a side a line must be to be hidden, centimetres: lines drawn on a side are
/// seen. Curved sides are only nearly flat, and need more.
const BEHIND: f64 = 0.04;
const BEHIND_CURVED: f64 = 0.7;
/// Lines this near to each other are one, centimetres.
const SAME: f64 = 0.02;
/// Where a curved sheet turns away from who looks there's a line, but not a short one:
/// centimetres. It's made of flat pieces, so those are only where they flicker.
const SHORTEST_FOLD: f64 = 9.0;
/// Sides seen this nearly from their edge hide nothing, of 1.
const EDGE_ON: f64 = 1e-3;

#[derive(Debug, Clone)]
struct Side {
    corners: Vec<usize>,
    /// It has no inside: it's seen from both sides.
    is_sheet: bool,
    /// Where it turns away there's an outline, however short it is.
    is_hoop: bool,
}

#[derive(Debug, Clone, Default)]
struct Edge {
    sides: Vec<usize>,
    /// It's a corner, and not only the way a round side is made.
    is_sharp: bool,
}

/// How a bar of [`Mesh::welded`] ends.
#[derive(Debug, Clone, Copy)]
pub(crate) enum End {
    /// Flat, with a line around it.
    Flat,
    /// In the side of another bar as thick, without a line.
    Inside,
    /// Where it meets two others as thick, each square to both others: cut to fit them. These
    /// are the ways they go from there.
    Corner([Spot; 2]),
}

/// What a thing is made of.
#[derive(Debug, Clone, Default)]
pub(crate) struct Mesh {
    spots: Vec<Spot>,
    sides: Vec<Side>,
    edges: HashMap<(usize, usize), Edge>,
    wires: Vec<Vec<Spot>>,
    /// Read from a file: its thin sheets are flat, and may be right behind each other.
    is_read: bool,
    /// Some of it is [`Self::welded`].
    is_welded: bool,
    /// Glass: seen through, and drawn only where it's shaded.
    panes: Vec<Vec<Spot>>,
    /// The lines along its leaves, from the stem to the tip.
    ribs: Vec<Vec<Spot>>,
    /// How far it'll be turned, degrees, so that what's round has its outline where it's
    /// seen.
    turn: f64,
}

/// A side as it's seen, to hide what's behind it.
struct Seen {
    around: Bounds,
    corners: Vec<Pt>,
    /// How near it is: at a point, and how that changes to the right and down.
    near: (Pt, f64, Pt),
    slack: f64,
    side: usize,
}

fn less(a: Spot, b: Spot) -> Spot {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Spot, b: Spot) -> Spot {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Spot, b: Spot) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: Spot) -> Spot {
    let long = dot(a, a).sqrt().max(1e-12);
    a.map(|v| v / long)
}

impl Mesh {
    /// Nothing yet, of what will be turned so far.
    pub(crate) fn new(turn: f64) -> Self {
        Self {
            turn,
            ..Self::default()
        }
    }

    /// A thing that was read from a file, standing this way up.
    pub(crate) fn read(&mut self, form: &Form, way: u8) {
        self.add(form, form.spots(way), false);
    }

    /// A part of a thing that was read from a file, whose corners are where `place` says.
    pub(crate) fn read_part(&mut self, form: &Form, is_hoop: bool, place: impl Fn(Spot) -> Spot) {
        self.add(form, form.spots(0).map(place), is_hoop);
    }

    fn add(&mut self, form: &Form, spots: impl Iterator<Item = Spot>, is_hoop: bool) {
        self.is_read = true;
        let (from, first) = (self.spots.len(), self.sides.len());
        self.spots.extend(spots);
        self.edges.reserve(form.sides().len() * 2);
        for side in form.sides() {
            let corners = side.corners.iter().map(|c| *c as usize + from).collect();
            self.side(corners, side.is_sheet, |i| side.sharp & 1 << i != 0);
        }
        for side in &mut self.sides[first..] {
            side.is_hoop = is_hoop;
        }
    }

    fn side(&mut self, corners: Vec<usize>, is_sheet: bool, is_sharp: impl Fn(usize) -> bool) {
        let side = self.sides.len();
        for (i, a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            let edge = self.edges.entry((*a.min(&b), *a.max(&b))).or_default();
            edge.sides.push(side);
            edge.is_sharp |= is_sharp(i);
        }
        self.sides.push(Side {
            corners,
            is_sheet,
            is_hoop: false,
        });
    }

    /// A solid with no hollows, of sides given by their corners.
    fn solid(&mut self, spots: &[Spot], sides: &[&[usize]]) {
        let n = spots.len() as f64;
        let middle: Spot = std::array::from_fn(|i| spots.iter().map(|s| s[i]).sum::<f64>() / n);
        let from = self.spots.len();
        self.spots.extend(spots);
        for corners in sides {
            let mut corners: Vec<usize> = corners.iter().map(|i| i + from).collect();
            let out = less(self.spots[corners[0]], middle);
            if dot(self.normal(&corners), out) < 0.0 {
                corners.reverse();
            }
            self.side(corners, false, |_| true);
        }
    }

    /// Out of a side whose corners go round counterclockwise.
    fn normal(&self, corners: &[usize]) -> Spot {
        let mut sum = [0.0; 3];
        for (i, a) in corners.iter().enumerate() {
            let b = self.spots[corners[(i + 1) % corners.len()]];
            let by = cross(self.spots[*a], b);
            sum = std::array::from_fn(|k| sum[k] + by[k]);
        }
        sum
    }

    /// From one side to the other along x, y and z.
    pub(crate) fn block(&mut self, x: [f64; 2], y: [f64; 2], z: [f64; 2]) {
        let floor = |z: f64| {
            [
                [x[0], y[0], z],
                [x[1], y[0], z],
                [x[1], y[1], z],
                [x[0], y[1], z],
            ]
        };
        self.between_floors(floor(z[0]), floor(z[1]));
    }

    /// Between two four-sided ends whose corners belong together.
    pub(crate) fn between_floors(&mut self, a: [Spot; 4], b: [Spot; 4]) {
        let spots: Vec<Spot> = a.into_iter().chain(b).collect();
        let sides: [&[usize]; 6] = [
            &[0, 1, 2, 3],
            &[4, 5, 6, 7],
            &[0, 1, 5, 4],
            &[1, 2, 6, 5],
            &[2, 3, 7, 6],
            &[3, 0, 4, 7],
        ];
        self.solid(&spots, &sides);
    }

    /// A shape in the plane of the wall, given by its x and z, from one y to another.
    pub(crate) fn slab(&mut self, corners: &[(f64, f64)], y: [f64; 2]) {
        let n = corners.len();
        let at = |y: f64| corners.iter().map(move |(x, z)| [*x, y, *z]);
        let spots: Vec<Spot> = at(y[0]).chain(at(y[1])).collect();
        let ends = [(0..n).collect::<Vec<_>>(), (n..2 * n).collect()];
        let around = (0..n).map(|i| {
            let next = (i + 1) % n;
            vec![i, next, next + n, i + n]
        });
        let sides: Vec<Vec<usize>> = ends.into_iter().chain(around).collect();
        let sides: Vec<&[usize]> = sides.iter().map(Vec::as_slice).collect();
        self.solid(&spots, &sides);
    }

    /// A level plate with this outline, x and y, from one height to another. It has no hollows,
    /// and what's round in it has no lines.
    pub(crate) fn plate(&mut self, corners: &[(f64, f64)], z: [f64; 2]) {
        let ring = |z: f64| corners.iter().map(|(x, y)| [*x, *y, z]).collect();
        self.rings(&z.map(|z| (ring(z), true)), true);
    }

    /// A level frame between two outlines of as many corners, x and y, which go round
    /// counterclockwise from above. What's round in it has no lines.
    pub(crate) fn frame(&mut self, outer: &[(f64, f64)], inner: &[(f64, f64)], z: [f64; 2]) {
        let n = outer.len().min(inner.len());
        let from = self.spots.len();
        for (outline, z) in [(outer, z[0]), (outer, z[1]), (inner, z[1]), (inner, z[0])] {
            self.spots
                .extend(outline[..n].iter().map(|(x, y)| [*x, *y, z]));
        }
        for k in 0..4 {
            let [a, b] = [k, (k + 1) % 4].map(|line| from + line * n);
            for i in 0..n {
                let next = (i + 1) % n;
                let corners = vec![a + i, a + next, b + next, b + i];
                self.side(corners, false, |edge| edge % 2 == 0);
            }
        }
    }

    /// A square bar, so thick, that ends level.
    pub(crate) fn bar(&mut self, a: Spot, b: Spot, [wide, deep]: [f64; 2]) {
        let end = |[x, y, z]: Spot| {
            let (w, d) = (wide / 2.0, deep / 2.0);
            [
                [x - w, y - d, z],
                [x + w, y - d, z],
                [x + w, y + d, z],
                [x - w, y + d, z],
            ]
        };
        self.between_floors(end(a), end(b));
    }

    /// A round bar.
    pub(crate) fn tube(&mut self, a: Spot, b: Spot, r: f64) {
        self.pipe(a, b, r, 8);
    }

    /// A round bar of so many sides.
    pub(crate) fn pipe(&mut self, a: Spot, b: Spot, r: f64, sides: usize) {
        let along = unit(less(b, a));
        let other = if along[2].abs() > 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let u = unit(cross(along, other));
        let v = cross(along, u);
        let ring = |at: Spot| -> Vec<Spot> {
            (0..sides)
                .map(|i| {
                    let (sin, cos) = (i as f64 / sides as f64 * std::f64::consts::TAU).sin_cos();
                    std::array::from_fn(|k| at[k] + (u[k] * cos + v[k] * sin) * r)
                })
                .collect()
        };
        self.rings(&[(ring(a), true), (ring(b), true)], true);
    }

    /// Round bars from one spot to the next, welded where they turn: cut aslant, without a line
    /// between them.
    pub(crate) fn welded(&mut self, path: &[Spot], r: f64, ends: [End; 2]) {
        /// With corners at the very top and sides, where the outline is, and halfway between
        /// those, where three bars that meet all touch.
        const SIDES: u32 = 16;
        /// How thick the end of one is that's inside another, so that it doesn't show.
        const THIN: f64 = 0.9;
        self.is_welded = true;
        let ways: Vec<Spot> = path.windows(2).map(|w| unit(less(w[1], w[0]))).collect();
        let (Some(first), Some(last)) = (ways.first(), ways.last()) else {
            return;
        };
        let other = if first[2].abs() > 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let u = unit(cross(*first, other));
        let v = cross(*first, u);
        let around: Vec<Spot> = (0..SIDES)
            .map(|i| {
                let angle = f64::from(i) / f64::from(SIDES) * std::f64::consts::TAU;
                let (sin, cos) = angle.sin_cos();
                std::array::from_fn(|k| (u[k] * cos + v[k] * sin) * r)
            })
            .collect();
        let ring = |at: Spot, around: &[Spot], thick: f64| -> Vec<Spot> {
            let corner = |a: &Spot| std::array::from_fn(|k| at[k] + a[k] * thick);
            around.iter().map(corner).collect()
        };
        let [from, to] = [path[0], path[path.len() - 1]];
        // From the very end on, along the bar.
        let end = |at: Spot, way: Spot, around: &[Spot], end: End| match end {
            End::Flat => vec![(ring(at, around, 1.0), true)],
            End::Inside => {
                let on = std::array::from_fn(|k| at[k] + way[k] * r * 2.0);
                vec![
                    (ring(at, around, THIN), false),
                    (ring(on, around, 1.0), false),
                ]
            }
            End::Corner(others) => {
                let cut = |a: &Spot| {
                    let far = dot(*a, others[0]).max(dot(*a, others[1]));
                    std::array::from_fn(|k| a[k] + way[k] * far)
                };
                let cut: Vec<Spot> = around.iter().map(cut).collect();
                vec![(ring(at, &cut, 1.0), false)]
            }
        };
        let mut rings = end(from, *first, &around, ends[0]);
        let mut around = around;
        for (w, at) in ways.windows(2).zip(&path[1..]) {
            // Along the first bar, to the plane both are cut in, which faces between them.
            let faces: Spot = std::array::from_fn(|k| w[0][k] + w[1][k]);
            for a in &mut around {
                let far = dot(*a, faces) / dot(w[0], faces);
                *a = std::array::from_fn(|k| a[k] - w[0][k] * far);
            }
            rings.push((ring(*at, &around, 1.0), false));
            // Square to the next one again.
            for a in &mut around {
                let far = dot(*a, w[1]);
                *a = std::array::from_fn(|k| a[k] - w[1][k] * far);
            }
        }
        let back = last.map(|v| -v);
        rings.extend(end(to, back, &around, ends[1]).into_iter().rev());
        // At a corner it goes on in the others.
        let is_closed = ends.map(|e| !matches!(e, End::Corner(_)));
        self.skin(&rings, is_closed, false);
    }

    /// What's round about an upright line: how wide it is, and where, from below. Where a
    /// width has `true` there's a line around it.
    pub(crate) fn round(&mut self, x: f64, y: f64, sides: u32, around: &[(f64, f64, bool)]) {
        let rings: Vec<_> = around
            .iter()
            .map(|(r, z, is_sharp)| (self.ring([x, y, *z], *r, sides), *is_sharp))
            .collect();
        self.rings(&rings, true);
    }

    /// A level circle whose corners are where its outline will be.
    pub(crate) fn ring(&self, [x, y, z]: Spot, r: f64, sides: u32) -> Vec<Spot> {
        let turn = self.turn.to_radians();
        let corner = |i: u32| {
            let angle = f64::from(i) / f64::from(sides) * std::f64::consts::TAU - turn;
            [x + r * angle.cos(), y + r * angle.sin(), z]
        };
        (0..sides).map(corner).collect()
    }

    /// An upright wheel that rolls to the left and right.
    pub(crate) fn wheel(&mut self, [x, y, z]: Spot, r: f64, wide: f64) {
        let ring = |y: f64| -> Vec<Spot> { upright(x, z, r).map(|(x, z)| [x, y, z]).collect() };
        let ends = [(ring(y - wide / 2.0), true), (ring(y + wide / 2.0), true)];
        self.rings(&ends, true);
    }

    /// The skin around rings of as many corners each, closed at its ends or not.
    fn rings(&mut self, rings: &[(Vec<Spot>, bool)], is_closed: bool) {
        self.skin(rings, [is_closed; 2], !is_closed);
    }

    /// The same, closed at either end. An end of a solid that isn't goes on in what has corners
    /// at the same spots.
    fn skin(&mut self, rings: &[(Vec<Spot>, bool)], is_closed: [bool; 2], is_sheet: bool) {
        let (Some(n), Some(last)) = (rings.first().map(|r| r.0.len()), rings.len().checked_sub(1))
        else {
            return;
        };
        let (from, first) = (self.spots.len(), self.sides.len());
        let mut at: Vec<Vec<usize>> = Vec::with_capacity(rings.len());
        for (i, (ring, _)) in rings.iter().enumerate() {
            let goes_on = !is_sheet && (i == 0 && !is_closed[0] || i == last && !is_closed[1]);
            let corner = |spot: &Spot| {
                let is_there = |s: &Spot| less(*s, *spot).iter().all(|v| v.abs() < SAME / 2.0);
                let there = goes_on.then(|| self.spots[..from].iter().position(is_there));
                there.flatten().unwrap_or_else(|| {
                    self.spots.push(*spot);
                    self.spots.len() - 1
                })
            };
            at.push(ring.iter().map(corner).collect());
        }
        for (pair, on) in rings.windows(2).zip(at.windows(2)) {
            let sharp = [pair[0].1, false, pair[1].1, false];
            for k in 0..n {
                let next = (k + 1) % n;
                self.side(
                    vec![on[0][k], on[0][next], on[1][next], on[1][k]],
                    is_sheet,
                    move |i| sharp[i],
                );
            }
        }
        if is_sheet {
            return;
        }
        if is_closed[0] {
            self.side(at[0].iter().rev().copied().collect(), false, |_| false);
        }
        if is_closed[1] {
            self.side(at[last].clone(), false, |_| false);
        }
        // Which way they go round depends on how the rings were given.
        let count = (n * rings.len()) as f64;
        let spots = || rings.iter().flat_map(|r| &r.0);
        let middle: Spot = std::array::from_fn(|k| spots().map(|s| s[k]).sum::<f64>() / count);
        let volume: f64 = self.sides[first..]
            .iter()
            .map(|s| {
                let out = less(self.spots[s.corners[0]], middle);
                dot(self.normal(&s.corners), out)
            })
            .sum();
        if volume < 0.0 {
            for side in &mut self.sides[first..] {
                side.corners.reverse();
            }
        }
    }

    /// A body given by its cross sections along x: where, from which height to which, and half
    /// as wide as it is there below and above. Those with `true` have a line around them.
    pub(crate) fn along(&mut self, sections: &[(f64, [f64; 2], [f64; 2], bool)]) {
        let from = self.spots.len();
        for (x, z, half, _) in sections {
            self.spots.extend([
                [*x, -half[0], z[0]],
                [*x, half[0], z[0]],
                [*x, half[1], z[1]],
                [*x, -half[1], z[1]],
            ]);
        }
        let first = self.sides.len();
        for (i, pair) in sections.windows(2).enumerate() {
            let [a, b] = [from + i * 4, from + (i + 1) * 4];
            let (is, next) = (pair[0].3, pair[1].3);
            for k in 0..4 {
                let to = (k + 1) % 4;
                let corners = vec![a + k, a + to, b + to, b + k];
                self.side(corners, false, move |i| [is, true, next, true][i]);
            }
        }
        let last = from + (sections.len() - 1) * 4;
        self.side((from..from + 4).rev().collect(), false, |_| true);
        self.side((last..last + 4).collect(), false, |_| true);
        let volume: f64 = self.sides[first..]
            .iter()
            .map(|s| dot(self.normal(&s.corners), self.spots[s.corners[0]]))
            .sum();
        if volume < 0.0 {
            for side in &mut self.sides[first..] {
                side.corners.reverse();
            }
        }
    }

    /// A curved sheet through rows of as many points each.
    pub(crate) fn sheet(&mut self, rows: &[Vec<Spot>]) {
        let Some(n) = rows.first().map(Vec::len) else {
            return;
        };
        let from = self.spots.len();
        for row in rows {
            self.spots.extend(row);
        }
        let last = rows.len() - 1;
        for i in 0..last {
            for k in 0..n - 1 {
                let a = from + i * n + k;
                let is_edge = [i == 0, k + 2 == n, i + 1 == last, k == 0];
                self.side(vec![a, a + 1, a + n + 1, a + n], true, move |i| is_edge[i]);
            }
        }
    }

    /// A line, also one drawn on a side.
    pub(crate) fn wire(&mut self, spots: impl IntoIterator<Item = Spot>) {
        self.wires.push(spots.into_iter().collect());
    }

    /// A flat piece of glass, which draws no line itself.
    pub(crate) fn pane(&mut self, spots: impl IntoIterator<Item = Spot>) {
        self.panes.push(spots.into_iter().collect());
    }

    /// A line along a leaf.
    pub(crate) fn rib(&mut self, spots: impl IntoIterator<Item = Spot>) {
        self.ribs.push(spots.into_iter().collect());
        self.wires.extend(self.ribs.last().cloned());
    }

    pub(crate) fn ribs(&self) -> &[Vec<Spot>] {
        &self.ribs
    }

    /// Its sides as triangles, each corner with which way it faces: round sides are smooth.
    pub(crate) fn triangles(&self) -> Vec<[(Spot, Spot); 3]> {
        /// Sides that meet at less than this are one round side: the cosine of the angle, a
        /// little more than a pipe of six sides has.
        const ROUND: f64 = 0.45;
        let faces: Vec<Spot> = self.sides.iter().map(|s| self.normal(&s.corners)).collect();
        let units: Vec<Spot> = faces.iter().map(|n| unit(*n)).collect();
        // Corners in the same place are one, as at the top of a ball.
        let place = |c: usize| self.spots[c].map(|v| (v / SAME).round() as i64);
        let mut at: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
        for (i, side) in self.sides.iter().enumerate() {
            for c in &side.corners {
                at.entry(place(*c)).or_default().push(i);
            }
        }
        let mut triangles = Vec::new();
        for (i, side) in self.sides.iter().enumerate() {
            let corner = |c: usize| {
                let mut sum = [0.0; 3];
                let near = at.get(&place(c)).into_iter().flatten();
                for k in near.filter(|k| dot(units[**k], units[i]) > ROUND) {
                    for (s, v) in sum.iter_mut().zip(faces[*k]) {
                        *s += v;
                    }
                }
                (self.spots[c], unit(sum))
            };
            let corners: Vec<_> = side.corners.iter().map(|c| corner(*c)).collect();
            for w in corners.windows(2).skip(1) {
                triangles.push([corners[0], w[0], w[1]]);
            }
        }
        triangles
    }

    /// The edges of its hoops, which are too thin to be seen from in front of them.
    pub(crate) fn rims(&self) -> Vec<[Spot; 2]> {
        let is_hoop = |edge: &Edge| edge.sides.iter().all(|s| self.sides[*s].is_hoop);
        let edges = self.edges.iter().filter(|(_, e)| e.is_sharp && is_hoop(e));
        edges
            .map(|((a, b), _)| [self.spots[*a], self.spots[*b]])
            .collect()
    }

    pub(crate) fn glass(&self) -> &[Vec<Spot>] {
        &self.panes
    }

    /// Takes the lines away that are on no side, as a stem: they'd be a thin tube.
    pub(crate) fn take_wires(&mut self) -> Vec<Vec<Spot>> {
        /// How near a line is to the side it's drawn on, centimetres.
        const ON: f64 = 0.6;
        let sides: Vec<(Spot, Spot, &Side)> = self
            .sides
            .iter()
            .map(|s| (self.spots[s.corners[0]], unit(self.normal(&s.corners)), s))
            .collect();
        let is_on_side = |p: Spot| {
            sides.iter().any(|(at, faces, side)| {
                let off = dot(less(p, *at), *faces);
                off.abs() < ON
                    && (0..side.corners.len()).all(|i| {
                        let a = self.spots[side.corners[i]];
                        let b = self.spots[side.corners[(i + 1) % side.corners.len()]];
                        dot(cross(less(b, a), less(p, a)), *faces) >= -ON
                    })
            })
        };
        let wires = std::mem::take(&mut self.wires);
        let (drawn, free): (Vec<_>, Vec<_>) = wires.iter().cloned().partition(|wire| {
            self.ribs.contains(wire)
                || wire
                    .windows(2)
                    .all(|w| is_on_side(std::array::from_fn(|i| (w[0][i] + w[1][i]) / 2.0)))
        });
        self.wires = drawn;
        free
    }

    /// Everything where `f` says.
    pub(crate) fn map(&mut self, f: impl Fn(Spot) -> Spot, is_mirrored: bool) {
        let lines = self.wires.iter_mut().chain(&mut self.panes);
        let lines = lines.chain(&mut self.ribs);
        for spot in self.spots.iter_mut().chain(lines.flatten()) {
            *spot = f(*spot);
        }
        if is_mirrored {
            for side in &mut self.sides {
                side.corners.reverse();
            }
        }
    }

    /// The least and the most of x, y and z.
    pub(crate) fn extent(&self) -> [Spot; 2] {
        let mut extent = [[f64::MAX; 3], [f64::MIN; 3]];
        for spot in self.spots.iter().chain(self.wires.iter().flatten()) {
            for i in 0..3 {
                extent[0][i] = extent[0][i].min(spot[i]);
                extent[1][i] = extent[1][i].max(spot[i]);
            }
        }
        extent
    }

    /// The nearest it touches what it stands on, seen from there: a plant's leaves are nearer
    /// than its pot.
    pub(crate) fn stands_at(&self, view: View) -> f64 {
        /// What's this near its lowest point stands on the floor too, centimetres: also a movable
        /// wall's boards, that hang 2 above it.
        const ON_FLOOR: f64 = 2.5;
        let floor = self.extent()[0][2] + ON_FLOOR;
        let spots = self.spots.iter().chain(self.wires.iter().flatten());
        let on = spots.filter(|s| s[2] <= floor).map(|s| view.see(*s).1);
        on.fold(f64::MIN, f64::max)
    }

    /// Its lines, and the pieces of what it hides, all without hollows.
    pub(crate) fn seen(&self, view: View) -> (Vec<Vec<Pt>>, Vec<Vec<Pt>>) {
        let (lines, _, pieces) = self.look(view, false);
        (joined(&lines), fewer(pieces))
    }

    /// The way it's made, where it's seen: every edge of its sides, each on its own, and the
    /// corners they meet in.
    pub(crate) fn net(&self, view: View) -> (Vec<Vec<Pt>>, Vec<Pt>) {
        let (lines, corners, _) = self.look(view, true);
        (lines.iter().map(|l| l.to_vec()).collect(), corners)
    }

    /// What's seen of its edges, or only of those that are its lines; which of their ends are,
    /// and the sides that hide.
    fn look(&self, view: View, is_all: bool) -> (Vec<[Pt; 2]>, Vec<Pt>, Vec<Vec<Pt>>) {
        let faces = self.faces(view);
        let is_seen = |i: usize| faces[i] > EDGE_ON || self.sides[i].is_sheet;
        let mut hiding = Vec::new();
        for (i, side) in self.sides.iter().enumerate() {
            if is_seen(i) && faces[i].abs() > EDGE_ON {
                hiding.extend(self.seen_side(i, side, view));
            }
        }
        let (mut lines, mut folds) = (Vec::new(), Vec::new());
        let mut cells = Cells::new(hiding.iter().map(|s| s.around));
        for side in &hiding {
            cells.add(side.around);
        }
        let mut corners = Vec::new();
        let mut keep = |a: Spot, b: Spot, own: &[usize], out: Pt, lines: &mut Vec<[Pt; 2]>| {
            let ((p, near), (q, far)) = (view.see(a), view.see(b));
            if p.dist(q) > SAME {
                let ends = [p, q];
                let (p, q) = (p + out, q + out);
                let by = cells.near(Bounds::of(p, q));
                let by = by.into_iter().filter_map(|i| hiding.get(i));
                let from = lines.len();
                shown(p, q, [near, far], by, own, lines);
                for p in lines[from..].iter_mut().flatten() {
                    *p = *p - out;
                }
                if is_all {
                    let mut seen = lines[from..].iter().flatten();
                    let is_seen = |end: &Pt| seen.any(|p| p.dist(*end) < SAME);
                    corners.extend(ends.into_iter().filter(is_seen));
                }
            }
        };
        // Of a round thing with many sides, what's just in front of its outline reaches as far
        // as that. So it's looked at a hair outside of it.
        let beside = |a: usize, b: usize, sides: &[usize]| {
            /// Centimetres.
            const HAIR: f64 = 0.05;
            let see = |i: usize| view.see(self.spots[i]).0;
            let (p, q) = (see(a), see(b));
            let corners = sides.iter().flat_map(|s| &self.sides[*s].corners);
            let inside = corners.fold(Pt::default(), |sum, c| sum + (see(*c) - p));
            let along = q - p;
            let aside = pt(-along.y, along.x) * (HAIR / along.len().max(1e-9));
            if aside.x * inside.x + aside.y * inside.y > 0.0 {
                aside * -1.0
            } else {
                aside
            }
        };
        let mut edges: Vec<_> = self.edges.iter().collect();
        // Always in the same order.
        edges.sort_by_key(|(ends, _)| **ends);
        for ((a, b), edge) in edges {
            let is_outline = || self.is_outline(edge, &faces);
            // The outline of a wall that's nearly flat is between two sides seen from their edge.
            let is_wall = self.is_read && edge.sides.iter().any(|s| faces[*s] > 0.0);
            let is_there = is_wall || edge.sides.iter().any(|s| is_seen(*s));
            if is_there && (is_all || edge.is_sharp || is_outline()) {
                let lines = if !is_all && self.is_fold(edge) {
                    &mut folds
                } else {
                    &mut lines
                };
                let is_round = self.is_read || self.is_welded && !edge.is_sharp;
                let out = if is_round && is_outline() {
                    beside(*a, *b, &edge.sides)
                } else {
                    Pt::default()
                };
                keep(self.spots[*a], self.spots[*b], &edge.sides, out, lines);
            }
        }
        for wire in &self.wires {
            for w in wire.windows(2) {
                keep(w[0], w[1], &[], Pt::default(), &mut lines);
            }
        }
        for fold in joined(&once(folds)) {
            let long: f64 = fold.windows(2).map(|w| w[0].dist(w[1])).sum();
            if long >= SHORTEST_FOLD {
                lines.extend(fold.windows(2).map(|w| [w[0], w[1]]));
            }
        }
        let pieces = hiding.into_iter().map(|s| s.corners).collect();
        (once(lines), apart(corners), pieces)
    }

    /// How much each side faces who looks, from -1 to 1.
    fn faces(&self, view: View) -> Vec<f64> {
        let sides = self.sides.iter();
        let faces = sides.map(|s| view.see(unit(self.normal(&s.corners))).1);
        faces.collect()
    }

    /// Whether an edge is where the thing turns away from who looks.
    fn is_outline(&self, edge: &Edge, faces: &[f64]) -> bool {
        match edge.sides[..] {
            [a, b] => (faces[a] > 0.0) != (faces[b] > 0.0),
            // Where more meet, or one's gone as it was made coarser, it's as between two.
            _ if self.is_read && !edge.is_sharp => {
                let mut sides = edge.sides.iter().map(|s| faces[*s] > 0.0);
                let first = sides.next();
                sides.any(|is| Some(is) != first)
            }
            _ => true,
        }
    }

    /// Whether an edge is only the way a curved sheet is made.
    fn is_fold(&self, edge: &Edge) -> bool {
        let is_curve = |s: &usize| self.sides[*s].is_sheet && !self.sides[*s].is_hoop;
        !edge.is_sharp && edge.sides.iter().all(is_curve)
    }

    /// The lines that its own sides hide: all of its edges, but for where [`Self::seen`] has a
    /// line already.
    pub(crate) fn hidden(&self, view: View) -> Vec<Vec<Pt>> {
        let faces = self.faces(view);
        let mut edges: Vec<_> = self
            .edges
            .iter()
            .filter(|(_, e)| e.is_sharp || !self.is_fold(e) && self.is_outline(e, &faces))
            .map(|(ends, _)| *ends)
            .collect();
        // Always in the same order.
        edges.sort_unstable();
        let see = |spot: Spot| view.see(spot).0;
        let edges = edges
            .into_iter()
            .map(|(a, b)| [see(self.spots[a]), see(self.spots[b])]);
        let wires = self.wires.iter().flat_map(|wire| wire.windows(2));
        let wires = wires.map(|w| [see(w[0]), see(w[1])]);
        let all = edges.chain(wires).filter(|[p, q]| p.dist(*q) > SAME);
        let (seen, _) = self.seen(view);
        let seen = seen.iter().flat_map(|line| line.windows(2));
        let seen = seen.map(|w| [w[0], w[1]]).collect();
        joined(&without(seen, all.collect()))
    }

    fn seen_side(&self, i: usize, side: &Side, view: View) -> Option<Seen> {
        let (Pt { x: right, y: down }, near) = view.see(self.normal(&side.corners));
        let seen: Vec<_> = side
            .corners
            .iter()
            .map(|c| view.see(self.spots[*c]))
            .collect();
        let n = seen.len() as f64;
        let middle = seen.iter().fold(Pt::default(), |sum, s| sum + s.0) * (1.0 / n);
        let deep = seen.iter().map(|s| s.1).sum::<f64>() / n;
        let points: Vec<Pt> = seen.iter().map(|s| s.0).collect();
        let corners = hull(&points);
        Some(Seen {
            around: Bounds::around(points)?,
            corners: (corners.len() > 2).then_some(corners)?,
            near: (middle, deep, pt(-right / near, -down / near)),
            // A steep side is far nearer or farther only a hair beside its edge.
            slack: if side.is_sheet && !self.is_read {
                BEHIND_CURVED
            } else {
                BEHIND
            } + pt(right / near, down / near).len() * SAME,
            side: i,
        })
    }
}

/// The corners of an upright circle.
fn upright(x: f64, z: f64, r: f64) -> impl Iterator<Item = (f64, f64)> {
    const SIDES: u32 = 32;
    (0..SIDES).map(move |i| {
        let (sin, cos) = (f64::from(i) / f64::from(SIDES) * std::f64::consts::TAU).sin_cos();
        (x + r * cos, z + r * sin)
    })
}

/// A closed circle on the front of something, or part of one: from which to which angle,
/// degrees, counterclockwise from the right.
pub(crate) fn arc(x: f64, y: f64, z: f64, r: f64, [from, to]: [f64; 2]) -> Vec<Spot> {
    let n = ((to - from) / 360.0 * 32.0).ceil().max(1.0);
    (0..=n as u32)
        .map(|i| (from + (to - from) * f64::from(i) / n).to_radians())
        .map(|a| [x + r * a.cos(), y, z + r * a.sin()])
        .collect()
}

/// The part of the line from `p` to `q`, from 0 to 1, that's inside `piece`, which has no
/// hollows and goes round as [`hull`] gives it. What's less than `slack` outside counts too.
pub(crate) fn part_inside(p: Pt, q: Pt, piece: &[Pt], slack: f64) -> Option<(f64, f64)> {
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    let d = q - p;
    for (i, corner) in piece.iter().enumerate() {
        let side = piece[(i + 1) % piece.len()] - *corner;
        let long = side.len();
        if long < 1e-9 {
            continue;
        }
        let off = p - *corner;
        let is = (side.x * off.y - side.y * off.x) / long + slack;
        let by = (side.x * d.y - side.y * d.x) / long;
        if by.abs() < 1e-12 {
            if is <= 0.0 {
                return None;
            }
        } else if by > 0.0 {
            from = from.max(-is / by);
        } else {
            to = to.min(-is / by);
        }
        if from >= to {
            return None;
        }
    }
    Some((from, to))
}

/// Where things are, by the cells of a grid they're in, so that only what's near something is
/// looked at.
struct Cells {
    min: Pt,
    size: Pt,
    n: usize,
    cells: Vec<Vec<u32>>,
    many: u32,
}

impl Cells {
    /// For so many things, with what's around each.
    fn new(all: impl ExactSizeIterator<Item = Bounds>) -> Self {
        /// Fewer than this are looked at one by one.
        const FEW: usize = 200;
        const MOST: f64 = 256.0;
        let n = if all.len() < FEW {
            1
        } else {
            (all.len() as f64 / 4.0).sqrt().min(MOST) as usize
        };
        let around = all.reduce(Bounds::union);
        let around = around.unwrap_or_else(|| Bounds::of(Pt::default(), Pt::default()));
        Self {
            min: around.min,
            size: pt(around.width().max(SAME), around.height().max(SAME)) * (1.0 / n as f64),
            n,
            cells: vec![Vec::new(); n * n],
            many: 0,
        }
    }

    /// The cells that are at least partly in there, with a little around it.
    fn within(&self, b: Bounds) -> impl Iterator<Item = usize> + use<> {
        let (min, size, n) = (self.min, self.size, self.n);
        // What's beside the grid is in the cells at its edge.
        let at = move |v: f64, from: f64, size: f64| {
            ((v - from) / size).clamp(0.0, (n - 1) as f64) as usize
        };
        let x = [
            at(b.min.x - SAME * 2.0, min.x, size.x),
            at(b.max.x + SAME * 2.0, min.x, size.x),
        ];
        let y = [
            at(b.min.y - SAME * 2.0, min.y, size.y),
            at(b.max.y + SAME * 2.0, min.y, size.y),
        ];
        (y[0]..=y[1]).flat_map(move |y| (x[0]..=x[1]).map(move |x| y * n + x))
    }

    /// Puts the next thing there.
    fn add(&mut self, b: Bounds) {
        for i in self.within(b) {
            self.cells[i].push(self.many);
        }
        self.many += 1;
    }

    /// Which things may be there, each once, in the order they were put.
    fn near(&self, b: Bounds) -> Vec<usize> {
        let mut near: Vec<usize> = self
            .within(b)
            .flat_map(|i| &self.cells[i])
            .map(|i| *i as usize)
            .collect();
        if self.n > 1 {
            near.sort_unstable();
            near.dedup();
        }
        near
    }
}

/// The same area in fewer pieces, if they're very many: those at its edges as they are, and
/// rectangles for all between them.
fn fewer(pieces: Vec<Vec<Pt>>) -> Vec<Vec<Pt>> {
    /// So many are no trouble.
    const FEW: usize = 400;
    /// The cells along the longer side, and the points looked at along each cell.
    const CELLS: f64 = 120.0;
    const FINE: usize = 4;
    let around = Bounds::around(pieces.iter().flatten().copied());
    let Some(around) = around.filter(|_| pieces.len() > FEW) else {
        return pieces;
    };
    let cell = around.width().max(around.height()) / CELLS;
    let [w, h] = [around.width(), around.height()].map(|v| (v / cell).ceil().max(1.0) as usize);
    let step = cell / FINE as f64;
    let (wide, high) = (w * FINE + 1, h * FINE + 1);
    let mut is_in = vec![false; wide * high];
    let place = |v: f64, from: f64, most: usize| ((v - from) / step).clamp(0.0, most as f64);
    for piece in &pieces {
        let Some(b) = Bounds::around(piece.iter().copied()) else {
            continue;
        };
        let x = place(b.min.x, around.min.x, wide - 1).ceil() as usize
            ..=place(b.max.x, around.min.x, wide - 1) as usize;
        for row in place(b.min.y, around.min.y, high - 1).ceil() as usize
            ..=place(b.max.y, around.min.y, high - 1) as usize
        {
            for column in x.clone() {
                let p = around.min + pt(column as f64, row as f64) * step;
                let inside = (0..piece.len()).all(|i| {
                    let (a, b) = (piece[i], piece[(i + 1) % piece.len()]);
                    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) >= 0.0
                });
                is_in[row * wide + column] |= inside;
            }
        }
    }
    let is_full = |x: usize, y: usize| {
        let mut rows = y * FINE..=(y + 1) * FINE;
        rows.all(|row| {
            is_in[row * wide + x * FINE..=row * wide + (x + 1) * FINE]
                .iter()
                .all(|v| *v)
        })
    };
    let full: Vec<bool> = (0..w * h).map(|i| is_full(i % w, i / w)).collect();
    let mut kept: Vec<Vec<Pt>> = pieces
        .into_iter()
        .filter(|piece| {
            let b = Bounds::around(piece.iter().copied());
            // One that's seen from its edge hides nothing.
            let is_thin = |b: &Bounds| b.width().min(b.height()) < cell / 40.0;
            b.filter(|b| !is_thin(b)).is_some_and(|b| {
                let at = |v: f64, from: f64, most: usize| {
                    ((v - from) / cell).clamp(0.0, (most - 1) as f64) as usize
                };
                let mut rows = at(b.min.y, around.min.y, h)..=at(b.max.y, around.min.y, h);
                rows.any(|y| {
                    (at(b.min.x, around.min.x, w)..=at(b.max.x, around.min.x, w))
                        .any(|x| !full[y * w + x])
                })
            })
        })
        .collect();
    // As high as they go, of what's as wide in each row.
    let mut open: HashMap<(usize, usize), usize> = HashMap::new();
    for y in 0..=h {
        let mut runs = Vec::new();
        let mut x = 0;
        while y < h && x < w {
            let from = x;
            while x < w && full[y * w + x] {
                x += 1;
            }
            if x > from {
                runs.push((from, x));
            }
            x += 1;
        }
        let mut done: Vec<_> = open.extract_if(|run, _| !runs.contains(run)).collect();
        done.sort_unstable();
        for ((from, to), top) in done {
            let at = |x: usize, y: usize| around.min + pt(x as f64, y as f64) * cell;
            kept.push(vec![at(from, top), at(to, top), at(to, y), at(from, y)]);
        }
        for run in runs {
            open.entry(run).or_insert(y);
        }
    }
    kept
}

/// Keeps the parts of a line that nothing hides.
fn shown<'a>(
    p: Pt,
    q: Pt,
    near: [f64; 2],
    hiding: impl Iterator<Item = &'a Seen>,
    own: &[usize],
    lines: &mut Vec<[Pt; 2]>,
) {
    let around = Bounds::of(p, q);
    let mut hidden: Vec<(f64, f64)> = Vec::new();
    for side in hiding {
        if own.contains(&side.side) || !side.around.meets(&around, SAME) {
            continue;
        }
        let (at, deep, slope) = side.near;
        let off = |p: Pt, near: f64| {
            let d = p - at;
            deep + d.x * slope.x + d.y * slope.y - near - side.slack
        };
        // How far in front of both ends it is.
        let (a, b) = (off(p, near[0]), off(q, near[1]));
        if a <= 0.0 && b <= 0.0 {
            continue;
        }
        let Some((mut from, mut to)) = part_inside(p, q, &side.corners, SAME / 4.0) else {
            continue;
        };
        if a <= 0.0 {
            from = from.max(a / (a - b));
        } else if b <= 0.0 {
            to = to.min(a / (a - b));
        }
        if to > from {
            hidden.push((from, to));
        }
    }
    hidden.sort_by(|a, b| a.0.total_cmp(&b.0));
    let long = p.dist(q);
    let mut from = 0.0;
    for (start, end) in hidden.into_iter().chain([(1.0, 1.0)]) {
        if (start - from) * long > SAME * 2.0 {
            lines.push([p.lerp(q, from), p.lerp(q, start)]);
        }
        from = f64::max(from, end);
    }
}

/// Points without those that are there already, always in the same order.
pub(crate) fn apart(mut points: Vec<Pt>) -> Vec<Pt> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.dist(*b) < SAME);
    points
}

/// The lines without the parts that are there already.
fn once(lines: Vec<[Pt; 2]>) -> Vec<[Pt; 2]> {
    without(Vec::new(), lines)
}

/// The same, and without the parts that are in `kept`.
fn without(mut kept: Vec<[Pt; 2]>, lines: Vec<[Pt; 2]>) -> Vec<[Pt; 2]> {
    let first = kept.len();
    let around = |lines: &[[Pt; 2]]| -> Vec<Bounds> {
        lines.iter().map(|[p, q]| Bounds::of(*p, *q)).collect()
    };
    let there = around(&kept);
    let all = [there.as_slice(), &around(&lines)].concat();
    let mut cells = Cells::new(all.into_iter());
    for b in there {
        cells.add(b);
    }
    for [p, q] in lines {
        let d = q - p;
        let long = d.len();
        let way = d * (1.0 / long);
        let mut there = Vec::new();
        let near = cells.near(Bounds::of(p, q));
        for [a, b] in near.into_iter().filter_map(|i| kept.get(i)) {
            let [a, b] =
                [*a - p, *b - p].map(|v| (v.x * way.x + v.y * way.y, v.y * way.x - v.x * way.y));
            if a.1.abs() < SAME && b.1.abs() < SAME {
                there.push((a.0.min(b.0), a.0.max(b.0)));
            }
        }
        there.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut from = 0.0;
        for (start, end) in there.into_iter().chain([(long, long)]) {
            if start.min(long) - from > SAME * 2.0 {
                let part = [p + way * from, p + way * start.min(long)];
                cells.add(Bounds::of(part[0], part[1]));
                kept.push(part);
            }
            from = f64::max(from, end);
        }
    }
    kept.split_off(first)
}

/// Pieces of lines that meet, as whole lines, each going on as straight as it can.
fn joined(pieces: &[[Pt; 2]]) -> Vec<Vec<Pt>> {
    let key = |p: Pt| {
        (
            (p.x / SAME / 3.0).round() as i64,
            (p.y / SAME / 3.0).round() as i64,
        )
    };
    let mut ends: HashMap<_, Vec<usize>> = HashMap::new();
    for (i, piece) in pieces.iter().enumerate() {
        for p in piece {
            ends.entry(key(*p)).or_default().push(i);
        }
    }
    let mut is_used = vec![false; pieces.len()];
    let mut lines = Vec::new();
    for i in 0..pieces.len() {
        if std::mem::replace(&mut is_used[i], true) {
            continue;
        }
        let mut line = pieces[i].to_vec();
        for _ in 0..2 {
            while let [.., before, last] = line[..] {
                if line.len() > 2 && key(last) == key(line[0]) {
                    break;
                }
                let way = last - before;
                let next = ends.get(&key(last)).into_iter().flatten();
                let next = next.filter(|k| !is_used[**k]).map(|k| {
                    let [a, b] = pieces[*k];
                    let to = if key(a) == key(last) { b } else { a };
                    let on = to - last;
                    let straight = (on.x * way.x + on.y * way.y) / on.len().max(1e-9);
                    (straight, *k, to)
                });
                let Some((_, k, to)) = next.max_by(|a, b| a.0.total_cmp(&b.0)) else {
                    break;
                };
                is_used[k] = true;
                line.push(to);
            }
            line.reverse();
        }
        if line.len() > 2 && key(line[0]) == key(line[line.len() - 1]) {
            let last = line.len() - 1;
            line[last] = line[0];
        }
        lines.push(straightened(line));
    }
    lines
}

/// Without the points that are on the way between their neighbours.
fn straightened(line: Vec<Pt>) -> Vec<Pt> {
    let mut kept: Vec<Pt> = Vec::with_capacity(line.len());
    for p in line {
        while let [.., a, b] = kept[..]
            && crate::geom::segment_distance(b, a, p) < SAME / 4.0
            && (b - a).x * (p - b).x + (b - a).y * (p - b).y >= 0.0
        {
            kept.pop();
        }
        kept.push(p);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long(lines: &[Vec<Pt>]) -> f64 {
        let of = |l: &Vec<Pt>| l.windows(2).map(|w| (w[1] - w[0]).len()).sum::<f64>();
        lines.iter().map(of).sum()
    }

    #[test]
    fn very_many_pieces_become_fewer_and_cover_the_same() {
        // A ring of small ones, so that there's a hole.
        let cell = |x: i32, y: i32| {
            let at = |x: i32, y: i32| pt(f64::from(x), f64::from(y));
            hull(&[at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)])
        };
        let is_ring = |x: i32, y: i32| (20..45).contains(&(x * x + y * y).isqrt());
        let all: Vec<_> = (-50..50)
            .flat_map(|x| (-50..50).map(move |y| (x, y)))
            .filter(|(x, y)| is_ring(*x, *y))
            .map(|(x, y)| cell(x, y))
            .collect();
        let less = fewer(all.clone());
        assert!(
            less.len() * 3 < all.len(),
            "{} of {}",
            less.len(),
            all.len()
        );
        let is_in = |pieces: &[Vec<Pt>], p: Pt| {
            pieces.iter().any(|c| {
                (0..c.len()).all(|i| {
                    let (a, b) = (c[i], c[(i + 1) % c.len()]);
                    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) >= -1e-9
                })
            })
        };
        for i in 0..100 {
            for k in 0..100 {
                let p = pt(f64::from(i) - 49.63, f64::from(k) - 49.63);
                assert_eq!(is_in(&all, p), is_in(&less, p), "{p:?}");
            }
        }
    }

    #[test]
    fn a_block_shows_its_front_and_what_is_behind_it_does_not() {
        let mut m = Mesh::new(0.0);
        m.block([0.0, 10.0], [0.0, 5.0], [0.0, 20.0]);
        let (lines, _) = m.seen(View::Front);
        assert!((long(&lines) - 60.0).abs() < 0.01, "{lines:?}");
        assert!((long(&m.seen(View::Above).0) - 30.0).abs() < 0.01);
        // One behind it, of which half sticks out.
        m.block([5.0, 15.0], [-9.0, -4.0], [0.0, 20.0]);
        let (lines, _) = m.seen(View::Front);
        assert!((long(&lines) - 90.0).abs() < 0.2, "{}", long(&lines));
    }

    #[test]
    fn what_a_block_hides_is_what_is_not_seen_of_it() {
        let mut m = Mesh::default();
        m.block([0.0, 10.0], [0.0, 5.0], [0.0, 8.0]);
        // Its back is right behind its front.
        assert_eq!(m.hidden(View::Front), Vec::<Vec<Pt>>::new());
        // At a slant three of its twelve edges are behind it, and meet in one corner.
        let of = |m: &Mesh| {
            (
                long(&m.seen(View::Isometric).0),
                long(&m.hidden(View::Isometric)),
            )
        };
        let (seen, hidden) = of(&m);
        assert!(hidden > 0.0);
        assert!((seen - hidden * 3.0).abs() < 0.1, "{seen} {hidden}");
        // Another one behind it shows there too.
        m.block([2.0, 4.0], [-4.0, -2.0], [2.0, 4.0]);
        assert!((long(&m.hidden(View::Front)) - 8.0).abs() < 0.1);
    }

    #[test]
    fn a_net_has_every_edge_and_corner_that_is_seen() {
        let mut m = Mesh::default();
        m.block([0.0, 10.0], [0.0, 5.0], [0.0, 8.0]);
        let (lines, corners) = m.net(View::Isometric);
        // All but the three edges that meet in the corner behind it, and that.
        assert_eq!((lines.len(), corners.len()), (9, 7));
        // A round one has lines that aren't drawn otherwise.
        let mut m = Mesh::default();
        m.pipe([0.0; 3], [0.0, 0.0, 10.0], 5.0, 12);
        let (lines, _) = m.net(View::Front);
        let lines = long(&lines);
        assert!(lines > long(&m.seen(View::Front).0) + 30.0, "{lines}");
    }

    #[test]
    fn a_line_on_a_side_is_seen_only_from_there() {
        let mut m = Mesh::new(0.0);
        m.block([0.0, 10.0], [0.0, 5.0], [0.0, 10.0]);
        m.wire([[2.0, 5.0, 5.0], [8.0, 5.0, 5.0]]);
        assert!((long(&m.seen(View::Front).0) - 46.0).abs() < 0.01);
        m.map(|[x, y, z]| [-x, -y, z], false);
        assert!((long(&m.seen(View::Front).0) - 40.0).abs() < 0.01);
    }

    #[test]
    fn a_pot_is_an_outline_from_the_front_and_circles_from_above() {
        let mut m = Mesh::new(17.0);
        m.round(0.0, 0.0, 48, &[(8.0, 0.0, true), (10.0, 30.0, true)]);
        m.map(
            |[x, y, z]| {
                let p = pt(x, y).turned(17.0, Pt::default());
                [p.x, p.y, z]
            },
            false,
        );
        let (lines, _) = m.seen(View::Front);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!((long(&lines) - 36.0 - 2.0 * 30.07).abs() < 0.1);
        assert!((long(&m.seen(View::Above).0) - 62.8).abs() < 0.3);
    }

    #[test]
    fn a_bar_has_both_its_outlines_however_its_turned_and_ends() {
        let three = End::Corner([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0]]);
        for turn in 0..720 {
            for end in [End::Flat, End::Inside, three] {
                let mut m = Mesh::default();
                let bar = [[0.0, -40.0, 28.0], [0.0, 40.0, 28.0]];
                m.welded(&bar, 1.6, [End::Inside, end]);
                let (sin, cos) = (f64::from(turn) * 0.25 + 0.1).to_radians().sin_cos();
                m.map(|[x, y, z]| [x * cos - y * sin, x * sin + y * cos, z], false);
                let lines = m.seen(View::Above).0;
                assert!(long(&lines) > 2.0 * 76.0, "{turn} {end:?} {lines:?}");
            }
        }
    }

    #[test]
    fn three_bars_that_meet_are_closed_at_their_corner() {
        let [left, back, down] = [[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]];
        let mut m = Mesh::default();
        for (way, others) in [
            (left, [back, down]),
            (back, [left, down]),
            (down, [left, back]),
        ] {
            let bar = [[0.0; 3], way.map(|v| v * 30.0)];
            m.welded(&bar, 1.6, [End::Corner(others), End::Flat]);
        }
        assert!(m.edges.values().all(|e| e.sides.len() == 2));
        // Each has its end, and nothing else is seen of where they meet.
        assert_eq!(m.edges.values().filter(|e| e.is_sharp).count(), 3 * 16);
    }
}
