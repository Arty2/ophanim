//! The bodies of the people and the children: a GLB file each, in `assets/models`, whose
//! `README.md` says what's in one. Their bones, turned, bend them.
//!
//! Centimetres of the drawing, in which every adult is as tall: to their left, up from the
//! middle between their hips, and before them.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use crate::body::{eased, mix};
use crate::bones::{Bones, Turn};
use crate::build::{BUILDS, Build, KIDS};
use crate::flesh::{self, Corner, Spot};
use crate::form::glb::{OnBones, SHAPES, Skinned};

/// How many there are: the people, and then the children.
pub(crate) const MANY: usize = 8;

/// The bones, as their files call them. Those of an arm and of a leg follow each other.
const NAMES: [&str; 17] = [
    "hips",
    "spine",
    "chest",
    "neck",
    "head",
    "rightUpperArm",
    "rightLowerArm",
    "rightHand",
    "leftUpperArm",
    "leftLowerArm",
    "leftHand",
    "rightUpperLeg",
    "rightLowerLeg",
    "rightFoot",
    "leftUpperLeg",
    "leftLowerLeg",
    "leftFoot",
];
const HIPS: usize = 0;
const SPINE: usize = 1;
const CHEST: usize = 2;
const NECK: usize = 3;
const HEAD: usize = 4;
/// The first bone of each arm and of each leg, their right one first.
const ARMS: [usize; 2] = [5, 8];
const LEGS: [usize; 2] = [11, 14];
/// To which side their right and their left are.
pub(crate) const SIDES: [f64; 2] = [-1.0, 1.0];

/// How far in and up a shoulder goes with an arm that's right up, and how far ahead with one
/// that's straight ahead.
const SHRUGS: [f64; 2] = [3.5, 3.5];
const GOES_AHEAD: f64 = 3.5;
/// How far up an upper arm is, of 1 for straight up, once the skin is all the way as it is then.
const RIGHT_UP: f64 = 0.95;
/// And how far down one is, once that's all the way as it hangs.
const HANGS: f64 = -0.93;
/// How far the shoulder of a raised arm goes along as the arm swings, to the side and down,
/// centimetres for each of how far it does; and at most.
const SWINGS: [f64; 2] = [14.0, 10.0];
const SWINGS_MOST: f64 = 0.1;
/// In the files the arms are half down and the palms are to the body, and with nothing turned
/// they're straight out with the palms down: how far a hand is turned between those, degrees.
const PALM: f64 = 90.0;
/// How much nearer to each other the legs begin in the drawing, their right one first.
const APARTS: [f64; 2] = [3.5, 0.5];

/// The body and the limbs, as [`crate::rig::Posed::seen`] has them.
const REGIONS: usize = 5;

/// A patch of skin without hollows: some triangles and their corners.
#[derive(Debug, Clone)]
pub(crate) struct Band {
    pub(crate) corners: Vec<u32>,
    pub(crate) sides: Vec<[u32; 3]>,
}

/// The patches of the body or of a limb, from where it's on the body.
#[derive(Debug, Clone)]
pub(crate) struct Region {
    pub(crate) bands: Vec<Band>,
}

/// An edge of the skin with what's on both sides of it: the region and the triangle.
#[derive(Debug, Clone)]
pub(crate) struct Edge {
    pub(crate) ends: [u32; 2],
    pub(crate) sides: [(usize, [u32; 3]); 2],
}

/// How a skin is cut, and its edges.
#[derive(Debug)]
pub(crate) struct Cut {
    pub(crate) regions: Vec<Region>,
    pub(crate) edges: Vec<Edge>,
}

type Holds = [(usize, f64); 4];

/// Corners that follow bones.
#[derive(Debug, Clone)]
struct Flesh {
    spots: Vec<Spot>,
    /// How far each goes with the arm at its side hanging down, straight out, and right up; empty
    /// if none does.
    shapes: [Vec<Spot>; SHAPES.len()],
    holds: Arc<[Holds]>,
    cut: Arc<Cut>,
}

#[derive(Debug, Clone)]
struct Person {
    flesh: Flesh,
    joints: [Spot; NAMES.len()],
    /// Each lock of hair, a tail or a bun.
    hair: Vec<Flesh>,
}

/// Which region a corner is of, by the bone it follows most.
fn region_of(holds: &Holds) -> usize {
    let most = holds.iter().max_by(|a, b| a.1.total_cmp(&b.1));
    match most.map_or(HIPS, |(bone, _)| *bone) {
        11..=13 => 1,
        14..=16 => 2,
        5..=7 => 3,
        8..=10 => 4,
        _ => 0,
    }
}

fn added(a: Spot, b: Spot) -> Spot {
    std::array::from_fn(|i| a[i] + b[i])
}

