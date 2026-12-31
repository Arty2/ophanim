//! The standing and the sitting person and the child from every side but the one they're drawn
//! from by hand: made of slices measured in those drawings, which are so what's seen of them from there.
//!
//! Centimetres: along the drawing, up, and before it, as it lies on the paper.

use std::borrow::Cow;
use std::sync::OnceLock;

use crate::body::mix;
use crate::build::{self, BUILDS, Build, Face, KIDS};
use crate::flesh::{self, Block, Corner, Spot};
use crate::front::{self, Region};
use crate::furniture::{self, ChairPart};
use crate::geom::{Bounds, Pt, pt};
use crate::mesh::{Mesh, View};
use crate::model::Kind;
use crate::outline::{contour, hull, is_in, joined, outline};
use crate::sight::Sight;
use crate::solid::Layer;
use crate::still::Still;

/// A slice of a body: where it's cut at one side and at the other, as they're drawn, how far
/// before the drawing its middle is, and how thick it is from there, to each side.
type Slice = [f64; 6];

/// A foot on the floor, seen from above: the middle of its heel and of its toes, and half of
/// how wide it is.
#[derive(Clone)]
struct Foot {
    heel: [f64; 2],
    toes: [f64; 2],
    half: f64,
}

/// A limb, from where it's on the body.
#[derive(Clone)]
pub(crate) struct Limb {
    slices: Cow<'static, [Slice]>,
    foot: Option<Foot>,
    /// The thumb, which has a chain of its own.
    thumb: Cow<'static, [Slice]>,
    /// How many of its first slices are one with the body.
    joint: usize,
    /// What its last slices, a neck and a head, look like; without one all are round.
    face: Option<Head>,
}

#[derive(Clone)]
pub(crate) struct Figure {
    /// The pelvis up to the head.
    body: Limb,
    limbs: [Limb; 4],
    /// Hair and a bun.
    more: Vec<Limb>,
    /// Where the middle of the drawing is, about which they're turned.
    middle: f64,
    /// Half of how thick the body, the legs and the arms are at most.
    deep: [f64; 3],
}

static STANDING: Figure = Figure {
    body: Limb {
        slices: Cow::Borrowed(&[
            [-14.0, 88.5, 19.0, 88.0, -1.0, 9.5],
            [-20.0, 92.0, 22.3, 92.0, -1.0, 11.0],
            [-15.0, 103.0, 15.5, 103.0, 0.0, 9.5],
            [-11.0, 113.0, 11.0, 113.0, 0.5, 8.5],
            [-15.5, 127.0, 17.5, 126.5, 0.5, 10.5],
            [-19.0, 139.0, 23.0, 137.0, 0.5, 11.0],
            // Nearly as deep as the chest, for shoulders to show from aside under the neck.
            [-22.0, 150.5, 18.0, 153.5, -0.3, 9.3],
            [-5.0, 156.0, 5.0, 156.0, 0.0, 5.6],
            [-4.0, 161.0, 4.0, 161.0, 0.5, 5.0],
            [-8.0, 165.0, 8.0, 166.0, 1.5, 8.0],
            [-9.0, 175.0, 8.0, 178.0, 0.5, 9.0],
            [-5.0, 182.0, 2.0, 183.0, 0.0, 4.5],
        ]),
        foot: None,
        thumb: Cow::Borrowed(&[]),
        joint: 0,
        face: None,
    },
    limbs: [
        Limb {
            slices: Cow::Borrowed(&[
                // Up into the hip, or it would end in a ledge from aside.
                [-10.0, 107.0, -5.0, 107.0, 0.0, 5.0],
                [-20.0, 92.0, 4.4, 90.0, -1.0, 9.5],
                [-20.0, 82.0, 3.4, 82.0, -0.5, 9.5],
                [-20.0, 74.0, 2.3, 74.0, 0.0, 9.0],
                [-17.1, 64.0, 1.0, 64.0, 0.5, 8.2],
                [-13.0, 50.0, -3.0, 49.0, 1.0, 6.2],
                [-17.0, 35.0, -2.0, 36.0, -1.0, 6.2],
                [-15.0, 10.0, -8.0, 10.0, -1.5, 4.0],
            ]),
            foot: Some(Foot {
                heel: [-8.0, -4.0],
                toes: [-24.0, 11.0],
                half: 4.0,
            }),
            thumb: Cow::Borrowed(&[]),
            joint: 2,
            face: None,
        },
        Limb {
            slices: Cow::Borrowed(&[
                [4.0, 107.0, 9.0, 107.0, 0.0, 5.0],
                [2.5, 90.0, 21.5, 93.5, -1.0, 9.5],
                [6.5, 82.0, 25.8, 82.0, -0.5, 9.5],
                [11.5, 73.5, 28.0, 75.0, 0.0, 9.0],
                [15.0, 62.0, 28.0, 64.0, 0.5, 8.2],
                [18.0, 52.0, 28.0, 54.0, 1.0, 6.2],
                [25.0, 38.0, 36.0, 37.0, -1.0, 6.2],
                [30.0, 11.0, 37.0, 11.0, -1.5, 4.0],
            ]),
            foot: Some(Foot {
                heel: [32.0, -4.0],
                toes: [48.0, 11.0],
                half: 4.0,
            }),
            thumb: Cow::Borrowed(&[]),
            joint: 2,
            face: None,
        },
        Limb {
            slices: Cow::Borrowed(&[
                // Along the shoulder into the body, or there'd be a step between them.
                [-10.0, 154.6, -9.0, 146.0, 0.0, 6.0],
                [-26.0, 151.0, -15.0, 149.0, 0.0, 5.5],
                [-31.5, 146.0, -18.0, 143.0, 0.0, 6.2],
                [-34.7, 137.0, -19.6, 137.0, -0.3, 5.8],
                [-37.0, 119.0, -28.0, 117.0, -1.0, 4.6],
                [-40.0, 98.0, -33.0, 97.0, 2.0, 3.2],
                [-40.8, 93.0, -28.6, 91.6, 3.0, 3.4],
                [-42.0, 86.0, -29.4, 86.0, 3.6, 3.4],
                [-38.0, 76.0, -31.0, 79.0, 4.0, 2.4],
            ]),
            foot: None,
            thumb: Cow::Borrowed(&[
                [-33.6, 96.6, -30.0, 88.5, 3.0, 2.6],
                [-27.0, 82.8, -23.4, 86.2, 3.5, 1.8],
            ]),
            joint: 2,
            face: None,
        },
        Limb {
            slices: Cow::Borrowed(&[
                [5.0, 156.0, 23.0, 137.0, 0.0, 6.5],
                [17.0, 158.0, 28.0, 147.6, 0.0, 6.5],
                // The upper arm goes up and ahead, and the forearm up and a little back.
                [17.6, 161.0, 31.0, 157.0, 4.5, 5.8],
                [21.0, 181.0, 30.0, 180.0, 14.0, 4.6],
                [20.0, 202.0, 27.0, 202.0, 6.4, 3.2],
                [20.0, 213.0, 35.0, 213.0, 2.4, 3.4],
                [21.0, 223.0, 33.0, 224.0, -1.4, 3.0],
                [24.0, 225.4, 28.5, 225.4, -2.2, 2.0],
            ]),
            foot: None,
            thumb: Cow::Borrowed(&[
                [12.0, 207.0, 13.0, 212.0, 4.8, 1.8],
                [21.0, 203.0, 21.0, 213.0, 4.2, 2.4],
            ]),
            joint: 1,
            face: None,
        },
    ],
    more: Vec::new(),
    middle: 4.5,
    deep: [14.0, 9.0, 5.5],
};

