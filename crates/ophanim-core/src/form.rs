//! Things read from 3D files: their sides, and nothing else.
//!
//! The files come from anywhere, so they're read in the helper process and handed over in a
//! format of Ophanim's own, which is checked again. That's also how a drawing keeps them.

mod fbx;
pub(crate) mod glb;
mod obj;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::mesh::Spot;
use crate::picture::PictureId;

/// The kinds of files, by their extensions.
pub const KINDS: [&str; 3] = ["obj", "fbx", "glb"];
/// The most sides one has: about as many as can be drawn anew while it's turned. A finer one
/// is made coarser.
pub const MOST_SIDES: usize = 20_000;
/// The most corners and sides read of a file.
const MOST_READ: usize = 4_000_000;
/// The most corners of one side; one with more is cut into triangles.
const MOST_CORNERS: usize = 16;
/// Corners this near to each other are one, of its longest side.
const SAME: f64 = 2e-6;
/// Sides that meet at more than this have a line between them: the cosine of the angle. A pipe
/// of twelve sides is round.
const SHARP: f64 = 0.85;
/// Something is this long from end to end, centimetres; any other unit was meant.
const SIZES: std::ops::RangeInclusive<f64> = 5.0..=2000.0;
/// The longest one may be when it's kept, centimetres.
const LONGEST: f64 = 1e5;
/// How the format begins, with its version.
const MARK: &[u8; 4] = b"FRM1";
/// How many ways up there are.
pub(crate) const WAYS: u8 = 6;

/// Why a file wasn't read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Wrong {
    #[error("not a 3D file that can be read")]
    Unreadable,
    #[error("there are no sides in it")]
    Empty,
    #[error("too large")]
    TooLarge,
}

/// What a file says: corners, right, near and up, and the sides between them.
#[derive(Debug, Default)]
pub(crate) struct Raw {
    pub spots: Vec<Spot>,
    pub sides: Vec<Vec<u32>>,
    /// How many centimetres one of its units is, if it says so.
    pub unit: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Side {
    pub corners: Vec<u32>,
    /// It has no inside: it's seen from both sides.
    pub is_sheet: bool,
    /// Which of its edges have a line, each a bit, from its first corner on.
    pub sharp: u64,
}

/// A thing read from a 3D file, in centimetres: right, near and up.
#[derive(Debug, PartialEq)]
pub struct Form {
    spots: Vec<[f32; 3]>,
    sides: Vec<Side>,
}

impl Form {
    /// Reads a file of the kind with this extension.
    ///
    /// # Errors
    /// It isn't one, or too large.
    pub fn read(data: &[u8], kind: &str) -> Result<Self, Wrong> {
        // Some editors begin a text with a mark of its encoding.
        let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
        Self::of(match kind {
            "obj" => obj::read(data)?,
            "fbx" => fbx::read(data)?,
            "glb" => glb::read(data)?,
            _ => return Err(Wrong::Unreadable),
        })
    }

