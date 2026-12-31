//! Cell and Clay: which things in the room are lit, and in which pose they're held. What's
//! drawn by hand, text, sizes and pictures are as they are in Line.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::Color32;
use eframe::egui_wgpu::RenderState;
use ophanim_core::drawing::{Drawing, Object, ObjectId, Shape};
use ophanim_core::eye::Eye;
use ophanim_core::fire::Burned;
use ophanim_core::geom::{Pt, pt};
use ophanim_core::mesh::View as Side;
use ophanim_core::model::{Glass, Model};
use ophanim_core::outline::triangles;
use ophanim_core::solid::{self, Corner, Drawn, Shader, Solid};

use crate::graphics::{self, Bodies};
use crate::theme;

/// How thick something is that has no body of its own while it's bent, of its height.
const FLAT: f64 = 0.06;

/// How wide the lines of things are in Clay, of their own: fine, as on an architect's
/// drawing.
const FINE: f64 = 0.35;

pub type Bends = HashMap<ObjectId, Box<dyn Fn(Pt) -> Pt>>;

/// What tells how something is lit now.
pub struct Now<'a> {
    pub shader: Shader,
    pub side: Side,
    /// The eye it's seen from, in perspective.
    pub eye: Option<Eye>,
    /// How bright each is, of 1.
    pub light: &'a dyn Fn(&Object) -> f32,
    pub drawing: &'a Drawing,
    /// As it's drawn, before it's played.
    pub before: &'a Drawing,
    /// How leaves are bent by the wind.
    pub swaying: &'a Bends,
    /// Shapes for a moment, as of someone who yawns.
    pub moved: &'a HashMap<ObjectId, Shape>,
    pub pose: u64,
    /// What comes or goes, or burns.
    pub partly: Vec<Partly<'a>>,
    /// Where it's on the canvas, points from its top left.
    pub place: &'a dyn Fn(Pt) -> Pt,
    /// What someone who plays hides.
    pub pieces: &'a dyn Fn(ObjectId) -> Option<Vec<Vec<Pt>>>,
    /// The body of someone who does something without Play.
    pub body: &'a dyn Fn(ObjectId) -> Option<Solid>,
    /// Those that show what Seraphim does.
    pub showing: &'a [ObjectId],
    /// Who rides which bicycle: they're before and behind it.
    pub riders: &'a [(ObjectId, ObjectId)],
}

/// Something that's only partly there.
pub struct Partly<'a> {
    pub id: ObjectId,
    /// How much of it is, from 0 to 1, as it comes or goes.
    pub seen: f64,
    pub burned: Option<Burned<'a>>,
}

impl Partly<'_> {
    /// Whether it still hides what's behind it.
    fn hides(&self) -> bool {
        self.seen * self.burned.map_or(1.0, |b| b.whole().there) >= HIDES
    }
}

/// How far from the middle of a bicycle nothing of it or its rider is, millimetres.
const RIDES: f32 = 3000.0;

/// From this much of it seen on, something that comes or goes hides what's behind it.
pub const HIDES: f64 = 0.5;
/// Something burns differently in parts of it this large, points.
const PART: f64 = 8.0;

#[derive(Default)]
pub struct Lit {
    render: Option<RenderState>,
    /// Bodies from their foot, of the things as they are.
    known: HashMap<ObjectId, (Model, Arc<Solid>)>,
    drawn: Arc<HashMap<ObjectId, Drawn>>,
    bodies: Arc<Bodies>,
    /// Where bodies have a hole, through which what's painted before them is seen: the glass of
    /// monitors that show something.
    glasses: Arc<HashMap<ObjectId, Glass>>,
    /// How much of the bodies' bytes, at their end, are those holes.
    holes: usize,
    /// Which of the drawing show something.
    showing: Vec<ObjectId>,
    /// Of this drawing, in this pose and look, but for these.
    of: Option<(Drawing, u64, Shader, Vec<ObjectId>)>,
    /// In Play, the drawing at the start of this pose.
    posed: Option<(u64, Drawing)>,
    /// Those who had a body of their own then.
    bent: HashMap<ObjectId, Solid>,
    /// From which side, and whose eye it's seen from. Models are the same from wherever
    /// they're seen.
    from: (Side, Option<Eye>),
    /// How bright each of them was.
    lights: Vec<f32>,
}

impl Lit {
    pub fn start(&mut self, render: Option<&RenderState>) {
        self.render = render.filter(|r| graphics::start(r)).cloned();
    }

    /// Whether there's a graphics card that can do it.
    pub fn is_able(&self) -> bool {
        self.render.is_some()
    }

    pub fn render(&self) -> Option<&RenderState> {
        self.render.as_ref()
    }

    pub fn drawn(&self) -> Arc<HashMap<ObjectId, Drawn>> {
        Arc::clone(&self.drawn)
    }