fn less(a: Spot, b: Spot) -> Spot {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: Spot, b: Spot) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross([a, b, c]: Spot, [x, y, z]: Spot) -> Spot {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}

fn long(a: Spot) -> f64 {
    dot(a, a).sqrt()
}

/// The shortest turn from one way to another.
pub(crate) fn turn_to(from: Spot, to: Spot) -> Turn {
    let (from, to) = (from.map(|v| v / long(from)), to.map(|v| v / long(to)));
    let [a, b, c] = from;
    let [x, y, z] = to;
    let w = 1.0 + a * x + b * y + c * z;
    let [i, j, k] = cross([a, b, c], [x, y, z]);
    let turn = [i, j, k, w];
    let size = turn.iter().map(|v| v * v).sum::<f64>().sqrt();
    // Right the other way round, any turn by a half will do.
    if size < 1e-9 {
        return Turn::about(1, 180.0);
    }
    Turn(turn.map(|v| v / size))
}

/// Cuts triangles into bands: by how many edges each is away from the corners it begins at.
fn bands(sides: &[[u32; 3]], begin: &[u32]) -> Vec<Vec<[u32; 3]>> {
    let mut beside: HashMap<u32, Vec<u32>> = HashMap::new();
    for [a, b, c] in sides {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            beside.entry(*from).or_default().push(*to);
            beside.entry(*to).or_default().push(*from);
        }
    }
    let mut far: HashMap<u32, usize> = begin.iter().map(|c| (*c, 0)).collect();
    let mut next = begin.to_vec();
    let mut steps = 0;
    while !next.is_empty() {
        steps += 1;
        let around = next.iter().filter_map(|c| beside.get(c)).flatten();
        let mut found = Vec::new();
        for corner in around {
            far.entry(*corner).or_insert_with(|| {
                found.push(*corner);
                steps
            });
        }
        next = found;
    }
    let mut bands: Vec<Vec<[u32; 3]>> = Vec::new();
    for side in sides {
        // What's between corners of the same ring is with those before it.
        let most = side.iter().filter_map(|c| far.get(c)).max();
        let band = most.map_or(0, |most| most.saturating_sub(1));
        if bands.len() <= band {
            bands.resize(band + 1, Vec::new());
        }
        bands[band].push(*side);
    }
    bands
}

/// Some triangles that make a patch, with how each lies.
#[derive(Default)]
struct Patch {
    sides: Vec<[u32; 3]>,
    /// Which way each faces, one long, and how far out it is that way: in every shape.
    faces: Vec<Vec<(Spot, f64)>>,
}

impl Patch {
    /// Whether another triangle and these have no hollow between them in any shape.
    fn takes(&self, side: [u32; 3], faces: &[(Spot, f64)], shapes: &[Vec<Spot>]) -> bool {
        /// How deep one is at most, centimetres.
        const DEEP: f64 = 0.7;
        let is_under = |side: &[u32; 3], faces: &[(Spot, f64)]| {
            shapes.iter().zip(faces).all(|(spots, (way, far))| {
                let mut over = side.iter().map(|c| dot(spots[*c as usize], *way) - far);
                over.all(|over| over < DEEP)
            })
        };
        self.sides.iter().all(|own| is_under(own, faces))
            && self.faces.iter().all(|own| is_under(&side, own))
    }
}

/// The rings of a region cut into patches without hollows.
fn patches(rings: Vec<Vec<[u32; 3]>>, flesh: &Flesh) -> Vec<Band> {
    let mut shapes = vec![flesh.spots.clone()];
    for shape in flesh.shapes.iter().filter(|shape| !shape.is_empty()) {
        let spots = flesh.spots.iter().zip(shape);
        shapes.push(spots.map(|(spot, to)| added(*spot, *to)).collect());
    }
    let facing = |side| -> Vec<_> {
        shapes
            .iter()
            .map(|spots| self::facing(side, spots))
            .collect()
    };
    let mut all: Vec<Vec<[u32; 3]>> = Vec::new();
    for mut band in rings {
        let mut own = Vec::new();
        while !band.is_empty() {
            let mut patch = Patch::default();
            let mut around: Vec<[u32; 2]> = Vec::new();
            // Those beside the ones it has, until there are none.
            loop {
                let next = band.iter().position(|side| {
                    let is_beside = edges_of(*side).iter().any(|edge| around.contains(edge));
                    (patch.sides.is_empty() || is_beside)
                        && patch.takes(*side, &facing(*side), &shapes)
                });
                let Some(next) = next else {
                    break;
                };
                let side = band.remove(next);
                patch.sides.push(side);
                patch.faces.push(facing(side));
                around.extend(edges_of(side));
            }
            own.push(patch.sides);
        }
        // The largest first.
        own.sort_by_key(|sides| std::cmp::Reverse(sides.len()));
        all.extend(own);
    }
    let whole = |sides: Vec<[u32; 3]>| Band {
        corners: corners(&sides),
        sides,
    };
    all.into_iter().map(whole).collect()
}