    pub(crate) fn of(raw: Raw) -> Result<Self, Wrong> {
        let Raw { spots, sides, unit } = raw;
        let is_good = |c: &u32| {
            let spot = spots.get(*c as usize);
            spot.is_some_and(|s| s.iter().all(|v| v.is_finite() && v.abs() < 1e12))
        };
        let sides: Vec<Vec<u32>> = sides
            .into_iter()
            .filter(|s| s.iter().all(is_good))
            .collect();
        let used = || sides.iter().flatten().map(|c| spots[*c as usize]);
        let mut ends = [[f64::MAX; 3], [f64::MIN; 3]];
        for spot in used() {
            for i in 0..3 {
                ends[0][i] = ends[0][i].min(spot[i]);
                ends[1][i] = ends[1][i].max(spot[i]);
            }
        }
        let long = (0..3).map(|i| ends[1][i] - ends[0][i]).fold(0.0, f64::max);
        if sides.is_empty() || long <= 0.0 {
            return Err(Wrong::Empty);
        }
        let scale = scale(long, unit);
        let middle: Spot = std::array::from_fn(|i| f64::midpoint(ends[0][i], ends[1][i]));
        let spots: Vec<Spot> = spots
            .iter()
            .map(|s| std::array::from_fn(|i| (s[i] - middle[i]) * scale))
            .collect();
        let long = long * scale;
        let (spots, sides, _) = welded(&spots, sides, long * SAME);
        if sides.is_empty() {
            return Err(Wrong::Empty);
        }
        let sides = sides.into_iter().flat_map(|side| flat(&spots, side));
        let mut form = Self::checked(&spots, sides.collect());
        // Coarser until it's few enough.
        let mut cells = 600.0;
        while form.sides.len() > MOST_SIDES {
            form = form.coarser(long / cells);
            cells *= 0.8;
        }
        if form.sides.is_empty() {
            return Err(Wrong::Empty);
        }
        Ok(form)
    }

    /// One of Ophanim's own, or a part of it, in centimetres: just as large, and where it is.
    ///
    /// It has lines where `faces`, the ways its corners face, break off at an edge. Where they
    /// say nothing it has them where it's sharp, as any other.
    pub(crate) fn as_made(spots: &[Spot], faces: &[Spot], sides: Vec<Vec<u32>>) -> Self {
        /// Corners this near to each other are one, centimetres.
        const CELL: f64 = 1e-3;
        /// Corners that face as much the same way as this are on one round side: the cosine of
        /// the angle.
        const ROUND: f64 = 0.999;
        let was = sides.clone();
        let (spots, mut sides, Now { spot, side }) = welded(spots, sides, CELL);
        let edges = edges(&sides);
        // Which way a side faces at one of its corners.
        let faces_at = |i: u32, corner: u32| {
            let mut own = was[side[i as usize]].iter();
            let c = own.find(|c| spot[**c as usize] == Some(corner))?;
            let faces = faces.get(*c as usize).filter(|f| dot(**f, **f) > 0.0)?;
            Some(unit(*faces))
        };
        let planes: Vec<Spot> = sides.iter().map(|s| unit(normal(&spots, s))).collect();
        let is_split = |a: u32, b: u32, at: &[u32]| {
            let [one, other] = at else {
                return true;
            };
            let same = [a, b].map(|c| Some(dot(faces_at(*one, c)?, faces_at(*other, c)?)));
            match same {
                [Some(a), Some(b)] => a.min(b) < ROUND,
                // They may go round either way.
                _ => dot(planes[*one as usize], planes[*other as usize]).abs() < SHARP,
            }
        };
        let split: HashSet<(u32, u32)> = edges
            .iter()
            .filter(|((a, b), at)| is_split(*a, *b, at))
            .map(|(edge, _)| *edge)
            .collect();
        let is_closed = turned(&spots, &mut sides, &edges);
        let is_sharp = |a: u32, b: u32| split.contains(&(a.min(b), a.max(b)));
        let sides = whole(&spots, sides, &is_closed, is_sharp);
        let sides = sides.into_iter().map(|(corners, is_closed)| Side {
            sharp: bits(&corners, is_sharp),
            corners,
            is_sheet: !is_closed,
        });
        Self {
            sides: sides.collect(),
            spots: spots.iter().map(|s| s.map(|v| v as f32)).collect(),
        }
    }

