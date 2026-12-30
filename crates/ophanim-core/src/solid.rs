//! Bodies for the shaders: things in the room as triangles that can be lit. What's only a
//! drawing, as people are, is swollen like a balloon; what's only a line becomes a thin tube.
//!
//! Millimetres here, as the drawing is seen: right, down, and near to who looks.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::drawing::{Object, ObjectId, Rgb, Shape, Style};
use crate::geom::{Bounds, Pt, pt, segment_distance};
use crate::mesh::{Mesh, Spot, View, part_inside};
use crate::model::{Kind, Model};
use crate::outline::{hull, is_in, triangles};
use crate::scene::Seen;
use crate::symbol::SITTER_LINES;

/// How the things in the room look, all of a drawing alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shader {
    /// Only their lines.
    #[default]
    Line,
    /// Flat tones and hard shadows with dark lines, as in an anime.
    Cell,
    /// Soft light on one white, matte material with fine lines, as an architect's model.
    Clay,
}

impl Shader {
    pub const ALL: [Self; 3] = [Self::Line, Self::Cell, Self::Clay];

    pub(crate) fn is_line(&self) -> bool {
        *self == Self::Line
    }

    /// The next one round.
    pub fn next(self) -> Self {
        match self {
            Self::Line => Self::Cell,
            Self::Cell => Self::Clay,
            Self::Clay => Self::Line,
        }
    }

    /// The color of the dark lines on what has a body.
    pub const INK: Rgb = Rgb([0x0a, 0x0a, 0x0c]);

    /// How much of that color those lines have. In Clay they let through what they're on, and
    /// so are a darker shade of just what's there: its color, its light and how rough it is.
    pub fn strength(self) -> f32 {
        match self {
            Self::Line | Self::Cell => 1.0,
            Self::Clay => 0.5,
        }
    }

    /// How many times a second what moves is posed anew: `None` as often as the display
    /// shows. A quick move has twice as many in Cell.
    pub fn poses(self, is_quick: bool) -> Option<f64> {
        match self {
            Self::Line => None,
            Self::Cell if is_quick => Some(24.0),
            Self::Cell => Some(12.0),
            // Smooth, but no more than bodies can be made anew in time.
            Self::Clay => Some(24.0),
        }
    }
}

const CM: f64 = 10.0;
/// How thick a single line is as a tube.
const TUBE: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub at: [f32; 3],
    /// Which way the surface faces there, of length 1.
    pub faces: [f32; 3],
    /// Where it is on what the thing is made of, millimetres: that goes along with the thing,
    /// however it's moved, turned or bent.
    pub skin: [f32; 2],
    /// Half as thick as the tube it's on is, millimetres, or 0 if it's on none: from afar
    /// that's too thin to be seen whole, and has to be made wider.
    pub slim: f32,
}

/// A thing that can be lit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Solid {
    /// Triangles, three each.
    pub corners: Vec<Corner>,
    /// What's seen through, triangles too.
    pub glass: Vec<Corner>,
    /// Its dark lines: edges and what's drawn on it, but none of what's a tube.
    pub lines: Vec<Vec<Pt>>,
    /// Lines beside it, as what someone says, which are lines in every shader.
    pub beside: Vec<Vec<Pt>>,
}

/// Something flat that's swollen: pieces without hollows that are one body.
#[derive(Debug, Clone)]
pub struct Layer {
    pub pieces: Vec<Vec<Pt>>,
    /// How near its middle is.
    pub near: f64,
    /// The most it's swollen to each side.
    pub deep: f64,
    /// Where it grows out of the body, if it's a limb of someone.
    pub joint: Option<Joint>,
}

/// Where a limb grows out of a body.
#[derive(Debug, Clone, Copy)]
pub struct Joint {
    /// Where it begins in the body, and where it leaves that.
    pub at: [Pt; 2],
    /// How far from between those it's one with the body.
    pub one: f64,
    /// How far from between those it's all on its own.
    pub far: f64,
    /// How many of its first pieces go on from the body.
    pub many: usize,
}

impl Layer {
    /// Put elsewhere and made so much larger, with its pieces the right way round.
    #[must_use]
    pub(crate) fn placed(&self, place: impl Fn(Pt) -> Pt, larger: f64) -> Self {
        // Of some nothing is left, as below a car's window.
        let is_there = |piece: &&Vec<Pt>| piece.len() > 2;
        let around = |piece: &Vec<Pt>| hull(&piece.iter().map(|p| place(*p)).collect::<Vec<_>>());
        Self {
            pieces: self.pieces.iter().filter(is_there).map(around).collect(),
            near: self.near * larger,
            deep: self.deep * larger,
            joint: self.joint.map(|joint| Joint {
                at: joint.at.map(&place),
                one: joint.one * larger,
                far: joint.far * larger,
                many: self.pieces.iter().take(joint.many).filter(is_there).count(),
            }),
        }
    }
}

/// Twice as large as a side is as it's seen.
fn side_area([a, b, c]: &[Corner; 3]) -> f32 {
    let [u, v] = [b, c].map(|p| [p.at[0] - a.at[0], p.at[1] - a.at[1]]);
    (u[0] * v[1] - u[1] * v[0]).abs()
}

impl Corner {
    fn half_way(&self, other: &Self) -> Self {
        fn half<const N: usize>(a: [f32; N], b: [f32; N]) -> [f32; N] {
            std::array::from_fn(|i| (a[i] + b[i]) * 0.5)
        }
        Self {
            at: half(self.at, other.at),
            faces: half(self.faces, other.faces),
            skin: half(self.skin, other.skin),
            slim: (self.slim + other.slim) * 0.5,
        }
    }
}

fn corner(at: [f64; 3], faces: [f64; 3]) -> Corner {
    Corner {
        at: at.map(|v| v as f32),
        faces: faces.map(|v| v as f32),
        skin: [at[0] + at[2] * ASIDE, at[1] + at[2] * ASIDE].map(|v| v as f32),
        slim: 0.0,
    }
}

/// How far aside what it's made of is for what's nearer, so that two sides one before the
/// other aren't the same.
const ASIDE: f64 = 0.37;

/// Where pieces have their middle, however they're cut.
fn middle(pieces: &[Vec<Pt>]) -> Pt {
    let (mut sum, mut all) = (Pt::default(), 0.0);
    for piece in pieces {
        let Some((first, rest)) = piece.split_first() else {
            continue;
        };
        for w in rest.windows(2) {
            let [a, b] = [w[0] - *first, w[1] - *first];
            let area = (a.x * b.y - a.y * b.x).abs();
            sum = sum + (*first + (a + b) * (1.0 / 3.0)) * area;
            all += area;
        }
    }
    if all > 0.0 {
        sum * (1.0 / all)
    } else {
        Pt::default()
    }
}

