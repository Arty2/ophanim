//! What turns on a bicycle that's ridden: its wheels as far as it goes, its pedals as its chain has
//! them, and its steering.

use super::walker::Wheelie;
use super::*;
use crate::body::SWINGS;
use crate::furniture::Ridden;
use crate::outline::uncovered_but;
use crate::solid::Layer;

/// How large its wheels are, of its height.
const RADIUS: f64 = 35.0 / 103.0;
/// How often its wheels go round for once with the pedals: the chain's rings are 8 and 4 cm.
const GEAR: f64 = 2.0;
/// Which part of a turn the near pedal has gone from the top, as it's drawn.
const DRAWN: f64 = 0.375;
/// How far the steering is turned as it turns round and on its rear wheel, and as it goes, degrees.
const STEERED: f64 = 38.0;
const WEAVES: f64 = 4.0;
/// It's steered until it looks so far to the side it goes to.
const TURNED: f64 = 0.7;
/// How quickly it gets there.
const STEERS: f64 = 9.0;
/// Where the ends of the handlebar are from what they turn about: behind it and aside, of how far
/// the saddle is from them.
const BAR: Pt = pt(0.27, 0.58);

#[derive(Debug)]
pub(super) struct Bicycle {
    pub(super) id: ObjectId,
    /// How far its wheels have turned, degrees.
    wheels: f64,
    /// Which part of a turn the pedal at its right has gone, from the top.
    pedals: f64,
    /// To its right, degrees.
    steering: f64,
    /// Which way it looks, as [`Self::facing`] has it.
    facing: f64,
    /// It's drawn as in a mirror.
    is_mirrored: bool,
}

/// What a rider is made of, in pieces without hollows: the arm and the leg that are at the far
/// side of the bicycle, and the rest.
pub(super) struct Astride {
    pub(super) far: Vec<Vec<Pt>>,
    pub(super) near: Vec<Vec<Pt>>,
}

impl Astride {
    /// Of someone's parts, the nearest last; `None` if they aren't seen from a side.
    pub(super) fn of(layers: &[Layer]) -> Option<Self> {
        let [arm, leg, rest @ ..] = layers else {
            return None;
        };
        let pieces =
            |of: &[Layer]| -> Vec<_> { of.iter().flat_map(|l| l.pieces.clone()).collect() };
        (!rest.is_empty()).then(|| Self {
            far: [arm.pieces.clone(), leg.pieces.clone()].concat(),
            near: pieces(rest),
        })
    }

    /// The rider's lines without those that the bicycle, made of these pieces, hides.
    pub(super) fn shown(&self, lines: &[Vec<Pt>], bicycle: &[Vec<Pt>]) -> Vec<Vec<Pt>> {
        /// How far from their near parts a line may still be one of those, millimetres.
        const BESIDE: f64 = 3.0;
        uncovered_but(lines, bicycle, &self.near, BESIDE)
    }
}

/// What its rider does in one step.
pub(super) struct Riding {
    /// How far it went, the way it looks, metres.
    pub(super) gone: f64,
    pub(super) is_pedalled: bool,
    /// Which way it looks: 1 to the right, -1 to the left.
    pub(super) way: f64,
    pub(super) is_on: bool,
    /// They brake, to turn round.
    pub(super) turns: bool,
    pub(super) wheelie: Option<Wheelie>,
}

impl Bicycle {
    fn go_on(&mut self, dt: f64, radius: f64, riding: &Riding) {
        let turned = riding.gone / (radius * std::f64::consts::TAU);
        self.wheels = (self.wheels + turned * 360.0).rem_euclid(360.0);
        if riding.is_pedalled {
            self.pedals = (self.pedals + turned.max(0.0) / GEAR).rem_euclid(1.0);
        }
        self.facing += (riding.way - self.facing) * (1.0 - (-dt * SWINGS).exp());
        if !riding.is_on || (riding.way - self.facing).abs() < 0.001 {
            self.facing = riding.way;
        }
        let to = if let Some(wheelie) = &riding.wheelie {
            wheelie.up * wheelie.side * STEERED
        } else if riding.turns {
            // It turns past who looks: that's at its right when it looks to the right.
            STEERED * riding.way
        } else if self.facing * riding.way < TURNED {
            -STEERED * riding.way
        } else if riding.is_pedalled {
            WEAVES * (self.pedals * std::f64::consts::TAU).sin()
        } else {
            0.0
        };
        self.steering += (to - self.steering) * (1.0 - (-dt * STEERS).exp());
    }

    /// Which part of a turn the pedals have gone, from the one at its right being up.
    pub(super) fn pedals(&self) -> f64 {
        self.pedals
    }