/// Facing along the drawing, so that their right side is before it.
static SITTING: Figure = Figure {
    body: Limb {
        slices: Cow::Borrowed(&[
            [6.0, 45.5, 26.0, 46.5, 0.0, 16.0],
            [3.0, 54.0, 28.0, 55.0, 0.0, 17.0],
            [4.0, 66.0, 26.5, 66.0, 0.0, 13.5],
            [1.8, 75.0, 24.0, 75.0, 0.0, 13.5],
            [0.0, 84.0, 22.8, 84.0, 0.0, 15.0],
            [2.4, 96.0, 20.4, 96.0, 0.0, 17.0],
            [7.6, 104.0, 18.8, 104.5, 0.0, 10.5],
            [10.5, 107.4, 18.2, 107.4, 0.0, 5.6],
            [13.0, 113.0, 19.0, 112.0, 0.0, 4.6],
            [13.0, 113.2, 24.0, 113.0, 0.0, 4.8],
            [10.0, 118.0, 27.0, 118.0, 0.0, 7.6],
            [9.0, 128.0, 26.0, 129.0, 0.0, 7.8],
            [14.0, 134.0, 21.0, 135.0, 0.0, 4.2],
        ]),
        foot: None,
        thumb: Cow::Borrowed(&[]),
        joint: 0,
        face: None,
    },
    limbs: [
        // The right leg is a step ahead of the left one.
        Limb {
            slices: Cow::Borrowed(&[
                [9.0, 45.2, 11.0, 61.0, 8.5, 8.0],
                [24.0, 46.2, 26.0, 67.5, 10.0, 8.0],
                [39.6, 47.3, 42.0, 64.5, 12.0, 7.2],
                [50.0, 48.2, 56.0, 61.5, 13.3, 6.2],
                [54.8, 48.7, 66.3, 55.0, 14.0, 5.6],
                [55.2, 43.0, 64.7, 46.0, 14.0, 5.2],
                [55.5, 37.0, 65.9, 37.0, 14.0, 5.2],
                [57.5, 24.0, 67.7, 25.0, 14.0, 4.8],
                [64.3, 9.0, 70.5, 9.0, 14.0, 3.4],
            ]),
            foot: Some(Foot {
                heel: [63.2, 13.6],
                toes: [75.8, 19.4],
                half: 3.9,
            }),
            thumb: Cow::Borrowed(&[]),
            joint: 1,
            face: None,
        },
        Limb {
            slices: Cow::Borrowed(&[
                [9.0, 45.2, 11.0, 61.0, -8.5, 8.0],
                [24.0, 46.2, 26.0, 67.5, -10.0, 8.0],
                [36.0, 46.6, 40.0, 64.8, -11.8, 7.2],
                [42.0, 45.4, 53.0, 61.0, -13.0, 6.2],
                [46.0, 41.5, 57.0, 52.0, -13.6, 5.6],
                [45.7, 36.0, 55.3, 37.0, -13.6, 5.2],
                [44.5, 28.0, 53.3, 28.0, -13.6, 4.9],
                [47.3, 10.0, 52.5, 9.6, -13.6, 3.4],
            ]),
            foot: Some(Foot {
                heel: [44.2, -13.2],
                toes: [56.8, -19.0],
                half: 3.9,
            }),
            thumb: Cow::Borrowed(&[]),
            joint: 1,
            face: None,
        },
        // The right hand hangs over its knee, and the left one lies across the other.
        Limb {
            slices: Cow::Borrowed(&[
                // From the chest, so that there's no crease between them.
                [9.0, 104.0, 20.4, 92.0, 8.0, 5.0],
                [8.5, 99.5, 19.9, 102.0, 15.0, 3.2],
                [10.5, 94.0, 22.4, 95.0, 18.0, 5.2],
                [14.0, 86.0, 25.6, 86.7, 20.5, 5.0],
                [18.0, 72.0, 30.5, 77.5, 22.8, 4.5],
                [34.2, 64.0, 36.8, 72.0, 21.0, 4.0],
                [49.5, 61.2, 49.0, 66.2, 18.2, 3.0],
                [54.0, 60.0, 54.6, 66.2, 18.5, 4.0],
                [59.5, 58.0, 61.3, 63.6, 18.0, 3.8],
                [61.4, 57.2, 65.2, 60.0, 17.5, 3.1],
                [62.2, 56.8, 65.4, 58.0, 17.5, 2.0],
            ]),
            foot: None,
            thumb: Cow::Borrowed(&[]),
            joint: 2,
            face: None,
        },
        Limb {
            slices: Cow::Borrowed(&[
                // From the chest, so that there's no crease between them.
                [9.0, 104.0, 20.4, 92.0, -8.0, 5.0],
                [8.5, 101.0, 19.2, 103.6, -14.6, 3.2],
                [10.5, 96.0, 21.9, 96.2, -17.0, 5.2],
                [14.0, 87.0, 25.0, 87.0, -21.0, 5.0],
                [18.5, 73.0, 30.0, 77.5, -24.0, 4.5],
                [34.2, 64.5, 36.6, 71.5, -21.0, 4.0],
                [50.0, 61.0, 49.5, 66.0, -14.5, 3.2],
                [54.0, 60.0, 54.5, 65.2, -11.0, 4.0],
                [58.0, 58.6, 59.0, 62.6, -7.0, 3.2],
            ]),
            foot: None,
            thumb: Cow::Borrowed(&[]),
            joint: 2,
            face: None,
        },
    ],
    more: Vec::new(),
    middle: 34.85,
    deep: [14.0, 8.0, 5.0],
};

/// Standing with a hand up.
static CHILD: Figure = Figure {
    body: Limb {
        slices: Cow::Borrowed(&[
            [-10.0, 51.0, 12.0, 50.5, -0.5, 7.5],
            [-12.1, 56.0, 13.0, 56.0, -0.5, 8.0],
            [-10.0, 70.0, 11.0, 70.0, 0.8, 8.2],
            [-13.0, 84.0, 14.0, 81.0, 0.3, 7.8],
            [-14.5, 93.4, 13.5, 94.5, 0.0, 5.0],
            [-4.0, 97.0, 4.0, 97.0, 0.0, 4.0],
            [-4.0, 100.0, 4.0, 100.0, 0.3, 4.0],
            [-8.0, 103.5, 8.0, 103.0, 0.8, 8.0],
            [-9.2, 112.0, 9.7, 109.5, 0.0, 9.8],
            [-7.5, 119.5, 8.5, 118.0, -0.3, 7.8],
            [0.0, 121.5, 3.5, 121.3, 0.0, 2.0],
        ]),
        foot: None,
        thumb: Cow::Borrowed(&[]),
        joint: 0,
        face: None,
    },
    limbs: [
        Limb {
            slices: Cow::Borrowed(&[
                // Up into the hip, or it would end in a ledge from aside.
                [-7.0, 67.0, -3.0, 67.0, 0.0, 4.0],
                [-12.1, 55.0, 0.9, 53.0, -0.5, 7.0],
                [-12.5, 46.0, 0.0, 46.0, -0.2, 6.6],
                [-12.0, 29.0, -2.1, 29.0, 0.0, 5.0],
                [-11.0, 8.0, -5.0, 8.0, -1.0, 3.2],
            ]),
            foot: Some(Foot {
                heel: [-5.2, -3.5],
                toes: [-15.8, 8.2],
                half: 3.0,
            }),
            thumb: Cow::Borrowed(&[]),
            joint: 2,
            face: None,
        },
        Limb {
            slices: Cow::Borrowed(&[
                [3.0, 67.0, 8.0, 67.0, 0.0, 4.0],
                [-0.7, 53.0, 13.4, 54.0, -0.5, 7.0],
                [2.0, 46.0, 14.3, 46.0, -0.2, 6.6],
                [9.0, 28.0, 17.0, 27.0, 0.0, 5.0],
                [11.0, 8.5, 17.0, 9.0, -1.0, 3.2],
            ]),
            foot: Some(Foot {
                heel: [13.0, -3.3],
                toes: [26.0, 8.0],
                half: 3.0,
            }),
            thumb: Cow::Borrowed(&[]),
            joint: 2,
            face: None,
        },
        Limb {
            slices: Cow::Borrowed(&[
                // Along the shoulder into the body, or there'd be a step between them.
                [-6.0, 96.2, -5.0, 90.0, 0.0, 3.8],
                [-14.0, 93.8, -9.0, 91.0, 0.0, 4.0],
                [-20.0, 89.0, -13.0, 84.0, 0.0, 4.3],
                [-24.0, 76.0, -18.0, 72.0, 0.0, 4.0],
                [-27.0, 60.0, -20.0, 58.0, 0.6, 3.2],
                [-27.0, 50.0, -18.0, 50.0, 1.6, 3.0],
                [-22.6, 43.3, -21.0, 43.5, 2.0, 1.8],
            ]),
            foot: None,
            thumb: Cow::Borrowed(&[]),
            joint: 2,
            face: None,
        },
        Limb {
            slices: Cow::Borrowed(&[
                [5.0, 96.6, 6.0, 86.0, 0.0, 3.8],
                [12.5, 95.0, 11.0, 82.0, 0.0, 4.6],
                [15.0, 93.8, 15.0, 80.3, 0.0, 4.5],
                // Ahead to the elbow, and up and a little back from there.
                [21.0, 90.0, 21.0, 76.0, 2.8, 4.1],
                [28.0, 82.0, 28.0, 71.0, 6.4, 3.7],
                [28.4, 82.8, 34.0, 75.0, 8.0, 3.5],
                [33.0, 93.0, 39.0, 92.0, 3.0, 3.0],
                [31.8, 101.0, 38.5, 103.6, -0.6, 2.8],
                [34.3, 107.4, 35.8, 107.4, -2.3, 1.6],
            ]),
            foot: None,
            thumb: Cow::Borrowed(&[]),
            joint: 2,
            face: None,
        },
    ],
    more: Vec::new(),
    middle: 6.5,
    deep: [9.0, 7.0, 4.0],
};