/// The corners of some triangles, each once.
fn corners(sides: &[[u32; 3]]) -> Vec<u32> {
    let mut corners: Vec<u32> = sides.iter().flatten().copied().collect();
    corners.sort_unstable();
    corners.dedup();
    corners
}

/// Which way a triangle faces, one long, and how far out it is that way.
fn facing(side: [u32; 3], spots: &[Spot]) -> (Spot, f64) {
    let [a, b, c] = side.map(|c| spots[c as usize]);
    let way = cross(less(b, a), less(c, a));
    let size = long(way).max(1e-12);
    let way = way.map(|v| v / size);
    (way, dot(a, way))
}

fn edges_of([a, b, c]: [u32; 3]) -> [[u32; 2]; 3] {
    [(a, b), (b, c), (c, a)].map(|(a, b)| [a.min(b), a.max(b)])
}

fn root(to: &mut [usize], mut i: usize) -> usize {
    while to[i] != i {
        to[i] = to[to[i]];
        i = to[i];
    }
    i
}

/// The edges between the triangles of some regions.
fn edges(regions: &[Region]) -> Vec<Edge> {
    let mut one = HashMap::new();
    let mut both = Vec::new();
    for (i, region) in regions.iter().enumerate() {
        for side in region.bands.iter().flat_map(|b| &b.sides) {
            for ends in edges_of(*side) {
                if let Some(other) = one.insert(ends, (i, *side)) {
                    both.push(Edge {
                        ends,
                        sides: [other, (i, *side)],
                    });
                }
            }
        }
    }
    both
}

/// The corners at the open ends of some triangles.
fn ends(sides: &[[u32; 3]]) -> Vec<u32> {
    let mut edges: HashMap<[u32; 2], usize> = HashMap::new();
    for edge in sides.iter().flat_map(|side| edges_of(*side)) {
        *edges.entry(edge).or_default() += 1;
    }
    let open = edges.into_iter().filter(|(_, many)| *many == 1);
    let mut corners: Vec<u32> = open.flat_map(|(edge, _)| edge).collect();
    corners.sort_unstable();
    corners.dedup();
    corners
}

/// The parts of some triangles that don't touch each other.
fn apart(sides: &[[u32; 3]], many: usize) -> Vec<Vec<[u32; 3]>> {
    let mut to: Vec<usize> = (0..many).collect();
    for side in sides {
        let [a, b, c] = side.map(|c| root(&mut to, c as usize));
        to[b] = a;
        let c = root(&mut to, c);
        to[c] = a;
    }
    let mut parts: Vec<(usize, Vec<[u32; 3]>)> = Vec::new();
    for side in sides {
        let own = root(&mut to, side[0] as usize);
        match parts.iter_mut().find(|(root, _)| *root == own) {
            Some((_, part)) => part.push(*side),
            None => parts.push((own, vec![*side])),
        }
    }
    parts.into_iter().map(|(_, part)| part).collect()
}

impl Flesh {
    /// Of a mesh in a file, whose bones are these; so many centimetres to its metre.
    fn of(skin: &OnBones, which: &[Option<usize>], size: f64, hips: f64) -> Option<Self> {
        let spots = skin.spots.iter();
        let spots = spots.map(|[x, y, z]| [x * size, (y - hips) * size, z * size]);
        let is_there = |c: &u32| (*c as usize) < skin.spots.len();
        if !skin.sides.iter().flatten().all(is_there) {
            return None;
        }
        let holds = skin.holds.iter().map(|holds| {
            let mut own = [(HIPS, 0.0); 4];
            for (own, (bone, much)) in own.iter_mut().zip(holds) {
                if *much > 0.0 {
                    *own = ((*which.get(*bone)?)?, *much);
                }
            }
            Some(own)
        });
        let shapes = std::array::from_fn(|i| {
            let shape = skin.shapes[i].iter();
            shape.map(|to| to.map(|v| v * size)).collect()
        });
        Some(Self {
            spots: spots.collect(),
            shapes,
            holds: holds.collect::<Option<Vec<_>>>()?.into(),
            cut: Cut::of(Vec::new()),
        })
    }
}

impl Cut {
    fn of(regions: Vec<Region>) -> Arc<Self> {
        let edges = edges(&regions);
        Arc::new(Self { regions, edges })
    }
}

