//! What turns on a bicycle that's ridden: its wheels as far as it goes, its pedals as its chain has
//! them, and its steering.

use super::walker::Wheelie;
use super::*;
use crate::furniture::Ridden;

/// How large its wheels are, of its height.
const RADIUS: f64 = 35.0 / 103.0;
/// How often its wheels go round for once with the pedals: the chain's rings are 8 and 4 cm.
const GEAR: f64 = 2.0;
/// Which part of a turn the near pedal has gone from the top, as it's drawn.
const DRAWN: f64 = 0.375;
/// How far the steering is turned as it turns round and on its rear wheel, and as it goes, degrees.
const STEERED: f64 = 38.0;
const WEAVES: f64 = 4.0;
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
    /// Which part of a turn the pedal that's near has gone, from the top.
    pedals: f64,
    /// Toward who looks, degrees.
    steering: f64,
}

/// What its rider does in one step.
pub(super) struct Riding {
    /// How far it went, the way it looks, metres.
    pub(super) gone: f64,
    pub(super) is_pedalled: bool,
    /// It has just turned round.
    pub(super) is_turned: bool,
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
        if riding.is_turned {
            self.steering = STEERED;
        }
        let to = if let Some(wheelie) = &riding.wheelie {
            wheelie.up * wheelie.side * STEERED
        } else if riding.turns {
            STEERED
        } else if riding.is_pedalled {
            WEAVES * (self.pedals * std::f64::consts::TAU).sin()
        } else {
            0.0
        };
        self.steering += (to - self.steering) * (1.0 - (-dt * STEERS).exp());
    }

    /// Which part of a turn the pedals have gone, from the near one being up.
    pub(super) fn pedals(&self) -> f64 {
        self.pedals
    }

    /// How much farther ahead the near and the far end of its handlebar are than unsteered, of how
    /// far they are from the saddle.
    pub(super) fn reaches(&self) -> [f64; 2] {
        let (sin, cos) = self.steering.to_radians().sin_cos();
        [-1.0, 1.0].map(|side| BAR.x * (1.0 - cos) + side * BAR.y * sin)
    }

    pub(super) fn seen(&self, shape: &Shape) -> Option<Shape> {
        let model = shape.model()?.clone();
        // From its other side, what's near is the other one.
        let is_away = model.is_other_way() != model.is_mirrored();
        let (half, side) = if is_away { (0.5, -1.0) } else { (0.0, 1.0) };
        let ridden = Ridden {
            wheels: self.wheels,
            cranks: (self.pedals - DRAWN + half) * 360.0,
            steering: self.steering * side,
        };
        Some(Shape::Model(model.with_ridden(ridden)))
    }
}

impl Play {
    pub(super) fn bicycle(&self, id: ObjectId) -> Option<&Bicycle> {
        self.bicycles.iter().find(|b| b.id == id)
    }

    /// Lets a bicycle go on with who's on it, for one step.
    pub(super) fn ride(&mut self, id: ObjectId, riding: &Riding) {
        let model = self.before.get(id).and_then(|o| o.shape.model());
        let Some(high) = model.map(|m| m.size()[2] / 1000.0) else {
            return;
        };
        if self.bicycle(id).is_none() {
            self.bicycles.push(Bicycle {
                id,
                wheels: 0.0,
                pedals: DRAWN,
                steering: 0.0,
            });
        }
        if let Some(bicycle) = self.bicycles.iter_mut().find(|b| b.id == id) {
            bicycle.go_on(1.0 / STEPS, high * RADIUS, riding);
        }
    }
}
