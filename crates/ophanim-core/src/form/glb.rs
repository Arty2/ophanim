//! GLB files: glTF 2.0 with everything in one file. Of that only corners, sides, lines, how the
//! parts hang together and how they move are read. What a file names elsewhere stays closed, and
//! one that needs it isn't read.

use std::collections::HashMap;
use std::ops::Range;

use serde::Deserialize;

use super::{MOST_READ, Raw, Wrong};
use crate::mesh::Spot;

/// Centimetres in the metres that every such file is in.
const UNIT: f64 = 100.0;
/// How numbers are written, as the format has it.
const BYTE: u32 = 5121;
const SHORT: u32 = 5123;
const WHOLE: u32 = 5125;
const FLOAT: u32 = 5126;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct File {
    extensions_required: Vec<String>,
    scene: Option<usize>,
    scenes: Vec<Scene>,
    nodes: Vec<Node>,
    meshes: Vec<Mesh>,
    skins: Vec<Skin>,
    accessors: Vec<Accessor>,
    buffer_views: Vec<BufferView>,
    buffers: Vec<Buffer>,
    animations: Vec<Animation>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Scene {
    nodes: Vec<usize>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Node {
    name: String,
    children: Vec<usize>,
    mesh: Option<usize>,
    skin: Option<usize>,
    /// By columns; or else the three below.
    matrix: Option<[f64; 16]>,
    translation: Option<[f64; 3]>,
    rotation: Option<[f64; 4]>,
    scale: Option<[f64; 3]>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Mesh {
    primitives: Vec<Primitive>,
    extras: Extras,
}

/// What a mesh can become is only named here.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Extras {
    target_names: Vec<String>,
}

/// The bones that the corners of a mesh follow.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Skin {
    joints: Vec<usize>,
    /// From where each bone was when the mesh was put on them.
    inverse_bind_matrices: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct Primitive {
    attributes: Attributes,
    indices: Option<usize>,
    mode: Option<u32>,
    /// Shapes it can become: how far each corner goes for that.
    #[serde(default)]
    targets: Vec<Attributes>,
}

#[derive(Debug, Deserialize)]
struct Attributes {
    #[serde(rename = "POSITION")]
    position: Option<usize>,
    /// Which way the surface faces at each corner.
    #[serde(rename = "NORMAL")]
    faces: Option<usize>,
    /// The four bones that each corner follows, and how much.
    #[serde(rename = "JOINTS_0")]
    bones: Option<usize>,
    #[serde(rename = "WEIGHTS_0")]
    weights: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Accessor {
    buffer_view: Option<usize>,
    #[serde(default)]
    byte_offset: usize,
    component_type: u32,
    count: usize,
    #[serde(rename = "type")]
    kind: String,
    sparse: Option<serde::de::IgnoredAny>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BufferView {
    buffer: usize,
    #[serde(default)]
    byte_offset: usize,
    byte_length: usize,
    byte_stride: Option<usize>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Buffer {
    uri: Option<serde::de::IgnoredAny>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Animation {
    channels: Vec<Channel>,
    samplers: Vec<Sampler>,
}

#[derive(Debug, Deserialize)]
struct Channel {
    sampler: usize,
    target: Target,
}

#[derive(Debug, Deserialize)]
struct Target {
    node: Option<usize>,
    path: String,
}

#[derive(Debug, Deserialize)]
struct Sampler {
    input: usize,
    output: usize,
    interpolation: Option<String>,
}

/// Where something of a part goes: three rows, the last of each how far it's moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Place([[f64; 4]; 3]);

/// A node that's turned about its origin, with all that hangs on it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Turn<'a> {
    pub name: &'a str,
    pub about: About,
    /// Degrees, the way a screw goes in along the axis.
    pub by: f64,
}

/// Which of a node's own axes it turns about, as the file has them.
#[derive(Debug, Clone, Copy)]
pub(crate) enum About {
    Up,
    Near,
}

impl Turn<'_> {
    fn place(&self) -> Place {
        let (sin, cos) = (self.by / 2.0).to_radians().sin_cos();
        let turned = match self.about {
            About::Up => [0.0, sin, 0.0, cos],
            About::Near => [0.0, 0.0, sin, cos],
        };
        Place::new(turned, [0.0; 3], [1.0; 3])
    }
}

impl Place {
    const HERE: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ]);

    /// By columns, as they're in the file.
    fn of_columns(m: &[f64; 16]) -> Self {
        Self(std::array::from_fn(|i| {
            std::array::from_fn(|k| m[k * 4 + i])
        }))
    }

    fn new([x, y, z, w]: [f64; 4], moved: Spot, scale: Spot) -> Self {
        let long = (x * x + y * y + z * z + w * w).sqrt();
        let [x, y, z, w] = [x, y, z, w].map(|v| v / long);
        let turn = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - z * w),
                2.0 * (x * z + y * w),
            ],
            [
                2.0 * (x * y + z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - x * w),
            ],
            [
                2.0 * (x * z - y * w),
                2.0 * (y * z + x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        Self(std::array::from_fn(|i| {
            let [a, b, c] = turn[i];
            [a * scale[0], b * scale[1], c * scale[2], moved[i]]
        }))
    }

    /// What's placed so within what's placed as `self`.
    fn of(&self, inner: &Self) -> Self {
        Self(self.0.map(|row| {
            std::array::from_fn(|k| {
                let moved = if k == 3 { row[3] } else { 0.0 };
                (0..3).map(|i| row[i] * inner.0[i][k]).sum::<f64>() + moved
            })
        }))
    }

    fn at(&self, [x, y, z]: Spot) -> Spot {
        self.0.map(|[a, b, c, d]| a * x + b * y + c * z + d)
    }

    /// Where a corner in the room's own axes and centimetres is: right, near and up.
    pub(crate) fn put(&self, spot: Spot) -> Spot {
        room(self.at(room(spot).map(|v| v / UNIT))).map(|v| v * UNIT)
    }
}

/// From the file's right, up and near to the room's right, near and up, and back.
fn room([x, y, z]: Spot) -> Spot {
    [x, z, y]
}

/// What's drawn by one node, as it's before the node is placed, in metres.
#[derive(Debug, Default)]
struct Drawn {
    spots: Vec<Spot>,
    /// Which way each corner faces; nowhere where the file doesn't say, or it isn't read.
    faces: Vec<Spot>,
    sides: Vec<Vec<u32>>,
    lines: Vec<[u32; 2]>,
    /// The bones of its skin that each corner follows, and how much; empty without a skin.
    holds: Vec<[(u32, f64); 4]>,
}

/// A node that something hangs on or that's drawn.
#[derive(Debug)]
struct Joint {
    name: String,
    /// The one it hangs on, which comes before it.
    on: Option<usize>,
    /// Its number in the file.
    node: usize,
    place: Place,
    drawn: Drawn,
    skin: Option<usize>,
}

/// How one node moves in one way: when, and where it is then.
#[derive(Debug)]
struct Move {
    joint: usize,
    path: Path,
    times: Vec<f64>,
    values: Vec<[f64; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Path {
    Moved,
    Turned,
    Scaled,
}

/// The way a node is placed, in its three parts.
type Parts = ([f64; 4], Spot, Spot);

struct Reader<'a> {
    file: File,
    bytes: &'a [u8],
    /// How much more is read at most.
    left: usize,
    /// Whether which way corners face is read too.
    has_faces: bool,
}

/// A piece of the file: what it's called, and its bytes.
fn chunk(data: &[u8]) -> Option<([u8; 4], &[u8], &[u8])> {
    let (long, rest) = data.split_first_chunk()?;
    let (name, rest) = rest.split_first_chunk()?;
    let long = usize::try_from(u32::from_le_bytes(*long)).ok()?;
    let (inside, rest) = rest.split_at_checked(long)?;
    Some((*name, inside, rest))
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Option<Self> {
        let rest = data.strip_prefix(b"glTF\x02\0\0\0")?;
        // Its whole length, which the pieces say as well.
        let (_, rest) = rest.split_first_chunk::<4>()?;
        let (name, text, rest) = chunk(rest)?;
        let file: File = (name == *b"JSON").then(|| serde_json::from_slice(text).ok())??;
        let bytes = match chunk(rest) {
            Some((name, bytes, _)) if name == *b"BIN\0" => bytes,
            _ => &[],
        };
        // How it looks isn't read, but packed corners would have to be unpacked.
        let is_look =
            |name: &String| name.starts_with("KHR_materials_") || name.contains("texture");
        file.extensions_required
            .iter()
            .all(is_look)
            .then_some(Self {
                file,
                bytes,
                left: MOST_READ,
                has_faces: false,
            })
    }

    fn spend(&mut self, much: usize) -> Result<(), Wrong> {
        self.left = self.left.checked_sub(much).ok_or(Wrong::TooLarge)?;
        Ok(())
    }

    /// Where the numbers of a list are: so many of so many bytes each.
    fn list(
        &mut self,
        which: usize,
        kind: &str,
        of: u32,
        each: usize,
    ) -> Result<Vec<Range<usize>>, Wrong> {
        let count = self.file.accessors.get(which).map_or(0, |a| a.count);
        self.spend(count)?;
        self.ranges(which, kind, of, each).ok_or(Wrong::Unreadable)
    }

    fn ranges(&self, which: usize, kind: &str, of: u32, each: usize) -> Option<Vec<Range<usize>>> {
        let list = self.file.accessors.get(which)?;
        if list.kind != kind || list.component_type != of || list.sparse.is_some() {
            return None;
        }
        let view = self.file.buffer_views.get(list.buffer_view?)?;
        // Only the first can be in the file itself.
        let is_inside = view.buffer == 0 && self.file.buffers.first()?.uri.is_none();
        let to = view.byte_offset.checked_add(view.byte_length)?;
        if !is_inside || to > self.bytes.len() {
            return None;
        }
        let step = view.byte_stride.unwrap_or(each);
        let from = view.byte_offset.checked_add(list.byte_offset)?;
        let last = list.count.checked_sub(1)?.checked_mul(step)?;
        let end = from.checked_add(last)?.checked_add(each)?;
        (step >= each && end <= to).then(|| {
            let at = (0..list.count).map(|i| from + i * step);
            at.map(|at| at..at + each).collect()
        })
    }

    fn floats<const N: usize>(&mut self, which: usize, kind: &str) -> Result<Vec<[f64; N]>, Wrong> {
        let ranges = self.list(which, kind, FLOAT, N * 4)?;
        let (all, bytes) = (ranges.into_iter(), self.bytes);
        let number = |four: &[u8]| {
            four.try_into()
                .map_or(f64::NAN, |b| f32::from_le_bytes(b).into())
        };
        let read = |range: Range<usize>| {
            let four = &bytes[range];
            std::array::from_fn(|i| number(&four[i * 4..i * 4 + 4]))
        };
        let all: Vec<[f64; N]> = all.map(read).collect();
        let is_good = all.iter().flatten().all(|v| v.is_finite());
        is_good.then_some(all).ok_or(Wrong::Unreadable)
    }

    fn corners(&mut self, which: usize) -> Result<Vec<u32>, Wrong> {
        let of = self.file.accessors.get(which).map(|a| a.component_type);
        let (of, each) = match of {
            Some(BYTE) => (BYTE, 1),
            Some(SHORT) => (SHORT, 2),
            _ => (WHOLE, 4),
        };
        let ranges = self.list(which, "SCALAR", of, each)?;
        Ok(ranges.into_iter().map(|r| self.whole(r)).collect())
    }

    /// The whole number in these bytes.
    fn whole(&self, range: Range<usize>) -> u32 {
        let bytes = self.bytes[range].iter().rev();
        bytes.fold(0, |sum, b| sum << 8 | u32::from(*b))
    }

    /// Four small whole numbers each, and how large they can be.
    fn fours(&mut self, which: usize) -> Result<(Vec<[u32; 4]>, u32), Wrong> {
        let of = self.file.accessors.get(which).map(|a| a.component_type);
        let (of, each, most) = match of {
            Some(BYTE) => (BYTE, 1, 255),
            _ => (SHORT, 2, 65_535),
        };
        let ranges = self.list(which, "VEC4", of, each * 4)?;
        let four = |r: Range<usize>| {
            std::array::from_fn(|i| self.whole(r.start + i * each..r.start + (i + 1) * each))
        };
        Ok((ranges.into_iter().map(four).collect(), most))
    }

    /// Which bones so many corners follow, and how much: one altogether.
    fn holds(
        &mut self,
        bones: usize,
        weights: usize,
        count: usize,
    ) -> Result<Vec<[(u32, f64); 4]>, Wrong> {
        let (bones, _) = self.fours(bones)?;
        let of = self.file.accessors.get(weights).map(|a| a.component_type);
        let weights: Vec<[f64; 4]> = if of == Some(FLOAT) {
            self.floats::<4>(weights, "VEC4")?
        } else {
            let (parts, most) = self.fours(weights)?;
            let part = |v: u32| f64::from(v) / f64::from(most);
            parts.into_iter().map(|w| w.map(part)).collect()
        };
        if bones.len() != count || weights.len() != count {
            return Err(Wrong::Unreadable);
        }
        let hold = |(bones, weights): ([u32; 4], [f64; 4])| {
            let all: f64 = weights.iter().sum();
            // One that follows none follows its first.
            let own = if all > 1e-6 {
                weights.map(|w| w / all)
            } else {
                [1.0, 0.0, 0.0, 0.0]
            };
            std::array::from_fn(|i| (bones[i], own[i]))
        };
        Ok(bones.into_iter().zip(weights).map(hold).collect())
    }

    /// How a skin's bones place what's on them, once every joint is placed.
    fn bones(
        &mut self,
        skin: usize,
        joints: &[Joint],
        places: &[Place],
    ) -> Result<Vec<Place>, Wrong> {
        let skin = self.file.skins.get(skin).ok_or(Wrong::Unreadable)?;
        let (nodes, back) = (skin.joints.clone(), skin.inverse_bind_matrices);
        self.spend(nodes.len() + self.file.nodes.len())?;
        let mut at = vec![None; self.file.nodes.len()];
        for (joint, place) in std::iter::zip(joints, places) {
            at[joint.node] = Some(*place);
        }
        let back = back.map(|b| self.floats::<16>(b, "MAT4")).transpose()?;
        let bone = |(i, node): (usize, &usize)| {
            let place: Place = (*at.get(*node)?)?;
            Some(match &back {
                Some(back) => place.of(&Place::of_columns(back.get(i)?)),
                None => place,
            })
        };
        let bones: Option<_> = nodes.iter().enumerate().map(bone).collect();
        bones.ok_or(Wrong::Unreadable)
    }

    fn drawn(&mut self, mesh: usize, has_skin: bool) -> Result<Drawn, Wrong> {
        let mesh = self.file.meshes.get(mesh).ok_or(Wrong::Unreadable)?;
        let primitives = mesh.primitives.iter();
        let primitives: Vec<_> = primitives
            .map(|p| {
                let of = &p.attributes;
                let holds = of.bones.zip(of.weights);
                (of.position, of.faces, p.indices, p.mode.unwrap_or(4), holds)
            })
            .collect();
        self.spend(primitives.len())?;
        let mut drawn = Drawn::default();
        for (spots, faces, corners, mode, holds) in primitives {
            // Without places nothing's drawn, and points aren't.
            let Some(spots) = spots.filter(|_| mode != 0) else {
                continue;
            };
            let spots = self.floats::<3>(spots, "VEC3")?;
            let faces = match faces.filter(|_| self.has_faces) {
                Some(faces) => self.floats::<3>(faces, "VEC3")?,
                None => vec![[0.0; 3]; spots.len()],
            };
            if faces.len() != spots.len() {
                return Err(Wrong::Unreadable);
            }
            let corners = match corners {
                Some(corners) => self.corners(corners)?,
                None => (0..spots.len() as u32).collect(),
            };
            if corners.iter().any(|c| *c as usize >= spots.len()) {
                return Err(Wrong::Unreadable);
            }
            if has_skin {
                let (bones, weights) = holds.ok_or(Wrong::Unreadable)?;
                drawn.holds.extend(self.holds(bones, weights, spots.len())?);
            }
            let from = drawn.spots.len() as u32;
            drawn.spots.extend(spots);
            drawn.faces.extend(faces);
            let c: Vec<u32> = corners.into_iter().map(|c| c + from).collect();
            let (sides, lines) = (&mut drawn.sides, &mut drawn.lines);
            match mode {
                1 => lines.extend(c.as_chunks().0),
                2 | 3 => {
                    lines.extend(c.windows(2).map(|w| [w[0], w[1]]));
                    if let ([first, _, .., last], 2) = (c.as_slice(), mode) {
                        lines.push([*last, *first]);
                    }
                }
                4 => sides.extend(c.as_chunks::<3>().0.iter().map(|c| c.to_vec())),
                // Every other one goes round the other way.
                5 => sides.extend(c.windows(3).enumerate().map(|(i, w)| match i % 2 {
                    0 => w.to_vec(),
                    _ => vec![w[1], w[0], w[2]],
                })),
                6 => sides.extend(c.windows(2).skip(1).map(|w| vec![c[0], w[0], w[1]])),
                _ => return Err(Wrong::Unreadable),
            }
        }
        Ok(drawn)
    }

    /// How far the corners of a node's mesh go for the shape of this name, if it has that.
    fn shape(&mut self, node: usize, name: &str) -> Result<Vec<Spot>, Wrong> {
        let mesh = self.file.nodes.get(node).and_then(|n| n.mesh);
        let Some(mesh) = mesh.and_then(|mesh| self.file.meshes.get(mesh)) else {
            return Ok(Vec::new());
        };
        let Some(which) = mesh.extras.target_names.iter().position(|n| n == name) else {
            return Ok(Vec::new());
        };
        let targets = mesh
            .primitives
            .iter()
            .map(|p| p.targets.get(which)?.position);
        let targets: Vec<usize> = targets.collect::<Option<_>>().ok_or(Wrong::Unreadable)?;
        let mut all = Vec::new();
        for target in targets {
            all.extend(self.floats::<3>(target, "VEC3")?);
        }
        Ok(all)
    }

    fn parts(node: &Node) -> Parts {
        (
            node.rotation.unwrap_or([0.0, 0.0, 0.0, 1.0]),
            node.translation.unwrap_or_default(),
            node.scale.unwrap_or([1.0; 3]),
        )
    }

    /// The nodes of its scene, each after the one it hangs on.
    fn joints(&mut self) -> Result<Vec<Joint>, Wrong> {
        let count = self.file.nodes.len();
        self.spend(count)?;
        let mut is_hung = vec![false; count];
        for child in self.file.nodes.iter().flat_map(|n| &n.children) {
            // Each hangs on one at most: so none hangs on itself.
            match is_hung.get_mut(*child) {
                Some(is_hung) if !*is_hung => *is_hung = true,
                _ => return Err(Wrong::Unreadable),
            }
        }
        let scene = self.file.scenes.get(self.file.scene.unwrap_or(0));
        let mut next: Vec<(usize, Option<usize>)> = match scene {
            Some(scene) => scene.nodes.iter().map(|n| (*n, None)).collect(),
            None => (0..count).map(|n| (n, None)).collect(),
        };
        next.retain(|(n, _)| is_hung.get(*n) == Some(&false));
        next.sort_unstable();
        next.dedup();
        next.reverse();
        let mut joints = Vec::new();
        while let Some((node, on)) = next.pop() {
            let it = &self.file.nodes[node];
            let place = match it.matrix {
                Some(m) => Place::of_columns(&m),
                None => {
                    let (turned, moved, scaled) = Self::parts(it);
                    Place::new(turned, moved, scaled)
                }
            };
            let (name, mesh, skin) = (it.name.clone(), it.mesh, it.skin);
            next.extend(it.children.iter().rev().map(|c| (*c, Some(joints.len()))));
            let drawn = mesh.map(|mesh| self.drawn(mesh, skin.is_some()));
            let drawn = drawn.transpose()?;
            joints.push(Joint {
                name,
                on,
                node,
                place,
                drawn: drawn.unwrap_or_default(),
                skin,
            });
        }
        Ok(joints)
    }

    /// How its first animation moves the joints, and how long that takes.
    fn moves(&mut self, joints: &[Joint]) -> Result<(Vec<Move>, f64), Wrong> {
        let Some(first) = self.file.animations.first_mut().map(std::mem::take) else {
            return Ok((Vec::new(), 0.0));
        };
        let mut moves = Vec::with_capacity(first.channels.len());
        for channel in first.channels {
            let path = match &*channel.target.path {
                "translation" => Path::Moved,
                "rotation" => Path::Turned,
                "scale" => Path::Scaled,
                // Shapes that become others.
                _ => continue,
            };
            let node = channel.target.node;
            let joint = joints.iter().position(|j| Some(j.node) == node);
            let sampler = first.samplers.get(channel.sampler);
            let (joint, sampler) = joint.zip(sampler).ok_or(Wrong::Unreadable)?;
            if sampler
                .interpolation
                .as_ref()
                .is_some_and(|i| i != "LINEAR")
            {
                return Err(Wrong::Unreadable);
            }
            let times = self.floats::<1>(sampler.input, "SCALAR")?;
            let times: Vec<f64> = times.into_iter().flatten().collect();
            let values = if path == Path::Turned {
                self.floats::<4>(sampler.output, "VEC4")?
            } else {
                let values = self.floats::<3>(sampler.output, "VEC3")?;
                values.into_iter().map(|[x, y, z]| [x, y, z, 0.0]).collect()
            };
            if times.len() != values.len() || !times.is_sorted() {
                return Err(Wrong::Unreadable);
            }
            moves.push(Move {
                joint,
                path,
                times,
                values,
            });
        }
        let long = moves.iter().filter_map(|m| m.times.last());
        let long = long.copied().fold(0.0, f64::max);
        Ok((moves, long))
    }
}

/// Between two turns, evenly and the shorter way round.
fn between(a: [f64; 4], mut b: [f64; 4], part: f64) -> [f64; 4] {
    let mut same: f64 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    if same < 0.0 {
        b = b.map(|v| -v);
        same = -same;
    }
    let angle = same.min(1.0).acos();
    let [k, l] = if angle < 1e-6 {
        [1.0 - part, part]
    } else {
        [1.0 - part, part].map(|part| (angle * part).sin() / angle.sin())
    };
    std::array::from_fn(|i| a[i] * k + b[i] * l)
}

impl Move {
    fn at(&self, time: f64) -> Option<[f64; 4]> {
        let next = self.times.partition_point(|t| *t <= time);
        let (Some(from), Some(to)) = (next.checked_sub(1), self.times.get(next)) else {
            // Before the first or after the last it stays there.
            return self.values.get(next.saturating_sub(1)).copied();
        };
        let part = (time - self.times[from]) / (to - self.times[from]);
        let (a, b) = (self.values[from], self.values[next]);
        Some(if self.path == Path::Turned {
            between(a, b, part)
        } else {
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
        })
    }
}

/// Where each joint is, once those it hangs on are placed.
fn placed(joints: &[Joint], place: impl Fn(usize) -> Place) -> Vec<Place> {
    let mut all: Vec<Place> = Vec::with_capacity(joints.len());
    for (i, joint) in joints.iter().enumerate() {
        let on = joint.on.map_or(Place::HERE, |on| all[on]);
        all.push(on.of(&place(i)));
    }
    all
}

/// What's in a file, standing as it does at rest, in one piece.
pub(super) fn read(data: &[u8]) -> Result<Raw, Wrong> {
    let mut reader = Reader::new(data).ok_or(Wrong::Unreadable)?;
    let joints = reader.joints()?;
    let places = placed(&joints, |i| joints[i].place);
    let mut raw = Raw {
        unit: Some(UNIT),
        ..Raw::default()
    };
    for (joint, place) in joints.iter().zip(&places) {
        let from = raw.spots.len() as u32;
        let sides = joint.drawn.sides.iter();
        raw.sides
            .extend(sides.map(|s| s.iter().map(|c| c + from).collect()));
        let spots = joint.drawn.spots.iter();
        let Some(skin) = joint.skin.filter(|_| !joint.drawn.spots.is_empty()) else {
            raw.spots.extend(spots.map(|s| room(place.at(*s))));
            continue;
        };
        // Its bones say where it is, and not its own node.
        let bones = reader.bones(skin, &joints, &places)?;
        for (spot, holds) in spots.zip(&joint.drawn.holds) {
            raw.spots.push(room(on_bones(*spot, holds, &bones)?));
        }
    }
    Ok(raw)
}

/// A mesh on bones, as it stands at rest: metres to the right, up and near.
#[derive(Debug)]
pub(crate) struct OnBones {
    pub name: String,
    pub spots: Vec<Spot>,
    pub sides: Vec<[u32; 3]>,
    /// Which of the joints each corner follows, and how much.
    pub holds: Vec<[(usize, f64); 4]>,
    /// How far each corner goes for each of [`SHAPES`]; empty without that one.
    pub shapes: [Vec<Spot>; SHAPES.len()],
}

/// The shapes that someone has with both arms hanging down, straight out, and right up.
pub(crate) const SHAPES: [&str; 3] = ["hanging", "level", "raised"];

/// The meshes of a file that are on bones, and all its nodes with where they are.
#[derive(Debug)]
pub(crate) struct Skinned {
    pub joints: Vec<(String, Spot)>,
    pub skins: Vec<OnBones>,
}

impl Skinned {
    pub(crate) fn read(data: &[u8]) -> Result<Self, Wrong> {
        let mut reader = Reader::new(data).ok_or(Wrong::Unreadable)?;
        let mut joints = reader.joints()?;
        let places = placed(&joints, |i| joints[i].place);
        let mut skins = Vec::new();
        for i in 0..joints.len() {
            let Some(skin) = joints[i].skin else {
                continue;
            };
            let bones = reader.bones(skin, &joints, &places)?;
            let nodes = &reader.file.skins.get(skin).ok_or(Wrong::Unreadable)?.joints;
            let joint_of = |bone: u32| {
                let node = nodes.get(bone as usize)?;
                joints.iter().position(|j| j.node == *node)
            };
            let holds = joints[i].drawn.holds.iter().map(|holds| {
                let mut own = [(0, 0.0); 4];
                for (own, (bone, much)) in own.iter_mut().zip(holds) {
                    *own = (joint_of(*bone).ok_or(Wrong::Unreadable)?, *much);
                }
                Ok(own)
            });
            let holds = holds.collect::<Result<Vec<_>, Wrong>>()?;
            let mut shapes = SHAPES.map(|_| Vec::new());
            for (shape, name) in shapes.iter_mut().zip(SHAPES) {
                *shape = reader.shape(joints[i].node, name)?;
            }
            let drawn = std::mem::take(&mut joints[i].drawn);
            let is_whole = |shape: &Vec<Spot>| shape.is_empty() || shape.len() == drawn.spots.len();
            if !shapes.iter().all(is_whole) {
                return Err(Wrong::Unreadable);
            }
            let spots = drawn.spots.iter().zip(&drawn.holds);
            let spots = spots.map(|(spot, holds)| on_bones(*spot, holds, &bones));
            let sides = drawn.sides.iter();
            skins.push(OnBones {
                name: joints[i].name.clone(),
                spots: spots.collect::<Result<_, _>>()?,
                sides: sides.filter_map(|s| s.as_slice().try_into().ok()).collect(),
                holds,
                shapes,
            });
        }
        let joints = joints.into_iter().zip(places);
        Ok(Self {
            joints: joints.map(|(j, p)| (j.name, p.at([0.0; 3]))).collect(),
            skins,
        })
    }
}

/// Where a corner is that follows some bones.
fn on_bones(spot: Spot, holds: &[(u32, f64); 4], bones: &[Place]) -> Result<Spot, Wrong> {
    let mut at = [0.0; 3];
    for (bone, part) in holds.iter().filter(|(_, part)| *part != 0.0) {
        let bone = bones.get(*bone as usize).ok_or(Wrong::Unreadable)?;
        let to = bone.at(spot);
        at = std::array::from_fn(|i| at[i] + to[i] * part);
    }
    Ok(at)
}

/// Lines that go on from one corner to the next, of pieces in any order. They end where they
/// meet others.
fn chained(pieces: &[[u32; 2]]) -> Vec<Vec<u32>> {
    let mut at: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, piece) in pieces.iter().enumerate() {
        for c in piece {
            at.entry(*c).or_default().push(i);
        }
    }
    let mut is_done = vec![false; pieces.len()];
    let mut lines = Vec::new();
    // Those with an end from there, and then those that are closed.
    let is_end = |c: &u32| at[c].len() != 2;
    let ends = pieces.iter().flatten().copied().filter(is_end);
    for from in ends.chain(pieces.iter().map(|p| p[0])) {
        for first in &at[&from] {
            if std::mem::replace(&mut is_done[*first], true) {
                continue;
            }
            let (mut line, mut last) = (vec![from], *first);
            loop {
                let [a, b] = pieces[last];
                let to = if line.last() == Some(&a) { b } else { a };
                line.push(to);
                let next = at[&to].iter().find(|i| !is_done[**i]);
                let Some(next) = next.filter(|_| !is_end(&to)) else {
                    break;
                };
                is_done[*next] = true;
                last = *next;
            }
            lines.push(line);
        }
    }
    lines
}

/// What one node draws, in the room's axes and centimetres, before it's placed.
#[derive(Debug)]
pub(crate) struct Part {
    pub name: String,
    pub spots: Vec<Spot>,
    /// Which way each corner faces; nowhere where the file doesn't say.
    pub faces: Vec<Spot>,
    pub sides: Vec<Vec<u32>>,
    pub lines: Vec<Vec<Spot>>,
    joint: usize,
}

/// The nodes of a file, without skins, with how they hang together and move.
#[derive(Debug)]
pub(crate) struct Rig {
    joints: Vec<Joint>,
    /// Each joint's turn, place and scale at rest.
    rest: Vec<Parts>,
    moves: Vec<Move>,
    long: f64,
}

impl Rig {
    /// Reads a file with its parts kept apart.
    pub(crate) fn read(data: &[u8]) -> Result<(Self, Vec<Part>), Wrong> {
        let mut reader = Reader::new(data).ok_or(Wrong::Unreadable)?;
        reader.has_faces = true;
        let mut joints = reader.joints()?;
        if joints.iter().any(|j| j.skin.is_some()) {
            return Err(Wrong::Unreadable);
        }
        let (moves, long) = reader.moves(&joints)?;
        let nodes = &reader.file.nodes;
        let rest = joints.iter().map(|j| Reader::parts(&nodes[j.node]));
        let rest = rest.collect();
        let part = |(i, joint): (usize, &mut Joint)| {
            let Drawn {
                spots,
                faces,
                sides,
                lines,
                ..
            } = std::mem::take(&mut joint.drawn);
            let spots: Vec<Spot> = spots.iter().map(|s| room(*s).map(|v| v * UNIT)).collect();
            let lines = chained(&lines).into_iter();
            let lines = lines.map(|l| l.into_iter().map(|c| spots[c as usize]).collect());
            Part {
                name: joint.name.clone(),
                lines: lines.collect(),
                faces: faces.into_iter().map(room).collect(),
                spots,
                sides,
                joint: i,
            }
        };
        let mut parts: Vec<Part> = joints.iter_mut().enumerate().map(part).collect();
        parts.retain(|p| !p.spots.is_empty());
        let rig = Self {
            joints,
            rest,
            moves,
            long,
        };
        Ok((rig, parts))
    }

    /// Where every joint is at a part of its animation, from 0 to 1, with some turned besides
    /// that.
    pub(crate) fn at(&self, part: f64, turns: &[Turn<'_>]) -> Vec<Place> {
        let still = self.still_at(part);
        placed(&self.joints, |i| {
            let turn = turns.iter().find(|t| t.name == self.joints[i].name);
            turn.map_or(still[i], |t| still[i].of(&t.place()))
        })
    }

    /// Where every joint is on the one it hangs on.
    fn still_at(&self, part: f64) -> Vec<Place> {
        let time = part * self.long;
        let at = |i: usize| {
            let mut own = self.moves.iter().filter(|m| m.joint == i).peekable();
            if own.peek().is_none() {
                return self.joints[i].place;
            }
            let (mut turned, mut moved, mut scaled) = self.rest[i];
            for (path, value) in own.filter_map(|m| Some((m.path, m.at(time)?))) {
                let [x, y, z, _] = value;
                match path {
                    Path::Moved => moved = [x, y, z],
                    Path::Turned => turned = value,
                    Path::Scaled => scaled = [x, y, z],
                }
            }
            Place::new(turned, moved, scaled)
        };
        (0..self.joints.len()).map(at).collect()
    }
}

impl Part {
    /// Where it is, of [`Rig::at`].
    pub(crate) fn place<'a>(&self, places: &'a [Place]) -> &'a Place {
        &places[self.joint]
    }
}