impl Person {
    /// `tall` is how tall they are, of the drawn person.
    fn read(data: &[u8], tall: f64) -> Option<Self> {
        let Skinned { joints, skins } = Skinned::read(data).ok()?;
        let which: Vec<_> = joints
            .iter()
            .map(|(name, _)| NAMES.iter().position(|n| n == name))
            .collect();
        let place = |name: &str| joints.iter().find(|(n, _)| n == name).map(|(_, at)| *at);
        let hips = place(NAMES[HIPS])?[1];
        let size = 100.0 / tall;
        let mut own = [[0.0; 3]; NAMES.len()];
        for (own, name) in own.iter_mut().zip(NAMES) {
            let [x, y, z] = place(name)?;
            *own = [x * size, (y - hips) * size, z * size];
        }
        let (mut bodies, hair): (Vec<_>, Vec<_>) =
            skins.iter().partition(|skin| skin.name != "hair");
        let body = bodies.pop()?;
        let mut flesh = Flesh::of(body, &which, size, hips)?;
        flesh.cut = Cut::of(regions(&flesh, &body.sides)?.into());
        let hair = hair.into_iter().map(|skin| {
            let flesh = Flesh::of(skin, &which, size, hips)?;
            let locks = apart(&skin.sides, flesh.spots.len()).into_iter();
            Some(locks.map(move |sides| {
                // From its lowest corner up.
                let high = |c: &u32| flesh.spots[*c as usize][1];
                let corners = sides.iter().flatten().copied();
                let low = corners.min_by(|a, b| high(a).total_cmp(&high(b)));
                let region = Region {
                    bands: patches(bands(&sides, low.as_slice()), &flesh),
                };
                Flesh {
                    cut: Cut::of(vec![region]),
                    ..flesh.clone()
                }
            }))
        });
        let hair: Option<Vec<_>> = hair.collect();
        Some(Self {
            flesh,
            joints: own,
            hair: hair?.into_iter().flatten().collect(),
        })
    }
}

/// The body and the limbs, each cut into bands.
fn regions(flesh: &Flesh, sides: &[[u32; 3]]) -> Option<[Region; REGIONS]> {
    let of: Vec<usize> = flesh.holds.iter().map(region_of).collect();
    let mut own: [Vec<[u32; 3]>; REGIONS] = Default::default();
    for side in sides {
        // What touches a limb is of that.
        let region = side.iter().map(|c| of.get(*c as usize)).max()??;
        own[*region].push(*side);
    }
    let is_leg = |c: &u32| own[1].iter().chain(&own[2]).flatten().any(|l| l == c);
    let made = std::array::from_fn(|i| {
        let mut begin = ends(&own[i]);
        if i == 0 {
            // The body begins where the legs do.
            begin.retain(is_leg);
        }
        let rings = bands(&own[i], &begin);
        Region {
            bands: patches(rings, flesh),
        }
    });
    made.iter()
        .all(|r: &Region| !r.bands.is_empty())
        .then_some(made)
}

/// Everyone, in the order of [`MANY`]; empty if a file isn't what it has to be.
static ALL: LazyLock<Vec<Person>> = LazyLock::new(|| {
    const FILES: [&[u8]; MANY] = [
        include_bytes!("../../../assets/models/person-0.glb"),
        include_bytes!("../../../assets/models/person-1.glb"),
        include_bytes!("../../../assets/models/person-3.glb"),
        include_bytes!("../../../assets/models/person-4.glb"),
        include_bytes!("../../../assets/models/child-0.glb"),
        include_bytes!("../../../assets/models/child-1.glb"),
        include_bytes!("../../../assets/models/child-2.glb"),
        include_bytes!("../../../assets/models/child-3.glb"),
    ];
    let builds = BUILDS.iter().chain(&KIDS);
    let read = FILES.iter().zip(builds);
    let read: Option<_> = read.map(|(data, b)| Person::read(data, b.tall)).collect();
    read.unwrap_or_default()
});

/// How a bone moves what's on it, as two quaternions: so what's between two bones bends about
/// their joint, and never gets thinner there as it would between two places.
#[derive(Debug, Clone, Copy)]
struct Moved {
    turn: Turn,
    by: [f64; 4],
}

impl Moved {
    /// About a joint that goes from one place to another.
    fn about(from: Spot, to: Spot, turn: Turn) -> Self {
        let [x, y, z] = less(to, turn.at(from));
        let by = Turn([x, y, z, 0.0]).of(turn).0.map(|v| v / 2.0);
        Self { turn, by }
    }

    fn at(&self, spot: Spot) -> Spot {
        let Turn([x, y, z, _]) = Turn(self.by).of(self.turn.back());
        added(self.turn.at(spot), [x, y, z].map(|v| v * 2.0))
    }