/// How high a foot is where it's as long as on the floor.
const SOLE: f64 = 3.0;
/// How many corners a slice has.
const ROUND: usize = 16;

/// The corners around a slice.
fn around([ax, ay, bx, by, before, half]: Slice) -> Vec<Spot> {
    let corner = |i: usize| {
        let (sin, cos) = (i as f64 / ROUND as f64 * std::f64::consts::TAU).sin_cos();
        let part = 0.5 - cos * 0.5;
        [
            bx + (ax - bx) * part,
            by + (ay - by) * part,
            before + sin * half,
        ]
    };
    (0..ROUND).map(corner).collect()
}

/// How the head of who sits is shaped: they're drawn from their side, with their profile, so
/// it's only flatter before it.
const ASIDE: f64 = 0.6;

/// What a neck and a head look like, for which of the body's last slices.
#[derive(Clone, Copy)]
enum Head {
    /// Out of the drawing.
    Ahead(Face, usize),
    /// Along it.
    Aside(usize),
}

impl Head {
    /// The corners around a slice of that head, nearly flat before it and round behind: that
    /// with this number, from the neck up.
    fn around(self, slice: Slice, number: usize) -> Vec<Spot> {
        let mut ring = around(slice);
        let [ax, _, bx, _, _, half] = slice;
        for (i, [x, y, before]) in ring.iter_mut().enumerate() {
            let (sin, cos) = (i as f64 / ROUND as f64 * std::f64::consts::TAU).sin_cos();
            match self {
                Self::Aside(_) => {
                    let part = if cos > 0.0 { cos.powf(ASIDE) } else { cos };
                    *x = (ax + bx) / 2.0 + (bx - ax) / 2.0 * part;
                }
                Self::Ahead(face, _) => {
                    let [ahead, lower] = face.at(number, sin);
                    *before = half * ahead;
                    *y -= half * lower;
                }
            }
        }
        ring
    }

    fn many(self) -> usize {
        match self {
            Self::Ahead(_, many) | Self::Aside(many) => many,
        }
    }
}

impl Foot {
    /// Its corners so high up, each to the same side as those of a slice are: a block with
    /// blunt toes.
    fn around(&self, up: f64) -> Vec<Spot> {
        let [heel, toes] = [self.heel, self.toes].map(|[x, y]| pt(x, y));
        let (middle, along) = (heel.lerp(toes, 0.5), toes - heel);
        let long = along.len().max(1e-6);
        let along = along * (1.0 / long);
        let corner = |i: usize| {
            let (sin, cos) = (i as f64 / ROUND as f64 * std::f64::consts::TAU).sin_cos();
            let ahead = cos * along.x + sin * along.y;
            let aside = sin * along.x - cos * along.y;
            let far = (long / 2.0 / ahead.abs().max(1e-6)).min(self.half / aside.abs().max(1e-6));
            [middle.x + cos * far, up, middle.y + sin * far]
        };
        (0..ROUND).map(corner).collect()
    }
}

/// A corner as it's seen, and how near it is.
pub(crate) type Seen = (Pt, f64);

/// Between two slices, without hollows.
struct Piece {
    flat: Vec<Pt>,
    bounds: Bounds,
    sides: Vec<[Seen; 3]>,
}

impl Piece {
    fn between(a: &[Spot], b: &[Spot], see: &impl Fn(Spot) -> Seen) -> Self {
        let [a, b] = [a, b].map(|ring| ring.iter().map(|s| see(*s)).collect::<Vec<_>>());
        let mut sides = Vec::new();
        for i in 0..ROUND {
            let k = (i + 1) % ROUND;
            sides.extend([[a[i], a[k], b[i]], [b[i], a[k], b[k]]]);
            sides.extend([&a, &b].map(|ring| [ring[0], ring[i], ring[k]]));
        }
        let points: Vec<_> = a.iter().chain(&b).map(|(p, _)| *p).collect();
        let flat = hull(&points);
        let bounds =
            Bounds::around(flat.iter().copied()).unwrap_or(Bounds::of(points[0], points[0]));
        Self {
            flat,
            bounds,
            sides,
        }
    }

    fn is_at(&self, p: Pt) -> bool {
        self.bounds.meets(&Bounds::of(p, p), 0.0) && is_in(&self.flat, p)
    }

    /// How near its back and its front are there.
    fn reach(&self, p: Pt) -> Option<[f64; 2]> {
        let at = self.bounds.meets(&Bounds::of(p, p), 0.0);
        at.then(|| reach(&self.sides, p)).flatten()
    }

    /// Just past its outline from a point of that: where two have the same one, neither is
    /// behind the other there.
    fn beyond(&self, p: Pt) -> Pt {
        /// Centimetres.
        const PAST: f64 = 0.15;
        let out = p - self.middle();
        p + out * (PAST / out.len().max(1e-9))
    }

    fn middle(&self) -> Pt {
        let sum = self.flat.iter().fold(Pt::default(), |a, b| a + *b);
        sum * (1.0 / self.flat.len() as f64)
    }

    /// How near its outline is at a point of that.
    fn edge(&self, p: Pt) -> f64 {
        let middle = self.middle();
        // On the outline itself it may be beside every side.
        let near = [0.02, 0.1, 0.5].map(|by| self.reach(p.lerp(middle, by)));
        let near = near.into_iter().flatten().next();
        near.map_or(f64::MIN, |[back, front]| (back + front) / 2.0)
    }
}

/// How near the farthest and the nearest of some triangles are at a point.
fn reach(sides: &[[Seen; 3]], p: Pt) -> Option<[f64; 2]> {
    let mut found: Option<[f64; 2]> = None;
    for [(a, near_a), (b, near_b), (c, near_c)] in sides {
        let turns = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        let whole = turns(*a, *b, *c);
        if whole.abs() < 1e-9 {
            continue;
        }
        let (u, v) = (turns(p, *b, *c) / whole, turns(*a, p, *c) / whole);
        let w = 1.0 - u - v;
        if u.min(v).min(w) < -1e-9 {
            continue;
        }
        let near = u * near_a + v * near_b + w * near_c;
        let [back, front] = found.unwrap_or([near; 2]);
        found = Some([back.min(near), front.max(near)]);
    }
    found
}

impl Limb {
    /// The slices of it, and those of its thumb.
    pub(crate) fn chains(&self) -> [Vec<Vec<Spot>>; 2] {
        let [mut rings, thumb] = [&self.slices, &self.thumb]
            .map(|slices| slices.iter().map(|s| around(*s)).collect::<Vec<_>>());
        if let Some(face) = self.face {
            let from = rings.len().saturating_sub(face.many());
            for (i, ring) in rings[from..].iter_mut().enumerate() {
                *ring = face.around(self.slices[from + i], i);
            }
        }
        if let Some(foot) = &self.foot {
            rings.extend([SOLE, 0.0].map(|up| foot.around(up)));
        }
        [rings, thumb]
    }

    /// Its blocks, with a foot that's a little too large: what's thin loses its corners in the
    /// grid of the skin.
    fn blocks(&self) -> Vec<Block> {
        const LARGER: f64 = 1.0;
        let mut limb = self.clone();
        if let Some(Foot { heel, toes, half }) = &mut limb.foot {
            let way = pt(toes[0] - heel[0], toes[1] - heel[1]);
            let way = way * (LARGER / way.len().max(1e-6));
            *heel = [heel[0] - way.x, heel[1] - way.y];
            *toes = [toes[0] + way.x, toes[1] + way.y];
            *half += LARGER / 2.0;
        }
        limb.pairs(Block::between)
    }

    /// Something of each two slices that follow each other.
    fn pairs<T>(&self, of: impl Fn(&[Spot], &[Spot]) -> T) -> Vec<T> {
        let chains = self.chains();
        let pairs = chains.iter().flat_map(|rings| rings.windows(2));
        pairs.map(|w| of(&w[0], &w[1])).collect()
    }
}