/// Where the corners of a side are on what a thing is made of: laid flat on the side, as it is
/// before it's turned.
fn skins(side: &[(Spot, Spot); 3], yaw: f64) -> [[f32; 2]; 3] {
    let (sin, cos) = yaw.to_radians().sin_cos();
    let back = |[x, y, z]: Spot| [x * cos + y * sin, y * cos - x * sin, z];
    let mut faces = [0.0; 3];
    for (_, n) in side {
        for (sum, v) in faces.iter_mut().zip(back(*n)) {
            *sum += v;
        }
    }
    let [x, y, z] = faces.map(f64::abs);
    side.map(|(at, _)| {
        let at = back(at).map(|v| v * CM);
        let [across, down, off] = if z >= x && z >= y {
            [at[0], at[1], at[2]]
        } else if y >= x {
            [at[0], -at[2], at[1]]
        } else {
            [at[1], -at[2], at[0]]
        };
        [across + off * ASIDE, down + off * ASIDE].map(|v| v as f32)
    })
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let long = v.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
    v.map(|v| v / long)
}

impl Solid {
    /// A thing in the room from its foot, before it's put anywhere. `None` for what's drawn
    /// by hand.
    pub fn of(model: &Model) -> Self {
        let model = model.bare();
        let view = model.view();
        if let Some(mut mesh) = model.mesh() {
            let wires = mesh.take_wires();
            let mut solid = Self::of_mesh(&mesh, view, model.yaw());
            for wire in wires
                .iter()
                .map(Vec::as_slice)
                .chain(mesh.rims().iter().map(|r| &r[..]))
            {
                let spots: Vec<_> = wire.iter().map(|s| seen(view, *s)).collect();
                solid.tube(&spots);
            }
            return solid;
        }
        if let Some(mut solid) = Self::of_figure(&model) {
            if let Some(chair) = model.emptied() {
                let chair = Self::of(&chair).placed(&chair);
                solid.corners.extend(chair.corners);
            }
            return solid;
        }
        let mut solid = Self::default();
        let [_, deep, high] = model.size();
        if let Some(layers) = model.layers() {
            let mut solid = Self::of_layers(&layers, Shape::Model(model.clone()).lines());
            if view == View::Isometric {
                // It stands there upright: its head is nearer than its feet.
                for c in &mut solid.corners {
                    c.at[2] -= c.at[1] * std::f32::consts::FRAC_1_SQRT_2;
                }
            }
            return solid;
        }
        if let Some(parts) = crate::beast::parts(model.kind()).filter(|_| view != View::Above) {
            // Each leg on its own, before the others or behind them.
            let mut pieces = model.pieces().into_iter();
            let layers: Vec<_> = parts
                .into_iter()
                .map(|(many, near)| Layer {
                    pieces: pieces.by_ref().take(many).collect(),
                    near: near * high,
                    deep: deep / 2.0,
                    joint: None,
                })
                .collect();
            return Self::of_layers(&layers, Shape::Model(model).lines());
        }
        let (lines, mut pieces) = (Shape::Model(model.clone()).lines(), model.pieces());
        // On the wall it's as deep as it is; on the floor it lies there as high as it is.
        let (mut near, half) = match view {
            View::Above => (high * 0.5, high * 0.4),
            _ => (0.0, deep / 2.0),
        };
        if let Some(chair) = model.emptied() {
            solid = Self::of(&chair).placed(&chair);
            if view != View::Above {
                solid.sitter(&lines, near.max(1.0), half);
                return solid;
            }
            // Without the seat, which is a square.
            pieces.retain(|p| p.len() != 4);
            near = near.max(1.0);
        }
        solid.cutout(&lines, pieces, near, half, model.kind() == Kind::Tree);
        solid
    }

    /// The person who stands or sits, or the child: the same body from every side, with the lines
    /// it has from there. `None` for all else, and from above.
    fn of_figure(model: &Model) -> Option<Self> {
        let place = model.figure()?;
        Some(Self {
            corners: crate::figure::skin(model.kind(), model.number())?
                .iter()
                .flat_map(|side| side.iter().zip(skins(side, 0.0)))
                .map(|(c, skin)| {
                    let (at, faces) = place(*c);
                    Corner {
                        skin,
                        ..corner(at, unit(faces))
                    }
                })
                .collect(),
            lines: Shape::Model(model.clone()).lines(),
            ..Self::default()
        })
    }

    fn of_mesh(mesh: &Mesh, view: View, yaw: f64) -> Self {
        let place = |((at, faces), skin): ((Spot, Spot), [f32; 2])| {
            let (p, near) = view.see(faces);
            // Isometrically all is a little larger than it's seen.
            Corner {
                skin,
                ..corner(seen(view, at), unit([p.x, p.y, near]))
            }
        };
        let laid = |side: [(Spot, Spot); 3]| {
            let skins = skins(&side, yaw);
            side.into_iter().zip(skins).map(place)
        };
        let (mut lines, _) = mesh.seen(view);
        for p in lines.iter_mut().flatten() {
            *p = *p * CM;
        }
        lines.retain(|l| l.len() > 1);
        let glass = mesh.glass().iter().flat_map(|pane| {
            let spots: Vec<_> = pane.iter().map(|s| seen(view, *s)).collect();
            let faces = facing(&spots);
            let corners: Vec<_> = spots.iter().map(|s| corner(*s, faces)).collect();
            let rest = corners.windows(2).skip(1);
            rest.flat_map(|w| [corners[0], w[0], w[1]])
                .collect::<Vec<_>>()
        });
        Self {
            corners: mesh.triangles().into_iter().flat_map(laid).collect(),
            glass: glass.collect(),
            lines,
            beside: Vec::new(),
        }
    }

    /// Something that's only flat, `near` who looks and swollen by `half` at most to them.
    /// Lines of it that are on none of its pieces are tubes.
    pub fn flat(lines: &[Vec<Pt>], pieces: Vec<Vec<Pt>>, near: f64, half: f64) -> Self {
        let mut solid = Self::default();
        solid.cutout(lines, pieces, near, half, false);
        solid
    }