    /// With fewer sides: corners within `cell` of each other are one. What's sharp and what's
    /// closed is still what it was, and nothing else gets lines.
    fn coarser(self, cell: f64) -> Self {
        let edge = |a: u32, b: u32| (a.min(b), a.max(b));
        let mut sharp = HashSet::new();
        for side in &self.sides {
            for (i, (a, b)) in around(&side.corners).enumerate() {
                if side.sharp & 1 << i != 0 {
                    sharp.insert(edge(a, b));
                }
            }
        }
        let spots: Vec<Spot> = self.spots.iter().map(|s| s.map(f64::from)).collect();
        let is_sheet: Vec<bool> = self.sides.iter().map(|s| s.is_sheet).collect();
        let corners = self.sides.into_iter().map(|s| s.corners).collect();
        let (spots, sides, Now { spot, side: was }) = welded(&spots, corners, cell);
        let sharp: HashSet<(u32, u32)> = sharp
            .into_iter()
            .filter_map(|(a, b)| {
                let (a, b) = (spot[a as usize]?, spot[b as usize]?);
                (a != b).then_some(edge(a, b))
            })
            .collect();
        let mut new = Vec::with_capacity(sides.len());
        for (corners, was) in sides.into_iter().zip(was) {
            for corners in flat(&spots, corners) {
                new.push(Side {
                    sharp: bits(&corners, |a, b| sharp.contains(&edge(a, b))),
                    corners,
                    is_sheet: is_sheet[was],
                });
            }
        }
        Self {
            spots: spots.iter().map(|s| s.map(|v| v as f32)).collect(),
            sides: new,
        }
    }

    /// Finds out which sides are around something, and where there are lines.
    fn checked(spots: &[Spot], mut sides: Vec<Vec<u32>>) -> Self {
        let edges = edges(&sides);
        let is_closed = turned(spots, &mut sides, &edges);
        let faces: Vec<Spot> = sides.iter().map(|s| unit(normal(spots, s))).collect();
        let is_sharp = |a: u32, b: u32| {
            let at = &edges[&(a.min(b), a.max(b))];
            let first = faces[at[0] as usize];
            at.len() == 1
                || at
                    .iter()
                    .any(|i| dot(first, faces[*i as usize]).abs() < SHARP)
                || at.len() == 2 && dot(first, faces[at[1] as usize]) < SHARP
        };
        let sides = sides
            .iter()
            .zip(is_closed)
            .map(|(corners, is_closed)| Side {
                sharp: bits(corners, is_sharp),
                corners: corners.clone(),
                is_sheet: !is_closed,
            })
            .collect();
        let spots = spots.iter().map(|s| s.map(|v| v as f32)).collect();
        Self { spots, sides }
    }

    /// As it's kept.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = MARK.to_vec();
        let whole = |v: usize| (v as u32).to_le_bytes();
        bytes.extend(whole(self.spots.len()));
        bytes.extend(whole(self.sides.len()));
        for v in self.spots.iter().flatten() {
            bytes.extend(v.to_le_bytes());
        }
        for side in &self.sides {
            bytes.push(side.corners.len() as u8);
            bytes.push(side.is_sheet.into());
            // No side of one that's kept has more corners than bits.
            bytes.extend((side.sharp as u16).to_le_bytes());
            for c in &side.corners {
                bytes.extend(c.to_le_bytes());
            }
        }
        bytes
    }

    /// Reads one that was kept; `None` if it isn't one.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut rest = bytes.strip_prefix(MARK)?;
        let mut four = || -> Option<[u8; 4]> {
            let (first, others) = rest.split_first_chunk()?;
            rest = others;
            Some(*first)
        };
        let [many, count] = [four()?, four()?].map(|b| u32::from_le_bytes(b) as usize);
        if many > bytes.len() / 12 || count > MOST_SIDES * 2 || count == 0 {
            return None;
        }
        let mut spots = Vec::with_capacity(many);
        for _ in 0..many {
            let spot = [four()?, four()?, four()?].map(f32::from_le_bytes);
            if !spot.iter().all(|v| f64::from(v.abs()) <= LONGEST) {
                return None;
            }
            spots.push(spot);
        }
        let mut sides = Vec::with_capacity(count);
        for _ in 0..count {
            let [n, is_sheet, low, high] = four()?;
            if !(3..=MOST_CORNERS).contains(&n.into()) {
                return None;
            }
            let corners = (0..n).map(|_| four().map(u32::from_le_bytes));
            let corners: Vec<u32> = corners.collect::<Option<_>>()?;
            if corners.iter().any(|c| *c as usize >= many) {
                return None;
            }
            sides.push(Side {
                corners,
                is_sheet: is_sheet != 0,
                sharp: u16::from_le_bytes([low, high]).into(),
            });
        }
        rest.is_empty().then_some(Self { spots, sides })
    }

    /// Its corners, standing this way up.
    pub(crate) fn spots(&self, way: u8) -> impl Iterator<Item = Spot> {
        self.spots.iter().map(move |s| up(way, s.map(f64::from)))
    }

    pub(crate) fn sides(&self) -> &[Side] {
        &self.sides
    }
}