    /// What's a part of each of these, one altogether.
    fn mixed(of: impl Iterator<Item = (Self, f64)>) -> Option<Self> {
        let (mut first, mut turn, mut by) = (None, [0.0; 4], [0.0; 4]);
        for (moved, much) in of {
            let first = *first.get_or_insert(moved.turn.0);
            let same: f64 = first.iter().zip(moved.turn.0).map(|(a, b)| a * b).sum();
            let much = much.copysign(same);
            for i in 0..4 {
                turn[i] += moved.turn.0[i] * much;
                by[i] += moved.by[i] * much;
            }
        }
        let long = turn.iter().map(|v| v * v).sum::<f64>().sqrt();
        (long > 1e-9).then(|| Self {
            turn: Turn(turn.map(|v| v / long)),
            by: by.map(|v| v / long),
        })
    }
}

/// What someone does with their bones besides turning them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Held {
    /// Taller by so much, from the ribs up.
    pub(crate) breath: f64,
    /// How much their toes are up with the heel on the floor.
    pub(crate) sits: f64,
    /// How much they stand as they're drawn, from 0 to 1.
    pub(crate) drawn: f64,
    /// How much their left arm is the one that's raised in the drawing, from 0 to 1.
    pub(crate) raised: f64,
    /// Their weight to their left, at the shoulders.
    pub(crate) sway: f64,
}

/// Skin that's bent: its corners, and how it's cut.
#[derive(Debug)]
pub(crate) struct Bent {
    pub(crate) spots: Vec<Spot>,
    pub(crate) cut: Arc<Cut>,
}

/// Someone as they hold themselves.
#[derive(Debug)]
pub(crate) struct Posed {
    pub(crate) body: Bent,
    pub(crate) hair: Vec<Bent>,
}

impl Bent {
    /// Its triangles, with which way the skin faces at each corner: between what's around it.
    fn skin(&self) -> impl Iterator<Item = [Corner; 3]> {
        let at = |c: u32| self.spots[c as usize];
        let bands = self.cut.regions.iter().flat_map(|region| &region.bands);
        let sides = bands.flat_map(|band| &band.sides);
        let faces = flesh::faces(self.spots.len(), sides.clone(), at);
        sides.map(move |side| side.map(|c| (at(c), faces[c as usize])))
    }
}

impl Posed {
    pub(crate) fn all(&mut self) -> impl Iterator<Item = &mut Spot> {
        let hair = self.hair.iter_mut().flat_map(|hair| &mut hair.spots);
        self.body.spots.iter_mut().chain(hair)
    }

    #[cfg(test)]
    pub(crate) fn high(&self) -> f64 {
        // Without the arm that's up.
        let head = self.body.cut.regions[0].bands.iter();
        let corners = head.flat_map(|band| &band.corners);
        let ys = corners.map(|c| self.body.spots[*c as usize][1]);
        ys.fold(f64::MIN, f64::max)
    }

    pub(crate) fn skin(&self) -> Vec<[Corner; 3]> {
        let all = std::iter::once(&self.body).chain(&self.hair);
        all.flat_map(Bent::skin).collect()
    }
}

/// How long the thigh, the calf, the upper arm and the forearm are.
pub(crate) type Lengths = [[f64; 2]; 2];

/// How the raised arm of the drawing goes from joint to joint: its upper arm, its forearm and its
/// hand; and how the bones are turned then.
pub(crate) struct Raised {
    pub(crate) shoulder: Spot,
    pub(crate) ways: [Spot; 3],
    pub(crate) turns: [Turn; 3],
}

/// Someone between those a build is of, before they're bent.
fn someone(build: &Build) -> Option<Person> {
    let all = ALL.iter().zip(build.who).filter(|(_, much)| *much > 0.0);
    let (first, most) = all.clone().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let mut new = first.clone();
    let is_one = most >= 1.0;
    if is_one {
        return Some(new);
    }
    // Those whose corners are others can't be mixed.
    let many = |p: &Person| {
        let shapes = p.flesh.shapes.each_ref().map(Vec::len);
        (p.flesh.spots.len(), shapes)
    };
    let alike = all.filter(|(p, _)| many(p) == many(first));
    let whole: f64 = alike.clone().map(|(_, much)| much).sum();
    let shapes = new.flesh.shapes.iter_mut().flatten();
    let spots = new.flesh.spots.iter_mut().chain(shapes);
    let spots = spots.chain(&mut new.joints);
    spots.for_each(|spot| *spot = [0.0; 3]);
    new.hair.clear();
    for (person, much) in alike {
        let much = much / whole;
        let own = person.flesh.spots.iter();
        let own = own.chain(person.flesh.shapes.iter().flatten());
        let own = own.chain(&person.joints);
        let shapes = new.flesh.shapes.iter_mut().flatten();
        let spots = new.flesh.spots.iter_mut().chain(shapes);
        let spots = spots.chain(&mut new.joints);
        for (spot, own) in spots.zip(own) {
            *spot = std::array::from_fn(|i| spot[i] + own[i] * much);
        }
    }
    // Hair grows out of the middle of the head, and goes back into it.
    for (person, much) in ALL.iter().zip(build.who).filter(|(_, much)| *much > 0.0) {
        let in_head = |head: Spot| added(head, [0.0, IN_HEAD, 0.0]);
        let (from, to) = (in_head(person.joints[HEAD]), in_head(new.joints[HEAD]));
        new.hair.extend(person.hair.iter().cloned().map(|mut lock| {
            for spot in &mut lock.spots {
                let off = less(*spot, from);
                *spot = added(to, off.map(|v| v * much));
            }
            lock
        }));
    }
    Some(new)
}