    fn cutout(
        &mut self,
        lines: &[Vec<Pt>],
        pieces: Vec<Vec<Pt>>,
        near: f64,
        half: f64,
        is_tree: bool,
    ) {
        /// How far beside a piece a line is still on it.
        const BESIDE: f64 = 4.0;
        /// A closed line around less than this of it all is a part of its own, as a head is
        /// from above.
        const PART: f64 = 0.5;
        let Some(around) = Bounds::around(pieces.iter().flatten().copied()) else {
            for line in lines {
                self.flat_tube(line, near);
            }
            return;
        };
        let boxes: Vec<_> = pieces
            .iter()
            .filter_map(|p| Bounds::around(p.iter().copied()))
            .collect();
        let is_on = |p: Pt| {
            let spots = [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
            spots.iter().any(|(x, y)| {
                let p = p + pt(*x, *y) * BESIDE;
                let at = Bounds::of(p, p);
                let mut near = pieces.iter().zip(&boxes).filter(|(_, b)| b.meets(&at, 0.0));
                near.any(|(piece, _)| is_in(piece, p))
            })
        };
        let mut layers = Vec::new();
        for line in lines {
            let own = Bounds::around(line.iter().copied()).unwrap_or(around);
            let is_part = own.width() * own.height() < PART * around.width() * around.height();
            if line.first() == line.last() && is_part && line.len() > 6 {
                layers.push(Layer {
                    pieces: triangles(line),
                    near: near + half * 0.6 * (1 + layers.len()) as f64,
                    deep: half,
                    joint: None,
                });
                self.lines.push(line.clone());
                continue;
            }
            // Parts of it that are on it are drawn, the others stand out as a tail does.
            let mut goes_on = false;
            let mut tube: Vec<Pt> = Vec::new();
            for w in line.windows(2) {
                if is_tree || is_on(w[0].lerp(w[1], 0.5)) {
                    self.flat_tube(&std::mem::take(&mut tube), near);
                    match self.lines.last_mut() {
                        Some(last) if goes_on => last.push(w[1]),
                        _ => self.lines.push(w.to_vec()),
                    }
                    goes_on = true;
                } else {
                    if tube.is_empty() {
                        tube.push(w[0]);
                    }
                    tube.push(w[1]);
                    goes_on = false;
                }
            }
            self.flat_tube(&tube, near);
        }
        let whole = Layer {
            pieces,
            near,
            deep: half,
            joint: None,
        };
        for layer in std::iter::once(&whole).chain(&layers) {
            self.swell(layer);
        }
    }

    /// Someone who sits, seen from the side: the far leg, the body with the near leg before
    /// it, and the near arm on that, which grows out of the shoulder.
    fn sitter(&mut self, lines: &[Vec<Pt>], near: f64, half: f64) {
        /// How thick the arm is, how far before the body, and how far behind it the far leg
        /// is, of half of how deep they are.
        const ARM: f64 = 0.8;
        const BEFORE: f64 = 0.45;
        const BEHIND: f64 = 0.5;
        /// How far up behind the near leg the far one goes on, too.
        const HIDDEN: f64 = 0.4;
        /// Where the legs begin to come apart, of the way from the seat's edge to the hip.
        const PARTS: f64 = 0.4;
        let Some([around, arm, leg]) = lines.first_chunk::<SITTER_LINES>() else {
            return;
        };
        self.lines.extend([around, arm, leg].map(Vec::clone));
        let [.., knee, seat] = leg[..] else {
            return;
        };
        // Out of sight between them it goes on to the hip, the corner before the seat's.
        let hip = nearest(around, seat).and_then(|i| around.get(i.checked_sub(1)?));
        let hip = *hip.unwrap_or(&seat);
        let parting = [leg.as_slice(), &[hip]].concat();
        let (body, mut far) = parted(around, &parting);
        // It goes on behind the near one, so that it isn't thin where that begins.
        far.extend(along(&parting, half * HIDDEN, &body));
        let [far, near_leg, arm_layer] = [
            (far, near - half * BEHIND),
            (body.clone(), near),
            (along(arm, half * ARM, &body), near + half * BEFORE),
        ]
        .map(|(pieces, near)| Layer {
            pieces,
            near,
            deep: half,
            joint: None,
        });
        let whole = Layer {
            pieces: triangles(around),
            near,
            deep: half,
            joint: None,
        };
        // The legs come apart little by little until they leave the seat.
        let from = seat.lerp(hip, PARTS);
        self.grow_out(&far, &whole, from, knee);
        self.grow_out(&near_leg, &whole, from, knee);
        if let [.., elbow, shoulder] = arm[..] {
            self.grow_out(&arm_layer, &whole, shoulder, elbow);
        }
    }

    /// Swells a limb that's on a body: level with that at `from`, and all of it its own at
    /// `to`.
    fn grow_out(&mut self, limb: &Layer, body: &Layer, from: Pt, to: Pt) {
        /// From one point to another near it, to see how steep it is there, millimetres.
        const STEP: f64 = 2.0;
        let (Some(own), Some(under)) = (Grid::of(&limb.pieces), Grid::of(&body.pieces)) else {
            return;
        };
        let way = to - from;
        let long = (way.x * way.x + way.y * way.y).max(1e-6);
        let near = |p: Pt| {
            let off = p - from;
            let part = ((off.x * way.x + off.y * way.y) / long).clamp(0.0, 1.0);
            let part = part * part * (3.0 - 2.0 * part);
            let [low, high] = [(&under, body), (&own, limb)].map(|(grid, layer)| {
                let much = grid.at(p).0.max(0.0).sqrt();
                let deep = layer.deep.max(1.0);
                layer.near + deep * (much / deep).tanh()
            });
            low + (high - low) * part
        };
        let place = |p: Pt| {
            let slope = |by: Pt| (near(p + by) - near(p - by)) / (2.0 * STEP);
            let faces = [-slope(pt(STEP, 0.0)), -slope(pt(0.0, STEP)), 1.0];
            corner([p.x, p.y, near(p)], unit(faces))
        };
        self.skin(&own, &limb.pieces, place);
    }

    /// People in Play: each layer swollen on its own, the nearest last. Limbs grow out of the
    /// body: at their joints both are as if they were swollen as one.
    pub fn of_layers(layers: &[Layer], lines: Vec<Vec<Pt>>) -> Self {
        let mut solid = Self {
            lines,
            ..Self::default()
        };
        let joints: Vec<Joint> = layers.iter().filter_map(|l| l.joint).collect();
        let own = layers.iter().filter(|l| l.joint.is_none());
        let body = own.max_by(|a, b| a.deep.total_cmp(&b.deep));
        let whole = body.filter(|_| !joints.is_empty()).and_then(|body| {
            let upper = |l: &Layer| l.pieces[..l.joint.map_or(0, |j| j.many)].to_vec();
            let limbs = layers.iter().flat_map(upper);
            let pieces: Vec<_> = body.pieces.iter().cloned().chain(limbs).collect();
            Some((body, Grid::coarse(&pieces, Grid::FINE / 2.0)?))
        });
        for layer in layers {
            let at = layer.joint.as_ref().map(std::slice::from_ref);
            match &whole {
                Some((body, whole)) if at.is_some() || std::ptr::eq(*body, layer) => {
                    solid.swell_out(layer, body, whole, at.unwrap_or(&joints));
                }
                _ => solid.swell(layer),
            }
        }
        solid
    }

    /// Swells a layer as it's one with the `whole` of a body at some joints, and on its own away
    /// from those.
    fn swell_out(&mut self, layer: &Layer, body: &Layer, whole: &Grid, joints: &[Joint]) {
        let Some(grid) = Grid::of(&layer.pieces) else {
            return;
        };
        let middle = middle(&layer.pieces);
        let high = |grid: &Grid, layer: &Layer, p: Pt| {
            let deep = layer.deep.max(1.0);
            let (much, slope) = grid.at(p);
            let high = much.max(0.0).sqrt();
            let part = (high / deep).tanh();
            // How near it is, and how that changes, times how high it is: on its outline it
            // would be endless.
            (
                layer.near + deep * part,
                slope * (0.5 * (1.0 - part * part)),
                high.max(1e-3),
            )
        };
        let place = |p: Pt| {
            let off = |j: &Joint| {
                let off = segment_distance(p, j.at[0], j.at[1]) - j.one;
                off.max(0.0) / (j.far - j.one).max(1e-6)
            };
            let part = joints.iter().map(off).fold(1.0, f64::min);
            let part = part * part * (3.0 - 2.0 * part);
            let (near, slope, high_own) = high(&grid, layer, p);
            let (near_whole, slope_whole, high_whole) = high(whole, body, p);
            let faces = |slope: Pt, high: f64| unit([-slope.x, -slope.y, high]);
            let [own, one] = [faces(slope, high_own), faces(slope_whole, high_whole)];
            let mixed = |a: f64, b: f64| a + (b - a) * part;
            Corner {
                skin: [p.x - middle.x, p.y - middle.y].map(|v| v as f32),
                ..corner(
                    [p.x, p.y, mixed(near_whole, near)],
                    unit(std::array::from_fn(|i| mixed(one[i], own[i]))),
                )
            }
        };
        self.skin(&grid, &layer.pieces, place);
    }

    fn flat_tube(&mut self, line: &[Pt], near: f64) {
        let spots: Vec<_> = line.iter().map(|p| [p.x, p.y, near]).collect();
        self.tube(&spots);
    }

    /// A tube along a line, with bends that are closed.
    fn tube(&mut self, spots: &[[f64; 3]]) {
        const SIDES: usize = 6;
        const R: f64 = TUBE / 2.0;
        for w in spots.windows(2) {
            let along: [f64; 3] = std::array::from_fn(|i| w[1][i] - w[0][i]);
            if along.iter().all(|v| v.abs() < 1e-6) {
                continue;
            }
            let along = unit(along);
            // Something that's not along it, to find what's across.
            let other = if along[2].abs() < 0.8 {
                [0.0, 0.0, 1.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            let u = unit(cross(along, other));
            let v = cross(along, u);
            // A little into the next one, so that no bend is open.
            let ends = [
                std::array::from_fn(|i| w[0][i] - along[i] * R * 0.6),
                std::array::from_fn(|i| w[1][i] + along[i] * R * 0.6),
            ];
            let at = |end: [f64; 3], k: usize| {
                let (sin, cos) = (k as f64 / SIDES as f64 * std::f64::consts::TAU).sin_cos();
                let faces: [f64; 3] = std::array::from_fn(|i| u[i] * cos + v[i] * sin);
                Corner {
                    slim: R as f32,
                    ..corner(std::array::from_fn(|i| end[i] + faces[i] * R), faces)
                }
            };
            for k in 0..SIDES {
                let [a, b] = ends.map(|e| at(e, k));
                let [c, d] = ends.map(|e| at(e, k + 1));
                self.corners.extend([a, b, c, c, b, d]);
            }
        }
    }

    /// Swells a layer to who looks, thickest in the middle of each limb. Its back isn't
    /// there, as nobody sees it.
    fn swell(&mut self, layer: &Layer) {
        let Some(grid) = Grid::of(&layer.pieces) else {
            return;
        };
        let deep = layer.deep.max(1.0);
        // Someone's limbs move each on their own.
        let middle = middle(&layer.pieces);
        let place = |p: Pt| {
            let (much, slope) = grid.at(p);
            let high = much.max(0.0).sqrt();
            // No thicker than it is, but round there too.
            let part = (high / deep).tanh();
            let k = 0.5 * (1.0 - part * part);
            Corner {
                skin: [p.x - middle.x, p.y - middle.y].map(|v| v as f32),
                ..corner(
                    [p.x, p.y, layer.near + deep * part],
                    unit([-slope.x * k, -slope.y * k, high.max(1e-3)]),
                )
            }
        };
        self.skin(&grid, &layer.pieces, place);
    }

    /// Pieces cut along a grid, with each corner where `place` has it.
    fn skin(&mut self, grid: &Grid, pieces: &[Vec<Pt>], place: impl Fn(Pt) -> Corner) {
        for piece in pieces {
            grid.cells(piece, |cell| {
                let corners: Vec<_> = cell.iter().map(|p| place(*p)).collect();
                for w in corners.windows(2).skip(1) {
                    self.corners.extend([corners[0], w[0], w[1]]);
                }
            });
        }
    }

    /// Where the model it's of stands, and tumbled over as that is.
    pub fn placed(mut self, model: &Model) -> Self {
        let (foot, tilt) = (model.stands(), model.tilt());
        let by = pt(foot[0], foot[1]);
        self.shift(|p| p + by);
        for c in self.corners.iter_mut().chain(&mut self.glass) {
            c.at[2] += foot[2] as f32;
        }
        if tilt != 0.0 {
            let middle = model.middle();
            self.shift(|p| p.turned(tilt, middle));
            for c in self.corners.iter_mut().chain(&mut self.glass) {
                let faces = pt(c.faces[0].into(), c.faces[1].into()).turned(tilt, Pt::default());
                (c.faces[0], c.faces[1]) = (faces.x as f32, faces.y as f32);
            }
        }
        self
    }

    /// Adds the surfaces of another one, but not its lines.
    pub(crate) fn join(&mut self, other: Self) {
        self.corners.extend(other.corners);
        self.glass.extend(other.glass);
        self.beside.extend(other.beside);
    }

    /// Moves everything as it's seen, as wind does with leaves, and turns what it faces with
    /// it.
    pub fn bend(&mut self, f: impl Fn(Pt) -> Pt) {
        /// From one point to another near it, to see how it's turned there, millimetres.
        const STEP: f64 = 2.0;
        for c in self.corners.iter_mut().chain(&mut self.glass) {
            let p = pt(c.at[0].into(), c.at[1].into());
            let to = f(p);
            let [a, b] = [pt(STEP, 0.0), pt(0.0, STEP)].map(|d| (f(p + d) - to) * (1.0 / STEP));
            let size = a.x * b.y - a.y * b.x;
            (c.at[0], c.at[1]) = (to.x as f32, to.y as f32);
            if size.abs() > 1e-3 {
                let [x, y, z] = c.faces.map(f64::from);
                let faces = [(b.y * x - a.y * y) / size, (a.x * y - b.x * x) / size, z];
                c.faces = unit(faces).map(|v| v as f32);
            }
        }
        for p in self.lines.iter_mut().chain(&mut self.beside).flatten() {
            *p = f(*p);
        }
    }

    fn shift(&mut self, f: impl Fn(Pt) -> Pt) {
        for c in self.corners.iter_mut().chain(&mut self.glass) {
            let p = f(pt(c.at[0].into(), c.at[1].into()));
            (c.at[0], c.at[1]) = (p.x as f32, p.y as f32);
        }
        for p in self.lines.iter_mut().chain(&mut self.beside).flatten() {
            *p = f(*p);
        }
    }

    /// Cuts its sides until none is longer than this as it's seen, so that each part of them
    /// can look different. It stays as it is.
    pub fn cut(&mut self, long: f64) {
        /// The most corners it gets: larger sides stay as they are then.
        const MOST: usize = 90_000;
        let long = (long.max(1.0) * long.max(1.0)) as f32;
        for corners in [&mut self.corners, &mut self.glass] {
            let mut left: Vec<[Corner; 3]> = corners.as_chunks().0.to_vec();
            corners.clear();
            while let Some(side) = left.pop() {
                let far = |k: usize| {
                    let (a, b) = (side[k].at, side[(k + 1) % 3].at);
                    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
                };
                let k = (0..3)
                    .max_by(|a, b| far(*a).total_cmp(&far(*b)))
                    .unwrap_or(0);
                // What's seen from its edge isn't seen at all.
                let is_seen = side_area(&side).powi(2) > far(k);
                if far(k) <= long || !is_seen || corners.len() + left.len() * 3 > MOST {
                    corners.extend(side);
                    continue;
                }
                // Two sides that meet are cut at the same place, so there's no gap.
                let [a, b, c] = [side[k], side[(k + 1) % 3], side[(k + 2) % 3]];
                let half = a.half_way(&b);
                left.extend([[a, half, c], [half, b, c]]);
            }
        }
    }

    /// From how far to how near it goes.
    pub fn reach(&self) -> Option<[f32; 2]> {
        let near = self.corners.iter().chain(&self.glass).map(|c| c.at[2]);
        let least = near.clone().reduce(f32::min)?;
        Some([least, near.reduce(f32::max)?])
    }
}

fn seen(view: View, spot: Spot) -> [f64; 3] {
    let (p, near) = view.see(spot);
    [p.x * CM, p.y * CM, near * CM]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn facing(spots: &[[f64; 3]]) -> [f64; 3] {
    let [a, b, c] = match spots {
        [a, b, c, ..] => [*a, *b, *c],
        _ => return [0.0, 0.0, 1.0],
    };
    let less = |p: [f64; 3], q: [f64; 3]| std::array::from_fn(|i| p[i] - q[i]);
    unit(cross(less(b, a), less(c, a)))
}

/// What's drawn with a body, and what the body hides.
#[derive(Debug, Clone)]
pub struct Drawn {
    /// Its dark lines.
    pub lines: Shape,
    /// The color of those: of what's faint its own, as they're all there is of it.
    pub ink: Rgb,
    /// How much of it they have, from 0 to 1.
    pub strength: f32,
    /// How wide those are, of the thing's own line: in Clay they're fine, as on a drawing.
    pub wide: f64,
    /// What's beside it, in its own color.
    pub beside: Option<Shape>,
    pub pieces: Vec<Vec<Pt>>,
}

impl Drawn {
    /// How its dark lines are drawn, of a thing with this style.
    pub fn style(&self, style: Style) -> Style {
        Style {
            width: style.width * self.wide,
            ..style
        }
    }

    /// As what hides others and is hidden by them. What's hidden of it shows if it's a ghost,
    /// as while it's selected.
    pub fn seen<'a>(&'a self, o: &Object, is_ghost: bool) -> Seen<'a> {
        Seen {
            id: o.id,
            shape: &self.lines,
            pieces: self.pieces.clone(),
            is_ghost,
            is_painted: o.paint.is_some() || o.traits.joined.is_some(),
        }
    }
}

/// Puts what's beside each body right after it.
pub fn add_beside<'a>(seen: &mut Vec<Seen<'a>>, bodies: &'a HashMap<ObjectId, Drawn>) {
    let mut all = Vec::with_capacity(seen.len());
    for one in seen.drain(..) {
        let id = one.id;
        all.push(one);
        let shape = bodies.get(&id).and_then(|body| body.beside.as_ref());
        all.extend(shape.map(|shape| Seen {
            id: beside(id),
            shape,
            pieces: Vec::new(),
            is_ghost: false,
            is_painted: false,
        }));
    }
    *seen = all;
}

/// The number of what's beside something with a body: no object has one as large.
pub fn beside(id: ObjectId) -> ObjectId {
    ObjectId((u64::MAX / 2).wrapping_add(id.0))
}

/// What's painted one after the other: the objects by their place, and all bodies at once as
/// `None`. A picture behind a body comes before them, and what's beyond it too.
pub fn in_order(objects: &[Arc<Object>], bodies: &HashMap<ObjectId, Drawn>) -> Vec<Option<usize>> {
    let has_body = |i: &usize| bodies.contains_key(&objects[*i].id);
    if bodies.is_empty() {
        return (0..objects.len()).map(Some).collect();
    }
    let is_behind = |i: &usize| {
        let Shape::Picture { .. } = objects[*i].shape else {
            return false;
        };
        let b = objects[*i].shape.bounds();
        let mut after = (*i + 1..objects.len()).filter(has_body);
        after.any(|i| objects[i].shape.bounds().meets(&b, 0.0))
    };
    let first = (0..objects.len()).rfind(is_behind).map_or(0, |i| i + 1);
    let before = (0..first).filter(|i| !has_body(i)).map(Some);
    let after = (0..first).filter(has_body).chain(first..objects.len());
    before.chain([None]).chain(after.map(Some)).collect()
}

/// How much something flat swells, at the crossings of a grid over it: the shape a skin takes
/// that's held at its outline and blown up.
struct Grid {
    from: Pt,
    cell: f64,
    wide: usize,
    high: usize,
    /// The square of how high it is, and how that changes to the right and down.
    much: Vec<f64>,
    slopes: Vec<Pt>,
}

impl Grid {
    /// How many cells its longer side has, and how large those are at least.
    const FINE: f64 = 110.0;
    const LEAST: f64 = 4.0;
    /// How often it's worked out again until it no longer changes: limbs are few cells wide.
    const ROUNDS: usize = 60;
    /// Between that of a ball, 4, and of a long pipe, 2, both as thick as they're wide.
    const BLOWN: f64 = 2.5;