/// Everyone there's a drawing of: the people, the children and the one who sits.
const EVERYONE: usize = BUILDS.len() + KIDS.len() + 1;

/// Which of [`EVERYONE`] it is.
fn place_of(kind: Kind, number: u64) -> Option<usize> {
    match kind {
        Kind::Person => Some(build::place(false, number)),
        Kind::Child => Some(BUILDS.len() + build::place(true, number)),
        Kind::Sitting => Some(EVERYONE - 1),
        _ => None,
    }
}

impl Figure {
    /// Made once for each.
    fn of(kind: Kind, number: u64) -> Option<&'static Self> {
        static MADE: [OnceLock<Figure>; EVERYONE] = [const { OnceLock::new() }; EVERYONE];
        let place = place_of(kind, number)?;
        let own = MADE.get(place)?;
        let is_child = kind == Kind::Child;
        let build = Build::drawn(is_child, number);
        Some(own.get_or_init(|| {
            let mut new = match kind {
                Kind::Sitting => SITTING.clone(),
                Kind::Person if build == BUILDS[0] => STANDING.clone(),
                _ => Self::drawn(kind, number, &build),
            };
            // A child has one slice more at the top.
            new.body.face = Some(match kind {
                Kind::Sitting => Head::Aside(4),
                Kind::Child => Head::Ahead(build.face, 5),
                _ => Head::Ahead(build.face, 4),
            });
            new.fit(kind, number);
            new
        }))
    }

    /// Makes it exactly as wide and as high from the front as they're drawn, which is how large
    /// someone is said to be.
    fn fit(&mut self, kind: Kind, number: u64) {
        /// A foot gets no wider, only longer, so it takes a few times.
        const TIMES: usize = 8;
        let around = |lines: &[Vec<Pt>]| Bounds::around(lines.iter().flatten().copied());
        let Some(to) = furniture::front(kind, number).and_then(|d| around(&d.lines)) else {
            return;
        };
        let (middle, high) = (to.center().x, to.height());
        for _ in 0..TIMES {
            let rings = self.parts().flat_map(Limb::chains).flatten().flatten();
            let Some(own) = Bounds::around(rings.map(|[x, y, _]| pt(x - self.middle, y))) else {
                return;
            };
            // Behind who sits their chair goes farther.
            let from = if kind == Kind::Sitting {
                0.0
            } else {
                own.min.x
            };
            let to_from = if kind == Kind::Sitting {
                0.0
            } else {
                to.min.x - middle
            };
            let wide = (to.max.x - middle - to_from) / (own.max.x - from);
            let tall = high / own.max.y;
            let at = |x: f64| self.middle + to_from + (x - self.middle - from) * wide;
            let limbs = std::iter::once(&mut self.body).chain(&mut self.limbs);
            for limb in limbs.chain(&mut self.more) {
                let slices = limb.slices.to_mut().iter_mut().chain(limb.thumb.to_mut());
                for [ax, ay, bx, by, ..] in slices {
                    (*ax, *bx) = (at(*ax), at(*bx));
                    (*ay, *by) = (*ay * tall, *by * tall);
                }
                if let Some(foot) = &mut limb.foot {
                    (foot.heel[0], foot.toes[0]) = (at(foot.heel[0]), at(foot.toes[0]));
                }
            }
        }
    }

    /// Someone of another build, as tall and in the place they're drawn.
    fn drawn(kind: Kind, number: u64, build: &Build) -> Self {
        let is_child = kind == Kind::Child;
        let mut new = Self::built(is_child, build);
        new.scale(if is_child { 1.0 } else { build.tall });
        let drawn = furniture::front(kind, number);
        let around = drawn.and_then(|d| Bounds::around(d.lines.into_iter().flatten()));
        new.middle = around.map_or(new.middle, |b| b.center().x);
        new
    }

    /// Someone of another build, as their drawing is made out of the usual one, and as high.
    pub(crate) fn built(is_child: bool, build: &Build) -> Self {
        /// How much deeper a breast is, centimetres, how high the slice of the usual person is
        /// that it's in, and how much higher that is with it.
        const BREAST: (f64, f64, f64) = (2.7, 127.0, 6.5);
        /// How high the slice above that is, which goes over into it, and how much of it.
        const OVER: (f64, f64) = (139.0, 0.5);
        /// How much wider the chest gets on each side as it's higher.
        const WIDENS: f64 = 0.35;
        /// How much of how narrow a head's own shape is it has from the side too.
        const DEEP: f64 = 0.4;
        /// Where the arm that hangs meets the body, and its elbow at that side.
        const ARMPIT: (f64, f64) = (-19.0, 139.0);
        const INNER_ELBOW: (f64, f64) = (-28.0, 117.0);
        let unshaped = Build {
            skull: build::DRAWN.skull,
            ..*build
        };
        let mut new = if is_child { &CHILD } else { &STANDING }.clone();
        let regions = [
            Region::Body,
            Region::LeftLeg,
            Region::RightLeg,
            Region::Hanging,
            Region::Lifted,
        ];
        let limbs = std::iter::once(&mut new.body).chain(&mut new.limbs);
        for (limb, region) in limbs.zip(regions) {
            // How many of an arm's first slices are in the shoulder, and move with the body as
            // the drawing's corners do there.
            let inner = match region {
                Region::Hanging if !is_child => 3,
                Region::Hanging | Region::Lifted if is_child => 2,
                Region::Lifted => 1,
                _ => 0,
            };
            let slices = limb.slices.to_mut().iter_mut().chain(limb.thumb.to_mut());
            for (i, slice) in slices.enumerate() {
                let region = if i < inner { Region::Body } else { region };
                let to = |x: f64, y: f64| front::moved(is_child, region, pt(x, y), build);
                let [mut ax, mut ay, mut bx, mut by, before, half] = *slice;
                let is_breast = !is_child && region == Region::Body && ay == BREAST.1;
                if is_breast {
                    let up = BREAST.2 * build.breast;
                    (ax, bx) = (ax - up * WIDENS, bx + up * WIDENS);
                    (ay, by) = (ay + up, by + up);
                }
                let (a, mut b) = (to(ax, ay), to(bx, by));
                if !is_child && region == Region::Hanging && i == inner {
                    // From the armpit, which is the body's, straight on to the arm, or a thick arm
                    // would fill it.
                    let armpit = front::moved(false, Region::Body, pt(ARMPIT.0, ARMPIT.1), build);
                    let elbow = to(INNER_ELBOW.0, INNER_ELBOW.1);
                    b = armpit.lerp(elbow, (ARMPIT.1 - by) / (ARMPIT.1 - INNER_ELBOW.1));
                }
                // As much thicker as it's wider, but a head that's narrower of its own is nearly as
                // deep.
                let plain = |x, y| front::moved(is_child, region, pt(x, y), &unshaped);
                let usual = plain(ax, ay).dist(plain(bx, by));
                let k = usual / pt(ax, ay).dist(pt(bx, by)) * (a.dist(b) / usual).powf(DEEP);
                let is_over = !is_child && region == Region::Body && slice[1] == OVER.0;
                let part = f64::from(u8::from(is_breast)) + OVER.1 * f64::from(u8::from(is_over));
                let more = BREAST.0 * build.breast * part;
                // Only the back is elsewhere, not the belly.
                let is_back = matches!(region, Region::Body | Region::LeftLeg | Region::RightLeg);
                let hollow = if is_back && i >= inner {
                    hollow(slice[1]) * build.back / 2.0
                } else {
                    0.0
                };
                *slice = [
                    a.x,
                    a.y,
                    b.x,
                    b.y,
                    before + more + hollow,
                    half * k + more - hollow,
                ];
            }
            if let Some(foot) = &mut limb.foot {
                let to = |x: f64, y: f64| front::moved(is_child, region, pt(x, y), build);
                let was = foot.heel[0] - foot.toes[0];
                for end in [&mut foot.heel, &mut foot.toes] {
                    end[0] = to(end[0], SOLE).x;
                }
                let k = (foot.heel[0] - foot.toes[0]) / was;
                foot.heel[1] *= k;
                foot.toes[1] *= k;
                foot.half *= k;
            }
        }
        new.more = all_hair(is_child, build);
        // A child has one slice more at the top.
        new.body.face = Some(Head::Ahead(build.face, if is_child { 5 } else { 4 }));
        new
    }

    pub(crate) fn body(&self) -> &Limb {
        &self.body
    }

    /// The leg and the arm at the left of the drawing, which hang straight down.
    pub(crate) fn leg_and_arm(&self) -> [&Limb; 2] {
        [&self.limbs[0], &self.limbs[2]]
    }

    /// Those at the right: the leg that stands farther out, and the arm that's raised.
    pub(crate) fn other_leg_and_arm(&self) -> [&Limb; 2] {
        [&self.limbs[1], &self.limbs[3]]
    }

    pub(crate) fn hair(&self) -> impl Iterator<Item = &Limb> {
        self.more.iter()
    }

    fn scale(&mut self, k: f64) {
        let limbs = std::iter::once(&mut self.body).chain(&mut self.limbs);
        for limb in limbs.chain(&mut self.more) {
            let slices = limb.slices.to_mut().iter_mut().chain(limb.thumb.to_mut());
            slices.flatten().for_each(|v| *v *= k);
            if let Some(foot) = &mut limb.foot {
                let ends = foot.heel.iter_mut().chain(&mut foot.toes);
                ends.chain([&mut foot.half]).for_each(|v| *v *= k);
            }
        }
        self.middle *= k;
        self.deep = self.deep.map(|v| v * k);
    }

    /// The body, the limbs, and their hair.
    fn parts(&self) -> impl Iterator<Item = &Limb> {
        std::iter::once(&self.body)
            .chain(&self.limbs)
            .chain(&self.more)
    }
}