/// Where something is once it's stood up another way: tipped forward by quarters, and to both
/// sides.
fn up(way: u8, [x, y, z]: Spot) -> Spot {
    match way % WAYS {
        0 => [x, y, z],
        1 => [x, z, -y],
        2 => [x, -y, -z],
        3 => [x, -z, y],
        4 => [z, y, -x],
        _ => [-z, y, x],
    }
}

/// How many centimetres one of its units is: what the file says, or else what makes it the
/// likeliest size, in metres, centimetres or millimetres.
fn scale(long: f64, unit: Option<f64>) -> f64 {
    /// About how long most things are, centimetres.
    const USUAL: f64 = 150.0;
    if let Some(unit) = unit.filter(|u| (1.0..=LONGEST / 4.0).contains(&(u * long))) {
        return unit;
    }
    let off = |unit: &f64| {
        let is_size = SIZES.contains(&(unit * long));
        let off = (unit * long / USUAL).ln().abs();
        if is_size { off } else { off + 100.0 }
    };
    let likeliest = [100.0, 1.0, 0.1]
        .into_iter()
        .min_by(|a, b| off(a).total_cmp(&off(b)));
    let unit = likeliest.unwrap_or(1.0);
    // Something is wrong with one that's still a mountain, or a grain.
    if (1.0..=LONGEST / 4.0).contains(&(unit * long)) {
        unit
    } else {
        USUAL / long
    }
}

/// Which of the file's axes goes up, if it doesn't say so: y, or else z. Things stand with
/// their feet at zero and their middle over it, or else on the larger foot.
fn is_z_up(spots: &[Spot]) -> bool {
    /// How near to zero is at it, of its size.
    const NEAR: f64 = 0.02;
    /// Its foot must be so much larger one way: most files have y up.
    const LARGER: f64 = 1.5;
    let mut ends = [[f64::MAX; 3], [f64::MIN; 3]];
    for spot in spots {
        for i in 0..3 {
            ends[0][i] = ends[0][i].min(spot[i]);
            ends[1][i] = ends[1][i].max(spot[i]);
        }
    }
    let long: Spot = std::array::from_fn(|i| (ends[1][i] - ends[0][i]).max(1e-12));
    let stands = |i: usize| ends[0][i].abs() < long[i] * NEAR;
    let is_over = |i: usize| (ends[0][i] + ends[1][i]).abs() < long[i] * NEAR * 4.0;
    if stands(1) != stands(2) {
        let up = if stands(1) { 1 } else { 2 };
        if is_over(3 - up) {
            return up == 2;
        }
    }
    let foot = |up: usize| {
        let low = spots
            .iter()
            .filter(|s| s[up] < ends[0][up] + long[up] * NEAR);
        let other = 3 - up;
        let mut foot = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
        for s in low {
            foot = [
                foot[0].min(s[0]),
                foot[1].max(s[0]),
                foot[2].min(s[other]),
                foot[3].max(s[other]),
            ];
        }
        (foot[1] - foot[0]) / long[0] * (foot[3] - foot[2]) / long[other]
    };
    foot(2) > foot(1) * LARGER
}