    fn of(pieces: &[Vec<Pt>]) -> Option<Self> {
        Self::coarse(pieces, Self::FINE)
    }

    /// With so many cells on its longer side.
    fn coarse(pieces: &[Vec<Pt>], fine: f64) -> Option<Self> {
        let around = Bounds::around(pieces.iter().flatten().copied())?;
        let long = around.width().max(around.height());
        if !long.is_finite() || long <= 0.0 {
            return None;
        }
        let cell = (long / fine).max(Self::LEAST);
        let from = around.min - pt(cell, cell);
        let [wide, high] =
            [around.width(), around.height()].map(|v| (v / cell).ceil() as usize + 3);
        let at = |i: usize| from + pt((i % wide) as f64, (i / wide) as f64) * cell;
        let boxed: Vec<_> = pieces
            .iter()
            .filter_map(|p| Some((Bounds::around(p.iter().copied())?, p)))
            .collect();
        let mut inside = vec![false; wide * high];
        let column = |v: f64| ((v / cell).max(0.0)) as usize;
        for (b, piece) in &boxed {
            for y in column(b.min.y - from.y)..=column(b.max.y - from.y).min(high - 1) {
                for x in column(b.min.x - from.x)..=column(b.max.x - from.x).min(wide - 1) {
                    let i = y * wide + x;
                    inside[i] = inside[i] || is_in(piece, at(i));
                }
            }
        }
        // How far it is to each neighbour, or to the outline before it, as its reciprocal.
        let steps = [1_isize, -1, wide as isize, -(wide as isize)];
        let nodes: Vec<usize> = (0..wide * high).filter(|i| inside[*i]).collect();
        let pulls: Vec<[f64; 4]> = nodes
            .iter()
            .map(|i| {
                steps.map(|step| {
                    let next = i.wrapping_add_signed(step);
                    if inside.get(next).copied().unwrap_or(false) {
                        return 1.0;
                    }
                    let (p, q) = (at(*i), at(next));
                    let line = Bounds::of(p, q);
                    let near = boxed.iter().filter(|(b, _)| b.meets(&line, 0.0));
                    let ends = near.filter_map(|(_, piece)| part_inside(p, q, piece, 0.0));
                    let end = ends.filter(|(a, _)| *a < 1e-6).map(|(_, b)| b);
                    1.0 / end.fold(0.05, f64::max)
                })
            })
            .collect();
        let mut much = vec![0.0; wide * high];
        let blown = Self::BLOWN * cell * cell;
        // Going too far each time is soonest there: how much so depends on how wide it is.
        let across = wide.min(high) as f64;
        let far = 2.0 / (1.0 + (std::f64::consts::PI / across).sin());
        for round in 0..Self::ROUNDS {
            let mut go = |n: usize| {
                let (i, pulls) = (nodes[n], pulls[n]);
                let mut sum = blown;
                for (step, pull) in steps.iter().zip(pulls) {
                    if pull <= 1.0 {
                        sum += much[i.wrapping_add_signed(*step)];
                    }
                }
                let to = sum / pulls.iter().sum::<f64>();
                much[i] += (to - much[i]) * far;
            };
            if round % 2 == 0 {
                (0..nodes.len()).for_each(&mut go);
            } else {
                (0..nodes.len()).rev().for_each(&mut go);
            }
        }
        // Beyond the outline it goes on as steeply, so that it's flat on it.
        let mut beyond = vec![(0.0, 0.0); wide * high];
        for (i, pulls) in nodes.iter().zip(&pulls) {
            for (step, pull) in steps.iter().zip(pulls).filter(|(_, p)| **p > 1.0) {
                let next = &mut beyond[i.wrapping_add_signed(*step)];
                next.0 -= much[*i] * (pull - 1.0).min(3.0);
                next.1 += 1.0;
            }
        }
        for (v, (sum, n)) in much.iter_mut().zip(beyond) {
            if n > 0.0 {
                *v = sum / n;
            }
        }
        let slope = |i: usize, step: usize| {
            let [a, b] = [i.checked_sub(step), Some(i + step)]
                .map(|i| i.and_then(|i| much.get(i)).copied().unwrap_or(0.0));
            (b - a) / (2.0 * cell)
        };
        let slopes = (0..wide * high)
            .map(|i| pt(slope(i, 1), slope(i, wide)))
            .collect();
        Some(Self {
            from,
            cell,
            wide,
            high,
            much,
            slopes,
        })
    }