    /// Where what's shown has to be painted before the bodies are.
    pub fn glasses(&self) -> Arc<HashMap<ObjectId, Glass>> {
        Arc::clone(&self.glasses)
    }

    /// Those that are all there, for a file: what's only partly there is drawn as if it weren't
    /// lit, and so as a whole.
    pub fn whole(&self) -> (HashMap<ObjectId, Drawn>, Bodies) {
        let partly = self.of.iter().flat_map(|(.., partly)| partly);
        let mut drawn = HashMap::clone(&self.drawn);
        partly.for_each(|id| drop(drawn.remove(id)));
        let mut bodies = Bodies::clone(&self.bodies);
        // Nothing is painted behind them there.
        bodies.solid.truncate(bodies.solid.len() - self.holes);
        if !bodies.partly.is_empty() || self.holes > 0 {
            bodies.partly.clear();
            // It's another picture.
            bodies.number = !bodies.number;
        }
        (drawn, bodies)
    }

    pub fn bodies(&self) -> Arc<Bodies> {
        Arc::clone(&self.bodies)
    }

    /// Nothing is lit.
    pub fn rest(&mut self) {
        if self.of.is_some() || !self.drawn.is_empty() {
            let render = self.render.take();
            let bodies = Bodies {
                number: self.bodies.number + 1,
                ..Bodies::default()
            };
            *self = Self {
                render,
                bodies: Arc::new(bodies),
                ..Self::default()
            };
        }
    }

    /// The drawing that's played with the things in the room held in their pose, while the
    /// others go on.
    pub fn held(
        &mut self,
        drawing: &Drawing,
        pose: u64,
        solids: impl FnOnce() -> HashMap<ObjectId, Solid>,
    ) -> Drawing {
        let is_new = self.posed.as_ref().is_none_or(|(was, _)| *was != pose);
        if is_new {
            self.posed = Some((pose, drawing.clone()));
            self.bent = solids();
            return drawing.clone();
        }
        let mut held = drawing.clone();
        if let Some((_, was)) = &self.posed {
            held.repose(|o| {
                if !self.drawn.contains_key(&o.id) {
                    return None;
                }
                let was = was.get(o.id)?;
                Some((was.shape.clone(), o.traits, was.paint.clone()))
            });
        }
        held
    }

    /// Play is over: what's drawn is where it is.
    pub fn let_go(&mut self) {
        if self.posed.take().is_some() {
            self.bent.clear();
            self.of = None;
        }
    }

