//! People as they're seen from any side: the lines of their skin, which is bent in `people.rs`. Who
//! sits in a drawing is made of slices here, measured in that drawing.
//!
//! Centimetres: along the drawing, up, and before it, as it lies on the paper.

use std::borrow::Cow;
use std::sync::{LazyLock, OnceLock};

use crate::body::{self, mix};
use crate::build::{self, BUILDS, Build};
use crate::flesh::{self, Block, Corner, Spot};
use crate::furniture::{self, ChairPart};
use crate::geom::{Bounds, Pt, pt, segment_distance};
use crate::mesh::{Mesh, View};
use crate::model::Kind;
use crate::outline::{contour, hull, is_in, joined};
use crate::people::{self, Cut, Edge, Posed, Region};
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
    /// How many of its last slices are a neck and a head; the others are round.
    head: usize,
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
        head: 0,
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
            head: 0,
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
            head: 0,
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
            head: 0,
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
            head: 0,
        },
    ],
    more: Vec::new(),
    middle: 34.85,
    deep: [14.0, 8.0, 5.0],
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

/// The corners around a slice of a neck or a head that's seen from its side.
fn around_head(slice: Slice) -> Vec<Spot> {
    let mut ring = around(slice);
    let [ax, _, bx, ..] = slice;
    for (i, [x, ..]) in ring.iter_mut().enumerate() {
        let cos = (i as f64 / ROUND as f64 * std::f64::consts::TAU).cos();
        let part = if cos > 0.0 { cos.powf(ASIDE) } else { cos };
        *x = (ax + bx) / 2.0 + (bx - ax) / 2.0 * part;
    }
    ring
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
        Self::new(&points, sides)
    }

    /// Around these points, with these sides between them.
    fn new(points: &[Pt], sides: Vec<[Seen; 3]>) -> Self {
        let flat = hull(points);
        let bounds =
            Bounds::around(flat.iter().copied()).unwrap_or(Bounds::of(points[0], points[0]));
        Self {
            flat,
            bounds,
            sides,
        }
    }

    /// Its sides, each flat, all facing away from its middle.
    fn skin(&self) -> Vec<[Corner; 3]> {
        let spot = |(p, near): Seen| [p.x, p.y, near];
        let all: Vec<Spot> = self.sides.iter().flatten().map(|c| spot(*c)).collect();
        let sum = all.iter().fold([0.0; 3], |sum, at| {
            std::array::from_fn(|i| sum[i] + at[i] / all.len() as f64)
        });
        let sides = self.sides.iter().filter_map(|side| {
            let side = side.map(spot);
            let to = flesh::facing(side);
            let out: f64 = (0..3).map(|i| to[i] * (side[0][i] - sum[i])).sum();
            (out != 0.0).then(|| side.map(|at| (at, to.map(|v| v * out.signum()))))
        });
        sides.collect()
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
        let from = rings.len().saturating_sub(self.head);
        for (ring, slice) in rings.iter_mut().zip(&*self.slices).skip(from) {
            *ring = around_head(*slice);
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

impl Figure {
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

    /// The body, the limbs, and their hair.
    fn parts(&self) -> impl Iterator<Item = &Limb> {
        std::iter::once(&self.body)
            .chain(&self.limbs)
            .chain(&self.more)
    }
}

/// The skin of the standing and of the sitting person and of the child, from the middle of
/// their foot.
pub(crate) fn skin(kind: Kind, number: u64) -> Option<Vec<[Corner; 3]>> {
    static SITTER: OnceLock<Vec<[Corner; 3]>> = OnceLock::new();
    if kind != Kind::Sitting {
        return Some(standing(kind, number)?.skin());
    }
    let made = SITTER.get_or_init(|| {
        let parts = SITS.parts().map(Limb::blocks);
        let mut skin = flesh::skin(&parts.collect::<Vec<_>>());
        for (at, _) in skin.iter_mut().flatten() {
            at[0] -= SITS.middle;
        }
        skin
    });
    Some(made.clone())
}

/// The sitting person, exactly as wide and as high from the front as they're drawn.
static SITS: LazyLock<Figure> = LazyLock::new(|| {
    let mut new = SITTING.clone();
    new.body.head = 4;
    new.fit(Kind::Sitting, 0);
    new
});

/// An edge of a skin where it turns away from who looks.
struct Rim {
    ends: [Seen; 2],
    /// Away from the side that's seen.
    out: Pt,
}

impl Rim {
    /// With the region of the side that's seen, by what says that of a side; `None` for an edge
    /// that isn't one, and in a hollow, where what's beyond it is before it.
    fn of(
        edge: &Edge,
        at: impl Fn(u32) -> Seen,
        is_seen: impl Fn([u32; 3]) -> bool,
    ) -> Option<(usize, Self)> {
        let [one, other] = edge.sides.map(|(_, side)| is_seen(side));
        if one == other {
            return None;
        }
        let ends = edge.ends.map(&at);
        let [(a, near_a), (b, near_b)] = ends;
        let along = b - a;
        let long = along.len();
        if long < 1e-6 {
            return None;
        }
        // How far beside the edge each side goes, and how much nearer it gets by then.
        let sides = edge.sides.map(|(_, side)| {
            let far = side.into_iter().find(|c| !edge.ends.contains(c));
            let (p, near) = far.map_or(ends[0], &at);
            let off = p - a;
            let part = (off.x * along.x + off.y * along.y) / (long * long);
            let beside = (along.x * off.y - along.y * off.x) / long;
            (beside, near - mix(near_a, near_b, part))
        });
        let seen = usize::from(other);
        let [(beside, nearer), hidden] = [sides[seen], sides[1 - seen]];
        if hidden.1 > nearer / beside * hidden.0 {
            return None;
        }
        let out = pt(along.y, -along.x) * (beside.signum() / long);
        // They all go around the same way.
        let [a, b] = ends;
        let ends = if beside > 0.0 { [a, b] } else { [b, a] };
        Some((edge.sides[seen].0, Self { ends, out }))
    }
}

/// The body or a limb as it's seen.
pub(crate) struct Part {
    pieces: Vec<Piece>,
    /// How near its joint with the body is, if it's a limb.
    joint: Option<f64>,
    joined: usize,
    /// Its sides all around it, but for one of who sits.
    skin: Vec<[Corner; 3]>,
    /// Where its skin turns away from who looks; `None` for what's made of pieces.
    rims: Option<Vec<Rim>>,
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
            skin: Vec::new(),
            rims: None,
        }
    }

    /// The regions of a skin whose corners are seen so.
    pub(crate) fn of_skin(cut: &Cut, seen: &[Seen]) -> Vec<Self> {
        let at = |corner: u32| seen[corner as usize];
        let large = |side: [u32; 3]| {
            let [a, b, c] = side.map(|c| at(c).0);
            (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
        };
        // Which way round the sides go that are seen: those are nearer than the others.
        fn sides(region: &Region) -> impl Iterator<Item = &[u32; 3]> + Clone {
            region.bands.iter().flat_map(|band| &band.sides)
        }
        let all = || cut.regions.iter().flat_map(sides);
        let way = all().map(|side| large(*side) * side.map(|c| at(c).1).iter().sum::<f64>());
        let way = way.sum::<f64>().signum();
        // One that's seen from its edge isn't.
        let is_seen = |side: [u32; 3]| large(side) * way > 1e-9;
        let spot = |c: u32| {
            let (p, near) = at(c);
            [p.x, p.y, near]
        };
        let faces = flesh::faces(seen.len(), all(), spot);
        let corner = |c: u32| (spot(c), faces[c as usize].map(|v| v * way));
        let regions = cut.regions.iter().map(|region| {
            // What's all turned away has what's seen before it, wherever it is.
            let pieces = region.bands.iter().filter_map(|band| {
                let sides = band.sides.iter().filter(|side| is_seen(**side));
                let sides: Vec<_> = sides.map(|side| side.map(at)).collect();
                let points = band.corners.iter().map(|c| at(*c).0);
                (!sides.is_empty()).then(|| Piece::new(&points.collect::<Vec<_>>(), sides))
            });
            Self {
                pieces: pieces.collect(),
                joint: None,
                joined: 0,
                skin: sides(region).map(|side| side.map(corner)).collect(),
                rims: Some(Vec::new()),
            }
        });
        let mut parts: Vec<Self> = regions.collect();
        for edge in &cut.edges {
            if let Some((i, rim)) = Rim::of(edge, at, is_seen) {
                parts[i].rims.get_or_insert_default().push(rim);
            }
        }
        parts
    }

    /// Its sides all around it, as they're seen.
    pub(crate) fn skin(&self) -> &[[Corner; 3]] {
        &self.skin
    }

    /// What's around those slices, of which so many are one with the body.
    pub(crate) fn around(rings: &[Vec<Spot>], joined: usize, see: &impl Fn(Spot) -> Seen) -> Self {
        let inner = rings.iter().take(joined + 1);
        let near: Vec<f64> = inner.flatten().map(|s| see(*s).1).collect();
        let pairs = rings.windows(2);
        let pieces: Vec<_> = pairs.map(|w| Piece::between(&w[0], &w[1], see)).collect();
        Self {
            skin: pieces.iter().flat_map(Piece::skin).collect(),
            pieces,
            joint: (joined > 0).then(|| near.iter().sum::<f64>() / near.len() as f64),
            joined,
            rims: None,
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
    if kind == Kind::Sitting {
        return Some(someone(&SITS, sight, &Chair::seen(sight)));
    }
    /// Half of how thick the body, the legs and the arms are.
    const DEEP: [f64; 5] = [13.0, 9.0, 9.0, 6.0, 6.0];
    let see = |[x, up, before]: Spot| sight.see(x, up, before);
    let parts = standing(kind, number)?.seen(&see);
    let lines = lines(&parts);
    // And their hair.
    let deep = DEEP.into_iter().chain(std::iter::repeat(DEEP[0]));
    Some(Still {
        lines,
        layers: layers(parts, deep),
    })
}

fn layers(parts: Vec<Part>, deep: impl Iterator<Item = f64>) -> Vec<Layer> {
    let layers = parts.into_iter().zip(deep).map(|(part, deep)| Layer {
        pieces: part.pieces.into_iter().map(|p| p.flat).collect(),
        near: 0.0,
        deep,
        skin: Vec::new(),
    });
    layers.collect()
}

/// The person who stands or the child, from the middle of their foot in centimetres, made once for
/// each: as wide and as high from the front as they're drawn, which is how large someone is said
/// to be.
fn standing(kind: Kind, number: u64) -> Option<&'static Posed> {
    static MADE: [OnceLock<Option<Posed>>; people::MANY] =
        [const { OnceLock::new() }; people::MANY];
    let is_child = kind == Kind::Child;
    if kind != Kind::Person && !is_child {
        return None;
    }
    let which = build::place(is_child, number);
    let own = MADE.get(if is_child {
        BUILDS.len() + which
    } else {
        which
    })?;
    let made = own.get_or_init(|| {
        let around = |points: &mut dyn Iterator<Item = Pt>| Bounds::around(points);
        let drawn = furniture::front(kind, number)?;
        let to = around(&mut drawn.lines.into_iter().flatten())?;
        let (mut posed, _) = body::drawn(&Build::drawn(is_child, number))?;
        let own = around(&mut posed.all().map(|[x, y, _]| pt(*x, *y)))?;
        let k = pt(to.width() / own.width(), to.height() / own.height());
        let left = to.min.x - to.center().x;
        for [x, y, before] in posed.all() {
            *x = left + (*x - own.min.x) * k.x;
            *y = (*y - own.min.y) * k.y;
            *before *= k.x;
        }
        Some(posed)
    });
    made.as_ref()
}

fn someone(figure: &Figure, sight: Sight, chair: &Chair) -> Still {
    let see = |[x, up, before]: Spot| sight.see(x - figure.middle, up, before);
    let parts: Vec<_> = figure.parts().map(|limb| Part::of(limb, &see)).collect();
    let lines = sitting(&parts, chair);
    let deep = figure.deep;
    let deep = [deep[0], deep[1], deep[1], deep[2], deep[2]]
        .into_iter()
        // And their hair.
        .chain(std::iter::repeat(deep[0]));
    Still {
        lines,
        layers: layers(parts, deep),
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

/// The outline of someone whose parts these are, and within it where their skin turns away from
/// who looks with something farther behind. What's made of pieces, as a phone in their hand, has
/// an outline of its own. Centimetres.
pub(crate) fn lines(parts: &[Part]) -> Vec<Vec<Pt>> {
    /// A line within that's no longer than this isn't one, and an outline: there are pinholes in
    /// the bend of an elbow.
    const LEAST: f64 = 4.0;
    const PINHOLE: f64 = 6.0;
    /// Nor is a line that goes to no other and is no longer than this: a fold in the skin.
    const ALONE: f64 = 14.0;
    /// How far beside a line it's looked at what's behind it, and how far behind that is at
    /// least: with less, the skin goes over into it.
    const BESIDE: f64 = 0.4;
    const BEHIND: f64 = 4.0;
    /// How near the outline all of a line is that only doubles it.
    const DOUBLE: f64 = 1.5;
    /// How near the outline a line that ends there goes on to it.
    const REACHES: f64 = 2.0;
    let long = |line: &[Pt]| line.windows(2).map(|w| w[0].dist(w[1])).sum::<f64>();
    /// How much nearer something has to be to hide what's made of pieces.
    const HIDES: f64 = 0.4;
    let (skins, things): (Vec<_>, Vec<_>) = parts.iter().partition(|part| part.rims.is_some());
    let nearest = |of: &[&Part], p: Pt| {
        let fronts = of.iter().filter_map(|part| part.front(p));
        fronts.reduce(f64::max)
    };
    let pieces: Vec<_> = skins.iter().flat_map(|part| &part.pieces).collect();
    let flat: Vec<_> = pieces.iter().map(|piece| piece.flat.clone()).collect();
    let around = contour(&flat).into_iter().flat_map(|(k, [a, b])| {
        if things.is_empty() {
            return vec![[a, b]];
        }
        let is_shown =
            |p: Pt| nearest(&things, p).is_none_or(|front| front <= pieces[k].edge(p) + HIDES);
        shown(a, b, is_shown)
    });
    let mut lines = joined(around.collect());
    // It's closed but for where something's before it: what's left between two patches isn't it.
    let is_closed = |line: &[Pt]| line.first() == line.last();
    lines.retain(|line| {
        let least = if is_closed(line) { PINHOLE } else { ALONE };
        long(line) > least
    });
    // Whether something's there, all of it farther back than that.
    let all: Vec<_> = parts.iter().flat_map(|part| &part.pieces).collect();
    let is_behind = |p: Pt, near: f64| {
        let mut is_there = false;
        for [_, front] in all.iter().filter_map(|piece| piece.reach(p)) {
            if front >= near {
                return false;
            }
            is_there = true;
        }
        is_there
    };
    let mut within = Vec::new();
    for Rim { ends, out } in parts.iter().filter_map(|p| p.rims.as_ref()).flatten() {
        let [(a, near_a), (b, near_b)] = *ends;
        let far = a.dist(b).max(1e-9);
        let is_shown = |p: Pt| {
            let near = mix(near_a, near_b, p.dist(a) / far);
            is_behind(p + *out * BESIDE, near - BEHIND)
        };
        within.extend(shown(a, b, is_shown));
    }
    let mut within = joined(within);
    let is_beside = |p: &Pt, by: f64| {
        let mut sides = lines.iter().flat_map(|line| line.windows(2));
        sides.any(|s| segment_distance(*p, s[0], s[1]) < by)
    };
    let ends = |line: &[Pt]| [line[0], line[line.len() - 1]];
    let all: Vec<_> = within.iter().map(|line| ends(line)).collect();
    within.retain(|line| {
        // It may go on in another, past a gap.
        let own = ends(line);
        let others = || all.iter().filter(|other| **other != own).flatten();
        let goes_on = |p: Pt| is_beside(&p, REACHES) || others().any(|o| o.dist(p) < REACHES);
        let is_alone = !own.into_iter().any(goes_on);
        let least = if is_alone { ALONE } else { LEAST };
        long(line) > least && !line.iter().all(|p| is_beside(p, DOUBLE))
    });
    for line in &mut within {
        let last = line.len() - 1;
        for (end, before) in [(0, 1), (last, last - 1)] {
            let p = line[end];
            let way = p - line[before];
            let on = p + way * (REACHES / way.len().max(1e-9));
            let sides = lines.iter().flat_map(|line| line.windows(2));
            let meets = sides.filter_map(|s| meet([p, on], [s[0], s[1]]));
            if let Some(to) = meets.min_by(|a, b| a.dist(p).total_cmp(&b.dist(p))) {
                line[end] = to;
            }
        }
    }
    lines.extend(within);
    for thing in things {
        let flat: Vec<_> = thing.flat().cloned().collect();
        let sides = contour(&flat).into_iter().flat_map(|(k, [a, b])| {
            shown(a, b, |p| {
                let near = thing.pieces[k].edge(p) + HIDES;
                nearest(&skins, p).is_none_or(|front| front <= near)
            })
        });
        lines.extend(joined(sides.collect()));
    }
    lines
}

/// Where two pieces of lines cross.
fn meet([a, b]: [Pt; 2], [c, d]: [Pt; 2]) -> Option<Pt> {
    let cross = |a: Pt, b: Pt| a.x * b.y - a.y * b.x;
    let (one, other) = (b - a, d - c);
    let whole = cross(one, other);
    if whole.abs() < 1e-12 {
        return None;
    }
    let (t, u) = (cross(c - a, other) / whole, cross(c - a, one) / whole);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| a + one * t)
}

/// The lines of who sits, the body first, that nothing nearer hides, with the chair they sit on.
/// Centimetres.
fn sitting(parts: &[Part], chair: &Chair) -> Vec<Vec<Pt>> {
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
    let mut segments = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let flat: Vec<_> = part.pieces.iter().map(|p| p.flat.clone()).collect();
        for (k, [a, b]) in contour(&flat) {
            let is_shown = |p: Pt| {
                // The limbs go over into the body without a line.
                let goes_over = if i == 0 {
                    let near = part.pieces[k].edge(p);
                    let is_near = |at: f64| (near - at).abs() < AT_JOINT;
                    let mut limbs = parts.iter();
                    limbs.any(|limb| limb.joint.is_some_and(is_near) && limb.is_joint(p))
                } else {
                    k <= part.joined && parts[0].is_at(part.pieces[k].beyond(p))
                };
                if goes_over {
                    return false;
                }
                let near = part.pieces[k].edge(p) + HIDES;
                let others = parts.iter().enumerate().filter(|(n, _)| *n != i);
                let mut fronts = others.filter_map(|(_, other)| other.front(p));
                !fronts.any(|front| front > near) && chair.front(p).is_none_or(|f| f <= near)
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
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Shape;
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
                let sight = Sight::level(turn);
                let see = |[x, y, before]: Spot| sight.see(x, y, before);
                let parts = standing(Kind::Person, number).unwrap().seen(&see);
                let legs = [1, 2].map(|i| parts[i].flat().cloned().collect::<Vec<_>>());
                let on = |leg: &[Vec<Pt>], p: Pt| leg.iter().any(|piece| is_in(piece, p));
                let lines = lines(&parts);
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

    /// How far outside some closed lines a point is, less than 0 inside.
    fn outside(lines: &[Vec<Pt>], p: Pt) -> f64 {
        let (mut far, mut is_in) = (f64::MAX, false);
        for w in lines.iter().flat_map(|line| line.windows(2)) {
            let [a, b] = [w[0], w[1]];
            let (side, off) = (b - a, p - a);
            let part = (off.dot(side) / side.dot(side).max(1e-12)).clamp(0.0, 1.0);
            let off = off - side * part;
            far = far.min(off.dot(off));
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + side.x * (p.y - a.y) / side.y {
                is_in = !is_in;
            }
        }
        let far = far.sqrt();
        if is_in { -far } else { far }
    }

    #[test]
    fn from_the_front_the_body_ends_where_its_lines_do() {
        /// Millimetres: how far past them it goes, and how far from them it ends, at most.
        const PAST: f64 = 8.0;
        const BEFORE: f64 = 16.0;
        for kind in [Kind::Person, Kind::Child] {
            for &number in build::numbers(kind == Kind::Child) {
                let solid = Solid::of(&Model::new(kind, View::Front, Pt::default(), number));
                let at = solid.corners.iter();
                let at: Vec<Pt> = at.map(|c| pt(c.at[0].into(), c.at[1].into())).collect();
                let sides = at.as_chunks::<3>().0;
                // The outline is closed, and lines within it aren't.
                let around = solid.lines.iter();
                let around = around.filter(|line| line[0] == line[line.len() - 1]);
                let around: Vec<_> = around.cloned().collect();
                let past = at.iter().map(|p| outside(&around, *p));
                let past = past.fold(f64::MIN, f64::max);
                assert!(past < PAST, "{kind:?} {number}: {past}");
                for w in solid.lines.iter().flat_map(|line| line.windows(2)) {
                    for part in [0.0, 0.25, 0.5, 0.75] {
                        let p = w[0].lerp(w[1], part);
                        let edges = sides.iter().flat_map(|[a, b, c]| [[a, b], [b, c], [c, a]]);
                        let far = edges.map(|[a, b]| segment_distance(p, *a, *b));
                        let far = far.fold(f64::MAX, f64::min);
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
                    figure(kind, 0, sight).unwrap().lines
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
    fn no_leg_ends_in_a_ledge_at_the_hip() {
        // Between the legs, which is lower, there may be a flat line.
        for (kind, hips) in [(Kind::Person, 0.49..0.55), (Kind::Child, 0.43..0.5)] {
            for &number in build::numbers(kind == Kind::Child) {
                for yaw in (20..360).step_by(30) {
                    let model = Model::new(kind, View::Front, Pt::default(), number);
                    let model = model.spun(f64::from(yaw));
                    let high = standing(kind, number).unwrap().high();
                    for w in Shape::Model(model)
                        .lines()
                        .iter()
                        .flat_map(|l| l.windows(2))
                    {
                        let (at, way) = (-w[0].y / high / 10.0, w[1] - w[0]);
                        // Not a hand beside the hips.
                        let is_beside = w[0].x.abs().min(w[1].x.abs()) > 100.0;
                        let is_flat = way.y.abs() < way.x.abs() * 0.3;
                        let long = way.len();
                        assert!(
                            !(hips.contains(&at) && !is_beside && is_flat && long > 6.0),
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