    fn at(&self, p: Pt) -> (f64, Pt) {
        let at = (p - self.from) * (1.0 / self.cell);
        let x = at.x.clamp(0.0, (self.wide - 2) as f64);
        let y = at.y.clamp(0.0, (self.high - 2) as f64);
        let i = y as usize * self.wide + x as usize;
        let (x, y) = (x.fract(), y.fract());
        let parts = [
            (i, (1.0 - x) * (1.0 - y)),
            (i + 1, x * (1.0 - y)),
            (i + self.wide, (1.0 - x) * y),
            (i + self.wide + 1, x * y),
        ];
        let mut sum = (0.0, Pt::default());
        for (i, part) in parts {
            sum.0 += self.much[i] * part;
            sum.1 = sum.1 + self.slopes[i] * part;
        }
        sum
    }

    /// Cuts a piece along the grid.
    fn cells(&self, piece: &[Pt], mut each: impl FnMut(&[Pt])) {
        let Some(b) = Bounds::around(piece.iter().copied()) else {
            return;
        };
        let part = |v: f64, from: f64| ((v - from) / self.cell).floor() as i64;
        for y in part(b.min.y, self.from.y)..=part(b.max.y, self.from.y) {
            let [top, low] = [y, y + 1].map(|y| self.from.y + y as f64 * self.cell);
            let row = cut(&cut(piece, |p| p.y - top), |p| low - p.y);
            let Some(b) = Bounds::around(row.iter().copied()) else {
                continue;
            };
            for x in part(b.min.x, self.from.x)..=part(b.max.x, self.from.x) {
                let [left, right] = [x, x + 1].map(|x| self.from.x + x as f64 * self.cell);
                let cell = cut(&cut(&row, |p| p.x - left), |p| right - p.x);
                if cell.len() > 2 {
                    each(&cell);
                }
            }
        }
    }
}

/// The part of a piece where `is` is 0 or more.
pub(crate) fn cut(piece: &[Pt], is: impl Fn(Pt) -> f64) -> Vec<Pt> {
    let mut left = Vec::with_capacity(piece.len() + 2);
    for (i, a) in piece.iter().enumerate() {
        let b = piece[(i + 1) % piece.len()];
        let (at, next) = (is(*a), is(b));
        if at >= 0.0 {
            left.push(*a);
        }
        if (at < 0.0) != (next < 0.0) {
            left.push(a.lerp(b, at / (at - next)));
        }
    }
    left
}

/// What two pieces without hollows have in common.
fn both(piece: &[Pt], other: &[Pt]) -> Vec<Pt> {
    let middle = other.iter().fold(Pt::default(), |a, b| a + *b) * (1.0 / other.len() as f64);
    let mut left = piece.to_vec();
    for (i, a) in other.iter().enumerate() {
        let along = other[(i + 1) % other.len()] - *a;
        let side = |p: Pt| along.x * (p.y - a.y) - along.y * (p.x - a.x);
        let inside = side(middle).signum();
        left = cut(&left, |p| side(p) * inside);
    }
    left
}

/// Which corner of an outline is nearest to a point.
fn nearest(around: &[Pt], p: Pt) -> Option<usize> {
    let far = |i: &usize| around[*i].dist(p);
    (0..around.len()).min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// A closed outline in two, along a line that goes on to the corners nearest to its ends: the
/// pieces of the part with the outline's start, and of the other.
fn parted(around: &[Pt], line: &[Pt]) -> (Vec<Vec<Pt>>, Vec<Vec<Pt>>) {
    let ends = [line.first(), line.last()].map(|p| nearest(around, *p?));
    let [Some(a), Some(b)] = ends else {
        return (triangles(around), Vec::new());
    };
    let mut line = [&[around[a]], line, &[around[b]]].concat();
    if a > b {
        line.reverse();
    }
    let (a, b) = (a.min(b), a.max(b));
    let with = [&around[..a], &line, &around[b + 1..]].concat();
    line.reverse();
    let without = [&around[a..b], &line].concat();
    (triangles(&with), triangles(&without))
}

/// A strip so wide along a line on a body, above it and before it whichever way they look,
/// but not beyond the body.
fn along(line: &[Pt], wide: f64, body: &[Vec<Pt>]) -> Vec<Vec<Pt>> {
    let [first, .., last] = line else {
        return Vec::new();
    };
    let sign = if last.x < first.x { -1.0 } else { 1.0 };
    let across: Vec<Pt> = line
        .windows(2)
        .map(|w| {
            let along = (w[1] - w[0]) * (1.0 / w[0].dist(w[1]).max(1e-6));
            pt(along.y, -along.x) * (sign * wide)
        })
        .collect();
    let edge: Vec<Pt> = (0..line.len())
        .map(|i| {
            let a = across[i.saturating_sub(1)];
            let b = across[i.min(across.len() - 1)];
            line[i] + (a + b) * 0.5
        })
        .collect();
    let strips = line.windows(2).zip(edge.windows(2));
    let strips = strips.map(|(l, e)| crate::outline::hull(&[l[0], l[1], e[1], e[0]]));
    let pieces = strips.flat_map(|strip| body.iter().map(move |piece| both(piece, &strip)));
    pieces.filter(|p| p.len() > 2).collect()
}

/// A person or two from the times when they were flat, for who looks at them from the front.
pub fn of_symbol(shape: &Shape) -> Option<Solid> {
    let Shape::Symbol { .. } = shape else {
        return None;
    };
    let high = shape.bounds().height();
    Some(Solid::flat(
        &shape.lines(),
        shape.pieces(),
        0.0,
        high * 0.06,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(view: View) -> impl Iterator<Item = (Kind, Solid)> {
        Kind::ALL
            .into_iter()
            .map(move |kind| (kind, Solid::of(&Model::new(kind, view, Pt::default(), 1))))
    }

    #[test]
    fn everything_has_a_body_as_large_as_it_is() {
        for view in View::ALL {
            for (kind, solid) in all(view) {
                assert!(!solid.corners.is_empty(), "{kind:?}");
                assert_eq!(solid.corners.len() % 3, 0);
                assert!(
                    solid.corners.len() < 240_000,
                    "{kind:?} {}",
                    solid.corners.len()
                );
                let spots = solid
                    .corners
                    .iter()
                    .map(|c| pt(c.at[0].into(), c.at[1].into()));
                let body = Bounds::around(spots).unwrap();
                let model = Model::new(kind, view, Pt::default(), 1);
                let drawn = Shape::Model(model).bounds();
                if !(kind == Kind::Door && view == View::Above) {
                    for (a, b) in [(body.min, drawn.min), (body.max, drawn.max)] {
                        assert!(a.dist(b) < 30.0, "{kind:?} {view:?}: {body:?} {drawn:?}");
                    }
                }
                for c in &solid.corners {
                    let long: f32 = c.faces.iter().map(|v| v * v).sum();
                    assert!((long - 1.0).abs() < 0.01, "{kind:?} {c:?}");
                    assert!(c.at.iter().all(|v| v.is_finite()));
                }
            }
        }
    }

    #[test]
    fn a_disc_swells_to_a_dome() {
        let around: Vec<_> = (0..40)
            .map(|i| (f64::from(i) / 40.0 * std::f64::consts::TAU).sin_cos())
            .map(|(sin, cos)| pt(cos, sin) * 100.0)
            .collect();
        let mut solid = Solid::default();
        solid.swell(&Layer {
            pieces: vec![hull(&around)],
            near: 50.0,
            deep: 1000.0,
            joint: None,
        });
        let nearest = |x: f32| {
            let near = |c: &&Corner| (c.at[0] - x).abs() < 6.0 && c.at[1].abs() < 6.0;
            *solid.corners.iter().find(near).unwrap()
        };
        let top = nearest(0.0);
        assert!((top.at[2] - 50.0 - 79.0).abs() < 4.0, "{top:?}");
        assert!(top.faces[2] > 0.99, "{top:?}");
        // To the side it goes down and faces there.
        let side = nearest(80.0);
        assert!(
            side.at[2] < top.at[2] - 20.0 && side.faces[0] > 0.5,
            "{side:?}"
        );
        assert!(solid.corners.iter().all(|c| c.at[2] >= 50.0));
    }

    #[test]
    fn a_sitters_legs_are_apart_and_their_shoulder_is_smooth() {
        for is_mirrored in [false, true] {
            let model = Model::new(Kind::Sitting, View::Front, Pt::default(), 0);
            let lines = Shape::Model(model).lines();
            let [around, arm, leg] = lines.first_chunk::<SITTER_LINES>().unwrap();
            let side = |l: &Vec<Pt>| -> Vec<Pt> {
                let sign = if is_mirrored { -1.0 } else { 1.0 };
                l.iter().map(|p| pt(p.x * sign, p.y)).collect()
            };
            let lines = [around, arm, leg].map(side);
            let mut solid = Solid::default();
            solid.sitter(&lines, 0.0, 250.0);
            let nearest = |p: Pt| {
                let at = |c: &Corner| pt(c.at[0].into(), c.at[1].into());
                let inside = |t: &&[Corner]| {
                    let t = hull(&[at(&t[0]), at(&t[1]), at(&t[2])]);
                    t.len() > 2 && is_in(&t, p)
                };
                let near = |t: &[Corner]| t.iter().map(|c| c.at[2]).fold(f32::MIN, f32::max);
                let all = solid.corners.chunks(3).filter(inside).map(near);
                all.fold(f32::MIN, f32::max)
            };
            // Across the back of the near calf, from the far leg.
            let [calf, knee, ..] = lines[2][..] else {
                panic!("the leg has a knee");
            };
            let middle = calf.lerp(knee, 0.5);
            let across = pt(if is_mirrored { -12.0 } else { 12.0 }, 0.0);
            let (far, near) = (nearest(middle - across), nearest(middle + across));
            assert!(near > far + 40.0, "{far} {near}");
            // Over the end of the arm, a step at a time.
            let [.., elbow, shoulder] = lines[1][..] else {
                panic!("the arm has an elbow");
            };
            let up = (shoulder - elbow) * (1.0 / shoulder.dist(elbow));
            let beside = shoulder + pt(across.x * 4.0, 0.0);
            let steps = (-10..10).map(|i| nearest(beside + up * (f64::from(i) * 4.0)));
            let steps: Vec<_> = steps.collect();
            for w in steps.windows(2) {
                assert!((w[0] - w[1]).abs() < 12.0, "{steps:?}");
            }
        }
    }

    #[test]
    fn what_it_is_made_of_goes_along_with_it() {
        let skins = |solid: Solid| -> Vec<_> { solid.corners.iter().map(|c| c.skin).collect() };
        let near = |a: &[[f32; 2]], b: &[[f32; 2]]| {
            let mut both = a.iter().flatten().zip(b.iter().flatten());
            a.len() == b.len() && both.all(|(a, b)| (a - b).abs() < 0.1)
        };
        let of = |yaw: f64, x: f64, tilt: f64| {
            let table = Model::new(Kind::Table, View::Front, pt(x, 0.0), 0).spun(yaw);
            let mut solid = Solid::of(&table.bare()).placed(&table.turned(tilt, Pt::default()));
            solid.bend(|p| p + pt(p.y * 0.1, 0.0));
            skins(solid)
        };
        let still = of(0.0, 0.0, 0.0);
        assert!(near(&still, &of(0.0, 900.0, 25.0)));
        assert!(near(&still, &of(20.0, 900.0, 0.0)));
        // One body from every side, too.
        let child = |yaw: f64| {
            let child = Model::new(Kind::Child, View::Front, Pt::default(), 0);
            skins(Solid::of(&child.spun(yaw)))
        };
        assert!(near(&child(20.0), &child(140.0)));
        // A limb, wherever it is and however it's cut.
        let limb = |x: f64, is_cut: bool| {
            let square = |a: f64, b: f64| vec![pt(a, 0.0), pt(b, 0.0), pt(b, 90.0), pt(a, 90.0)];
            let pieces = if is_cut {
                vec![square(x, x + 30.0), square(x + 30.0, x + 90.0)]
            } else {
                vec![square(x, x + 90.0)]
            };
            middle(&pieces) - pt(x, 0.0)
        };
        assert!(limb(0.0, false).dist(limb(700.0, true)) < 1e-6);
    }

    #[test]
    fn what_is_cut_stays_as_it_is() {
        let table = Model::new(Kind::Table, View::Front, pt(0.0, 0.0), 0);
        let whole = Solid::of(&table.bare());
        let mut cut = whole.clone();
        cut.cut(60.0);
        let area = |solid: &Solid| -> f32 {
            let sides = solid.corners.as_chunks::<3>().0.iter();
            sides.map(side_area).sum()
        };
        assert!(cut.corners.len() > whole.corners.len());
        assert!((area(&cut) / area(&whole) - 1.0).abs() < 1e-3);
        assert_eq!(cut.reach(), whole.reach());
        for side in cut.corners.as_chunks::<3>().0 {
            let far = |k: usize| {
                let (a, b) = (side[k].at, side[(k + 1) % 3].at);
                (a[0] - b[0]).hypot(a[1] - b[1])
            };
            let far = far(0).max(far(1)).max(far(2));
            assert!(far <= 60.01 || side_area(side) <= far * 1.001);
        }
    }

    #[test]
    fn it_is_placed_where_it_stands() {
        let model = Model::new(Kind::Chair, View::Front, pt(3000.0, -200.0), 0);
        let model = model.put_from_wall(700.0);
        let solid = Solid::of(&model).placed(&model);
        let b = Bounds::around(solid.lines.iter().flatten().copied()).unwrap();
        let drawn = Shape::Model(model).bounds();
        assert!(b.min.dist(drawn.min) < 1.0 && b.max.dist(drawn.max) < 1.0);
        let [far, near] = solid.reach().unwrap();
        assert!(far < 700.0 && near > 700.0, "{far} {near}");
    }

    #[test]
    fn a_car_and_the_coffee_table_have_glass() {
        for (kind, solid) in all(View::Front) {
            let has_glass = matches!(kind, Kind::Car | Kind::CoffeeTable);
            assert_eq!(!solid.glass.is_empty(), has_glass, "{kind:?}");
        }
        let cat = Solid::of(&Model::new(Kind::Cat, View::Front, Pt::default(), 0));
        // One leg is before the other.
        let [far, near] = cat.reach().unwrap();
        assert!(far < -10.0 && near > 60.0, "{far} {near}");
    }

    #[test]
    fn a_picture_behind_a_body_is_painted_before_it() {
        let mut d = crate::drawing::Drawing::default();
        let style = crate::drawing::Style {
            color: crate::drawing::Rgb::WHITE,
            width: 5.0,
            dash: crate::dash::Dash::Solid,
            heads: crate::heads::Heads::None,
        };
        let (a, b) = (pt(0.0, -1000.0), pt(1000.0, 0.0));
        let picture = |a, b| Shape::Picture {
            picture: crate::picture::PictureId::of(b"<svg/>"),
            a,
            b,
            mirrored: false,
            inverted: false,
            turn: 0.0,
        };
        let line = d.add(style, Shape::Line { a, b });
        let body = d.add(style, Shape::Rect { a, b, turn: 0.0 });
        let far = pt(9000.0, 0.0);
        d.add(style, picture(a, b));
        let other = d.add(style, Shape::Rect { a, b, turn: 0.0 });
        d.add(style, picture(a + far, b + far));
        let drawn = |_| Drawn {
            lines: Shape::Line { a, b },
            ink: Shader::INK,
            strength: 1.0,
            wide: 1.0,
            beside: Some(Shape::Line { a, b }),
            pieces: Vec::new(),
        };
        let bodies: HashMap<_, _> = [body, other].map(|id| (id, drawn(id))).into();
        let order = in_order(d.objects(), &bodies);
        let expected = [Some(0), Some(2), None, Some(1), Some(3), Some(4)];
        assert_eq!(order, expected, "the lines on a body come after it");
        assert!(
            in_order(d.objects(), &HashMap::new())
                .iter()
                .all(Option::is_some)
        );

        let mut seen: Vec<_> = d.objects().iter().map(|o| Seen::of(o)).collect();
        add_beside(&mut seen, &bodies);
        let ids: Vec<_> = seen.iter().map(|s| s.id).take(3).collect();
        assert_eq!(ids, [line, body, beside(body)]);
    }

    #[test]
    fn a_limb_grows_out_of_the_body_without_a_step() {
        let block =
            |[x, y, to_x, to_y]: [f64; 4]| vec![pt(x, y), pt(to_x, y), pt(to_x, to_y), pt(x, to_y)];
        let at = [pt(170.0, 60.0), pt(170.0, 100.0)];
        let layers = |joint: Option<Joint>| {
            let of = |piece, near, joint| Layer {
                pieces: vec![block(piece)],
                near,
                deep: 60.0,
                joint,
            };
            [
                of([140.0, 40.0, 200.0, 500.0], -100.0, joint),
                of([0.0, 0.0, 200.0, 300.0], 0.0, None),
            ]
        };
        // How far apart the nearest and the farthest skin are about where it leaves the body.
        let step = |joint: Option<Joint>| {
            let corners = Solid::of_layers(&layers(joint), Vec::new()).corners;
            let near = |c: &&Corner| (pt(c.at[0].into(), c.at[1].into()) - at[1]).len() < 8.0;
            let nears = corners.iter().filter(near).map(|c| c.at[2]);
            let ends = nears.fold([f32::MAX, f32::MIN], |[a, b], z| [a.min(z), b.max(z)]);
            ends[1] - ends[0]
        };
        assert!(step(None) > 80.0, "{}", step(None));
        let joined = step(Some(Joint {
            at,
            one: 30.0,
            far: 200.0,
            many: 1,
        }));
        assert!(joined < 15.0, "{joined}");
    }
}