/// How much further in a hollow back is so high up, and a full bottom further out, centimetres.
fn hollow(y: f64) -> f64 {
    const BACK: [[f64; 2]; 9] = [
        [50.0, 0.0],
        [74.0, 1.0],
        [82.0, -1.5],
        [92.0, -3.5],
        [103.0, 1.0],
        [113.0, 6.5],
        [127.0, 5.0],
        [139.0, 0.5],
        [155.0, 0.0],
    ];
    let mut at = 0.0;
    for [[from, was], [to, is]] in BACK.array_windows() {
        if y > *from {
            at = mix(*was, *is, ((y - from) / (to - from)).min(1.0));
        }
    }
    at
}

/// What's on the head, and one with it.
fn on_head(slices: Vec<Slice>) -> Limb {
    Limb {
        joint: slices.len(),
        face: None,
        slices: Cow::Owned(slices),
        foot: None,
        thumb: Cow::Borrowed(&[]),
    }
}

/// All the hair someone has: what's tied is the last.
fn all_hair(is_child: bool, build: &Build) -> Vec<Limb> {
    let loose = [hair(is_child, build), bun(is_child, build)];
    let mut all: Vec<_> = loose.into_iter().flatten().collect();
    if build.tails > 0.02 {
        all.extend([1.0, -1.0].map(|way| tail(way, is_child, build)));
    }
    all
}

/// Hair down to the jaw, as it's drawn, between that and the head.
fn hair(is_child: bool, build: &Build) -> Option<Limb> {
    /// Each slice on the head, and of the hair.
    const PERSON: &[[Slice; 2]] = &[
        // Its ends flick outwards, and farthest at the back.
        [
            [-7.0, 163.0, 7.0, 163.0, 0.0, 6.0],
            [-7.0, 158.8, 6.0, 160.2, -5.0, 6.5],
        ],
        [
            [-8.0, 164.0, 8.0, 164.0, 0.0, 7.0],
            [-13.4, 160.4, 13.2, 162.4, -7.0, 9.0],
        ],
        [
            [-8.0, 165.0, 8.0, 165.0, 0.0, 7.2],
            [-14.6, 161.8, 14.6, 165.0, -7.4, 9.4],
        ],
        // Beside the face it's behind that.
        [
            [-8.3, 168.0, 8.0, 168.0, 0.5, 8.0],
            [-11.4, 166.6, 10.2, 169.0, -3.9, 8.3],
        ],
        [
            [-8.8, 173.0, 8.0, 174.0, 0.5, 8.5],
            [-10.0, 173.0, 9.5, 174.0, -3.4, 8.6],
        ],
        // The fringe is before it.
        [
            [-8.7, 176.0, 8.0, 177.0, 0.5, 9.0],
            [-9.2, 177.0, 9.0, 177.6, -0.2, 10.4],
        ],
        [
            [-5.0, 182.0, 2.0, 183.0, 0.0, 4.5],
            [-6.6, 182.6, 2.7, 184.5, -0.5, 6.0],
        ],
    ];
    const KID: &[[Slice; 2]] = &[
        [
            [-4.0, 98.0, 4.0, 98.0, 0.0, 4.0],
            [-8.5, 95.0, 8.5, 95.0, -5.0, 4.5],
        ],
        [
            [-8.0, 103.5, 8.0, 103.0, 0.8, 8.0],
            [-10.6, 104.0, 10.6, 104.0, -2.5, 8.5],
        ],
        [
            [-9.2, 112.0, 9.7, 109.5, 0.0, 9.8],
            [-12.0, 111.0, 12.0, 111.0, -1.5, 10.5],
        ],
        [
            [-7.5, 119.5, 8.5, 118.0, -0.3, 7.8],
            [-8.0, 119.8, 9.0, 119.8, -0.8, 8.0],
        ],
        [
            [-1.0, 121.5, 3.0, 121.5, 0.0, 2.0],
            [-1.0, 123.0, 3.0, 123.0, -0.5, 2.0],
        ],
    ];
    let slices = if is_child { KID } else { PERSON };
    let slices = slices.iter().enumerate().map(|(i, [head, hair])| {
        let part = build.long_hair;
        // Between which corners of the head's outline it is, from the jaw up to the top.
        let at: f64 = if is_child {
            [0.0, 0.5, 1.0, 1.0, 2.0][i]
        } else {
            [0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 2.0][i]
        };
        let own = [0, 5].map(|jaw: usize| {
            let corner = |up: f64| front::skull(jaw.abs_diff(up as usize), build);
            corner(at.floor()).lerp(corner(at.ceil()), at.fract())
        });
        let [ax, ay, bx, by, before, half] =
            std::array::from_fn(|i| head[i] + (hair[i] - head[i]) * part);
        let [a, b] = [pt(ax, ay) + own[0], pt(bx, by) + own[1]];
        if is_child {
            return [a.x, a.y, b.x, b.y, before, half];
        }
        let [a, b] = [a, b].map(|p| front::on_head(p, build));
        [a.x, a.y, b.x, b.y, before, half * build.head()]
    });
    (build.long_hair > 0.02).then(|| on_head(slices.collect()))
}

/// A tail of someone's hair, at one side.
fn tail(way: f64, is_child: bool, build: &Build) -> Limb {
    const TAIL: [Slice; 6] = [
        // Thin where it's tied, and to the back from there, past the head from the side.
        [7.5, 112.5, 7.5, 115.8, -3.5, 1.8],
        [10.0, 110.0, 11.5, 117.2, -6.0, 3.6],
        [11.2, 106.5, 18.0, 117.0, -8.5, 5.2],
        [12.0, 104.0, 22.0, 110.0, -10.0, 5.2],
        [14.2, 101.5, 22.0, 103.5, -11.0, 4.0],
        [17.4, 97.9, 19.4, 98.3, -11.5, 1.4],
    ];
    /// Where it's tied on the child's head and on the drawn person's, and how large it is there.
    const TIED: [Pt; 2] = [pt(8.5, 114.5), pt(8.5, 175.7)];
    const LARGE: f64 = 0.94;
    let turned = TAIL.map(|[ax, ay, bx, by, before, half]| {
        if is_child {
            return [ax * way, ay, bx * way, by, before, half];
        }
        let k = LARGE * build.tails;
        let to = |x: f64, y: f64| front::on_head((pt(x, y) - TIED[0]) * k + TIED[1], build);
        let (a, b, k) = (to(ax, ay), to(bx, by), k * build.head());
        [a.x * way, a.y, b.x * way, b.y, before * k, half * k]
    });
    on_head(turned.into())
}

/// A bun at the back of the head.
fn bun(is_child: bool, build: &Build) -> Option<Limb> {
    /// How far behind the middle of the head it is, centimetres.
    const BEHIND: [f64; 2] = [5.0, 7.5];
    let behind = BEHIND[usize::from(is_child)];
    let (middle, r) = front::bun(is_child, build)?;
    let slices = [-0.95, -0.5, 0.0, 0.5, 0.95].map(|at: f64| {
        let half = r * (1.0 - at * at).sqrt();
        let y = middle.y + r * at;
        [middle.x - half, y, middle.x + half, y, -behind, half]
    });
    Some(on_head(slices.into()))
}