/// How far above where the head turns the middle of it is.
const IN_HEAD: f64 = 8.0;

/// Someone of this build whose bones are turned so, in the room.
pub(crate) fn posed(
    bones: &Bones,
    held: &Held,
    build: &Build,
    lengths: Lengths,
    raised: &Raised,
) -> Option<Posed> {
    let person = someone(build)?;
    let rest = &person.joints;
    let hips = bones.hips;
    let bones = Bones {
        hips: Turn::NONE,
        ..*bones
    }
    .in_room();
    let mut moved = [Moved::about([0.0; 3], [0.0; 3], Turn::NONE); NAMES.len()];
    // The back leans from between the hips.
    moved[SPINE] = Moved::about([0.0; 3], [0.0; 3], bones.spine);
    let ribs = moved[SPINE].at(rest[CHEST]);
    let ribs = added(ribs, bones.chest.at([0.0, held.breath, 0.0]));
    moved[CHEST] = Moved::about(rest[CHEST], ribs, bones.chest);
    moved[NECK] = Moved::about(rest[NECK], moved[CHEST].at(rest[NECK]), bones.neck);
    moved[HEAD] = Moved::about(rest[HEAD], moved[NECK].at(rest[HEAD]), bones.head);
    // Each limb's bones are as long as hands and feet are to reach: how much longer, and along
    // which way at rest.
    let mut longer = [([0.0; 3], 0.0); NAMES.len()];
    // How the skin of an arm begins, and how it's turned about its bone where that ends.
    let mut twists = [[None; 2]; 2];
    // How far each shoulder is as it is with the arm down, level and right up, and how far the forearm and
    // the hand are the raised ones of the drawing, which are larger.
    let mut ups = [[0.0; SHAPES.len()]; 2];
    let drawn = [0.0, held.raised];
    for (i, way) in SIDES.into_iter().enumerate() {
        let first = ARMS[i];
        let [a, b, c] = std::array::from_fn(|k| rest[first + k]);
        let mut turns = bones.arms[i];
        let [upper_long, lower_long] = lengths[0];
        let mut longs = [upper_long, lower_long];
        let out = [way, 0.0, 0.0];
        // How far up it goes, from -1 to 1.
        let height = |along: Spot| along[1] / long(along);
        let up = height(turns[0].at(out));
        let along = |up: f64| eased((up + 1.0) / 1.6);
        let [_, _, ahead] = turns[0].at(out);
        // The shoulder goes along from the start: up, and to where the arm goes.
        let was = height(less(b, a));
        let mut shrugs = [
            -SHRUGS[0] * up.max(0.0) * way,
            SHRUGS[1] * (along(up) - along(was)),
            GOES_AHEAD * ahead * along(up),
        ];
        if i == 1 && held.raised > 0.0 {
            // As it swings its shoulder goes along a little: inwards it's higher.
            let swings = turns[0].of(raised.turns[0].back()).at([0.0, 1.0, 0.0])[0];
            let swings = swings.clamp(-SWINGS_MOST, SWINGS_MOST) * held.raised;
            let [x, y, _] = less(raised.shoulder, a);
            shrugs[0] = mix(shrugs[0], x, held.raised) + SWINGS[0] * swings;
            shrugs[1] = mix(shrugs[1], y, held.raised) - SWINGS[1] * swings;
            for (k, turn) in turns.iter_mut().enumerate() {
                let drawn = raised.turns[k];
                let to = turn_to(drawn.at(out), raised.ways[k]);
                let own = turn.of(drawn.back()).of(to).of(drawn);
                *turn = turn.between(own, held.raised);
            }
            for (own, way) in longs.iter_mut().zip(raised.ways) {
                *own = mix(*own, long(way), held.raised);
            }
        }
        let ways = [less(b, a), less(c, b)];
        let at_rest = ways.map(|to| turn_to(out, to).back());
        let from = moved[CHEST].at(added(a, shrugs));
        let [upper, lower] = [0, 1].map(|k| turns[k].of(at_rest[k]));
        let palm = Turn::about(0, PALM).of(at_rest[1]);
        let mut hand = turns[2].of(palm);
        if i == 1 && held.raised > 0.0 {
            // The fingertips go where they do in the drawing, and from there along with the arm.
            let drawn = raised.turns[2].of(palm);
            let goes = drawn.at(less(tips(&person.flesh, first + 2, c), c));
            let to = turn_to(goes, raised.ways[2]);
            let own = turns[2].of(raised.turns[2].back()).of(to).of(drawn);
            hand = hand.between(own, held.raised);
        }
        let reach = |k: usize, turn: Turn| turn.at(ways[k].map(|v| v * longs[k] / long(ways[k])));
        let elbow = added(from, reach(0, upper));
        let wrist = added(elbow, reach(1, lower));
        let [down, off, high] =
            [(was - up) / (was - HANGS), up / was, up / RIGHT_UP].map(|part| eased(part.max(0.0)));
        ups[i] = [down, 1.0 - off.max(high), high];
        moved[first] = Moved::about(a, from, upper);
        moved[first + 1] = Moved::about(b, elbow, lower);
        moved[first + 2] = Moved::about(c, wrist, hand);
        for k in 0..2 {
            let size = long(ways[k]);
            longer[first + k] = (ways[k].map(|v| v / size), longs[k] / size - 1.0);
        }
        // What a hand is turned about its forearm the forearm goes along with, more and more; and so
        // does the upper arm with what it's turned about itself, which the shoulder doesn't.
        let swung = bones.chest.back().of(upper).at(ways[0]);
        let swung = bones.chest.of(turn_to(ways[0], swung));
        twists[i] = [
            Some((Moved::about(a, from, swung), upper)),
            Some((Moved::about(b, elbow, lower), hand)),
        ];
    }
    for (i, way) in SIDES.into_iter().enumerate() {
        let first = LEGS[i];
        let [a, b, c] = std::array::from_fn(|k| rest[first + k]);
        let ways = [less(b, a), less(c, b)];
        let down = [0.0, -1.0, 0.0];
        let turns = bones.legs[i];
        let [upper, lower] = [0, 1].map(|k| turns[k].of(turn_to(down, ways[k]).back()));
        let nearer = APARTS[i] * build.hips * held.drawn;
        let from = added(a, [-nearer * way, 0.0, 0.0]);
        // The leg that's drawn standing farther out reaches the floor as well.
        let more = if i == 1 {
            1.0 + REACHES * held.drawn
        } else {
            1.0
        };
        let reach = |k: usize, turn: Turn| {
            turn.at(ways[k].map(|v| v * lengths[1][k] * more / long(ways[k])))
        };
        let knee = added(from, reach(0, upper));
        let ankle = added(knee, reach(1, lower));
        moved[first] = Moved::about(a, from, upper);
        moved[first + 1] = Moved::about(b, knee, lower);
        for k in 0..2 {
            let size = long(ways[k]);
            longer[first + k] = (ways[k].map(|v| v / size), lengths[1][k] * more / size - 1.0);
        }
        // A foot points to where most of it is.
        let on_foot = person.flesh.holds.iter().zip(&person.flesh.spots);
        let on_foot = on_foot.filter(|(holds, _)| holds[0].0 == first + 2);
        let (mut to, mut back) = ([0.0; 3], 0.0_f64);
        let points = on_foot.map(|(_, spot)| less(*spot, c));
        let points: Vec<Spot> = points.collect();
        for p in &points {
            to = added(to, [p[0], 0.0, p[2]]);
        }
        let own = turn_to(
            [0.0, 0.0, 1.0],
            if long(to) > 1e-6 { to } else { [0.0, 0.0, 1.0] },
        );
        for p in &points {
            back = back.min(own.back().at(*p)[2]);
        }
        // Sitting, its toes go up about the heel.
        let heel = [
            0.0,
            -(rest[first + 2][1] - lowest(&person)) * held.sits,
            back * held.sits,
        ];
        let [x, _, before] = turns[2].at([1.0, 0.0, 0.0]);
        let flat = Turn::about(1, (-before).atan2(x).to_degrees());
        let ankle = added(ankle, less(flat.at(heel), turns[2].at(heel)));
        moved[first + 2] = Moved::about(c, ankle, turns[2].of(own.back()));
    }
    let bend = |flesh: &Flesh| -> Vec<Spot> {
        let bent =
            flesh
                .spots
                .iter()
                .zip(flesh.holds.iter())
                .enumerate()
                .map(|(i, (spot, holds))| {
                    let side = usize::from(spot[0] > 0.0);
                    let mut spot = *spot;
                    let ups = ups[side].into_iter().zip([0.0, 0.0, drawn[side]]);
                    for (shape, (near, far)) in flesh.shapes.iter().zip(ups) {
                        let Some(to) = shape.get(i) else {
                            continue;
                        };
                        let part = holds.iter().map(|(bone, much)| {
                            let is_far = *bone > ARMS[side];
                            much * if is_far { far } else { near }
                        });
                        let part: f64 = part.sum();
                        spot = added(spot, to.map(|v| v * part));
                    }
                    let mut at = spot;
                    for (bone, much) in holds {
                        let (along, longer) = longer[*bone];
                        let far: f64 = less(spot, rest[*bone])
                            .iter()
                            .zip(along)
                            .map(|(a, b)| a * b)
                            .sum();
                        at = added(at, along.map(|v| v * far * longer * much));
                    }
                    let own = holds
                        .iter()
                        .filter(|(_, much)| *much > 0.0)
                        .map(|(bone, much)| {
                            let of = |i: usize| (bone.checked_sub(ARMS[i])).filter(|k| *k < 2);
                            let twist = [0, 1].into_iter().find_map(|i| {
                                let k = of(i)?;
                                Some((ARMS[i] + k, twists[i][k]?))
                            });
                            let Some((bone, (skin, end))) = twist else {
                                return (moved[*bone], *much);
                            };
                            let [a, b] = [0, 1].map(|k| rest[bone + k]);
                            let along = less(b, a);
                            let far: f64 =
                                less(spot, a).iter().zip(along).map(|(a, b)| a * b).sum();
                            let part = (far / long(along).powi(2)).clamp(0.0, 1.0);
                            let turn = twisted(skin.turn, end, along, part);
                            (Moved::about(a, skin.at(a), turn), *much)
                        });
                    Moved::mixed(own).map_or(at, |moved| moved.at(at))
                });
        bent.collect()
    };
    let bent = |flesh: &Flesh| Bent {
        spots: bend(flesh),
        cut: Arc::clone(&flesh.cut),
    };
    let mut body = bent(&person.flesh);
    let mut hair: Vec<Bent> = person.hair.iter().map(bent).collect();
    if hips != Turn::NONE || held.sway != 0.0 {
        let high = -lowest(&person);
        let all = hair.iter_mut().flat_map(|h| &mut h.spots);
        for spot in body.spots.iter_mut().chain(all) {
            spot[0] += held.sway * eased((spot[1] + high) / SWAYS);
            *spot = hips.at(*spot);
        }
    }
    Some(Posed { body, hair })
}