    /// Makes the bodies anew if something changed; gives whether that was so.
    pub fn make(&mut self, now: &Now<'_>) -> bool {
        let partly: Vec<_> = now.partly.iter().map(|p| p.id).collect();
        let lights: Vec<_> = now
            .drawing
            .objects()
            .iter()
            .map(|o| (now.light)(o))
            .collect();
        if self.from != (now.side, now.eye) || self.lights != lights {
            (self.from, self.lights) = ((now.side, now.eye), lights);
            self.of = None;
        }
        if self.showing != now.showing {
            self.showing = now.showing.to_vec();
            self.of = None;
        }
        let is_same = self
            .of
            .as_ref()
            .is_some_and(|(drawing, pose, shader, was_partly)| {
                *shader == now.shader
                && *pose == now.pose
                && *was_partly == partly
                // In Play all that's lit is held.
                && (self.posed.is_some() || drawing == now.drawing)
            });
        if is_same {
            return false;
        }
        self.of = Some((now.drawing.clone(), now.pose, now.shader, partly));
        let mut known = HashMap::new();
        let mut drawn = HashMap::new();
        let mut glasses = HashMap::new();
        let mut holes = Vec::new();
        let objects = now.drawing.objects();
        let mut bodies = Bodies {
            number: self.bodies.number + 1,
            ..Bodies::default()
        };
        let many = objects.len().max(1) as f32;
        let [from, to] = [0.0, 1.0].map(|x| (now.place)(pt(x, 0.0)));
        let part = PART / from.dist(to).max(1e-6);
        // The place of a bicycle or its rider among all, whichever comes first, and its middle.
        let mut shared: Vec<(ObjectId, usize, f32)> = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            let partly = now.partly.iter().find(|p| p.id == o.id);
            if partly.is_some_and(|p| p.seen <= 0.0) {
                continue;
            }
            let Some(mut solid) = self.solid(o, now, &mut known) else {
                continue;
            };
            let Some([far, near]) = solid.reach() else {
                continue;
            };
            let mut light = self.lights.get(i).copied().unwrap_or(1.0);
            if now.shader == Shader::Clay {
                // It's told by its own shades, so what's far is only a little darker.
                light = 0.6 + 0.4 * light;
            }
            let [r, g, b] = o
                .style
                .color
                .0
                .map(|v| (f32::from(v) * light).round() as u8);
            let ink = [r, g, b, 255];
            let burned = partly.and_then(|p| p.burned);
            if burned.is_some() {
                solid.cut(part);
            }
            let mut known_parts = HashMap::new();
            // What's charred is darker, until it glows.
            let mut ink = |c: &Corner| {
                let Some(partly) = partly else {
                    return ink;
                };
                let left = burned.map(|b| {
                    let at = (now.place)(pt(c.at[0].into(), c.at[1].into()));
                    // Those near each other are the same, as finding out takes a while.
                    let near = [at.x, at.y].map(|v| (v * 2.0 / PART).round() as i64);
                    *known_parts.entry(near).or_insert_with(|| b.at(at))
                });
                let (part, there, glows) =
                    left.map_or((1.0, 1.0, 0.0), |l| (l.part, l.there, l.glows));
                let color = Color32::from_rgb(ink[0], ink[1], ink[2])
                    .lerp_to_gamma(Color32::BLACK, 1.0 - part as f32)
                    .lerp_to_gamma(theme::EMBER, glows as f32);
                let there = (partly.seen.min(1.0) * there * 255.0).round() as u8;
                [color.r(), color.g(), color.b(), there]
            };
            // No two are of the same piece.
            let from = [o.id.0 % 89, o.id.0 % 97].map(|v| v as f32 * 311.0);
            let long = (near - far).max(1.0);
            // What comes later in the drawing is in front of all that comes before.
            let mut order = (i, far, long);
            if let Some((_, on)) = now
                .riders
                .iter()
                .find(|(who, on)| [*who, *on].contains(&o.id))
            {
                // But of these two what's nearer is.
                let known = shared.iter().find(|(id, ..)| id == on).copied();
                let (_, first, middle) = known.unwrap_or((*on, i, (near + far) / 2.0));
                if known.is_none() {
                    shared.push((*on, first, middle));
                }
                order = (first, middle - RIDES, RIDES * 2.0);
            }
            let (place, from_far, deep) = order;
            let order = |at: f32| {
                let part = ((at - from_far) / deep).clamp(0.0, 1.0);
                (place as f32 + 0.05 + 0.9 * part) / many
            };
            for c in &solid.corners {
                // What's faint is glass: it hides nothing.
                let to = if o.traits.faded {
                    &mut bodies.glass
                } else if partly.is_some() {
                    &mut bodies.partly
                } else {
                    &mut bodies.solid
                };
                Bodies::add(to, c, from, ink(c), order(c.at[2]));
            }
            // While it comes, goes or burns it's off.
            if partly.is_none()
                && self.showing.contains(&o.id)
                && let Some(glass) = self.glass(o, now)
            {
                if !o.traits.faded {
                    // As far as its back, so that it casts no shadow, but drawn before all of it.
                    let order = (i as f32 + 0.97) / many;
                    for c in hole(&glass, far) {
                        Bodies::add(&mut holes, &c, [0.0; 2], [0; 4], order);
                    }
                }
                glasses.insert(o.id, glass);
            }
            for c in &solid.glass {
                Bodies::add(&mut bodies.glass, c, from, ink(c), order(c.at[2]));
            }
            let mut pieces = Vec::new();
            if !o.traits.faded && partly.is_none_or(Partly::hides) {
                pieces = (now.pieces)(o.id).unwrap_or_else(|| o.shape.pieces());
                if let Some(to) = now.swaying.get(&o.id) {
                    pieces.iter_mut().flatten().for_each(|p| *p = to(*p));
                }
            }
            let (lines, wide) = match now.shader {
                // What's faint has hardly a body, so its lines tell what it is.
                _ if o.traits.faded => (solid.lines, 1.0),
                Shader::Line | Shader::Cell => (solid.lines, 1.0),
                Shader::Clay => (solid.lines, FINE),
            };
            let beside = (!solid.beside.is_empty()).then_some(solid.beside);
            let made = Drawn {
                lines: Shape::Figure { lines },
                ink: if o.traits.faded {
                    o.style.color
                } else {
                    Shader::INK
                },
                strength: if o.traits.faded {
                    1.0
                } else {
                    now.shader.strength()
                },
                wide,
                beside: beside.map(|lines| Shape::Figure { lines }),
                pieces,
            };
            drawn.insert(o.id, made);
        }
        self.holes = holes.len();
        bodies.solid.extend(holes);
        self.glasses = Arc::new(glasses);
        self.known = known;
        self.drawn = Arc::new(drawn);
        self.bodies = Arc::new(bodies);
        true
    }

    /// Where what `o` shows is seen, if it has its usual body.
    fn glass(&self, o: &Object, now: &Now<'_>) -> Option<Glass> {
        let is_bent = self.bent.contains_key(&o.id)
            || now.swaying.contains_key(&o.id)
            || (now.body)(o.id).is_some();
        let shape = now.moved.get(&o.id).unwrap_or(&o.shape);
        shape.glass().filter(|_| !is_bent)
    }

    fn solid(
        &self,
        o: &Object,
        now: &Now<'_>,
        known: &mut HashMap<ObjectId, (Model, Arc<Solid>)>,
    ) -> Option<Solid> {
        if let Some(solid) = self.bent.get(&o.id) {
            return Some(solid.clone());
        }
        if let Some(solid) = (now.body)(o.id) {
            return Some(solid);
        }
        let shape = now
            .moved
            .get(&o.id)
            .filter(|_| !now.swaying.contains_key(&o.id));
        let shape = shape.unwrap_or(&o.shape);
        if let Shape::Model(model) = shape {
            let bare = model.bare();
            let made = match self.known.get(&o.id) {
                Some((was, made)) if *was == bare && was.is_eyed_as(&bare) => Arc::clone(made),
                _ => Arc::new(Solid::of(&bare)),
            };
            let mut solid = Solid::clone(&made).placed(model);
            known.insert(o.id, (bare, made));
            if let Some(to) = now.swaying.get(&o.id) {
                solid.bend(to);
            }
            return Some(solid);
        }
        if let Some(solid) = solid::of_symbol(shape) {
            return Some(solid);
        }
        // Something in the room that's bent for a moment is as thick as a board.
        let model = now.before.get(o.id)?.shape.model()?;
        let lines = shape.lines();
        let closed = lines.iter().filter(|l| l.first() == l.last());
        let pieces = closed.flat_map(|l| triangles(l)).collect();
        let half = shape.bounds().height() * FLAT;
        Some(Solid::flat(&lines, pieces, model.stands()[2], half))
    }
}