/// A side's edges, each from one corner to the next.
fn around(side: &[u32]) -> impl Iterator<Item = (u32, u32)> {
    let next = side.iter().cycle().skip(1);
    side.iter().copied().zip(next.copied())
}

/// The edges of a side that are so, one bit each.
fn bits(side: &[u32], is_so: impl Fn(u32, u32) -> bool) -> u64 {
    let edges = around(side).enumerate();
    let so = edges.filter(|(_, (a, b))| is_so(*a, *b));
    so.fold(0, |bits, (i, _)| bits | 1 << i)
}

/// The sides at each edge.
fn edges(sides: &[Vec<u32>]) -> HashMap<(u32, u32), Vec<u32>> {
    let mut edges: HashMap<_, Vec<u32>> = HashMap::with_capacity(sides.len() * 2);
    for (i, side) in sides.iter().enumerate() {
        for (a, b) in around(side) {
            edges
                .entry((a.min(b), a.max(b)))
                .or_default()
                .push(i as u32);
        }
    }
    edges
}

/// What's become of things: which corner each corner is now, and which side each side was.
struct Now {
    spot: Vec<Option<u32>>,
    side: Vec<usize>,
}

/// Makes corners within `cell` of each other one, and leaves out what's gone by that and what's
/// there twice.
fn welded(spots: &[Spot], sides: Vec<Vec<u32>>, cell: f64) -> (Vec<Spot>, Vec<Vec<u32>>, Now) {
    let mut at: HashMap<[i64; 3], u32> = HashMap::new();
    let mut new: Vec<(Spot, f64)> = Vec::new();
    let mut is: Vec<Option<u32>> = vec![None; spots.len()];
    let mut seen = HashSet::new();
    let mut kept = Vec::with_capacity(sides.len());
    let mut was = Vec::with_capacity(sides.len());
    for (i, mut side) in sides.into_iter().enumerate() {
        for c in &mut side {
            let spot = spots[*c as usize];
            *c = *is[*c as usize].get_or_insert_with(|| {
                let key = spot.map(|v| (v / cell).round() as i64);
                let i = *at.entry(key).or_insert_with(|| {
                    new.push(([0.0; 3], 0.0));
                    new.len() as u32 - 1
                });
                let (sum, n) = &mut new[i as usize];
                *n += 1.0;
                for (sum, v) in sum.iter_mut().zip(spot) {
                    *sum += v;
                }
                i
            });
        }
        side.dedup();
        while side.len() > 1 && side.first() == side.last() {
            side.pop();
        }
        let mut same = side.clone();
        same.sort_unstable();
        if side.len() >= 3 && seen.insert(same) {
            kept.push(side);
            was.push(i);
        }
    }
    let spots = new.into_iter().map(|(sum, n)| sum.map(|v| v / n));
    let now = Now {
        spot: is,
        side: was,
    };
    (spots.collect(), kept, now)
}