/// How high up someone is all the way over to where they sway.
const SWAYS: f64 = 145.0;
/// How much longer the leg is that's drawn standing farther out.
const REACHES: f64 = 0.038;

/// The middle of what's farthest from its joint on a bone.
fn tips(flesh: &Flesh, bone: usize, joint: Spot) -> Spot {
    /// Of how far the farthest is.
    const FAR: f64 = 0.85;
    let on = flesh.spots.iter().zip(flesh.holds.iter());
    let on = on.filter(|(_, holds)| holds[0] == (bone, 1.0));
    let far = |spot: &Spot| long(less(*spot, joint));
    let most = on.clone().map(|(spot, _)| far(spot)).fold(0.0, f64::max);
    let (mut sum, mut many) = ([0.0; 3], 0.0);
    for (spot, _) in on.filter(|(spot, _)| far(spot) >= most * FAR) {
        sum = added(sum, *spot);
        many += 1.0;
    }
    if many > 0.0 {
        sum.map(|v| v / many)
    } else {
        added(joint, [1.0, 0.0, 0.0])
    }
}

fn lowest(person: &Person) -> f64 {
    let ys = person.flesh.spots.iter().map(|p| p[1]);
    ys.fold(0.0, f64::min)
}

/// A forearm that goes along with a part of what its hand is turned about it.
fn twisted(lower: Turn, hand: Turn, along: Spot, part: f64) -> Turn {
    let axis = along.map(|v| v / long(along));
    let Turn(own) = lower.back().of(hand);
    // The shorter way round.
    let [x, y, z, w] = own.map(|v| v * 1.0_f64.copysign(own[3]));
    let about = x * axis[0] + y * axis[1] + z * axis[2];
    // Only what's about it, and not how the hand bends.
    let degrees = 2.0 * about.atan2(w).to_degrees();
    let (sin, cos) = (degrees * part / 2.0).to_radians().sin_cos();
    lower.of(Turn([axis[0] * sin, axis[1] * sin, axis[2] * sin, cos]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_has_the_shapes_of_a_shoulder_down_level_and_up() {
        for person in ALL.iter() {
            let Flesh { spots, shapes, .. } = &person.flesh;
            for shape in shapes {
                assert_eq!(shape.len(), spots.len());
                assert!(shape.iter().any(|to| long(*to) > 1.0));
                // It's of the arms: nothing else goes along.
                let legs = spots.iter().zip(shape).filter(|(spot, _)| spot[1] < 0.0);
                assert!(legs.into_iter().all(|(_, to)| long(*to) < 1e-3));
            }
        }
    }
}