/// Two triangles over what a monitor shows.
fn hole(glass: &Glass, near: f32) -> [Corner; 6] {
    let (wide, high) = (glass.across * glass.size.x, glass.down * glass.size.y);
    let [a, b, c, d] = [
        glass.corner,
        glass.corner + wide,
        glass.corner + wide + high,
        glass.corner + high,
    ];
    [a, b, c, a, c, d].map(|p| Corner {
        at: [p.x as f32, p.y as f32, near],
        faces: [0.0, 0.0, 1.0],
        skin: [0.0; 2],
        slim: 0.0,
    })
}

/// From the drawing to pixels and back, row by row, out of where three points of it go
/// before the window is squared up, and what does that.
pub fn sight(
    to: impl Fn(Pt) -> Pt,
    warp: Option<&ophanim_core::calibrate::Warp>,
    shifted: Pt,
) -> ([f64; 9], [f64; 9]) {
    let (o, x, y) = (to(Pt::default()), to(pt(1.0, 0.0)), to(pt(0.0, 1.0)));
    let (x, y) = (x - o, y - o);
    let flat = [x.x, y.x, o.x, x.y, y.y, o.y, 0.0, 0.0, 1.0];
    let there = warp.map_or(flat, |w| w.times(&flat));
    let shift = [1.0, 0.0, shifted.x, 0.0, 1.0, shifted.y, 0.0, 0.0, 1.0];
    let there = times(&shift, &there);
    (there, inverse(&there))
}

fn times(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    std::array::from_fn(|i| (0..3).map(|k| a[i / 3 * 3 + k] * b[k * 3 + i % 3]).sum())
}

fn inverse(m: &[f64; 9]) -> [f64; 9] {
    let part = |a: usize, b: usize, c: usize, d: usize| m[a] * m[b] - m[c] * m[d];
    let across = [
        part(4, 8, 5, 7),
        part(2, 7, 1, 8),
        part(1, 5, 2, 4),
        part(5, 6, 3, 8),
        part(0, 8, 2, 6),
        part(2, 3, 0, 5),
        part(3, 7, 4, 6),
        part(1, 6, 0, 7),
        part(0, 4, 1, 3),
    ];
    let size = m[0] * across[0] + m[1] * across[3] + m[2] * across[6];
    across.map(|v| v / size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sight_goes_there_and_back() {
        let to = |p: Pt| pt(p.x * 0.3 + 12.0, p.y * 0.3 - 40.0);
        let (there, back) = sight(to, None, pt(0.0, 900.0));
        let through = |m: &[f64; 9], p: Pt| {
            let [x, y, w] = [0, 3, 6].map(|i| m[i] * p.x + m[i + 1] * p.y + m[i + 2]);
            pt(x / w, y / w)
        };
        let p = pt(1234.0, -567.0);
        let px = through(&there, p);
        assert!(px.dist(to(p) + pt(0.0, 900.0)) < 1e-9);
        assert!(through(&back, px).dist(p) < 1e-6);
    }
}