/// The skin of the standing and of the sitting person and of the child, from the middle of
/// their foot.
pub(crate) fn skin(kind: Kind, number: u64) -> Option<&'static [[Corner; 3]]> {
    type Skin = OnceLock<Vec<[Corner; 3]>>;
    static MADE: [Skin; EVERYONE] = [const { OnceLock::new() }; EVERYONE];
    let figure = Figure::of(kind, number)?;
    let own = MADE.get(place_of(kind, number)?)?;
    Some(own.get_or_init(|| {
        let parts = figure.parts().map(Limb::blocks);
        // As wide as their lines go around them. Who sits is drawn with lines that hide each other.
        let mut drawn = if kind == Kind::Sitting {
            Vec::new()
        } else {
            let layers = someone(figure, Sight::level(0.0), None).layers;
            let pieces = layers.into_iter().flat_map(|layer| layer.pieces);
            outline(&[pieces.collect()])
        };
        drawn
            .iter_mut()
            .flatten()
            .for_each(|p| p.x += figure.middle);
        let mut skin = flesh::skin(&parts.collect::<Vec<_>>(), &drawn);
        for (at, _) in skin.iter_mut().flatten() {
            at[0] -= figure.middle;
        }
        skin
    }))
}

/// The body or a limb as it's seen.
pub(crate) struct Part {
    pieces: Vec<Piece>,
    /// How near its joint with the body is, if it's a limb.
    joint: Option<f64>,
    joined: usize,
}

impl Part {
    fn of(limb: &Limb, see: &impl Fn(Spot) -> Seen) -> Self {
        let near = limb.slices.iter().take(limb.joint + 1);
        let near = near
            .map(|[ax, ay, bx, by, before, _]| see([(ax + bx) / 2.0, (ay + by) / 2.0, *before]).1);
        Self {
            pieces: limb.pairs(|a, b| Piece::between(a, b, see)),
            joint: (limb.joint > 0).then(|| near.sum::<f64>() / (limb.joint + 1) as f64),
            joined: limb.joint,
        }
    }

    /// What's around those slices, of which so many are one with the body.
    pub(crate) fn around(rings: &[Vec<Spot>], joined: usize, see: &impl Fn(Spot) -> Seen) -> Self {
        let inner = rings.iter().take(joined + 1);
        let near: Vec<f64> = inner.flatten().map(|s| see(*s).1).collect();
        let pairs = rings.windows(2);
        Self {
            pieces: pairs.map(|w| Piece::between(&w[0], &w[1], see)).collect(),
            joint: (joined > 0).then(|| near.iter().sum::<f64>() / near.len() as f64),
            joined,
        }
    }

    /// A box, by a corner of it and the one across from that, each with 0 or 1 for the sides.
    pub(crate) fn block(corner: impl Fn([usize; 3]) -> Spot, see: &impl Fn(Spot) -> Seen) -> Self {
        let ring = |end: usize| -> Vec<Spot> {
            let sides = [[0, 0], [1, 0], [1, 1], [0, 1]];
            let corners = (0..ROUND).map(|i| sides[i * sides.len() / ROUND]);
            corners.map(|[a, b]| corner([end, a, b])).collect()
        };
        Self::around(&[ring(0), ring(1)], 0, see)
    }

    /// Its pieces without hollows, as they're seen.
    pub(crate) fn flat(&self) -> impl Iterator<Item = &Vec<Pt>> {
        self.pieces.iter().map(|p| &p.flat)
    }

    /// Whether that's where it's one with the body.
    fn is_joint(&self, p: Pt) -> bool {
        let mut pieces = self.pieces.iter().take(self.joined + 1);
        self.joint.is_some() && pieces.any(|piece| piece.is_at(p))
    }

    fn is_at(&self, p: Pt) -> bool {
        self.pieces.iter().any(|piece| piece.is_at(p))
    }

    fn front(&self, p: Pt) -> Option<f64> {
        let fronts = self.pieces.iter().filter_map(|piece| piece.reach(p));
        fronts.map(|[_, front]| front).reduce(f64::max)
    }
}

/// The chair under who sits, as it's seen.
pub(crate) struct Chair {
    lines: Vec<Vec<Pt>>,
    sides: Vec<[Seen; 3]>,
}

impl Chair {
    /// How far behind the middle of who sits that of their chair is.
    const BEHIND: f64 = 16.65;

    fn seen(sight: Sight) -> Self {
        let mut mesh = Mesh::new(0.0);
        for part in [
            ChairPart::Seat,
            ChairPart::Strip(0),
            ChairPart::Strip(1),
            ChairPart::Plank,
        ] {
            furniture::chair_part(&mut mesh, part);
        }
        let view = if sight.is_level() {
            View::Front
        } else {
            View::Isometric
        };
        let (sin, cos) = (sight.turn() + view.round()).to_radians().sin_cos();
        let middle = Kind::Chair.size()[0] / 20.0 + Self::BEHIND;
        let to = |[x, y, z]: Spot| {
            let x = x - middle;
            [x * cos - y * sin, x * sin + y * cos, z]
        };
        mesh.map(to, false);
        let k = 1.0 / sight.scale();
        let up = |p: Pt| pt(p.x, -p.y) * k;
        let (mut lines, _) = mesh.seen(view);
        lines.iter_mut().flatten().for_each(|p| *p = up(*p));
        let see = |(at, _): (Spot, Spot)| {
            let (p, near) = view.see(at);
            (up(p), near * k)
        };
        let sides = mesh.triangles().into_iter().map(|t| t.map(see));
        Self {
            lines,
            sides: sides.collect(),
        }
    }

    fn front(&self, p: Pt) -> Option<f64> {
        reach(&self.sides, p).map(|[_, front]| front)
    }

    /// How near one of its lines is there: as what's right beside it.
    fn edge(&self, p: Pt) -> f64 {
        const BESIDE: f64 = 0.15;
        let beside = [(1.0, 0.3), (-0.3, 1.0), (-1.0, -0.3), (0.3, -1.0)];
        let near = beside.map(|(x, y)| self.front(p + pt(x, y) * BESIDE));
        near.into_iter().flatten().fold(f64::MIN, f64::max)
    }
}

/// The parts of a line that show, found step by step.
fn shown(a: Pt, b: Pt, is_shown: impl Fn(Pt) -> bool) -> Vec<[Pt; 2]> {
    /// How long a step is, and how often the end of what shows is halved.
    const STEP: f64 = 1.0;
    const HALVED: usize = 6;
    let steps = (a.dist(b) / STEP).ceil().max(1.0) as usize;
    let at = |i: usize| (i as f64 + 0.5) / steps as f64;
    let is: Vec<bool> = (0..steps).map(|i| is_shown(a.lerp(b, at(i)))).collect();
    let mut parts = Vec::new();
    let mut from = is[0].then_some(0.0);
    for i in 1..steps {
        if is[i] == is[i - 1] {
            continue;
        }
        let (mut low, mut high) = (at(i - 1), at(i));
        for _ in 0..HALVED {
            let middle = (low + high) / 2.0;
            if is_shown(a.lerp(b, middle)) == is[i - 1] {
                low = middle;
            } else {
                high = middle;
            }
        }
        match from.take() {
            Some(start) => parts.push([a.lerp(b, start), a.lerp(b, high)]),
            None => from = Some(high),
        }
    }
    parts.extend(from.map(|start| [a.lerp(b, start), b]));
    parts
}

/// The standing or the sitting person or the child, up the page from the middle of their foot.
/// `None` for all else.
pub(crate) fn figure(kind: Kind, number: u64, sight: Sight) -> Option<Still> {
    let chair = (kind == Kind::Sitting).then(|| Chair::seen(sight));
    Some(someone(Figure::of(kind, number)?, sight, chair))
}

fn someone(figure: &Figure, sight: Sight, chair: Option<Chair>) -> Still {
    let see = |[x, up, before]: Spot| sight.see(x - figure.middle, up, before);
    let parts: Vec<_> = figure.parts().map(|limb| Part::of(limb, &see)).collect();
    let lines = lines(&parts, chair.as_ref());
    let deep = figure.deep;
    let deep = [deep[0], deep[1], deep[1], deep[2], deep[2]]
        .into_iter()
        // And their hair.
        .chain(std::iter::repeat(deep[0]));
    let layers = parts.into_iter().zip(deep).map(|(part, deep)| Layer {
        pieces: part.pieces.into_iter().map(|p| p.flat).collect(),
        near: 0.0,
        deep,
        joint: None,
    });
    Still {
        lines,
        layers: layers.collect(),
    }
}