    /// How much farther ahead the right and the left end of its handlebar are than unsteered, of how
    /// far they are from the saddle.
    pub(super) fn reaches(&self) -> [f64; 2] {
        let (sin, cos) = self.steering.to_radians().sin_cos();
        [-1.0, 1.0].map(|side| BAR.x * (1.0 - cos) + side * BAR.y * sin)
    }

    /// Which way it looks as it turns round: 1 to the right, 0 to who looks, -1 to the left.
    pub(super) fn facing(&self) -> f64 {
        self.facing
    }

    /// It in the room as it's `shape` in a mirror, or not, when it looks to the other side.
    pub(super) fn seen(&self, shape: &Shape) -> Option<Shape> {
        let model = shape.model()?.clone();
        let heading = headed(right(model.heading()), self.facing);
        // What's near as it's made is at its right, or in a mirror at its left.
        let (half, side) = if self.is_mirrored {
            (0.5, -1.0)
        } else {
            (0.0, 1.0)
        };
        let ridden = Ridden {
            wheels: self.wheels,
            cranks: (self.pedals - DRAWN + half) * 360.0,
            steering: self.steering * side,
        };
        let model = model.headed(self.is_mirrored, heading);
        Some(Shape::Model(model.with_ridden(ridden)))
    }
}

/// Which way something that looks to a side does when that's the right one, degrees.
pub(super) fn right(heading: f64) -> f64 {
    let cos = heading.to_radians().cos();
    let heading = (heading + 90.0).rem_euclid(360.0) - 90.0;
    if cos < 0.0 { 180.0 - heading } else { heading }
}

/// Which way it looks on its way round past who looks, from that at 1 to the other side at -1.
pub(super) fn headed(right: f64, facing: f64) -> f64 {
    right + (90.0 - right) * (1.0 - facing)
}

impl Play {
    pub(super) fn bicycle(&self, id: ObjectId) -> Option<&Bicycle> {
        self.bicycles.iter().find(|b| b.id == id)
    }

    /// The bicycle someone rides, if they're on it and as they always are.
    pub(super) fn ridden_by(&self, figure: &Figure) -> Option<ObjectId> {
        let id = self.bicycle(figure.on()?)?.id;
        let is_whole = figure.above.is_none() && figure.air == 0.0 && figure.leaving.is_none();
        (is_whole && figure.looks.rests() >= 0.9).then_some(id)
    }

    /// Who rides which bicycle: neither is before all of the other.
    pub fn riders(&self) -> Vec<(ObjectId, ObjectId)> {
        let figures = self.figures.iter().flatten();
        let riders = figures.filter_map(|f| Some((f.seen_as, self.ridden_by(f)?)));
        riders.collect()
    }

    /// What someone on a bicycle is made of that's behind it, and what's before it.
    pub(super) fn astride(&self, figure: &Figure) -> Option<(ObjectId, Astride)> {
        let id = self.ridden_by(figure)?;
        let place = self.placed(figure)?;
        let parts = figure.looks.parts().into_iter();
        let layers: Vec<_> = parts.map(|layer| layer.placed(&place, 1.0)).collect();
        Some((id, Astride::of(&layers)?))
    }

    /// A bicycle as it's now, with who's on it.
    pub(super) fn bicycle_now(&self, id: ObjectId) -> Option<Shape> {
        let o = self.one_moved(id)?;
        let mut stunts = self.figures.iter().flatten().filter_map(|f| self.stunt(f));
        let stunt = stunts.find(|(on, _)| *on == id);
        let stunt = stunt.map(|(_, stunt)| stunt.shape(&o.shape));
        self.bicycle(id)?.seen(stunt.as_ref().unwrap_or(&o.shape))
    }

    /// Lets a bicycle go on with who's on it, for one step.
    pub(super) fn ride(&mut self, id: ObjectId, riding: &Riding) {
        let model = self.before.get(id).and_then(|o| o.shape.model());
        let Some((high, is_mirrored)) = model.map(|m| (m.size()[2] / 1000.0, m.is_mirrored()))
        else {
            return;
        };
        if self.bicycle(id).is_none() {
            self.bicycles.push(Bicycle {
                id,
                wheels: 0.0,
                pedals: if is_mirrored { DRAWN + 0.5 } else { DRAWN },
                steering: 0.0,
                facing: riding.way,
                is_mirrored,
            });
        }
        if let Some(bicycle) = self.bicycles.iter_mut().find(|b| b.id == id) {
            bicycle.go_on(1.0 / STEPS, high * RADIUS, riding);
        }
    }
}