/// A side as it is if it's flat and has no hollows, or else as triangles.
fn flat(spots: &[Spot], side: Vec<u32>) -> Vec<Vec<u32>> {
    /// Cutting one with more corners properly would take too long.
    const MOST_CUT: usize = 2000;
    let faces = normal(spots, &side);
    let area = dot(faces, faces).sqrt();
    if area < 1e-12 {
        return Vec::new();
    }
    let faces = unit(faces);
    let spot = |c: u32| spots[c as usize];
    let turn =
        |a: u32, b: u32, c: u32| dot(cross(less(spot(b), spot(a)), less(spot(c), spot(b))), faces);
    let n = side.len();
    let is_whole = |c: &u32| side.iter().filter(|o| *o == c).count() == 1;
    let slack = area.sqrt() * 1e-3;
    let is_flat = n == 3
        || n <= MOST_CORNERS
            && (0..n).all(|i| turn(side[i], side[(i + 1) % n], side[(i + 2) % n]) >= -1e-9 * area)
            && side
                .iter()
                .all(|c| dot(less(spot(*c), spot(side[0])), faces).abs() < slack)
            && side.iter().all(is_whole);
    if is_flat {
        return vec![side];
    }
    let mut cut = Vec::with_capacity(n - 2);
    let mut left = side;
    while left.len() > 3 {
        let n = left.len();
        let is_ear = |i: usize| {
            let [a, b, c] = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            turn(a, b, c) > 0.0
                && left.iter().all(|p| {
                    [a, b, c].contains(p)
                        || turn(a, b, *p) < 0.0
                        || turn(b, c, *p) < 0.0
                        || turn(c, a, *p) < 0.0
                })
        };
        // One that crosses itself has none.
        let ear = if n > MOST_CUT {
            None
        } else {
            (0..n).find(|i| is_ear(*i))
        };
        let i = ear.unwrap_or(1);
        cut.push(vec![left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    cut.push(left);
    cut.retain(|c| {
        let faces = normal(spots, c);
        dot(faces, faces).sqrt() > area * 1e-12
    });
    cut
}

/// Puts triangles together to the sides they were cut from: two that follow each other to one
/// with four corners, though it's a little bent, and then all that are flat, so long as they
/// have no hollows. Each comes with whether it's closed.
fn whole(
    spots: &[Spot],
    sides: Vec<Vec<u32>>,
    is_closed: &[bool],
    is_sharp: impl Fn(u32, u32) -> bool,
) -> Vec<(Vec<u32>, bool)> {
    /// How much two that follow each other may be bent, and two that are flat: the cosines.
    const BENT: f64 = 0.9;
    const FLAT: f64 = 1.0 - 1e-6;
    /// As many corners as there are bits for their edges.
    const MOST: usize = u64::BITS as usize;
    let plane = |side: &[u32]| unit(normal(spots, side));
    // One of both, without the edges between them.
    let joined = |one: &[u32], other: &[u32], least: f64| -> Option<Vec<u32>> {
        let faces = plane(one);
        if dot(faces, plane(other)) < least || one.len() + other.len() > MOST + 2 {
            return None;
        }
        let (n, m) = (one.len(), other.len());
        let is_shared = |a: u32, b: u32| around(other).any(|edge| edge == (b, a));
        // From where they part, so that what they share comes last.
        let edges: Vec<_> = around(one).collect();
        let shared = edges.iter().filter(|(a, b)| is_shared(*a, *b)).count();
        let last = (0..n).find(|i| {
            let ((a, b), (c, d)) = (edges[*i], edges[(i + 1) % n]);
            is_shared(a, b) && !is_shared(c, d)
        })?;
        if edges
            .iter()
            .any(|(a, b)| is_shared(*a, *b) && is_sharp(*a, *b))
        {
            return None;
        }
        let own = (0..=n - shared).map(|i| one[(last + 1 + i) % n]);
        let mut all: Vec<u32> = own.collect();
        let from = other.iter().position(|c| all.last() == Some(c))?;
        all.extend((1..m - shared).map(|i| other[(from + i) % m]));
        let mut once = all.clone();
        once.sort_unstable();
        once.dedup();
        let k = all.len();
        let is_hollow = |i: usize| {
            let [a, b, c] = [i, i + 1, i + 2].map(|i| spots[all[i % k] as usize]);
            let turn = dot(cross(less(b, a), less(c, b)), faces);
            turn < -1e-6 * (dot(less(b, a), less(b, a)) * dot(less(c, b), less(c, b))).sqrt()
        };
        (once.len() == k && k > 2 && !(0..k).any(is_hollow)).then_some(all)
    };
    let mut paired: Vec<(Vec<u32>, bool)> = Vec::with_capacity(sides.len());
    for (side, is_closed) in sides.into_iter().zip(is_closed) {
        if let Some((last, _)) = paired.last_mut().filter(|(l, _)| l.len() == 3)
            && let Some(both) = joined(last, &side, BENT)
        {
            *last = both;
        } else {
            paired.push((side, *is_closed));
        }
    }
    // The flat ones, each with those beside it until none is left that fits.
    let mut at: HashMap<(u32, u32), usize> = HashMap::new();
    for (i, (side, _)) in paired.iter().enumerate() {
        at.extend(around(side).map(|edge| (edge, i)));
    }
    let mut is_gone = vec![false; paired.len()];
    for i in 0..paired.len() {
        while !is_gone[i] {
            let own = &paired[i].0;
            let fits = around(own).find_map(|(a, b)| {
                let k = at.get(&(b, a))?;
                let is_there = *k != i && !is_gone[*k];
                let both = is_there.then(|| joined(own, &paired[*k].0, FLAT));
                Some((*k, both??))
            });
            let Some((k, both)) = fits else {
                break;
            };
            is_gone[k] = true;
            at.extend(around(&both).map(|edge| (edge, i)));
            paired[i].0 = both;
        }
    }
    let kept = paired.into_iter().zip(is_gone);
    kept.filter_map(|(side, is_gone)| (!is_gone).then_some(side))
        .collect()
}

/// Has the sides that hang together go round the same way, outwards where they close around
/// something. Gives whether each does.
fn turned(
    spots: &[Spot],
    sides: &mut [Vec<u32>],
    edges: &HashMap<(u32, u32), Vec<u32>>,
) -> Vec<bool> {
    let mut is_closed = vec![false; sides.len()];
    let mut is_done = vec![false; sides.len()];
    for first in 0..sides.len() {
        if is_done[first] {
            continue;
        }
        is_done[first] = true;
        let mut part = vec![first];
        let mut closes = true;
        let mut next = 0;
        while let Some(i) = part.get(next).copied() {
            next += 1;
            for (a, b) in around(&sides[i].clone()) {
                let [one, other] = edges[&(a.min(b), a.max(b))][..] else {
                    closes = false;
                    continue;
                };
                let other = if one as usize == i { other } else { one } as usize;
                let goes_along = around(&sides[other]).any(|edge| edge == (a, b));
                if is_done[other] {
                    // It has only one side, as a loop of paper with a twist.
                    closes &= !goes_along && other != i;
                    continue;
                }
                if goes_along {
                    sides[other].reverse();
                }
                is_done[other] = true;
                part.push(other);
            }
        }
        if closes {
            let at = |i: &usize| spots[sides[*i][0] as usize];
            let volume: f64 = part
                .iter()
                .map(|i| dot(normal(spots, &sides[*i]), at(i)))
                .sum();
            for i in part {
                is_closed[i] = true;
                if volume < 0.0 {
                    sides[i].reverse();
                }
            }
        }
    }
    is_closed
}

fn normal(spots: &[Spot], side: &[u32]) -> Spot {
    let Some(first) = side.first() else {
        return [0.0; 3];
    };
    // From its first corner, as far from the middle little would be left of it.
    let spot = |c: u32| less(spots[c as usize], spots[*first as usize]);
    around(side).fold([0.0; 3], |sum, (a, b)| {
        let by = cross(spot(a), spot(b));
        std::array::from_fn(|i| sum[i] + by[i])
    })
}

fn less(a: Spot, b: Spot) -> Spot {
    std::array::from_fn(|i| a[i] - b[i])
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
    let long = dot(a, a).sqrt().max(1e-30);
    a.map(|v| v / long)
}

/// A form in a drawing, by the name of its bytes there, and which way up it stands.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Placed {
    pub id: PictureId,
    #[serde(default, skip_serializing_if = "is_first")]
    pub way: u8,
    /// Itself, once its bytes are read.
    #[serde(skip)]
    pub form: Option<Arc<Form>>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_first(way: &u8) -> bool {
    *way == 0
}

impl PartialEq for Placed {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.way == other.way
    }
}

#[cfg(test)]
pub(crate) mod tests;