/// The same lines, but where one ends no farther than `near` from where another begins, or the same
/// one, they go on: where one part goes over into another there's a small gap.
fn closed(mut lines: Vec<Vec<Pt>>, near: f64) -> Vec<Vec<Pt>> {
    loop {
        // One that ends where it begins goes on nowhere.
        let is_open = |i: usize| lines[i].first() != lines[i].last();
        // They all go around the same way.
        let gap = |from: usize, to: usize| match (lines[from].last(), lines[to].first()) {
            (Some(a), Some(b)) if is_open(from) && is_open(to) => a.dist(*b),
            _ => f64::MAX,
        };
        let all = 0..lines.len();
        let pairs = all.clone().flat_map(|i| all.clone().map(move |k| (i, k)));
        let nearest = pairs.min_by(|a, b| gap(a.0, a.1).total_cmp(&gap(b.0, b.1)));
        let Some((from, to)) = nearest.filter(|(from, to)| gap(*from, *to) <= near) else {
            return lines;
        };
        let next = lines[to].clone();
        if from == to {
            lines[from].push(next[0]);
        } else {
            lines[from].extend(next);
            lines.swap_remove(to);
        }
    }
}

/// The lines of someone's parts, the body first, that nothing nearer hides; with the chair they
/// sit on. Centimetres.
pub(crate) fn lines(parts: &[Part], chair: Option<&Chair>) -> Vec<Vec<Pt>> {
    /// How much nearer something has to be to hide a line.
    const HIDES: f64 = 0.4;
    /// A line that's no longer than this isn't one.
    const LEAST: f64 = 2.5;
    /// How near the end of one line another goes on from it.
    const BESIDE: f64 = 0.5;
    /// How large a gap is at most where one line ends and the next one begins: one as long as that
    /// may be missing there.
    const GAP: f64 = LEAST;
    /// How near a joint a line of the body is that it goes over.
    const AT_JOINT: f64 = 20.0;
    /// How much nearer one leg is than the other for a line between them where they begin: with
    /// less they're beside each other, and the line would go up into the belly.
    const BEFORE: f64 = 14.0;
    /// How far below the body a line between the legs begins at least.
    const BELOW: f64 = 6.0;
    /// How deep the notch between the tops of the legs is at most.
    const NOTCH: f64 = 3.0;
    /// How far behind the middle between both shoulders one is that's seen past the body.
    const BEHIND: f64 = 11.0;
    let mut segments = Vec::new();
    let shoulders = [3, 4].map(|i| parts.get(i).and_then(|arm| arm.joint));
    let past = match shoulders {
        [Some(a), Some(b)] if chair.is_none() => f64::midpoint(a, b) - BEHIND,
        _ => f64::MIN,
    };
    for (i, part) in parts.iter().enumerate() {
        let flat: Vec<_> = part.pieces.iter().map(|p| p.flat.clone()).collect();
        for (k, [a, b]) in contour(&flat) {
            let is_shown = |p: Pt| {
                let mut others = parts.iter().enumerate().filter(|(n, _)| *n != i);
                // Most of a line is at the very outside, which is quickly found.
                if !others.any(|(_, other)| other.is_at(p)) && chair.is_none() {
                    return true;
                }
                // The limbs go over into the body without a line.
                let goes_over = if i == 0 {
                    let near = part.pieces[k].edge(p);
                    let is_near = |at: f64| (near - at).abs() < AT_JOINT;
                    // But the chest has its line before an arm at the far side.
                    let mut limbs = parts.iter().filter(|limb| limb.joint > Some(past));
                    // Its lower end shows only between the legs, never on one, nor in the notch
                    // above where they meet.
                    let mut legs = parts.iter().skip(1).take(2);
                    let on_leg = k == 0
                        && chair.is_none()
                        && (legs.clone().any(|leg| leg.is_at(p))
                            || legs.all(|leg| leg.is_at(p - pt(0.0, NOTCH))));
                    on_leg || limbs.any(|limb| limb.joint.is_some_and(is_near) && limb.is_joint(p))
                } else {
                    let is_beside = |leg: &Part| {
                        let middle = leg.pieces.iter().find(|piece| piece.is_at(p));
                        let own = part.pieces[k].edge(p);
                        middle.is_some_and(|piece| (piece.edge(p) - own).abs() < BEFORE)
                    };
                    let on_other = (1..=2).contains(&i)
                        && k <= part.joined + 1
                        && chair.is_none()
                        && (is_beside(&parts[3 - i])
                            || parts[3 - i].is_at(p) && parts[0].is_at(p + pt(0.0, BELOW)));
                    on_other || k <= part.joined && parts[0].is_at(part.pieces[k].beyond(p))
                };
                if goes_over {
                    return false;
                }
                let near = part.pieces[k].edge(p) + HIDES;
                let others = parts.iter().enumerate().filter(|(n, _)| *n != i);
                let mut fronts = others.filter_map(|(_, other)| other.front(p));
                !fronts.any(|front| front > near)
                    && chair.and_then(|c| c.front(p)).is_none_or(|f| f <= near)
            };
            segments.extend(shown(a, b, is_shown));
        }
    }
    let lines = joined(segments);
    // What's left of a line where one goes just beside another.
    let long = |line: &[Pt]| line.windows(2).map(|w| w[0].dist(w[1])).sum::<f64>();
    let (mut lines, short): (Vec<_>, Vec<_>) = lines.into_iter().partition(|l| long(l) > LEAST);
    // But not where it goes on from one line to the next, or the outline would have a gap.
    let ends: Vec<Pt> = lines.iter().flat_map(|l| [l[0], l[l.len() - 1]]).collect();
    let goes_on = |p: &Pt| ends.iter().any(|end| end.dist(*p) < BESIDE);
    lines.extend(short.into_iter().filter(|line| {
        let ends = [line[0], line[line.len() - 1]];
        ends.iter().all(goes_on) && ends[0].dist(ends[1]) > BESIDE
    }));
    let mut lines = closed(lines, GAP);
    if let Some(chair) = chair {
        let sides = chair.lines.iter().flat_map(|line| line.windows(2));
        let is_shown = |p: Pt| {
            let mut fronts = parts.iter().filter_map(|part| part.front(p)).peekable();
            fronts.peek().is_none() || {
                let near = chair.edge(p) + HIDES;
                fronts.all(|front| front <= near)
            }
        };
        let left = sides.flat_map(|w| shown(w[0], w[1], is_shown));
        lines.extend(joined(left.collect()));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Shape;
    use crate::geom::segment_distance;
    use crate::model::Model;
    use crate::solid::Solid;

    const ALL: [Kind; 3] = [Kind::Person, Kind::Sitting, Kind::Child];

    fn turned(kind: Kind, view: View, yaw: f64) -> Model {
        Model::new(kind, view, Pt::default(), 0).spun(yaw)
    }

    #[test]
    fn everyone_else_is_as_their_drawing_from_a_little_aside_and_one_body() {
        for kind in [Kind::Person, Kind::Child] {
            for &number in build::numbers(kind == Kind::Child) {
                let of = |view, yaw| Model::new(kind, view, Pt::default(), number).spun(yaw);
                let [drawn, made] = [0.0, 0.5].map(|yaw| of(View::Front, yaw).frame());
                let off = drawn.min.dist(made.min).max(drawn.max.dist(made.max));
                assert!(off < 30.0, "{kind:?} {number}: {off}");
                let corners = |view, yaw| Solid::of(&of(view, yaw)).corners.len();
                assert_eq!(corners(View::Front, 70.0), corners(View::Isometric, 200.0));
            }
        }
    }

    #[test]
    fn no_line_goes_up_into_the_belly_of_who_looks_at_us() {
        // Turned a little, with the legs beside each other.
        for &number in build::numbers(false) {
            for turn in [-15.0, -8.0, 8.0, 15.0] {
                let figure = Figure::of(Kind::Person, number).unwrap();
                let sight = Sight::level(turn);
                let see = |[x, y, before]: Spot| sight.see(x, y, before);
                let parts: Vec<_> = figure.parts().map(|limb| Part::of(limb, &see)).collect();
                let legs = [1, 2].map(|i| parts[i].flat().cloned().collect::<Vec<_>>());
                let on = |leg: &[Vec<Pt>], p: Pt| leg.iter().any(|piece| is_in(piece, p));
                let lines = lines(&parts, None);
                let inner = lines
                    .iter()
                    .flat_map(|l| l.windows(2))
                    .map(|w| w[0].lerp(w[1], 0.5));
                let up = inner.filter(|p| p.y > 85.0 && p.y < 100.0);
                let up = up.filter(|p| legs.iter().all(|leg| on(leg, *p))).count();
                assert_eq!(up, 0, "{number} from {turn}");
            }
        }
    }

    fn far(p: Pt, lines: &[Vec<Pt>]) -> f64 {
        let sides = lines.iter().flat_map(|line| line.windows(2));
        let far = sides.map(|w| {
            let (off, way) = (p - w[0], w[1] - w[0]);
            let long = (way.x * way.x + way.y * way.y).max(1e-9);
            let part = ((off.x * way.x + off.y * way.y) / long).clamp(0.0, 1.0);
            p.dist(w[0].lerp(w[1], part))
        });
        far.fold(f64::MAX, f64::min)
    }

    #[test]
    fn from_the_front_the_body_ends_where_its_lines_do() {
        /// Millimetres: how far past them it goes, and how far from them it ends, at most. In
        /// a corner there's no spot of the grid right at it.
        const PAST: f64 = 8.0;
        const BEFORE: f64 = 16.0;
        for kind in [Kind::Person, Kind::Child] {
            for &number in build::numbers(kind == Kind::Child) {
                let solid = Solid::of(&Model::new(kind, View::Front, Pt::default(), number));
                let at = solid.corners.iter();
                let at: Vec<Pt> = at.map(|c| pt(c.at[0].into(), c.at[1].into())).collect();
                let past = at.iter().map(|p| flesh::outside(&solid.lines, *p));
                let past = past.fold(f64::MIN, f64::max);
                assert!(past < PAST, "{kind:?} {number}: {past}");
                for w in solid.lines.iter().flat_map(|line| line.windows(2)) {
                    for part in [0.0, 0.25, 0.5, 0.75] {
                        let p = w[0].lerp(w[1], part);
                        let far = at.iter().map(|q| p.dist(*q)).fold(f64::MAX, f64::min);
                        assert!(far < BEFORE, "{kind:?} {number} {p:?}: {far}");
                    }
                }
            }
        }
    }

    #[test]
    fn turned_a_little_they_are_still_as_they_are_drawn() {
        for kind in ALL {
            let [drawn, made] = [0.0, 0.5].map(|yaw| {
                let model = turned(kind, View::Front, yaw);
                Shape::Model(model).lines()
            });
            for (lines, others) in [(&drawn, &made), (&made, &drawn)] {
                for w in lines.iter().flat_map(|line| line.windows(2)) {
                    for part in [0.2, 0.5, 0.8] {
                        let p = w[0].lerp(w[1], part);
                        // The end of the arm in the body may be a little longer or shorter.
                        let most = if kind == Kind::Sitting { 120.0 } else { 25.0 };
                        assert!(far(p, others) < most, "{kind:?} {p:?} {}", far(p, others));
                    }
                }
            }
        }
    }

    /// How much of some lines, of 1, is nowhere near others.
    fn away(lines: &[Vec<Pt>], from: &[Vec<Pt>]) -> f64 {
        /// Centimetres: more than what's turned by 2 degrees goes.
        const NEAR: f64 = 3.0;
        let (mut all, mut off) = (0.0, 0.0);
        for w in lines.iter().flat_map(|line| line.windows(2)) {
            let parts = w[0].dist(w[1]).ceil().max(1.0);
            let long = w[0].dist(w[1]) / parts;
            for i in 0..parts as usize {
                let p = w[0].lerp(w[1], (i as f64 + 0.5) / parts);
                let mut sides = from.iter().flat_map(|line| line.windows(2));
                all += long;
                if !sides.any(|s| segment_distance(p, s[0], s[1]) < NEAR) {
                    off += long;
                }
            }
        }
        off / all
    }

    #[test]
    fn nothing_changes_at_once_as_they_turn() {
        for kind in ALL {
            for view in [View::Front, View::Isometric] {
                let seen = |i: i32| {
                    let sight = Sight::of(view, f64::from(i * 2));
                    someone(Figure::of(kind, 0).unwrap(), sight, None).lines
                };
                let all: Vec<_> = (0..=180).map(seen).collect();
                for (i, w) in all.windows(2).enumerate() {
                    let off = away(&w[0], &w[1]).max(away(&w[1], &w[0]));
                    assert!(off < 0.05, "{kind:?} {view:?} {}: {off}", i * 2);
                }
            }
        }
    }

    #[test]
    fn the_body_is_the_same_one_from_every_side() {
        for kind in ALL {
            let mut many = None;
            for (view, yaw) in [
                (View::Front, 0.0),
                (View::Front, 70.0),
                (View::Isometric, 200.0),
            ] {
                let model = turned(kind, view, yaw);
                let solid = Solid::of(&model);
                assert_eq!(
                    *many.get_or_insert(solid.corners.len()),
                    solid.corners.len()
                );
                let points = solid
                    .corners
                    .iter()
                    .map(|c| pt(c.at[0].into(), c.at[1].into()));
                let (body, lines) = (Bounds::around(points).unwrap(), model.frame());
                assert!(body.min.dist(lines.min) < 25.0, "{kind:?} {view:?} {yaw}");
                assert!(body.max.dist(lines.max) < 25.0, "{kind:?} {view:?} {yaw}");
            }
        }
    }

    #[test]
    fn a_shoulder_goes_down_without_a_step() {
        // Turned, the skin over the hanging arm's shoulder goes nowhere past the body and the
        // arm it's around, centimetres.
        const PAST: f64 = 0.7;
        for kind in [Kind::Person, Kind::Child] {
            for &number in build::numbers(kind == Kind::Child) {
                let sight = Sight::of(View::Front, 50.0);
                let made = Figure::of(kind, number).unwrap();
                let [x, high, ..] = made.limbs[2].slices[1];
                let shoulder = sight.at(x - made.middle, high, 0.0);
                let pieces = figure(kind, number, sight).unwrap().layers;
                let pieces = pieces.into_iter().flat_map(|layer| layer.pieces);
                let closed = pieces.map(|mut piece| {
                    piece.push(piece[0]);
                    [piece]
                });
                let closed: Vec<_> = closed.collect();
                let skin = skin(kind, number).unwrap().iter().flatten();
                let at = skin.map(|([x, up, before], _)| sight.at(*x, *up, *before));
                let over = at.filter(|p| p.dist(shoulder) < 6.0).map(|p| {
                    let far = closed.iter().map(|piece| flesh::outside(piece, p));
                    far.fold(f64::MAX, f64::min)
                });
                let over = over.fold(f64::MIN, f64::max);
                assert!(over < PAST, "{kind:?} {number}: {over}");
            }
        }
    }

    #[test]
    fn no_leg_ends_in_a_ledge_at_the_hip() {
        // Between the legs, which is lower, there may be a flat line.
        for (kind, hips) in [(Kind::Person, 0.49..0.55), (Kind::Child, 0.43..0.5)] {
            for &number in build::numbers(kind == Kind::Child) {
                for yaw in (20..360).step_by(30) {
                    let model = Model::new(kind, View::Front, Pt::default(), number);
                    let model = model.spun(f64::from(yaw));
                    let high = Figure::of(kind, number)
                        .unwrap()
                        .body
                        .slices
                        .last()
                        .unwrap()[1];
                    for w in Shape::Model(model)
                        .lines()
                        .iter()
                        .flat_map(|l| l.windows(2))
                    {
                        let (at, way) = (-w[0].y / high / 10.0, w[1] - w[0]);
                        let is_flat = way.y.abs() < way.x.abs() * 0.3;
                        let long = way.len();
                        assert!(
                            !(hips.contains(&at) && is_flat && long > 6.0),
                            "{kind:?} {number} {yaw}: {long} {at}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_line_that_is_closed_goes_on_nowhere() {
        let ring = vec![pt(0.0, 0.0), pt(9.0, 0.0), pt(9.0, 9.0), pt(0.0, 0.0)];
        let [from, to] = [
            vec![pt(1.0, 0.0), pt(1.0, 9.0)],
            vec![pt(1.0, 10.0), pt(1.0, 20.0)],
        ];
        let lines = closed(vec![ring.clone(), from, to], 2.5);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], ring);
        assert_eq!(lines[1].len(), 4);
    }
}
