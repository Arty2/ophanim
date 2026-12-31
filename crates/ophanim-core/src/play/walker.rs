//! The figures the players walk about: walking, jumping onto things, sitting, lying down,
//! driving, and how they come and go.

use crate::body::Horn;
use crate::fear::Fear;
use rapier2d::control::{
    CharacterAutostep, CharacterCollision, CharacterLength, KinematicCharacterController,
};
use rapier2d::parry::query::ShapeCastOptions;
use rapier2d::parry::query::distance;
use rapier2d::prelude::{Collider, QueryFilter, QueryPipeline, Ray};

use super::bystanders::Other;
use super::deeds::{Carried, Spot};
use super::idling::Idles;
use super::paintings::{Paints, stop_painting};
use super::petting::{Pets, stop_petting};
use super::riding::Riding;
use super::toys::Kicked;
use super::*;
use crate::body::{Body, CLIMBS, Doing, How, Rest, during, eased, mix};
use crate::build::{Build, DRAWN};
use crate::drawing::Style;
use crate::mesh::View;
use crate::outline::triangles;

/// A head is above the ceiling, and not only at it, from here on, metres.
const PAST: f64 = 0.02;
/// How fast someone walks, metres a second, and how much faster they run.
const WALKS: f64 = 1.4;
const RUNS: f64 = 2.5;
/// How high a person 1.83 m tall steps and jumps, metres.
const STEP: f64 = 0.2;
const JUMP: f64 = 0.5;
pub(super) const TALL: f64 = 1.83;
/// A grown person, kilograms.
const WEIGHT: f64 = 75.0;
/// How far ahead of someone's middle their hand is on a door, of their height.
const HAND_OUT: f64 = 0.33;
/// The part of their height left when crouching.
const CROUCHED: f64 = 0.6;
/// The part of a standing person's drawing that's below the raised hand.
const TO_HEAD: f64 = 1.83 / 2.26;
/// How long a figure takes to appear, and to leave: it swells first and then bursts, seconds.
const APPEARS: f64 = 0.4;
const SWELLS: f64 = 0.45;
const LEAVES: f64 = 1.25;
/// How long someone who's held fills with air until they burst, and to let it out, seconds.
const FILLS: f64 = 2.8;
const EMPTIES: f64 = 1.6;
/// How long one build takes to become another, seconds.
const CHANGES: f64 = 0.45;
/// From this much air on they float, and how fast they rise, metres a second.
const FLOATS: f64 = 0.2;
const RISES: f64 = 0.7;
/// How near something must be to use it, metres.
const NEAR: f64 = 0.45;
/// How far under a top someone may be and still be on it, metres.
const ON_TOP: f64 = 0.04;
/// Where a guest comes beside the first player, metres.
const BESIDE: f64 = 0.9;
/// How long who sat there stays seated before they get up, seconds, how far before the middle
/// of the chair they stand then, and where along its seat they sit.
const GETS_UP: f64 = 0.7;
const BEFORE: f64 = 0.45;
const SEATED: f64 = 0.4;
/// How long someone who burst is seen, seconds.
pub(super) const BURSTS: f64 = LEAVES - SWELLS;

/// How fast one drives and cycles, metres a second, and how quickly that speed is reached.
const DRIVES: f64 = 4.0;
const CYCLES: f64 = 2.8;
const GETS_GOING: f64 = 2.5;
/// Of the car: from the hip up to the window's lower edge, in parts of a person's height.
pub(super) const BELOW_WINDOW: f64 = 0.27;
/// Of the bicycle, from its saddle to its handlebar and to its pedals, as the catalog has it.
const TO_BAR: Pt = pt(48.0, 7.0);
const TO_PEDALS: Pt = pt(22.0, -66.0);
const CRANK: f64 = 17.0;

/// How fast someone climbs, metres a second, how long they take to sit down up there and at
/// which part of the tree's height, and how far from the trunk's middle they hold on, in parts
/// of their own height.
const CLIMBS_BY: f64 = 0.85;
const SITS_DOWN: f64 = 0.7;
pub(super) const TREETOP: f64 = 0.58;
const HOLDS_ON: f64 = 0.15;
/// How fast someone leaps from a tree, upwards, metres a second.
const LEAPS: f64 = 2.4;
/// From this fast on a bed or sofa throws them up again, how much of it is left then, more if
/// they jump, and the most. Metres a second.
const BOUNCES: f64 = 1.4;
const BOUNCED: (f64, f64, f64) = (0.62, 1.3, 5.2);
/// How fast someone walks with what rolls on castors, and with what doesn't, of the usual.
const ROLLS: f64 = 0.7;
const DRAGS: f64 = 0.4;
/// How long they go to its side at most, seconds.
const REACHES_SIDE: f64 = 1.0;
/// How long the button is held for that: a shorter press uses the thing, seconds.
const HOLDS: f64 = 0.3;
/// Within this long, a second press of down drops through what's walked on, seconds.
const DOUBLE: f64 = 0.4;
/// How far the physics keep someone off what they stand on, in parts of their height.
const OFF: f64 = 0.01;
/// The steepest slope that's walked up as a stair is, and from where on one slides, degrees.
const CLIMBED: f32 = 60.0;
const SLIDES_FROM: f32 = 65.0;
/// How far above or below a top's line someone's feet are who stands on it, metres.
const STANDS: f32 = 0.05;
/// What's kicked is at most this large, metres, and flies ahead and up, metres a second.
const KICKED: f32 = 0.35;
const KICK: (f64, f64) = (5.0, 2.4);

/// Someone seen from above.
#[derive(Debug, Clone)]
pub(super) struct Above {
    /// Where they were, millimetres.
    pub(super) home: Pt,
    /// About their middle, in parts of their height, y up.
    lines: Vec<Vec<Pt>>,
    /// What they hide, the same way.
    pieces: Vec<Vec<Pt>>,
    /// Which way they looked as they're drawn, and look now, degrees.
    pub(super) from: f64,
    pub(super) way: f64,
    /// How much of that is only a glance aside, degrees.
    pub(super) glance: f64,
    /// Where they have a hand, from their middle, in parts of their height, y up.
    pub(super) reaches: Option<Pt>,
    /// Seconds since they began to turn from side to side, to show who they are.
    shown: f64,
    pub(super) fear: Fear,
}

/// How long that takes, how far they turn, and how quickly they turn otherwise.
const SHOWS: f64 = 1.6;
const SHAKES: f64 = 35.0;
/// How far to each side who's scared looks, degrees.
const LOOKS_ABOUT: f64 = 42.0;
/// How far their arms turn to be before their face, degrees, and how far from their middle an
/// arm begins and is all arm, in parts of their height.
const COVERS: f64 = 85.0;
const SHOULDERS: [f64; 2] = [0.12, 0.17];
const TURNS: f64 = 12.0;

/// How wide something is that two can sit on, as a sofa, millimetres.
const SEATS_TWO: f64 = 900.0;

/// Where they sit then, from its one end to its other, of 1, and how near to that someone else
/// takes the seat.
const SEATS: [f64; 2] = [0.25, 0.75];
const TAKES: f64 = 0.2;

/// Whether two so tall fit on it beside each other, `k` of [`TALL`].
pub(super) fn seats_two(role: &Role, k: f64) -> bool {
    role.what == Use::SitFront && (role.to.x - role.from.x).abs() >= SEATS_TWO * k
}

impl Above {
    fn new(home: Pt, shape: &Shape, role: Role, height: f64) -> Self {
        let k = 1.0 / (height * 1000.0);
        let to = |all: Vec<Vec<Pt>>| -> Vec<Vec<Pt>> {
            let place = |p: Pt| pt((p.x - home.x) * k, (home.y - p.y) * k);
            let all = all.into_iter().map(|l| l.into_iter().map(place));
            all.map(Iterator::collect).collect()
        };
        let looks = role.to - role.from;
        let from = looks.y.atan2(looks.x).to_degrees();
        Self {
            home,
            lines: to(shape.lines()),
            pieces: to(shape.pieces()),
            from,
            way: from,
            glance: 0.0,
            reaches: None,
            shown: 0.0,
            fear: Fear::default(),
        }
    }

    /// Someone as the catalog has them.
    fn someone() -> Option<Self> {
        let person = Model::new(Kind::Person, View::Above, Pt::default(), 0);
        let role = person.role()?;
        let person = Shape::Model(person);
        Some(Self::new(Pt::default(), &person, role, TALL))
    }

    /// Looking that way at once.
    fn looking(self, way: f64) -> Self {
        Self { way, ..self }
    }

    /// How far they turned since they were drawn, degrees.
    pub(super) fn turned(&self) -> f64 {
        self.way - self.from
    }

    fn advance(&mut self, dt: f64, gone: Vector) {
        self.shown += dt;
        if gone.length() > real(dt * 0.05) {
            let to = f64::from(-gone.y).atan2(f64::from(gone.x)).to_degrees();
            // The short way around.
            let off = (to - self.way + 180.0).rem_euclid(360.0) - 180.0;
            self.way += off * (1.0 - (-dt * TURNS).exp());
            self.glance = 0.0;
        }
    }

    /// As it looks now, about [`MIDDLE`]: its lines, and what it hides.
    fn seen(&self, build: &Build) -> [Vec<Vec<Pt>>; 2] {
        // Ahead and aside, with y up.
        let (sin, cos) = (-self.from).to_radians().sin_cos();
        let (ahead, aside) = (pt(cos, sin), pt(-sin, cos));
        let deep = mix(1.0, build.waist, 0.4);
        let wide = build.shoulders.max(build.hips * 0.95);
        let fear = self.fear.much();
        let built = |p: Pt| {
            let (x, y) = (p.x * cos + p.y * sin, p.y * cos - p.x * sin);
            // The arms go before the face of who's scared, from the shoulders on.
            let shoulder = SHOULDERS[0].copysign(y);
            let is_arm = eased((y.abs() - SHOULDERS[0]) / (SHOULDERS[1] - SHOULDERS[0]));
            let covers = -COVERS * y.signum() * is_arm * fear;
            let p = pt(x, y - shoulder).turned(covers, Pt::default()) + pt(0.0, shoulder);
            ahead * (p.x * deep) + aside * (p.y * wide)
        };
        let shows = during(self.shown, 0.0, 0.2, SHOWS - 0.3, SHOWS);
        let shakes = SHAKES * shows * (self.shown * std::f64::consts::TAU * 1.6).sin();
        // With y up it's the other way round.
        let scared = LOOKS_ABOUT * self.fear.looks() + 2.5 * self.fear.trembles();
        let turn = -(self.turned() + shakes + scared * fear);
        let place = |p: &Pt| built(*p).turned(turn, Pt::default()) + MIDDLE;
        let [mut lines, mut pieces] = [&self.lines, &self.pieces].map(|all| {
            let all = all.iter().map(|l| l.iter().map(place).collect());
            all.collect::<Vec<Vec<Pt>>>()
        });
        if let Some(to) = self.reaches {
            // From the shoulder, which is so far aside.
            const FROM: f64 = 0.09;
            const ARM: [f64; 2] = [0.042, 0.03];
            let along = to * (1.0 / to.len().max(1e-6));
            let from = along * 0.05 + pt(-along.y, along.x) * -FROM;
            let mut arm = crate::outline::limb(from + MIDDLE, to + MIDDLE, ARM);
            arm.extend(arm.first().copied());
            pieces.extend(triangles(&arm));
            lines.push(arm);
        }
        [lines, pieces]
    }

    /// Turns towards what's there from their middle, millimetres.
    pub(super) fn looks_to(&mut self, to: Pt, dt: f64) {
        let to = to.y.atan2(to.x).to_degrees();
        let off = (to - self.way + 180.0).rem_euclid(360.0) - 180.0;
        self.way += off * (1.0 - (-dt * TURNS).exp());
    }
}

#[derive(Debug)]
pub(super) struct Figure {
    /// `None` for a guest, who isn't in the drawing.
    pub(super) id: Option<ObjectId>,
    /// And what they go by in what's shown.
    pub(super) seen_as: ObjectId,
    pub(super) style: Style,
    pub(super) body: RigidBodyHandle,
    /// Metres, and what it would be as drawn.
    pub(super) height: f64,
    drawn: f64,
    /// How tall they were when they came, metres.
    came: f64,
    /// How they were built, how they'll be, and how far that is, from 0 to 1.
    pub(super) builds: [Build; 2],
    changed: f64,
    /// What they carry, and where they stand while they're busy.
    pub(super) carries: Option<Carried>,
    pub(super) spot: Option<Spot>,
    /// The box they're about to kick.
    pub(super) kicks: Option<Kicked>,
    /// They sat there already, and get up in so many seconds.
    gets_up: Option<f64>,
    is_pushing: bool,
    /// The canvas they're at.
    pub(super) paints: Option<Paints>,
    /// The plant they pet.
    pub(super) pets: Option<Pets>,
    /// The button has been held so long beside something they could push, seconds.
    holds: Option<f64>,
    /// What they do by themselves.
    pub(super) idles: Idles,
    /// Whether down was held, the seconds since it was pressed, and what they're falling
    /// through.
    pub(super) was_crouching: bool,
    pub(super) since_crouch: f64,
    pub(super) through: Option<ColliderHandle>,
    /// What only those have who aren't players.
    pub(super) other: Other,
    /// What they push about.
    hauls: Option<Hauled>,
    is_running: bool,
    /// How fast they're thrown up by what they landed on, metres a second.
    bounce: f64,
    /// Upwards, metres a second.
    rising: f64,
    pub(super) is_grounded: bool,
    is_crouched: bool,
    pub(super) looks_left: bool,
    pub(super) is_moving: bool,
    /// How they hold themselves.
    pub(super) looks: Body,
    /// Who's seen from above has no pose of their own.
    pub(super) above: Option<Above>,
    /// What they're on.
    pub(super) using: Option<Using>,
    /// Whether the button for that is still held from before.
    acted: bool,
    /// The horn's button was held already.
    honked: bool,
    /// Where they went from or to while they get on or off something: the feet, metres.
    apart: Vector,
    /// Seconds since they came, and since they began to leave.
    pub(super) here: f64,
    /// They weren't there before, and fade in.
    pub(super) is_new: bool,
    pub(super) leaving: Option<f64>,
    /// How full of air they are, from 0 to 1, and whether more comes in.
    pub(super) air: f64,
    is_filling: bool,
    /// Things don't touch them: they've just got off one that stands around them, or leave.
    pub(super) is_airy: bool,
}

/// Something that's pushed about.
#[derive(Debug, Clone, Copy)]
struct Hauled {
    body: RigidBodyHandle,
    /// Where they stand to push it, and since when they go there, metres and seconds.
    x: f64,
    goes: f64,
    /// They have their hands on it.
    is_held: bool,
    /// It's on castors.
    rolls: bool,
}

/// What someone's on.
#[derive(Debug, Clone, Copy)]
pub(super) struct Using {
    id: ObjectId,
    body: RigidBodyHandle,
    pub(super) role: Role,
    /// As it's drawn, millimetres.
    bounds: Bounds,
    /// Where along its line.
    along: f64,
    /// Its speed to the right, metres a second.
    speed: f64,
    /// How far they've sat down in a tree, from 0 to 1.
    sits: f64,
    /// How often they honked or rang, and how long they've been showing off, seconds.
    horns: u32,
    stunt: Option<f64>,
    /// What kind of body it was, to be that again.
    was: RigidBodyType,
}

/// How many times they honk or ring before they show off.
const HORNS: u32 = 3;
/// How long a car spins, seconds, and how often it goes round.
const SPINS: (f64, f64) = (2.8, 3.0);
/// How long a wheelie takes, seconds, how many they do, and how far up the front goes, degrees.
const WHEELIE: (f64, f64, f64) = (1.8, 3.0, 38.0);
/// How far up a bicycle's front is, of all the way, and to which side it's steered then: 1 toward
/// who looks, and the other way each time.
pub(super) struct Wheelie {
    pub(super) up: f64,
    pub(super) side: f64,
}

impl Wheelie {
    /// So many seconds after the first began.
    fn at(t: f64) -> Self {
        let many = t / WHEELIE.0;
        let high = (many * std::f64::consts::PI).sin().abs();
        Self {
            // Held up there for a while.
            up: eased((high * 1.7).min(1.0)),
            side: if (many as u32).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            },
        }
    }
}

/// How large a bicycle's wheel is to its axle, of the bicycle's length.
const WHEEL: f64 = 0.19;

/// Where showing off takes a vehicle and who's on it, millimetres.
#[derive(Debug, Clone, Copy)]
pub(super) enum Stunt {
    /// About an upright axis there, degrees.
    Spin(f64, f64),
    /// Up on its rear wheel, about its axle, degrees.
    Wheelie(Pt, f64),
}

/// How wide something flat is seen that's turned so far about an upright axis: less than 0
/// from its other side, and never as thin as nothing.
fn wide(turn: f64) -> f64 {
    let wide = turn.to_radians().cos();
    wide.abs().max(0.08).copysign(wide)
}

impl Stunt {
    pub(super) fn at(self, p: Pt) -> Pt {
        match self {
            Self::Spin(x, turn) => pt(x + (p.x - x) * wide(turn), p.y),
            Self::Wheelie(axle, turn) => p.turned(turn, axle),
        }
    }

    pub(super) fn shape(self, shape: &Shape) -> Shape {
        match self {
            Self::Spin(x, turn) => {
                if let Some(model) = shape.model() {
                    // It goes round in the room.
                    return Shape::Model(model.clone().spun(turn));
                }
                let wide = wide(turn);
                let flipped = (wide < 0.0).then(|| shape.flipped(false, pt(x, 0.0)));
                let shape = flipped.as_ref().unwrap_or(shape);
                shape.map(|p| pt(x + (p.x - x) * wide.abs(), p.y))
            }
            Self::Wheelie(axle, turn) => shape.turned(turn, axle),
        }
    }
}

impl Using {
    fn is_driven(&self) -> bool {
        matches!(self.role.what, Use::Drive | Use::Ride)
    }
}

impl Figure {
    /// Whether they push this about, or drive it.
    pub(super) fn has(&self, body: RigidBodyHandle) -> bool {
        self.hauls.is_some_and(|h| h.body == body)
            || self.using.is_some_and(|u| u.is_driven() && u.body == body)
    }

    pub(super) fn is_gone(&self) -> bool {
        self.leaving.is_some_and(|t| t >= LEAVES)
    }

    /// How far below their middle their feet are, millimetres.
    pub(super) fn below(&self) -> f64 {
        self.tall() * 1000.0 * if self.above.is_some() { MIDDLE.y } else { 0.5 }
    }

    /// How far down they're drawn from where they are, millimetres: the physics keep them a
    /// little above the floor.
    pub(super) fn sinks(&self) -> f64 {
        if self.above.is_some() {
            0.0
        } else {
            OFF * self.height * 1000.0
        }
    }

    /// Their shape for the physics, this much of it.
    fn shape(&self, part: f64) -> SharedShape {
        if self.above.is_some() {
            SharedShape::ball(real(ROUND * self.height * part))
        } else {
            person_shape(self.height * part, self.is_crouched)
        }
    }

    pub(super) fn height(&self) -> f64 {
        self.height
    }

    /// How much taller they are than they're drawn.
    pub(super) fn grown(&self) -> f64 {
        self.height / self.came
    }

    /// Whether they don't walk where they're told, for what they do.
    pub(super) fn is_busy(&self) -> bool {
        self.looks.is_busy() || self.kicks.is_some() || self.carries.is_some_and(|c| !c.is_held())
    }

    /// Whether they sit where they sat when it began.
    fn sat_there(&self) -> bool {
        self.id.is_none() && self.using.is_some()
    }

    /// What they're on.
    pub(super) fn on(&self) -> Option<ObjectId> {
        self.using.map(|u| u.id)
    }

    /// The tree they're in.
    pub(super) fn climbs(&self) -> Option<ObjectId> {
        let using = self.using.filter(|u| u.role.what == Use::Tree)?;
        Some(using.id)
    }

    /// Whether they leave, or are full of air.
    pub(super) fn leaving_or_full(&self) -> bool {
        self.leaving.is_some() || self.is_filling || self.air > 0.0
    }

    /// Whether they stand there and stay, whatever they do.
    pub(super) fn is_there(&self) -> bool {
        self.leaving.is_none() && self.air == 0.0 && self.is_grounded && !self.is_moving
    }

    /// Whether they stand or sit there and could talk.
    pub(super) fn is_idle(&self) -> bool {
        let sits = |u: &Using| {
            let what = u.role.what;
            matches!(what, Use::Sit | Use::Perch) && self.looks.rests() >= 1.0
        };
        let is_resting = self.using.as_ref().is_some_and(sits) && self.leaving.is_none();
        (is_resting || self.is_free() && !self.is_moving) && self.above.is_none()
    }

    /// Whether they stand there with nothing to do.
    pub(super) fn is_free(&self) -> bool {
        self.using.is_none()
            && self.hauls.is_none()
            && self.carries.is_none()
            && self.kicks.is_none()
            && self.paints.is_none()
            && self.pets.is_none()
            && self.leaving.is_none()
            && self.air == 0.0
            && self.is_grounded
            && !self.is_crouched
            && !self.looks.is_busy()
    }

    pub(super) fn tall(&self) -> f64 {
        if self.is_crouched {
            self.height * CROUCHED
        } else {
            self.height
        }
    }
}

impl Play {
    /// Whether this player's someone to walk about, who isn't leaving.
    pub fn has_figure(&self, player: usize) -> bool {
        self.figures
            .get(player)
            .and_then(Option::as_ref)
            .is_some_and(|f| f.leaving.is_none())
    }

    /// Whether anyone's there, if only to leave.
    pub fn has_anyone(&self) -> bool {
        self.figures.iter().take(PLAYERS).any(Option::is_some)
    }

    /// What a player goes by in what's shown.
    pub fn player(&self, player: usize) -> Option<ObjectId> {
        Some(self.figures.get(player)?.as_ref()?.seen_as)
    }

    /// Where a player's figure is, millimetres.
    pub fn figure_at(&self, player: usize) -> Option<Pt> {
        let figure = self.figures.get(player)?.as_ref()?;
        Some(to_mm(self.world.bodies.get(figure.body)?.translation()))
    }

    /// How fast each figure that walks or rides goes, and where, millimetres.
    pub fn passing(&self) -> Vec<Pt> {
        let figures = self.figures.iter().flatten();
        let moving = figures.filter(|f| f.is_moving && f.leaving.is_none());
        moving
            .filter_map(|f| Some(to_mm(self.world.bodies.get(f.body)?.translation())))
            .collect()
    }

    /// How much of an object is seen, from 0 to 1: who comes and goes fades.
    pub fn presence(&self, id: ObjectId) -> f64 {
        let mut figures = self.figures.iter().flatten();
        let Some(f) = figures.find(|f| f.seen_as == id) else {
            // Who left isn't there, though they're in the drawing.
            return if self.walker == Some(id) {
                0.0
            } else {
                self.fades(id)
            };
        };
        let comes = if f.is_new {
            eased(f.here / APPEARS)
        } else {
            1.0
        };
        let goes = f.leaving.map_or(0.0, |t| (t - SWELLS) / (LEAVES - SWELLS));
        comes * (1.0 - eased(goes))
    }

    /// Has a player's figure wave, to show who it is.
    pub fn wave(&mut self, player: usize) {
        if let Some(Some(f)) = self.figures.get_mut(player) {
            f.looks.wave();
            if let Some(above) = &mut f.above {
                above.shown = 0.0;
            }
        }
    }

    /// Has a player's figure become who that player is, unless it's drawn as someone else.
    pub fn dress(&mut self, player: usize) {
        let figure = self.figures.get(player).and_then(Option::as_ref);
        if figure.is_some_and(|f| f.builds[1] == DRAWN) {
            self.change(player, player);
        }
    }

    /// Has a player's figure become someone of the build with this number. Who has only just
    /// come is that from the start.
    pub fn change(&mut self, player: usize, build: usize) {
        if let Some(Some(f)) = self.figures.get_mut(player)
            && f.leaving.is_none()
        {
            f.builds = [f.looks.build, Build::number(build)];
            f.changed = if f.is_new && f.here == 0.0 { 1.0 } else { 0.0 };
            if f.changed == 1.0 {
                f.looks.build = f.builds[1];
            }
        }
    }

    /// Lets a figure's build become what it's to be, for one step.
    fn grow(&mut self, figure: &mut Figure) {
        if figure.changed < 1.0 {
            figure.changed = (figure.changed + 1.0 / STEPS / CHANGES).min(1.0);
            let [from, to] = figure.builds;
            figure.looks.build = from.mixed(to, eased(figure.changed));
        }
        let (was, wanted) = (figure.height, figure.drawn * figure.looks.build.tall);
        if (was - wanted).abs() < 1e-9 {
            return;
        }
        let Some(at) = self.world.bodies.get(figure.body).map(|b| b.translation()) else {
            return;
        };
        if figure.using.is_some_and(|u| u.is_driven()) {
            // What's in the way is what they drive.
            figure.height = wanted;
            return;
        }
        let below = figure.below();
        figure.height = wanted;
        let up = (figure.below() - below) / 1000.0;
        let to = if figure.above.is_some() {
            at
        } else {
            at + Vector::new(0.0, real(up))
        };
        // Under a low ceiling they stay as tall as they were.
        if wanted > was && !self.is_plan && !self.has_room(figure, to) {
            figure.height = was;
            return;
        }
        let shape = figure.shape(1.0);
        self.take_shape(figure, shape, to);
    }

    /// Fills a player's figure with air for as long as it's held: it floats up, and in the end
    /// it bursts and has left. Let go, it comes down again.
    pub fn fill(&mut self, player: usize, is_held: bool) {
        if let Some(Some(f)) = self.figures.get_mut(player) {
            f.is_filling = is_held && f.leaving.is_none();
        }
    }

    /// Has a player leave: they burst like a balloon.
    pub fn leave(&mut self, player: usize) {
        let Some(mut figure) = self.figures.get_mut(player).and_then(Option::take) else {
            return;
        };
        figure.leaving.get_or_insert(0.0);
        stop_painting(&mut figure);
        stop_petting(&mut figure);
        self.release(&mut figure, false, 0.0);
        self.stop_hauling(&mut figure);
        if let Some(using) = figure.using {
            self.let_go(&using, figure.is_grounded);
        }
        self.be_airy(&mut figure, true);
        self.figures[player] = Some(figure);
    }

    /// Has the first player come back, where they were drawn.
    pub fn come_back(&mut self) {
        if self.has_figure(0) {
            return;
        }
        let Some(o) = self.walker.and_then(|id| self.before.get(id)).cloned() else {
            return;
        };
        if let Some(old) = self.figures[0].take() {
            self.world.remove_body(old.body);
        }
        let figure = self.figure(&o).map(|f| Figure { is_new: true, ..f });
        if let Some(f) = &figure {
            self.stand_before(f);
        }
        self.figures[0] = figure;
    }

    /// Has the second player join: who sits there gets up, or someone comes beside the first.
    pub fn join(&mut self, style: Style) {
        if self.figures[1]
            .as_ref()
            .is_some_and(|f| f.leaving.is_none())
        {
            return;
        }
        if let Some(old) = self.figures[1].take() {
            self.world.remove_body(old.body);
        }
        let sits = |f: &Option<Figure>| f.as_ref().is_some_and(Figure::sat_there);
        if self.sitter.is_none()
            && let Some(sitter) = self.figures.iter_mut().skip(PLAYERS).find(|f| sits(f))
            && let Some(sitter) = sitter.take()
        {
            self.sitter = sitter.on();
            self.stand_before(&sitter);
            self.figures[1] = Some(Figure {
                seen_as: GUEST,
                gets_up: Some(GETS_UP),
                ..sitter
            });
            return;
        }
        if let Some(sitter) = self.sitting()
            && let Some(figure) = self.get_up(&sitter)
        {
            self.stand_before(&figure);
            self.figures[1] = Some(figure);
            return;
        }
        let first = self.figures[0].as_ref().filter(|f| f.leaving.is_none());
        let (height, beside) = match first.and_then(|f| Some((f.drawn, self.foot(f)?))) {
            Some((height, foot)) => (height, to_metres(foot)),
            None => (TALL, to_metres(self.middle)),
        };
        let apart = real(if first.is_some() {
            BESIDE * height / TALL
        } else {
            0.0
        });
        // Seen from above if the first is, or if nobody's there to tell.
        let above = match &self.figures[0] {
            Some(f) => f.above.clone(),
            None => self.is_plan.then(Above::someone).flatten(),
        };
        let up = match &above {
            Some(_) => MIDDLE.y * height,
            None => height / 2.0 + THIN * 2.0,
        };
        let up = real(if first.is_none() && above.is_some() {
            0.0
        } else {
            up
        });
        // To the right, or to the left where there's a wall, or else in the same place.
        let places = [apart, -apart, 0.0].map(|x| beside + Vector::new(x, up));
        let is_free = |at: &&Vector| {
            let shape = person_shape(height * 0.9, false);
            let pipeline = self
                .world
                .query_pipeline_with_filter(QueryFilter::only_fixed());
            let mut met = pipeline.intersect_shape(Pose::from_translation(**at), &*shape);
            // The walls around, and the floor, have no body.
            met.all(|(_, c)| c.parent().is_some())
        };
        let middle = places.iter().find(is_free).unwrap_or(&places[2]);
        let middle = *middle;
        let above = above.map(|a| Above { shown: 0.0, ..a });
        let figure = self.figure_with(None, style, middle, height, false, above);
        self.stand_before(&figure);
        self.figures[1] = Some(figure);
    }

    /// Someone who sits there with nobody else on their chair: who got up from it before, or
    /// the first of them.
    fn sitting(&self) -> Option<Object> {
        let taken: Vec<_> = self
            .figures
            .iter()
            .flatten()
            .filter_map(Figure::on)
            .collect();
        let sits = |o: &Object| {
            let is_still = o.traits.motion == Motion::Fixed && !o.traits.locked;
            is_still && !taken.contains(&o.id) && o.shape.emptied().is_some()
        };
        if let Some(id) = self.sitter {
            return self.before.get(id).filter(|o| sits(o)).cloned();
        }
        let mut objects = self.before.objects().iter();
        objects.find(|o| sits(o)).map(|o| Object::clone(o))
    }

    /// Someone who sat there as the second player. Their chair stays, for anyone to sit on.
    fn get_up(&mut self, o: &Object) -> Option<Figure> {
        let is_first = self.sitter.is_none();
        if self.is_plan {
            let chair = o.shape.emptied()?;
            // Before it, as they'd get up from it.
            let model = o.shape.model()?;
            let [_, _, high] = model.size();
            let height = TALL * high / Kind::Sitting.size()[2];
            let turn = if model.is_mirrored() { 180.0 } else { 0.0 } + model.yaw();
            let ahead = pt(chair.frame().width() / 2.0 + 1000.0 * ROUND * height, 0.0);
            let at = to_metres(chair.frame().center() + ahead.turned(turn, Pt::default()));
            let above = Above::someone()?.looking(turn);
            self.sitter = Some(o.id);
            self.empty(o.id);
            return Some(self.figure_with(None, o.style, at, height, false, Some(above)));
        }
        let figure = self.seated(o)?;
        self.sitter = Some(o.id);
        Some(Figure {
            // They were there all along.
            is_new: !is_first,
            gets_up: Some(GETS_UP),
            ..figure
        })
    }

    /// Has a chair drawn without who sits on it.
    fn empty(&mut self, id: ObjectId) {
        if !self.emptied.contains(&id) {
            self.emptied.push(id);
        }
    }

    /// Someone on their chair, as they're drawn there. It's a chair for anyone from then on.
    pub(super) fn seated(&mut self, o: &Object) -> Option<Figure> {
        let chair = o.shape.emptied()?;
        let bounds = chair.bounds();
        let height = o.shape.frame().height() / 1000.0 * TALL / (Kind::Sitting.size()[2] / 1000.0);
        let role = chair.role().or_else(|| seat(&chair, o.shape.person()?.1))?;
        let (_, body) = *self.sitters.iter().find(|(id, _)| *id == o.id)?;
        if self.uses.iter().all(|(id, ..)| *id != o.id) {
            self.uses.push((o.id, body, role, bounds));
        }
        self.empty(o.id);
        let way = if role.to.x < role.from.x { -1.0 } else { 1.0 };
        let before = pt(
            bounds.center().x + way * BEFORE * height / TALL * 1000.0,
            bounds.max.y,
        );
        let middle = to_metres(before) + Vector::new(0.0, real(height / 2.0 + THIN * 2.0));
        let mut figure = self.figure_with(None, o.style, middle, height, false, None);
        let using = Using {
            id: o.id,
            body,
            role,
            bounds,
            along: if role.what == Use::SitFront {
                0.5
            } else {
                SEATED
            },
            speed: 0.0,
            sits: 0.0,
            horns: 0,
            stunt: None,
            was: RigidBodyType::Fixed,
        };
        figure.using = Some(using);
        figure.looks_left = way < 0.0;
        let rest = self.rest(&figure, using);
        figure.looks.settle(rest, figure.looks_left);
        Some(figure)
    }

    pub(super) fn figure(&mut self, o: &Object) -> Option<Figure> {
        let b = o.shape.frame();
        let is_child = bystanders::is_child(o);
        if let Some(role) = o.traits.role.filter(|r| r.what == Use::Walk) {
            let lines = o.shape.lines();
            let height = if let Some(model) = o.shape.model() {
                model.size()[2] / 1000.0 * TO_HEAD
            } else {
                // As tall as someone who's that wide, whichever way they're turned.
                let far = lines.iter().flatten().map(|p| p.dist(b.center()));
                far.fold(0.0, f64::max) / 1000.0 * TALL / ABOVE
            };
            if !(0.05..100.0).contains(&height) {
                return None;
            }
            let above = Above::new(b.center(), &o.shape, role, height);
            let at = to_metres(b.center());
            return Some(self.figure_with(Some(o.id), o.style, at, height, false, Some(above)));
        }
        // A child's raised hand is no higher than their head.
        let height = b.height() / 1000.0 * if is_child { 1.0 } else { TO_HEAD };
        if !(0.05..100.0).contains(&height) {
            return None;
        }
        let foot = pt(b.center().x, b.max.y);
        // A little above the line they stand on, as inside it they couldn't walk.
        let middle = to_metres(foot) + Vector::new(0.0, real(height / 2.0 + THIN * 2.0));
        let is_mirrored = o.shape.person().is_some_and(|(_, is_mirrored)| is_mirrored);
        let is_mirrored =
            is_mirrored || is_child && o.shape.model().is_some_and(Model::is_other_way);
        let mut figure = self.figure_with(Some(o.id), o.style, middle, height, is_mirrored, None);
        if is_child {
            figure.looks.is_child = true;
        }
        if is_child || o.shape.model().is_some() {
            let number = o.shape.model().map_or(0, Model::number);
            let build = Build::drawn(is_child, number);
            figure.drawn = height / build.tall;
            figure.builds = [build; 2];
            figure.looks.build = build;
        }
        Some(figure)
    }

    fn figure_with(
        &mut self,
        id: Option<ObjectId>,
        style: Style,
        middle: Vector,
        height: f64,
        is_mirrored: bool,
        above: Option<Above>,
    ) -> Figure {
        let body = RigidBodyBuilder::kinematic_position_based().translation(middle);
        // Players pass through each other.
        let shape = |part: f64| match &above {
            Some(_) => SharedShape::ball(real(ROUND * height * part)),
            None => person_shape(height * part, false),
        };
        let collider = ColliderBuilder::new(shape(1.0))
            .friction(0.0)
            .user_data(BEHIND);
        let (body, _) = self.world.insert(body, collider);
        Figure {
            id,
            seen_as: id.unwrap_or(GUEST),
            style,
            body,
            height,
            drawn: height,
            came: height,
            builds: [DRAWN; 2],
            changed: 1.0,
            carries: None,
            spot: None,
            kicks: None,
            gets_up: None,
            is_pushing: false,
            paints: None,
            pets: None,
            holds: None,
            idles: Idles::default(),
            was_crouching: false,
            since_crouch: DOUBLE,
            through: None,
            other: Other::default(),
            hauls: None,
            is_running: false,
            bounce: 0.0,
            rising: 0.0,
            is_grounded: true,
            is_crouched: false,
            looks_left: false,
            is_moving: false,
            looks: Body::new(is_mirrored).of(id.unwrap_or(GUEST).0),
            above,
            using: None,
            acted: true,
            honked: true,
            apart: Vector::ZERO,
            here: 0.0,
            is_new: id.is_none(),
            leaving: None,
            air: 0.0,
            is_filling: false,
            is_airy: false,
        }
    }

    /// What a player stands in front of when they come isn't in their way.
    pub(super) fn stand_before(&mut self, figure: &Figure) {
        let Some(at) = self.world.bodies.get(figure.body).map(|b| *b.position()) else {
            return;
        };
        // Smaller, so that what they stand on or beside still counts.
        let shape = figure.shape(0.9);
        let pipeline = self
            .world
            .query_pipeline_with_filter(QueryFilter::only_fixed());
        let met = pipeline.intersect_shape(at, &*shape);
        // The floor and the walls around have no body.
        let behind = met.filter(|(_, c)| c.parent().is_some());
        let behind: Vec<_> = behind.map(|(handle, _)| handle).collect();
        for handle in behind {
            // What's to stand on isn't in the way from below as it is.
            if self.tops.iter().all(|t| t.collider != handle)
                && let Some(c) = self.world.colliders.get_mut(handle)
            {
                c.user_data = BEHIND;
            }
        }
    }

    /// Lets a figure do what it's told, for one step.
    pub(super) fn move_on(
        &mut self,
        figure: &mut Figure,
        mut controls: Controls,
        gravity: f64,
        forces: &Forces,
    ) {
        figure.here += 1.0 / STEPS;
        if let Some(t) = &mut figure.leaving {
            *t += 1.0 / STEPS;
            if figure.is_gone() {
                self.world.remove_body(figure.body);
            }
            return;
        }
        self.grow(figure);
        let by = if figure.is_filling {
            1.0 / FILLS
        } else {
            -1.0 / EMPTIES
        };
        figure.air = (figure.air + by / STEPS).max(0.0);
        if figure.air > 0.05
            && let Some(using) = figure.using
        {
            self.get_off(figure, using);
        }
        if figure.air > 0.05 {
            self.release(figure, false, 0.0);
            self.stop_hauling(figure);
            stop_painting(figure);
            stop_petting(figure);
            (figure.spot, figure.kicks, figure.holds) = (None, None, None);
        }
        if figure.air >= 1.0 {
            // As full as it gets: only the bursting is left.
            figure.leaving = Some(SWELLS);
            self.be_airy(figure, true);
            return;
        }
        if figure.air > 0.05 {
            figure.looks.face_us();
            (controls.act, controls.crouch, controls.jump) = (false, false, false);
        }
        let acts = controls.act && !figure.acted;
        figure.acted = controls.act;
        self.rise(figure, &controls);
        if let Some(using) = figure.using {
            let may_leave = figure.is_grounded || !using.is_driven();
            if using.role.what == Use::Tree {
                self.climb(figure, using, controls, acts);
                return;
            }
            if acts && may_leave || controls.jump && !using.is_driven() {
                self.get_off(figure, using);
                // The same press isn't a jump too.
                controls.jump = false;
            } else {
                self.stay_on(figure, using, controls, gravity, forces);
                return;
            }
        } else if let Some(paints) = figure.paints {
            let is_told = controls.across != 0.0 || controls.jump || controls.crouch;
            if is_told || acts && paints.is_at_it() {
                stop_painting(figure);
                // The same press isn't a jump too.
                controls.jump = false;
            } else {
                controls = Controls::default();
            }
        } else if let Some(pets) = &figure.pets {
            let is_told = controls.across != 0.0
                || controls.jump
                || controls.crouch
                || self.is_plan && controls.along != 0.0;
            if is_told || acts && pets.is_at_it() {
                stop_petting(figure);
                controls.jump = false;
            } else {
                controls = Controls::default();
            }
        } else if figure.hauls.is_some() {
            if !controls.act {
                self.stop_hauling(figure);
            }
            (controls.jump, controls.crouch, controls.run) = (false, false, false);
        } else if acts
            && figure.carries.is_some_and(|c| {
                // Nobody throws an animal.
                c.is_held() && (controls.crouch || self.is_animal(c.body()))
            })
        {
            self.put_down(figure);
            controls = Controls::default();
        } else if acts && figure.carries.is_some_and(|c| c.is_held()) {
            let speed = if figure.is_moving {
                WALKS * if controls.run { RUNS } else { 1.0 }
            } else {
                0.0
            };
            self.release(figure, true, speed);
        } else if figure.is_busy() {
            // Until that's done.
            controls = Controls::default();
        } else if let Some(held) = figure.holds {
            let held = held + 1.0 / STEPS;
            figure.holds = Some(held);
            if !controls.act {
                figure.holds = None;
                if figure.is_grounded && self.get_on(figure) {
                    return;
                }
            } else if held > HOLDS {
                figure.holds = None;
                if let Some(id) = self.pushed_beside(figure) {
                    self.haul(figure, id);
                }
            }
        } else if acts && self.is_plan {
            if let Some(plant) = self.plant_beside(figure) {
                self.begin_petting(figure, plant);
            }
        } else if acts && figure.is_grounded {
            // Whether it's a short press is only known once it's let go.
            if self.pushed_beside(figure).is_some() {
                figure.holds = Some(0.0);
            } else if self.get_on(figure) {
                return;
            }
        }
        if !figure.is_busy()
            && figure.paints.is_none()
            && figure.pets.is_none()
            && !figure.idles.is_about()
        {
            figure.spot = None;
        }
        self.walk(figure, controls, gravity, forces);
    }

    /// Has who sat there as the second player get up after a moment, or once they're told to
    /// go anywhere, and wave when they stand.
    fn rise(&mut self, figure: &mut Figure, controls: &Controls) {
        let Some(left) = figure.gets_up else {
            return;
        };
        if let Some(using) = figure.using {
            let is_told = controls.across != 0.0 || controls.jump || controls.act;
            let left = if is_told { 0.0 } else { left - 1.0 / STEPS };
            figure.gets_up = Some(left);
            if left <= 0.0 {
                self.get_off(figure, using);
            }
        } else if figure.looks.rests() == 0.0 {
            figure.gets_up = None;
            if !figure.is_moving {
                figure.looks.wave();
            }
        }
    }

    /// Where something is that was drawn at `p`, metres.
    pub(super) fn now(&self, id: ObjectId, body: RigidBodyHandle, bounds: Bounds, p: Pt) -> Vector {
        let mover = self.movers.iter().find(|m| m.id == id);
        // Something fixed is where it was.
        let home = mover.map_or(bounds.center(), |m| m.home);
        let p = if mover.is_some_and(|m| m.is_mirrored) {
            pt(2.0 * home.x - p.x, p.y)
        } else {
            p
        };
        match (mover, self.world.bodies.get(body)) {
            (Some(_), Some(body)) => body.position().transform_point(to_metres(p - home)),
            _ => to_metres(p),
        }
    }

    /// The nearest thing that's of use, if one's near, and how far it is; only that one if
    /// it's said which.
    fn near(&self, figure: &Figure, only: Option<ObjectId>) -> Option<(f64, Using)> {
        let foot = self.foot(figure).map(to_metres)?;
        let k = figure.height / TALL;
        let taken: Vec<_> = self
            .figures
            .iter()
            .flatten()
            .filter_map(|f| f.using)
            .filter(|u| !seats_two(&u.role, k))
            .map(|u| u.id)
            .collect();
        // Only one of them pushes a thing.
        let others = self.figures.iter().flatten();
        let hauled: Vec<_> = others.filter_map(|f| f.hauls).map(|h| h.body).collect();
        let others = self.figures.iter().flatten();
        let painted: Vec<_> = others.filter_map(|f| f.paints).map(|p| p.easel()).collect();
        let mut best: Option<(f64, Using)> = None;
        let uses = self.uses.iter().filter(|u| only.is_none_or(|id| u.0 == id));
        for (id, body, role, bounds) in uses {
            let mover = self.movers.iter().find(|m| m.id == *id);
            // A door that swings, or a cat that falls, does that already.
            let is_loose = mover.is_some_and(|m| m.motion != Motion::Fixed);
            let is_still = matches!(
                role.what,
                Use::Open
                    | Use::Stroke
                    | Use::Tree
                    | Use::Push
                    | Use::Lift
                    | Use::Paint
                    | Use::Blow
                    | Use::Pet
            );
            if matches!(role.what, Use::Stand | Use::Push)
                || taken.contains(id)
                || hauled.contains(body)
                || is_still && is_loose
                || painted.contains(id)
                || self.is_held(*body)
            {
                continue;
            }
            let corners = bounds.corners().map(|p| self.now(*id, *body, *bounds, p));
            let xs = corners.map(|c| f64::from(c.x));
            let ys = corners.map(|c| f64::from(c.y));
            let (left, right) = if role.what == Use::Tree {
                // Its crown is wider than what one can hold on to.
                let trunk = f64::from(to_metres(role.from).x);
                (trunk - 0.1 * k, trunk + 0.1 * k)
            } else {
                (
                    xs.into_iter().fold(f64::MAX, f64::min),
                    xs.into_iter().fold(f64::MIN, f64::max),
                )
            };
            let (low, high) = (
                ys.into_iter().fold(f64::MAX, f64::min),
                ys.into_iter().fold(f64::MIN, f64::max),
            );
            let x = f64::from(foot.x);
            let y = f64::from(foot.y);
            let off = (left - x).max(x - right).max(0.0);
            let is_level = y > low - STEP * k * 2.0 && y < high + STEP * k;
            // An animal stops a little farther off, and the hand goes down to it.
            let near = if role.what == Use::Stroke { 1.3 } else { 1.0 } * NEAR;
            if off > near * k || !is_level {
                continue;
            }
            let [from, to] = [role.from, role.to].map(|p| self.now(*id, *body, *bounds, p));
            let along = match role.what {
                Use::SitFront if seats_two(role, k) => {
                    let others = self.figures.iter().flatten().filter_map(|f| f.using);
                    let sit: Vec<_> = others.filter(|u| u.id == *id).map(|u| u.along).collect();
                    let is_free = |s: &f64| sit.iter().all(|other| (other - s).abs() >= TAKES);
                    let far =
                        |s: &f64| f64::from((from.x + (to.x - from.x) * real(*s) - foot.x).abs());
                    let free = SEATS.into_iter().filter(is_free);
                    let Some(seat) = free.min_by(|a, b| far(a).total_cmp(&far(b))) else {
                        continue;
                    };
                    seat
                }
                Use::SitFront if (to.x - from.x).abs() > 1e-3 => {
                    f64::from((foot.x - from.x) / (to.x - from.x)).clamp(0.12, 0.88)
                }
                Use::Sit | Use::Perch => 0.4,
                _ => 0.0,
            };
            let far = off + (f64::from((from + to).x) / 2.0 - x).abs() * 0.01;
            let Some(was) = self.world.bodies.get(*body).map(|b| b.body_type()) else {
                continue;
            };
            if best.as_ref().is_none_or(|(least, _)| far < *least) {
                let using = Using {
                    id: *id,
                    body: *body,
                    role: *role,
                    bounds: *bounds,
                    along,
                    // Up the tree at once.
                    speed: 1.0,
                    sits: 0.0,
                    horns: 0,
                    stunt: None,
                    was,
                };
                best = Some((far, using));
            }
        }
        best
    }

    /// Gets on the nearest thing that's of use, or does what there's to do with it, if one's
    /// near.
    fn get_on(&mut self, figure: &mut Figure) -> bool {
        let Some(foot) = self.foot(figure).map(to_metres) else {
            return false;
        };
        let best = self.near(figure, None);
        let deed = self.deed(figure, foot);
        if let Some((far, deed)) = deed
            && best.as_ref().is_none_or(|(least, _)| far <= *least)
        {
            self.act(figure, deed);
            // They go on to where they do it.
            return false;
        }
        if best.is_none() {
            self.greet_sitter(figure);
        }
        best.is_some_and(|(_, using)| self.use_it(figure, using))
    }

    /// Uses this one, if it's near.
    pub(super) fn use_that(&mut self, figure: &mut Figure, id: ObjectId) -> bool {
        let Some((_, using)) = self.near(figure, Some(id)) else {
            return false;
        };
        self.use_it(figure, using);
        true
    }

    /// Whether they're on it now, and don't walk any more.
    fn use_it(&mut self, figure: &mut Figure, using: Using) -> bool {
        let Some(foot) = self.foot(figure).map(to_metres) else {
            return false;
        };
        match using.role.what {
            Use::Open => {
                self.stand_at(figure, &using);
                self.open(using.id);
                figure.looks.open();
                return false;
            }
            Use::Lift => {
                self.stand_at(figure, &using);
                self.send(using.id);
                figure.looks.open();
                return false;
            }
            Use::Blow => {
                self.stand_at(figure, &using);
                self.turn_on(using.id);
                figure.looks.open();
                return false;
            }
            Use::Paint => {
                self.begin_painting(figure, using.id, using.role);
                return false;
            }
            Use::Pet => {
                if !self.begin_petting(figure, using.id) {
                    self.greet_sitter(figure);
                }
                return false;
            }
            Use::Stroke => {
                self.stroke(figure, using.id);
                return false;
            }
            _ => {}
        }
        let using = Using {
            speed: if using.is_driven() { 0.0 } else { using.speed },
            ..using
        };
        if using.role.what == Use::Tree {
            figure.looks_left = to_metres(using.role.from).x < foot.x;
        }
        if std::mem::take(&mut figure.is_crouched)
            && let Some(at) = self.world.bodies.get(figure.body).map(|b| b.translation())
        {
            let up = figure.height * (1.0 - CROUCHED) / 2.0;
            let shape = figure.shape(1.0);
            self.take_shape(figure, shape, at + Vector::new(0.0, real(up)));
        }
        figure.using = Some(using);
        figure.rising = 0.0;
        if using.is_driven() {
            // From now on it's all of it that moves about.
            let half = self.half(using);
            if let Some(body) = self.world.bodies.get_mut(using.body) {
                body.set_body_type(RigidBodyType::KinematicPositionBased, true);
                // Upright, however it lay.
                let at = body.translation() + Vector::new(0.0, real(THIN));
                body.set_position(Pose::from_translation(at), true);
                self.take_shape(figure, SharedShape::cuboid(half.x * 0.94, half.y), at);
            }
        }
        if let Some(there) = self.foot(figure).map(to_metres) {
            figure.apart = foot - there;
        }
        true
    }

    /// Has someone turn to what they put a hand to, and stand as far from it as their arm
    /// reaches: a door's handle, or the edge of anything else.
    fn stand_at(&self, figure: &mut Figure, using: &Using) {
        let Some(x) = self.x_of(figure) else { return };
        let there = |p: Pt| f64::from(self.now(using.id, using.body, using.bounds, p).x);
        let (a, b) = (there(using.bounds.min), there(using.bounds.max));
        let (middle, half) = if using.role.what == Use::Open {
            (there(using.role.to), 0.0)
        } else {
            (f64::midpoint(a, b), (a - b).abs() / 2.0)
        };
        let off = half + HAND_OUT * figure.height;
        let is_right = self.free_side(figure, middle, off, x > middle);
        let is_right = is_right.unwrap_or(x > middle);
        figure.spot = Some(Spot {
            x: middle + if is_right { off } else { -off },
            looks_left: is_right,
        });
        figure.looks_left = is_right;
    }

    /// The nearest thing beside someone that can be pushed about.
    fn pushed_beside(&self, figure: &Figure) -> Option<ObjectId> {
        let foot = self.foot(figure).map(to_metres)?;
        let k = figure.scale();
        let hands: Vec<_> = self
            .figures
            .iter()
            .flatten()
            .filter_map(|f| f.hauls)
            .map(|h| h.body)
            .collect();
        let near = self.movers.iter().filter(|m| m.motion == Motion::Fixed);
        let near = near.filter_map(|m| {
            let o = self.before.get(m.id)?;
            o.shape.model()?.is_pushed()?;
            let at = self.world.bodies.get(m.body)?.translation();
            let up = f64::from(foot.y - (at.y - m.size.y / 2.0));
            let off = f64::from((foot.x - at.x).abs() - m.size.x / 2.0).max(0.0);
            let is_near = off < NEAR * k && up.abs() < STEP * k && !hands.contains(&m.body);
            is_near.then_some((off + f64::from((foot.x - at.x).abs()) * 0.01, m.id))
        });
        let nearest = near.min_by(|a, b| a.0.total_cmp(&b.0));
        nearest.map(|(_, id)| id)
    }

    /// Takes hold of something to push or pull it.
    fn haul(&mut self, figure: &mut Figure, id: ObjectId) {
        let x = self.world.bodies.get(figure.body);
        let Some(x) = x.map(|b| b.translation().x) else {
            return;
        };
        let model = self.before.get(id).and_then(|o| o.shape.model());
        let rolls = model.and_then(Model::is_pushed).unwrap_or(false);
        let Some(mover) = self.movers.iter().find(|m| m.id == id) else {
            return;
        };
        if let Some(body) = self.world.bodies.get_mut(mover.body) {
            body.set_body_type(RigidBodyType::KinematicPositionBased, true);
            // At the nearer of its sides, as far off as the arms reach.
            let middle = f64::from(body.translation().x);
            let half = f64::from(mover.size.x) / 2.0 + 0.36 * figure.height;
            let is_right = f64::from(x) > middle;
            figure.hauls = Some(Hauled {
                body: mover.body,
                x: middle + if is_right { half } else { -half },
                goes: 0.0,
                is_held: false,
                rolls,
            });
        }
    }

    /// How far what someone stands on goes in this step, metres.
    fn carried_along(&self, figure: &Figure) -> f32 {
        let Some(foot) = self.foot(figure).map(to_metres) else {
            return 0.0;
        };
        let on = self.tops.iter().find_map(|top| {
            let body = self.world.bodies.get(top.body)?;
            let at = body.position().inverse_transform_point(foot);
            let [first, last] = [top.line.first()?.x, top.line.last()?.x];
            // Also with only the side of a foot on an edge.
            let wide = real(0.12 * figure.height);
            let under = [-wide, 0.0, wide].map(|by| at.x + by);
            let is_on = under.into_iter().any(|x| {
                (first..=last).contains(&x) && (at.y - height_at(&top.line, x)).abs() < STANDS
            });
            (is_on && body.is_kinematic()).then(|| body.linvel().x)
        });
        on.unwrap_or(0.0) * real(1.0 / STEPS)
    }

    /// Whether what someone stands on is pushed about now.
    pub(super) fn is_carried_along(&self, figure: &Figure) -> bool {
        self.carried_along(figure).abs() > 1e-5
    }

    fn stop_hauling(&mut self, figure: &mut Figure) {
        let hauled = figure.hauls.take();
        if let Some(body) = hauled.and_then(|h| self.world.bodies.get_mut(h.body)) {
            body.set_body_type(RigidBodyType::Fixed, true);
        }
    }

    /// Climbs a tree for one step: up until they sit in it, and down again when asked.
    fn climb(&mut self, figure: &mut Figure, mut using: Using, controls: Controls, acts: bool) {
        let dt = 1.0 / STEPS;
        let k = figure.scale();
        if controls.jump && controls.along >= 0.0 {
            // With a leap, the way they're told to go.
            self.climb_off(figure, using);
            figure.rising = LEAPS * k.sqrt();
            return;
        }
        if acts {
            using.speed = -using.speed;
        } else if controls.along < -0.3 {
            using.speed = 1.0;
        } else if controls.along > 0.3 || controls.crouch {
            using.speed = -1.0;
        }
        let up = using.speed > 0.0;
        let before = using.along;
        // Not before they've got hold of it, nor while they get up from where they sit.
        if figure.looks.rests() >= 0.9 && (up || using.sits == 0.0) {
            let high = f64::from(to_metres(using.role.to).y - to_metres(using.role.from).y);
            let high = (high - CLIMBS * figure.height).max(0.1);
            let by = CLIMBS_BY * k.sqrt() * dt / high;
            using.along = (using.along + if up { by } else { -by }).clamp(0.0, 1.0);
        }
        let sits = up && using.along >= 1.0;
        using.sits = (using.sits + if sits { dt } else { -dt } / SITS_DOWN).clamp(0.0, 1.0);
        if !up && using.along <= 0.0 {
            self.climb_off(figure, using);
            return;
        }
        let was = self.place(figure, using).0;
        figure.using = Some(using);
        let gone = f64::from(
            was.y
                - self
                    .place(
                        figure,
                        Using {
                            along: before,
                            ..using
                        },
                    )
                    .0
                    .y,
        );
        // What looks for them finds them up there.
        let middle = was + Vector::new(0.0, real(figure.height / 2.0));
        if let Some(body) = self.world.bodies.get_mut(figure.body) {
            body.set_next_kinematic_translation(middle);
        }
        let rest = self.rest(figure, using);
        figure.is_moving = false;
        figure.looks.advance(
            dt,
            Doing {
                gone: gone * 1.5 / figure.height,
                is_moving: gone != 0.0,
                is_grounded: true,
                looks_left: figure.looks_left,
                rest: Some(rest),
                ..Doing::default()
            },
        );
    }

    /// Lets go of a tree, wherever they are in it.
    fn climb_off(&mut self, figure: &mut Figure, using: Using) {
        let foot = self.place(figure, using).0;
        let middle = foot + Vector::new(0.0, real(figure.height / 2.0 + THIN * 2.0));
        if let Some(body) = self.world.bodies.get_mut(figure.body) {
            body.set_translation(middle, true);
        }
        figure.using = None;
        figure.apart = Vector::ZERO;
        figure.is_grounded = using.along < 0.02;
        figure.rising = 0.0;
    }

    /// Whether a figure that goes this far has come down on a bed or a sofa.
    fn is_on_springs(&self, figure: &Figure, moved: Vector) -> bool {
        let Some(foot) = self.foot(figure).map(|foot| foot + to_mm(moved)) else {
            return false;
        };
        self.uses.iter().any(|(id, body, role, bounds)| {
            if role.what != Use::Lie && !seats_two(role, figure.height / TALL) {
                return false;
            }
            let [a, b] = [role.from, role.to].map(|p| self.now(*id, *body, *bounds, p));
            let [a, b] = [to_mm(a), to_mm(b)];
            let (left, right) = (a.x.min(b.x), a.x.max(b.x));
            (foot.y - a.y).abs() < 80.0 && (left..right).contains(&foot.x)
        })
    }

    /// Half the size of what's used, metres.
    fn half(&self, using: Using) -> Vector {
        let b = using.bounds;
        Vector::new(real(b.width() / 2000.0), real(b.height() / 2000.0))
    }

    fn take_shape(&mut self, figure: &Figure, shape: SharedShape, at: Vector) {
        let Some(body) = self.world.bodies.get_mut(figure.body) else {
            return;
        };
        body.set_translation(at, true);
        let collider = body.colliders().first().copied();
        if let Some(c) = collider.and_then(|c| self.world.colliders.get_mut(c)) {
            c.set_shape(shape);
        }
    }

    /// Something that was driven is as it was before. In the air it falls.
    fn let_go(&mut self, using: &Using, is_grounded: bool) {
        if using.is_driven()
            && let Some(body) = self.world.bodies.get_mut(using.body)
        {
            let is_still = using.was == RigidBodyType::Fixed;
            body.set_body_type(
                if is_still && !is_grounded {
                    RigidBodyType::Dynamic
                } else {
                    using.was
                },
                true,
            );
        }
    }

    /// Whether loose things pass through a figure instead of being thrown off.
    pub(super) fn be_airy(&mut self, figure: &mut Figure, is_airy: bool) {
        figure.is_airy = is_airy;
        let body = self.world.bodies.get(figure.body);
        let collider = body.and_then(|b| b.colliders().first().copied());
        if let Some(c) = collider.and_then(|c| self.world.colliders.get_mut(c)) {
            c.set_collision_groups(if is_airy {
                InteractionGroups::none()
            } else {
                InteractionGroups::all()
            });
        }
    }

    /// Whether something loose is where a figure is.
    pub(super) fn is_among(&self, figure: &Figure, at: Vector) -> bool {
        let filter = QueryFilter::only_dynamic().exclude_rigid_body(figure.body);
        let pipeline = self.world.query_pipeline_with_filter(filter);
        let shape = figure.shape(1.0);
        let there = Pose::from_translation(at);
        pipeline.intersect_shape(there, &*shape).next().is_some()
    }

    pub(super) fn get_off(&mut self, figure: &mut Figure, using: Using) {
        if using.role.what == Use::Tree {
            self.climb_off(figure, using);
            return;
        }
        let was = self.foot(figure).map(to_metres);
        self.let_go(&using, figure.is_grounded);
        figure.using = None;
        figure.is_grounded = true;
        figure.rising = 0.0;
        if using.is_driven()
            && let Some(at) = self.world.bodies.get(figure.body).map(|b| b.translation())
        {
            let foot = at.y - self.half(using).y;
            let middle = foot + real(figure.height / 2.0 + THIN);
            let shape = person_shape(figure.height, false);
            self.take_shape(figure, shape, Vector::new(at.x, middle));
            self.be_airy(figure, true);
        }
        if let Some((was, is)) = was.zip(self.foot(figure).map(to_metres)) {
            figure.apart = was - is;
        }
    }

    /// Sits, lies or drives for one step.
    pub(super) fn stay_on(
        &mut self,
        figure: &mut Figure,
        mut using: Using,
        controls: Controls,
        gravity: f64,
        forces: &Forces,
    ) {
        let dt = 1.0 / STEPS;
        let mut gone = 0.0;
        // There's no jumping in a car: that button sounds the horn.
        if using.is_driven() && controls.jump && !figure.honked && figure.looks.rests() > 0.9 {
            let horn = match using.role.what {
                Use::Drive => Horn::Car,
                _ => Horn::Bicycle,
            };
            if using.stunt.is_none() && using.horns >= HORNS {
                (using.horns, using.stunt) = (0, Some(0.0));
            } else {
                using.horns += u32::from(using.stunt.is_none());
                figure.looks.honk(horn);
                self.calls = (self.calls.0 + 1, Call::Horn(horn));
            }
        }
        let long = match using.role.what {
            Use::Drive => SPINS.0,
            _ => WHEELIE.0 * WHEELIE.1,
        };
        using.stunt = using.stunt.map(|t| t + dt).filter(|t| *t < long);
        figure.honked = controls.jump;
        if using.is_driven() {
            let speed = match using.role.what {
                Use::Drive => DRIVES,
                _ => CYCLES,
            };
            let faster = if controls.run { RUNS } else { 1.0 };
            let wanted = controls.across.clamp(-1.0, 1.0) * speed * faster * forces.pace;
            // Not before they're on it.
            let wanted = if figure.looks.rests() < 0.9 {
                0.0
            } else {
                wanted
            };
            using.speed += (wanted - using.speed) * (1.0 - (-dt * GETS_GOING).exp());
            if wanted != 0.0 && using.speed * wanted > 0.0 {
                self.face(&using, wanted < 0.0);
            }
            if figure.is_grounded {
                figure.rising = 0.0;
            }
            figure.rising -= gravity.max(GRAVITY * 0.05) * dt;
            let by = Vector::new(real(using.speed * dt), real(figure.rising * dt));
            let half = self.half(using);
            let shape = SharedShape::cuboid(half.x * 0.94, half.y);
            let moved = self.slide(figure, &shape, by, WEIGHT * 4.0, Some(&using));
            if moved.x.abs() < by.x.abs() * 0.5 {
                using.speed *= 0.5;
            }
            gone = f64::from(moved.x).abs();
            self.roll(&using, f64::from(moved.x) * 1000.0);
            if let Some(at) = self.world.bodies.get(figure.body).map(|b| b.translation())
                && let Some(body) = self.world.bodies.get_mut(using.body)
            {
                body.set_next_kinematic_translation(at + moved);
            }
            if using.role.what == Use::Ride {
                let is_left = self.is_left(&using);
                let way = if is_left { -1.0 } else { 1.0 };
                let riding = Riding {
                    gone: f64::from(moved.x) * way,
                    is_pedalled: wanted * way > 0.0,
                    way,
                    is_on: figure.looks.rests() >= 0.9,
                    turns: wanted * way < 0.0,
                    wheelie: using.stunt.map(Wheelie::at),
                };
                self.ride(using.id, &riding);
            }
        }
        figure.using = Some(using);
        figure.is_moving = gone > dt * 0.05;
        let [from, to] = [using.role.from, using.role.to]
            .map(|p| self.now(using.id, using.body, using.bounds, p));
        if using.role.what == Use::Perch {
            if controls.across != 0.0 {
                figure.looks_left = controls.across < 0.0;
            }
        } else if using.role.what != Use::SitFront {
            figure.looks_left = to.x < from.x;
        }
        let rest = self.rest(figure, using);
        figure.looks.advance(
            dt,
            Doing {
                gone: gone / figure.height,
                is_grounded: true,
                looks_left: figure.looks_left,
                rest: Some(rest),
                ..Doing::default()
            },
        );
    }

    /// Whether what's driven looks to the left.
    fn is_left(&self, using: &Using) -> bool {
        let mover = self.movers.iter().find(|m| m.id == using.id);
        (using.role.to.x < using.role.from.x) != mover.is_some_and(|m| m.is_mirrored)
    }

    /// Turns what's driven round, to face the way it goes.
    fn face(&mut self, using: &Using, to_the_left: bool) {
        let is_drawn_left = using.role.to.x < using.role.from.x;
        if let Some(mover) = self.movers.iter_mut().find(|m| m.id == using.id) {
            mover.is_mirrored = is_drawn_left != to_the_left;
        }
    }

    /// Lets the wheels of what's driven go round by how far it went to the right, millimetres.
    fn roll(&mut self, using: &Using, gone: f64) {
        let is_drawn_left = using.role.to.x < using.role.from.x;
        if let Some(mover) = self.movers.iter_mut().find(|m| m.id == using.id) {
            let looks_left = is_drawn_left != mover.is_mirrored;
            mover.rolled += if looks_left { -gone } else { gone };
        }
    }

    /// How a figure shows off now, and with what.
    pub(super) fn stunt(&self, figure: &Figure) -> Option<(ObjectId, Stunt)> {
        let using = figure.using?;
        let t = using.stunt?;
        let (role, b) = (using.role, using.bounds);
        let at = |p: Pt| to_mm(self.now(using.id, using.body, b, p));
        let stunt = if role.what == Use::Drive {
            let turn = eased(t / SPINS.0) * SPINS.1 * 360.0;
            Stunt::Spin(at(b.center()).x, turn)
        } else {
            // Seen from ahead it isn't seen to be tipped.
            let facing = self.bicycle(using.id).map(Bicycle::facing);
            let up = Wheelie::at(t).up * WHEELIE.2 * facing.map_or(1.0, f64::abs);
            let wheel = b.width() * WHEEL;
            let axle = if role.to.x > role.from.x {
                b.min.x + wheel
            } else {
                b.max.x - wheel
            };
            let is_left = at(role.to).x < at(role.from).x;
            let turn = if is_left { up } else { -up };
            Stunt::Wheelie(at(pt(axle, b.max.y - wheel)), turn)
        };
        Some((using.id, stunt))
    }

    /// The feet of someone on a thing, and their hips, metres.
    fn place(&self, figure: &Figure, using: Using) -> (Vector, Vector) {
        if using.role.what == Use::Tree {
            let [from, to] = [using.role.from, using.role.to].map(to_metres);
            // Where they sit, but for a tree that's lower than they are.
            let hip = real(CLIMBS * figure.height);
            let high = (to.y - from.y - hip).max(0.0) * real(using.along);
            let way = if figure.looks_left { 1.0 } else { -1.0 };
            let off = way * HOLDS_ON * figure.height * (1.0 - eased(using.sits));
            let foot = from + Vector::new(real(off), high);
            return (foot, foot + Vector::new(0.0, hip));
        }
        let at = |p: Pt| self.now(using.id, using.body, using.bounds, p);
        let line = at(using.role.from.lerp(using.role.to, using.along));
        let height = real(figure.height);
        let b = using.bounds;
        let floor = at(pt(b.center().x, b.max.y)).y;
        let to = at(using.role.to);
        let way = if to.x < line.x { -1.0 } else { 1.0 };
        let hip = match using.role.what {
            Use::Drive => line - Vector::new(0.0, real(BELOW_WINDOW) * height),
            Use::Lie => line + Vector::new(way * 0.42 * height, 0.05 * height),
            _ => line + Vector::new(0.0, 0.045 * height),
        };
        (Vector::new(hip.x, floor), hip)
    }

    pub(super) fn rest(&self, figure: &Figure, using: Using) -> Rest {
        let (foot, hip) = self.place(figure, using);
        let role = using.role;
        let bar = self.now(using.id, using.body, using.bounds, role.to);
        // As large as this bicycle is, of the catalog's.
        let k = role.from.dist(role.to) / 10.0 / TO_BAR.len();
        let height = figure.height * 100.0;
        // Where it is now, up a slope too.
        let bar = pt(
            f64::from((bar.x - hip.x).abs()) / figure.height,
            f64::from(bar.y - hip.y) / figure.height,
        );
        let bicycle = self.bicycle(using.id);
        let reaches = bicycle.map_or([0.0; 2], Bicycle::reaches);
        let far = TO_BAR.len() * k / height;
        let (mut turn, mut bars) = (
            bicycle.map_or(0.0, Bicycle::pedals),
            reaches.map(|by| bar + pt(by * far, 0.0)),
        );
        if figure.looks.is_mirrored() {
            // What's their right one is at their left then.
            turn = (turn + 0.5).rem_euclid(1.0);
            bars.reverse();
        }
        Rest {
            how: match role.what {
                Use::SitFront => How::SitsFront,
                Use::Lie => How::Lies,
                Use::Drive => How::Drives,
                Use::Ride => How::Rides,
                Use::Tree => How::Climbs,
                _ => How::Sits,
            },
            up: f64::from(hip.y - foot.y) / figure.height,
            pedals: TO_PEDALS * (k / height) - pt(0.0, 0.045),
            crank: CRANK * k / height,
            turn,
            bars,
            sits: eased(using.sits),
        }
    }

    /// How far aside and nearer who's on a bicycle is as it turns round about its middle than
    /// they'd be if it only looked to the other side, millimetres.
    pub(super) fn swung(&self, figure: &Figure) -> [f64; 2] {
        let swung = || {
            let using = figure.using?;
            let bicycle = self.bicycle(using.id)?;
            let model = self.before.get(using.id)?.shape.model()?;
            let now = |p| to_mm(self.now(using.id, using.body, using.bounds, p)).x;
            let role = using.role;
            let way = (now(role.to) - now(role.from)).signum();
            // From its middle to where they are along it, as it looks to the right.
            let off =
                way * (now(role.from.lerp(role.to, using.along)) - now(using.bounds.center()));
            let right = riding::right(model.heading());
            let (sin, cos) = right.to_radians().sin_cos();
            let (near, aside) = riding::headed(right, bicycle.facing())
                .to_radians()
                .sin_cos();
            // Seen from ahead there's no telling.
            let along = off / cos.max(0.2);
            Some([along * aside - way * off, along * (near - sin)])
        };
        swung().unwrap_or_default()
    }

    /// Where a figure's feet are, millimetres.
    pub(super) fn foot(&self, figure: &Figure) -> Option<Pt> {
        if let Some(using) = figure.using {
            return Some(to_mm(self.place(figure, using).0));
        }
        let at = to_mm(self.world.bodies.get(figure.body)?.translation());
        Some(pt(at.x, at.y + figure.below()))
    }

    /// The figure as it moves.
    pub(super) fn drawn(&self, figure: &Figure) -> Option<Shape> {
        let place = self.placed(figure)?;
        let mut lines = match &figure.above {
            Some(above) => {
                let [lines, _] = above.seen(&figure.looks.build);
                lines
            }
            None => figure.looks.lines(),
        };
        if let Some(window) = self.window(figure) {
            lines = above(lines, window);
        }
        lines = Self::bursting(figure, &lines, figure.above.is_some()).unwrap_or(lines);
        for p in lines.iter_mut().flatten() {
            *p = place(*p);
        }
        Some(Shape::Figure { lines })
    }

    /// How high the lower edge of the window is that who drives is seen in, in parts of their
    /// height.
    pub(super) fn window(&self, figure: &Figure) -> Option<f64> {
        let using = figure.using.filter(|u| u.role.what == Use::Drive)?;
        let up = self.rest(figure, using).up + BELOW_WINDOW;
        (figure.looks.rests() > 0.6).then_some(up)
    }

    /// The lines of who's full of air, or burst.
    pub(super) fn bursting(
        figure: &Figure,
        lines: &[Vec<Pt>],
        is_above: bool,
    ) -> Option<Vec<Vec<Pt>>> {
        let t = figure.leaving.unwrap_or(0.0);
        let air = figure.air.max(eased(t / SWELLS));
        if air <= 0.0 {
            return None;
        }
        let lines = blown(lines.to_vec(), air, figure.here, is_above);
        Some(if t > SWELLS {
            burst(&lines, t - SWELLS, is_above)
        } else {
            lines
        })
    }

    /// What a figure hides, in pieces without hollows. Nothing if they're seen in a window,
    /// or burst.
    pub(super) fn hides(&self, figure: &Figure) -> Option<Vec<Vec<Pt>>> {
        let is_behind_window = figure.using.is_some_and(|u| u.role.what == Use::Drive);
        if is_behind_window || figure.leaving.is_some() {
            return None;
        }
        if figure.air > 0.0 {
            let place = self.placed(figure)?;
            let pieces = match &figure.above {
                Some(above) => above.seen(&figure.looks.build)[1].clone(),
                None => figure.looks.pieces(),
            };
            let mut pieces = swollen(&pieces, figure.air, figure.here, figure.above.is_some());
            pieces.iter_mut().flatten().for_each(|p| *p = place(*p));
            return Some(pieces.iter().map(|piece| hull(piece)).collect());
        }
        let place = self.placed(figure)?;
        let pieces = match &figure.above {
            Some(above) => {
                let [_, pieces] = above.seen(&figure.looks.build);
                pieces
            }
            None => figure.looks.pieces(),
        };
        let pieces = pieces.iter().map(|piece| {
            // The other way round now, as up is down.
            hull(&piece.iter().map(|p| place(*p)).collect::<Vec<_>>())
        });
        Some(pieces.collect())
    }

    /// From parts of their height to where that is in the drawing.
    pub(super) fn placed(&self, figure: &Figure) -> Option<impl Fn(Pt) -> Pt + use<>> {
        let part = figure.looks.rests();
        let left = if figure.using.is_some() {
            1.0 - part
        } else {
            part
        };
        let sinks = figure.sinks() * (1.0 - part);
        let foot = self.foot(figure)? + to_mm(figure.apart * real(left)) + pt(0.0, sinks);
        // On the saddle as the bicycle turns round.
        let foot = foot + pt(self.swung(figure)[0], 0.0);
        let size = figure.height * 1000.0;
        let stunt = self.stunt(figure).map(|(_, stunt)| stunt);
        Some(move |p: Pt| {
            let to = pt(foot.x + p.x * size, foot.y - p.y * size);
            stunt.map_or(to, |s| s.at(to))
        })
    }

    /// What a figure passes through: what's in the background, what it's on, and tops it's
    /// under or on its way up past.
    fn passed(&self, figure: &Figure, on: Option<&Using>) -> Vec<ColliderHandle> {
        let mut passed = Vec::new();
        let bodies = &self.world.bodies;
        if let Some(body) = on.and_then(|u| bodies.get(u.body)) {
            passed.extend(body.colliders());
        }
        let Some(foot) = self.foot(figure).map(to_metres) else {
            return passed;
        };
        // Who's higher than the room, or above the ceiling already, isn't held by it.
        let top = foot.y + real(2.0 * figure.below() / 1000.0);
        passed.extend(self.ceiling.and_then(|(ceiling, y)| {
            let y = real(-y / 1000.0 + PAST);
            (real(figure.height) > y || top > y).then_some(ceiling)
        }));
        // People and animals walk through each other.
        let who = self.figures.iter().flatten().map(|f| f.body);
        for body in who.chain(self.animals.iter().map(|a| a.body)) {
            if let Some(body) = bodies.get(body) {
                passed.extend(body.colliders());
            }
        }
        // What they dropped through.
        passed.extend(figure.through);
        // What's loose is only in the way of who's in a hurry, or drives. Who comes from above
        // stands on it. Seen from above there's no height to come from, and they go past.
        if !figure.is_running && on.is_none() {
            let loose = self.movers.iter().filter(|m| {
                matches!(m.motion, Motion::Loose | Motion::Propeller) && !self.is_animal(m.body)
            });
            for c in loose
                .filter_map(|m| bodies.get(m.body))
                .flat_map(|b| b.colliders())
            {
                let top = self
                    .world
                    .colliders
                    .get(*c)
                    .map(|c| c.compute_aabb().maxs.y);
                let is_under = top.is_some_and(|top| foot.y < top - real(ON_TOP));
                if self.is_plan || figure.rising > 0.0 || is_under {
                    passed.push(*c);
                }
            }
        }
        // Nor is what anyone holds in the way.
        let others = self.figures.iter().flatten();
        for held in others.chain([figure]).filter_map(|f| f.carries) {
            if let Some(body) = bodies.get(held.body()) {
                passed.extend(body.colliders());
            }
        }
        for top in &self.tops {
            let Some(body) = bodies.get(top.body) else {
                continue;
            };
            let at = body.position().inverse_transform_point(foot);
            let up = height_at(&top.line, at.x);
            if figure.rising > 0.0 || at.y < up - real(ON_TOP) {
                passed.push(top.collider);
            }
        }
        passed
    }

    /// Moves a figure by as much of `by` as it can go, with what it's in or on, and pushes
    /// what's in its way.
    fn slide(
        &mut self,
        figure: &mut Figure,
        shape: &SharedShape,
        by: Vector,
        mass: f64,
        on: Option<&Using>,
    ) -> Vector {
        let Some(at) = self.world.bodies.get(figure.body).map(|b| *b.position()) else {
            return Vector::ZERO;
        };
        // The controller can't move by nothing: it would throw them up instead.
        if by.length() < 1e-7 {
            return Vector::ZERO;
        }
        let dt = real(1.0 / STEPS);
        let k = figure.height / TALL;
        // What's pushed about carries who's on it better with the usual slopes.
        let (climbs, slides) = if self.is_carried_along(figure) {
            let usual = KinematicCharacterController::default();
            (usual.max_slope_climb_angle, usual.min_slope_slide_angle)
        } else {
            (CLIMBED.to_radians(), SLIDES_FROM.to_radians())
        };
        let steps = (STEP * k).max(STEP.min(figure.height * 0.3));
        let walker = KinematicCharacterController {
            autostep: (!self.is_plan).then(|| CharacterAutostep {
                // Children climb stairs too.
                max_height: CharacterLength::Absolute(real(steps)),
                min_width: CharacterLength::Absolute(real(0.1)),
                include_dynamic_bodies: true,
            }),
            snap_to_ground: (!self.is_plan && figure.rising <= 0.0)
                .then(|| CharacterLength::Absolute(real(steps))),
            max_slope_climb_angle: climbs,
            min_slope_slide_angle: slides,
            offset: CharacterLength::Absolute(real(OFF * figure.height)),
            ..KinematicCharacterController::default()
        };
        let passed = self.passed(figure, on);
        let is_met = |handle: ColliderHandle, c: &Collider| {
            c.user_data != BEHIND && !passed.contains(&handle)
        };
        let filter = QueryFilter::default()
            .exclude_rigid_body(figure.body)
            .predicate(&is_met);
        figure.is_pushing = false;
        let mut met = Vec::new();
        let moved = {
            let pipeline = self.world.query_pipeline_with_filter(filter);
            let mut moved = walker.move_shape(dt, &pipeline, &**shape, &at, by, |c| met.push(c));
            let is_stopped = moved.translation.x.abs() < by.x.abs() * 0.3;
            if is_stopped
                && moved.grounded
                && !self.is_plan
                && on.is_none()
                && let Some(up) = step_up(&pipeline, &**shape, &at, by.x, real(steps))
            {
                moved.translation = up;
            }
            moved
        };
        // Something that reaches up to their hands is pushed with them.
        figure.is_pushing = met.iter().any(|m| {
            let Some(c) = self.world.colliders.get(m.handle) else {
                return false;
            };
            let body = c.parent().and_then(|b| self.world.bodies.get(b));
            let high = f64::from(c.compute_aabb().maxs.y - at.translation.y);
            body.is_some_and(|b| b.is_dynamic()) && high > -0.1 * figure.height && by.x != 0.0
        });
        self.kick(figure, &met, by);
        let world = &mut self.world;
        let mut pipeline = world.broad_phase.as_query_pipeline_mut(
            world.narrow_phase.query_dispatcher(),
            &mut world.bodies,
            &mut world.colliders,
            filter,
        );
        let mass = real(mass * k * k * k);
        walker.solve_character_collision_impulses(dt, &mut pipeline, &**shape, mass, &met);
        figure.is_grounded = moved.grounded || self.is_plan;
        // The head hit something.
        if figure.rising > 0.0 && moved.translation.y < by.y * 0.5 {
            figure.rising = 0.0;
        }
        if let Some(body) = self.world.bodies.get_mut(figure.body) {
            body.set_next_kinematic_translation(at.translation + moved.translation);
        }
        moved.translation
    }

    /// Kicks something small that a running figure met.
    fn kick(&mut self, figure: &mut Figure, met: &[CharacterCollision], by: Vector) {
        if !figure.is_running || !figure.is_grounded || by.x == 0.0 {
            return;
        }
        let bodies = met
            .iter()
            .filter_map(|m| self.world.colliders.get(m.handle)?.parent());
        let is_small = |m: &&Mover| m.motion == Motion::Loose && m.size.max_element() <= KICKED;
        let small: Vec<_> = self
            .movers
            .iter()
            .filter(is_small)
            .map(|m| m.body)
            .collect();
        let is_free = |b: &RigidBodyHandle| {
            let body = self.world.bodies.get(*b);
            small.contains(b) && body.is_some_and(|b| b.is_dynamic())
        };
        let Some(met) = bodies.into_iter().find(is_free) else {
            return;
        };
        if figure.looks.kick()
            && let Some(body) = self.world.bodies.get_mut(met)
        {
            let way = f64::from(by.x.signum());
            let k = figure.scale().sqrt();
            body.set_linvel(Vector::new(real(way * KICK.0 * k), real(KICK.1 * k)), true);
            body.set_angvel(real(-way * 8.0), true);
        }
    }

    pub(super) fn walk(
        &mut self,
        figure: &mut Figure,
        controls: Controls,
        gravity: f64,
        forces: &Forces,
    ) {
        let Some(at) = self.world.bodies.get(figure.body).map(|b| b.translation()) else {
            return;
        };
        let dt = 1.0 / STEPS;
        let ahead = Vector::new(real(controls.across * 0.1), 0.0);
        let is_among = self.is_among(figure, at) || self.is_among(figure, at + ahead);
        let goes_through = !controls.run && !self.is_plan && controls.across != 0.0;
        if is_among && goes_through && !figure.is_airy {
            self.be_airy(figure, true);
        } else if figure.is_airy && !is_among {
            self.be_airy(figure, false);
        }
        if !self.is_plan {
            self.drop_through(figure, controls.crouch);
        }
        // A child walks slower than a grown person, and jumps less high.
        let k = figure.height / TALL;
        if figure.is_crouched != controls.crouch && !self.is_plan {
            let by = figure.height * (1.0 - CROUCHED) / 2.0;
            let to = at + Vector::new(0.0, real(if controls.crouch { -by } else { by }));
            if controls.crouch || self.has_room(figure, to) {
                figure.is_crouched = controls.crouch;
                let shape = person_shape(figure.height, controls.crouch);
                self.take_shape(figure, shape, to);
            }
        }
        let mut speed = WALKS * k.sqrt() * forces.pace;
        if controls.run && !figure.is_crouched {
            speed *= RUNS;
        }
        if figure.is_crouched {
            speed *= 0.5;
        }
        if let Some(hauled) = figure.hauls.filter(|h| h.is_held) {
            speed *= if hauled.rolls { ROLLS } else { DRAGS };
        }
        figure.is_running = controls.run && !figure.is_crouched;
        let mut across = controls.across.clamp(-1.0, 1.0) * speed;
        if let Some(spot) = figure.spot {
            // To where they're needed, and no farther.
            across = ((spot.x - f64::from(at.x)) / 0.12).clamp(-1.0, 1.0) * speed;
        }
        if let Some(hauled) = figure.hauls.as_mut().filter(|h| !h.is_held) {
            hauled.goes += dt;
            let off = hauled.x - f64::from(at.x);
            hauled.is_held = off.abs() < 0.03 || hauled.goes > REACHES_SIDE;
            across = (off / 0.12).clamp(-1.0, 1.0) * speed;
        }
        let mut wanted = Vector::new(real(across * dt), 0.0);
        if self.is_plan {
            wanted.y = real(-controls.along.clamp(-1.0, 1.0) * speed * dt);
        } else {
            if figure.is_grounded {
                let bounce = std::mem::take(&mut figure.bounce);
                figure.rising = if controls.jump {
                    let more = (bounce / BOUNCED.0 * BOUNCED.1).min(BOUNCED.2 * k.sqrt());
                    (2.0 * GRAVITY * JUMP * k).sqrt().max(more)
                } else {
                    bounce
                };
            }
            figure.rising -= gravity.max(GRAVITY * 0.05) * dt;
            let floats = RISES * (figure.air - FLOATS) / (1.0 - FLOATS);
            if figure.is_filling && floats > 0.0 {
                // Up like a balloon, and gently down.
                figure.rising = floats;
            } else if figure.air > 0.0 {
                figure.rising = figure.rising.max(-1.2);
            }
            wanted.y = real(figure.rising * dt);
        }
        let along = if self.is_plan || figure.rising > 0.0 {
            0.0
        } else {
            self.carried_along(figure)
        };
        wanted.x += along;
        let shape = figure.shape(1.0);
        let fell = -figure.rising;
        let moved = self.slide(figure, &shape, wanted, WEIGHT, None);
        self.kick_away(figure);
        if figure.is_grounded
            && fell > BOUNCES
            && !self.is_plan
            && self.is_on_springs(figure, moved)
        {
            figure.bounce = fell * BOUNCED.0;
        }
        let held = figure.hauls.filter(|h| h.is_held);
        let mut backwards = false;
        if let Some(body) = held.and_then(|h| self.world.bodies.get_mut(h.body)) {
            let to = body.translation() + Vector::new(moved.x, 0.0);
            body.set_next_kinematic_translation(to);
            // They look at it, and walk backwards when they pull it.
            figure.looks_left = to.x < at.x;
            backwards = figure.looks_left == (moved.x > 0.0);
        }
        // Seen from above, they're always on the ground, and walk any way.
        let gone = if self.is_plan {
            f64::from(moved.length())
        } else {
            f64::from(moved.x - along).abs()
        };
        figure.is_moving = gone > speed * dt * 0.05;
        self.carry(figure, moved);
        if let Some(spot) = figure.spot {
            figure.looks_left = spot.looks_left;
        } else if across != 0.0 && held.is_none() {
            figure.looks_left = across < 0.0;
        }
        if let Some(above) = &mut figure.above {
            above.advance(dt, moved);
        }
        figure.looks.advance(
            dt,
            Doing {
                gone: if backwards { -gone } else { gone } / figure.height,
                // Full of air they hang there, facing us.
                is_moving: figure.is_moving && figure.air == 0.0,
                is_running: figure.is_running,
                is_crouched: figure.is_crouched,
                is_grounded: figure.is_grounded || figure.air > 0.0,
                looks_left: figure.looks_left,
                rising: figure.rising,
                rest: None,
                is_carrying: figure.carries.is_some_and(|c| c.is_taken()),
                is_pushing: held.is_some() || figure.is_pushing && across != 0.0,
            },
        );
    }

    /// Has who presses down twice on a slope or a stair fall through it.
    fn drop_through(&mut self, figure: &mut Figure, is_down: bool) {
        figure.since_crouch += 1.0 / STEPS;
        let pressed = is_down && !std::mem::replace(&mut figure.was_crouching, is_down);
        figure.was_crouching = is_down;
        if let Some(through) = figure.through
            && !self.is_in(figure, through)
        {
            figure.through = None;
        }
        if !pressed {
            return;
        }
        if figure.since_crouch < DOUBLE
            && figure.is_grounded
            && let Some(under) = self.under(figure)
        {
            figure.through = Some(under);
            figure.is_grounded = false;
        }
        figure.since_crouch = 0.0;
    }

    /// What someone stands on, if it's something drawn and not the floor.
    fn under(&self, figure: &Figure) -> Option<ColliderHandle> {
        let foot = self.foot(figure).map(to_metres)?;
        let from = Vector::new(foot.x, foot.y + real(0.3 * figure.height));
        let ray = Ray::new(from, Vector::new(0.0, -1.0));
        let passed = self.passed(figure, None);
        let is_met = |handle: ColliderHandle, c: &Collider| {
            // A top's only met here: it holds nobody by being in the way.
            let is_top = self.tops.iter().any(|t| t.collider == handle);
            (is_top || c.user_data != BEHIND && !c.collision_groups().memberships.is_empty())
                && !passed.contains(&handle)
        };
        let filter = QueryFilter::default()
            .exclude_rigid_body(figure.body)
            .predicate(&is_met);
        let pipeline = self.world.query_pipeline_with_filter(filter);
        let far = real(0.45 * figure.height);
        let (met, _) = pipeline.cast_ray(&ray, far, true)?;
        let shape = self.world.colliders.get(met)?.shape();
        shape.as_halfspace().is_none().then_some(met)
    }

    /// Whether someone's body still touches what they dropped through: until it's clear of them
    /// it doesn't hold them.
    fn is_in(&self, figure: &Figure, collider: ColliderHandle) -> bool {
        let Some(body) = self.world.bodies.get(figure.body) else {
            return false;
        };
        let Some(collider) = self.world.colliders.get(collider) else {
            return false;
        };
        let shape = figure.shape(1.0);
        let apart = distance(
            body.position(),
            &*shape,
            collider.position(),
            collider.shape(),
        );
        apart.is_ok_and(|apart| apart.distance < real(0.05))
    }

    /// Whether someone crouching could stand up there.
    fn has_room(&self, figure: &Figure, middle: Vector) -> bool {
        let passed = self.passed(figure, None);
        let is_met = |handle: ColliderHandle, c: &Collider| {
            c.user_data != BEHIND && !passed.contains(&handle)
        };
        let filter = QueryFilter::default()
            .exclude_rigid_body(figure.body)
            .predicate(&is_met);
        let pipeline = self.world.query_pipeline_with_filter(filter);
        // Slightly smaller, as they touch the ground.
        let shape = person_shape(figure.height * 0.95, false);
        let there = Pose::from_translation(middle);
        pipeline.intersect_shape(there, &*shape).next().is_none()
    }
}

/// The middle of someone, in parts of their height.
pub(super) const MIDDLE: Pt = pt(0.0, 0.52);
/// How large someone is seen from above: to the farthest of it, metres, and what's in the way
/// of others, in parts of their height.
const ABOVE: f64 = 0.34;
const ROUND: f64 = 0.14;

/// Whether it's someone who can be walked about, in a drawing seen from above or not.
pub fn can_walk(o: &Object, is_plan: bool) -> bool {
    let is_person = match o.shape.person() {
        Some((symbol, _)) => symbol == Symbol::Person,
        None => is_plan && o.traits.role.is_some_and(|r| r.what == Use::Walk),
    };
    !o.traits.locked && is_person
}

/// Someone who sits there from the start, and what they go by.
pub(super) fn is_there_already(figure: Figure, seen_as: ObjectId) -> Figure {
    let mut figure = Figure {
        seen_as,
        is_new: false,
        ..figure
    };
    figure.looks = figure.looks.of(seen_as.0);
    figure.looks.stop_waving();
    figure
}

/// Where one sits on the chair of an older drawing, that's only lines, from its back to its
/// front.
fn seat(chair: &Shape, is_mirrored: bool) -> Option<Role> {
    let [w, _, h] = Kind::Chair.size();
    let chair_role = Model::new(Kind::Chair, View::Front, Pt::default(), 0).role()?;
    let b = chair.bounds();
    let side = if is_mirrored { -1.0 } else { 1.0 };
    let at = |p: Pt| {
        pt(
            b.center().x + side * p.x / w * b.width(),
            b.max.y + p.y / h * b.height(),
        )
    };
    Some(Role {
        what: Use::Sit,
        from: at(chair_role.from),
        to: at(chair_role.to),
    })
}

/// Up onto what stopped them, if it's no higher than a step and there's room on it: the
/// controller's own way up has small people stand at a stair's foot.
fn step_up(
    around: &QueryPipeline<'_>,
    shape: &dyn rapier2d::parry::shape::Shape,
    at: &Pose,
    across: f32,
    high: f32,
) -> Option<Vector> {
    let gap = 0.01;
    let half = shape.compute_local_aabb().half_extents().x;
    let to = |by: Vector| Pose::from_translation(by) * *at;
    // So far onto it that they don't slide off its edge again.
    let on = across.signum() * half * 0.6;
    let lifted = [Vector::new(0.0, high), Vector::new(on, high)];
    if lifted
        .iter()
        .any(|by| around.intersect_shape(to(*by), shape).next().is_some())
    {
        return None;
    }
    let down = ShapeCastOptions {
        target_distance: gap,
        stop_at_penetration: false,
        max_time_of_impact: high,
        compute_impact_geometry_on_penetration: true,
    };
    let (_, hit) = around.cast_shape(&to(lifted[1]), Vector::new(0.0, -1.0), shape, down)?;
    let up = high - hit.time_of_impact;
    // Not up a slope that's too steep to stand on.
    (up > gap && hit.normal1.y > CLIMBED.to_radians().cos()).then(|| Vector::new(on, up))
}

fn person_shape(height: f64, is_crouched: bool) -> SharedShape {
    let height = if is_crouched {
        height * CROUCHED
    } else {
        height
    };
    let radius = (height * 0.12).min(0.25);
    SharedShape::capsule_y(real(height / 2.0 - radius), real(radius))
}

/// The height of a line from left to right at `x`; beyond its ends, that of the end.
fn height_at(line: &[Vector], x: f32) -> f32 {
    let i = line.partition_point(|p| p.x <= x);
    match (i.checked_sub(1).and_then(|i| line.get(i)), line.get(i)) {
        (Some(a), Some(b)) => a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x),
        (Some(p), None) | (None, Some(p)) => p.y,
        (None, None) => f32::MIN,
    }
}

/// What someone made of these pieces hides once they're filled with so much air. Not their lines:
/// those needn't be closed.
pub(super) fn swollen(pieces: &[Vec<Pt>], air: f64, seconds: f64, is_above: bool) -> Vec<Vec<Pt>> {
    let closed = |piece: &Vec<Pt>| piece.iter().chain(piece.first()).copied().collect();
    let pieces = blown(pieces.iter().map(closed).collect(), air, seconds, is_above);
    pieces.iter().map(|piece| hull(piece)).collect()
}

/// The parts of lines above a height.
pub(super) fn above(lines: Vec<Vec<Pt>>, height: f64) -> Vec<Vec<Pt>> {
    let mut parts = Vec::new();
    for line in lines {
        let mut part: Vec<Pt> = Vec::new();
        for w in line.windows(2) {
            let [a, b] = [w[0], w[1]];
            let (is_in, stays) = (a.y >= height, b.y >= height);
            let edge = || a.lerp(b, (height - a.y) / (b.y - a.y));
            if is_in && part.is_empty() {
                part.push(a);
            }
            match (is_in, stays) {
                (true, true) => part.push(b),
                (true, false) => {
                    part.push(edge());
                    parts.push(std::mem::take(&mut part));
                }
                (false, true) => part.extend([edge(), b]),
                (false, false) => {}
            }
        }
        if part.len() > 1 {
            parts.push(part);
        }
    }
    parts
}

/// How large someone is who's as full of air as they get, in parts of their height.
const BALLOON: f64 = 0.4;
const BALLOON_ABOVE: f64 = 0.3;
/// The longest straight piece of someone who's blown up, so that they get round.
const PIECE: f64 = 0.03;

/// Someone filled with so much air, from 0 to 1: rounder and rounder, until they're a ball.
fn blown(lines: Vec<Vec<Pt>>, air: f64, seconds: f64, is_above: bool) -> Vec<Vec<Pt>> {
    // More and more unsteady.
    let shakes = 0.014 * air.powi(3) * (seconds * 75.0).sin();
    // Quite round a while before they burst.
    let round = eased(air * 1.12);
    let full = if is_above { BALLOON_ABOVE } else { BALLOON };
    if round >= 1.0 {
        let sides = 72;
        let corner = |i: i32| {
            let (sin, cos) = (f64::from(i) / f64::from(sides) * std::f64::consts::TAU).sin_cos();
            MIDDLE + pt(cos, sin) * full + pt(shakes, 0.0)
        };
        return vec![(0..=sides).map(corner).collect()];
    }
    let place = |p: Pt| {
        // The middle grows first, as a belly does.
        let out = p - MIDDLE;
        let belly = 1.0 - (out.y / 0.6).powi(2).min(1.0);
        let fat = pt(out.x * (1.0 + 1.6 * round * belly), out.y);
        let far = fat.len().max(1e-6);
        MIDDLE + fat * mix(1.0, full / far, round) + pt(shakes, 0.0)
    };
    let mut blown = Vec::with_capacity(lines.len());
    for line in &lines {
        let mut points = Vec::with_capacity(line.len());
        for w in line.windows(2) {
            let n = (w[0].dist(w[1]) / PIECE).ceil().max(1.0) as u32;
            points.extend((0..n).map(|i| place(w[0].lerp(w[1], f64::from(i) / f64::from(n)))));
        }
        points.extend(line.last().map(|p| place(*p)));
        blown.push(points);
    }
    blown
}

/// Someone so many seconds after they burst: in pieces that fly off.
pub(super) fn burst(lines: &[Vec<Pt>], since: f64, is_above: bool) -> Vec<Vec<Pt>> {
    let slows = 1.0 - (-since * 4.0).exp();
    let small = 1.0 - 0.5 * eased(since / 0.8);
    // A few of the short pieces a ball is made of hold together.
    let pieces = lines.iter().flat_map(|l| l.chunks(5));
    let pieces = pieces.filter(|l| l.len() > 1).enumerate();
    pieces
        .map(|(i, w)| {
            let random = |k: u64| hash(i as u64 ^ k << 32);
            let at = w[0].lerp(w[w.len() - 1], 0.5);
            let out = at - MIDDLE;
            let away = out * (1.0 / out.len().max(0.05)) * mix(0.15, 0.5, random(1)) * slows;
            let falls = if is_above { 0.0 } else { -0.55 };
            let falls = pt(0.0, falls * since * since);
            let turn = (random(2) - 0.5) * 900.0 * since;
            let moved = |p: &Pt| (at + (*p - at) * small).turned(turn, at) + away + falls;
            w.iter().map(moved).collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::THINGS;
    use crate::furniture::Ridden;
    use crate::geom::segment_distance;
    use crate::outline::is_in;
    use crate::play::tests::{drawn_box, scene};

    const STYLE: Style = Style {
        color: crate::drawing::Rgb::WHITE,
        width: 5.0,
        dash: crate::dash::Dash::Solid,
        heads: crate::heads::Heads::None,
    };
    const NONE: Controls = Controls {
        across: 0.0,
        along: 0.0,
        run: false,
        jump: false,
        crouch: false,
        act: false,
    };
    const ACT: Controls = Controls { act: true, ..NONE };
    const PULL: Controls = Controls { act: true, ..RIGHT };
    const LEFT: Controls = Controls {
        across: -1.0,
        ..NONE
    };
    const RIGHT: Controls = Controls {
        across: 1.0,
        ..NONE
    };

    /// Someone at 0, and a thing with its middle at `x`.
    fn beside(word: &str, x: f64) -> (Play, ObjectId) {
        let mut d = Drawing::default();
        let thing = |word: &str| THINGS.iter().find(|t| t.words.contains(&word)).unwrap();
        let mut add = |word: &str, x: f64| {
            // A box is drawn, not taken from the catalog.
            let (shape, traits) = if word == "box" {
                drawn_box(x)
            } else {
                thing(word).placed(pt(x, 0.0), None).remove(0)
            };
            d.add_with(STYLE, shape, traits)
        };
        let id = add(word, x);
        let person = add("person", 0.0);
        let mut play = Play::new(&d, false, Some(person));
        play.step([NONE; 2], &Forces::default());
        (play, id)
    }

    fn run(play: &mut Play, seconds: f64, first: Controls) {
        for _ in 0..(seconds * STEPS) as u32 {
            play.step([first, NONE], &Forces::default());
        }
    }

    fn foot(play: &Play) -> Pt {
        play.foot(play.figures[0].as_ref().unwrap()).unwrap()
    }

    #[test]
    fn someone_climbs_a_tree_sits_in_it_and_leaps_off() {
        let (mut play, tree) = beside("tree", 200.0);
        run(&mut play, 0.1, ACT);
        run(&mut play, 4.0, NONE);
        let f = play.figures[0].as_ref().unwrap();
        assert_eq!(f.climbs(), Some(tree));
        assert_eq!(f.using.unwrap().sits, 1.0);
        let high = foot(&play);
        assert!((-2500.0..-1200.0).contains(&high.y), "{high:?}");
        assert!(play.figure_at(0).unwrap().y < high.y);
        // Down again by the same button.
        run(&mut play, 0.1, ACT);
        run(&mut play, 4.0, NONE);
        assert!(play.figures[0].as_ref().unwrap().using.is_none());
        assert!(foot(&play).y.abs() < 40.0);
        run(&mut play, 0.1, ACT);
        run(&mut play, 1.5, NONE);
        let leap = Controls {
            jump: true,
            ..RIGHT
        };
        let before = foot(&play);
        run(&mut play, 0.1, leap);
        assert!(play.figures[0].as_ref().unwrap().using.is_none());
        run(&mut play, 2.0, RIGHT);
        assert!(foot(&play).y.abs() < 40.0 && foot(&play).x > before.x + 1000.0);
    }

    #[test]
    fn a_sofa_seats_two_and_a_chair_that_faces_the_viewer_one() {
        let seats = |kind, yaw| {
            let model = Model::new(kind, View::Front, Pt::default(), 0).spun(yaw);
            let role = model.role().unwrap();
            assert_eq!(role.what, Use::SitFront);
            seats_two(&role, 1.0)
        };
        assert!(seats(Kind::Sofa, 0.0));
        assert!(!seats(Kind::Chair, 90.0));
    }

    #[test]
    fn each_takes_a_seat_of_a_sofa_and_a_third_none() {
        let people = [
            ("sofa", 0.0),
            ("person", 300.0),
            ("person", 420.0),
            ("person", 500.0),
        ];
        let (mut play, ids) = scene(&people, None);
        run(&mut play, 0.2, NONE);
        let mut sit = Vec::new();
        for i in 0..3 {
            let Some(mut figure) = play.figures.get_mut(i).and_then(Option::take) else {
                continue;
            };
            figure.using = None;
            play.use_that(&mut figure, ids[0]);
            sit.push(figure.using.map(|u| u.along));
            play.figures[i] = Some(figure);
        }
        assert_eq!(sit[..2], [Some(0.75), Some(0.25)]);
        assert!(sit.get(2).is_none_or(Option::is_none), "{sit:?}");
    }

    #[test]
    fn a_bed_throws_up_who_jumps_on_it() {
        let (mut play, _) = beside("bed", 0.0);
        let jump = Controls { jump: true, ..NONE };
        let mut top = 0.0_f64;
        for _ in 0..360 {
            play.step([jump, NONE], &Forces::default());
            top = top.min(foot(&play).y);
        }
        // Higher than from the floor, and not endlessly.
        assert!((-2200.0..-1300.0).contains(&top), "{top}");
        run(&mut play, 4.0, NONE);
        assert!((foot(&play).y + 320.0).abs() < 60.0, "{:?}", foot(&play));
    }

    #[test]
    fn a_wall_on_castors_is_pushed_and_left_there() {
        let (mut play, wall) = beside("wall", 600.0);
        let x = |play: &Play| play.kept().get(wall).unwrap().shape.bounds().center().x;
        let was = x(&play);
        // A short press isn't enough.
        run(&mut play, 0.1, ACT);
        run(&mut play, 0.5, NONE);
        assert!((x(&play) - was).abs() < 1.0);
        run(&mut play, 1.0, ACT);
        run(&mut play, 3.0, PULL);
        let there = x(&play);
        assert!(there > was + 700.0, "{was} {there}");
        run(&mut play, 2.0, RIGHT);
        assert!((x(&play) - there).abs() < 20.0);
    }

    #[test]
    fn what_play_keeps_is_not_seen_from_anywhere() {
        let mut d = Drawing::default();
        let style = STYLE;
        for (kind, x) in [
            (Kind::Chair, 0.0),
            (Kind::Person, 900.0),
            (Kind::Ball, 2000.0),
        ] {
            let shape = Shape::Model(Model::new(kind, View::Front, pt(x, 0.0), 0));
            let traits = Traits::default().of(&shape);
            d.add_with(style, shape, traits);
        }
        let mut play = Play::new(&d, false, None);
        play.look_from(Some(crate::eye::Eye::flat(
            0.0,
            crate::eye::Held::default(),
        )));
        run(&mut play, 0.5, NONE);
        for (kept, was) in play.kept().objects().iter().zip(d.objects()) {
            let (kept, was) = (kept.shape.model().unwrap(), was.shape.model().unwrap());
            assert!(kept.is_eyed_as(was), "{:?}", was.kind());
        }
    }

    #[test]
    fn furniture_is_dragged_while_the_button_is_held_and_a_car_stays() {
        let mut far = Vec::new();
        for word in ["steps", "sofa", "chair", "bed", "fan", "car"] {
            let (mut play, id) = beside(word, 600.0);
            let x = |play: &Play| play.kept().get(id).unwrap().shape.bounds().center().x;
            let was = x(&play);
            run(&mut play, 0.6, ACT);
            run(&mut play, 2.0, PULL);
            let hauls = play.figures[0].as_ref().unwrap().hauls.is_some();
            assert_eq!(hauls, word != "car", "{word}");
            if !hauls {
                // It's driven instead.
                continue;
            }
            run(&mut play, 0.1, NONE);
            let f = play.figures[0].as_ref().unwrap();
            assert!(f.hauls.is_none() && f.using.is_none(), "{word}");
            far.push(x(&play) - was);
        }
        let rolls = far[0];
        assert!(rolls > 900.0, "{far:?}");
        let is_slower = |d: &f64| (300.0..rolls * 0.8).contains(d);
        // The sofa is on castors too.
        assert!(!is_slower(&far[1]), "{far:?}");
        assert!(far[2..].iter().all(is_slower), "{far:?}");
    }

    #[test]
    fn the_steps_are_walked_up_and_carry_who_stands_on_them() {
        let (play, id) = beside("steps", 1500.0);
        let foot_of = |play: &Play, i: usize| play.foot(play.figures[i].as_ref().unwrap()).unwrap();
        let stairs = play.before.get(id).unwrap().shape.model().unwrap().clone();
        let mut d = Drawing::default();
        let turned = stairs;
        let (from, to) = {
            let line = turned.stairs().unwrap();
            (line[0], *line.last().unwrap())
        };
        let shape = Shape::Model(turned);
        let traits = Traits::default().of(&shape);
        let steps = d.add_with(STYLE, shape, traits);
        let way = (to.x - from.x).signum();
        let thing = THINGS.iter().find(|t| t.words.contains(&"person")).unwrap();
        let (shape, traits) = thing.placed(pt(from.x - way * 500.0, 0.0), None).remove(0);
        let person = d.add_with(STYLE, shape, traits);
        let mut play = Play::new(&d, false, Some(person));
        let up = Controls {
            across: way,
            ..NONE
        };
        let mut highest = 0.0_f64;
        for _ in 0..200 {
            play.step([up, NONE], &Forces::default());
            highest = highest.min(foot_of(&play, 0).y);
            if foot_of(&play, 0).y < to.y + 30.0 {
                break;
            }
        }
        assert!((highest - to.y).abs() < 40.0, "{highest} {to:?}");
        run(&mut play, 0.5, NONE);
        let stood = foot_of(&play, 0);
        assert!((stood.y - to.y).abs() < 40.0, "{stood:?}");
        // Someone else pushes them.
        play.join(STYLE);
        let body = play.figures[1].as_ref().unwrap().body;
        let at = to_metres(pt(from.x - way * 350.0, 0.0)) + Vector::new(0.0, 0.95);
        play.world
            .bodies
            .get_mut(body)
            .unwrap()
            .set_translation(at, true);
        run(&mut play, 0.5, NONE);
        let x = |play: &Play| play.kept().get(steps).unwrap().shape.bounds().center().x;
        let was = x(&play);
        for t in 0..150 {
            let pushes = Controls {
                across: if t > 70 { way } else { 0.0 },
                ..ACT
            };
            play.step([NONE, pushes], &Forces::default());
        }
        let gone = x(&play) - was;
        assert!(gone * way > 400.0, "{gone}");
        let along = foot_of(&play, 0) - stood;
        assert!(
            (along.x - gone).abs() < 40.0 && along.y.abs() < 20.0,
            "{along:?} {gone}"
        );
    }

    #[test]
    fn only_one_player_pushes_a_wall() {
        let (mut play, _) = beside("wall", 450.0);
        play.join(STYLE);
        run(&mut play, 0.5, NONE);
        for _ in 0..60 {
            play.step([ACT; 2], &Forces::default());
        }
        let hauls = |f: &Option<Figure>| f.as_ref().is_some_and(|f| f.hauls.is_some());
        assert_eq!(play.figures.iter().filter(|f| hauls(f)).count(), 1);
    }

    #[test]
    fn who_sat_down_crouching_stands_up_again() {
        for word in ["chair", "bed"] {
            let (mut play, _) = beside(word, 0.0);
            let crouch = Controls {
                crouch: true,
                ..NONE
            };
            run(&mut play, 0.5, crouch);
            run(
                &mut play,
                0.1,
                Controls {
                    act: true,
                    ..crouch
                },
            );
            play.step([crouch, NONE], &Forces::default());
            assert!(play.figures[0].as_ref().unwrap().using.is_some(), "{word}");
            run(&mut play, 4.0, NONE);
            run(&mut play, 0.1, ACT);
            run(&mut play, 4.0, NONE);
            let f = play.figures[0].as_ref().unwrap();
            assert!(f.using.is_none(), "{word}");
            assert!(foot(&play).y.abs() < 40.0, "{word}: {:?}", foot(&play));
            let body = play.world.bodies.get(f.body).unwrap();
            let collider = play.world.colliders.get(body.colliders()[0]).unwrap();
            let high = f64::from(collider.compute_aabb().half_extents().y) * 2.0;
            assert!((high - f.height).abs() < 0.01, "{word}: {high}");
        }
    }

    #[test]
    fn who_runs_into_a_ball_kicks_it() {
        let (mut play, ball) = beside("ball", 1500.0);
        let runs = Controls { run: true, ..RIGHT };
        run(&mut play, 1.0, runs);
        let at = play.posed().get(ball).unwrap().shape.bounds().center();
        assert!(at.x > foot(&play).x + 200.0, "{at:?}");
    }

    #[test]
    fn who_is_full_of_air_is_round() {
        let (mut play, _) = beside("ball", 5000.0);
        let mut wide = Vec::new();
        for _ in 0..5 {
            play.fill(0, true);
            run(&mut play, 0.52, NONE);
            let f = play.figures[0].as_ref().unwrap();
            let shape = play.drawn(f).unwrap();
            let b = shape.bounds();
            let far = shape.lines().concat();
            let far = far.iter().map(|p| p.dist(b.center()));
            wide.push(far.clone().fold(f64::MAX, f64::min) / far.fold(0.0, f64::max));
        }
        assert!(wide.is_sorted(), "{wide:?}");
        assert!(wide[4] > 0.99);
    }

    #[test]
    fn who_only_walks_goes_through_what_is_loose() {
        for word in ["ball", "box"] {
            let (mut play, thing) = beside(word, 1500.0);
            let middle = |play: &Play| play.posed().get(thing).unwrap().shape.bounds().center();
            run(&mut play, 1.0, NONE);
            let was = middle(&play);
            run(&mut play, 4.0, RIGHT);
            assert!(foot(&play).x > 3000.0, "{word}: {:?}", foot(&play));
            assert!(foot(&play).y.abs() < 40.0, "{word}: {:?}", foot(&play));
            assert!(
                middle(&play).dist(was) < 30.0,
                "{word}: {was:?} {:?}",
                middle(&play)
            );
        }
    }

    #[test]
    fn everyone_passes_in_front_of_furniture_and_trees() {
        for word in [
            "tree", "door", "wall", "table", "chair", "sofa", "bed", "car", "shelf",
        ] {
            let (mut play, _) = beside(word, 3500.0);
            run(&mut play, 6.0, RIGHT);
            assert!(foot(&play).x > 7000.0, "{word}: {:?}", foot(&play));
            assert!(foot(&play).y.abs() < 40.0, "{word}");
        }
    }

    #[test]
    fn who_jumps_onto_something_stands_on_it() {
        let jump = Controls {
            jump: true,
            ..RIGHT
        };
        for (word, high) in [("chair", 460.0), ("bed", 320.0), ("stool", 450.0)] {
            let (mut play, _) = beside(word, 1000.0);
            let mut best = 0.0_f64;
            // Up, and then still.
            for _ in 0..40 {
                play.step([jump, NONE], &Forces::default());
            }
            for _ in 0..60 {
                play.step([NONE; 2], &Forces::default());
                best = best.max(-foot(&play).y);
            }
            let up = -foot(&play).y;
            assert!(
                (up - high).abs() < 60.0 || word != "bed" && up < 40.0,
                "{word}: {up}"
            );
            assert!(best > 300.0, "{word}");
        }
    }

    #[test]
    fn furniture_is_used_and_left_again() {
        for word in ["chair", "stool", "sofa", "bed"] {
            let (mut play, _) = beside(word, 400.0);
            run(&mut play, 0.2, ACT);
            run(&mut play, 1.0, NONE);
            let using = |play: &Play| play.figures[0].as_ref().unwrap().using.is_some();
            assert!(using(&play), "{word}");
            run(&mut play, 0.2, ACT);
            assert!(!using(&play), "{word}");
            run(&mut play, 1.0, NONE);
            assert!(
                foot(&play).dist(pt(0.0, 0.0)) < 60.0,
                "{word}: {:?}",
                foot(&play)
            );
        }
        // Nothing's near.
        let (mut play, _) = beside("chair", 4000.0);
        run(&mut play, 0.5, ACT);
        assert!(play.figures[0].as_ref().unwrap().using.is_none());
    }

    #[test]
    fn a_car_and_a_bicycle_go_where_they_are_driven() {
        for word in ["car", "bicycle"] {
            let (mut play, id) = beside(word, 500.0);
            run(&mut play, 1.0, ACT);
            run(&mut play, 3.0, RIGHT);
            let there = play.posed();
            let b = there.get(id).unwrap().shape.bounds();
            assert!(b.center().x > 4000.0, "{word}: {b:?}");
            assert!(b.max.y.abs() < 60.0, "{word}: {b:?}");
            run(&mut play, 1.0, NONE);
            run(&mut play, 0.1, ACT);
            let at = foot(&play);
            assert!(at.x > 4000.0 && at.y.abs() < 60.0, "{word}: {at:?}");
            // It looks the way it went, and stays there.
            let kept = play.kept();
            let role = kept.get(id).unwrap().traits.role.unwrap();
            assert!(role.to.x > role.from.x, "{word}");
            let mut walks = play;
            run(&mut walks, 2.0, RIGHT);
            assert!(foot(&walks).x > at.x + 2000.0, "{word}");
        }
    }

    #[test]
    fn the_wheels_of_a_bicycle_turn_as_far_as_it_goes() {
        for way in [RIGHT, LEFT] {
            let (mut play, id) = beside("bicycle", 300.0);
            run(&mut play, 1.5, ACT);
            run(&mut play, 2.0, way);
            let x = |play: &Play| play.posed().get(id).unwrap().shape.bounds().center().x;
            let model = |play: &Play| play.posed().get(id).unwrap().shape.model().unwrap().clone();
            let wheels = |play: &Play| model(play).ridden().wheels;
            let (from, was) = (x(&play), wheels(&play));
            // Less than one round of a wheel, which is 2.2 metres.
            run(&mut play, 0.5, way);
            let gone = (x(&play) - from).abs();
            assert!((800.0..2100.0).contains(&gone), "{gone}");
            let turned = (wheels(&play) - was).rem_euclid(360.0);
            let far = turned.to_radians() * 350.0;
            assert!((far - gone).abs() < 40.0, "{far} {gone}");
            // Nothing turns once it stands.
            run(&mut play, 4.0, NONE);
            let stood = model(&play).ridden();
            run(&mut play, 0.5, NONE);
            assert!((model(&play).ridden().wheels - stood.wheels).abs() < 1.0);
            assert_eq!(model(&play).ridden().cranks, stood.cranks);
            assert!(stood.steering.abs() < 1.0);
            // It's drawn as it was once Play is over.
            let kept = play.kept();
            assert_eq!(
                kept.get(id).unwrap().shape.model().unwrap().ridden(),
                Ridden::default()
            );
        }
    }

    #[test]
    fn a_bicycle_is_steered_as_it_turns_round_and_on_its_rear_wheel() {
        let (mut play, id) = beside("bicycle", 300.0);
        run(&mut play, 1.5, ACT);
        run(&mut play, 2.0, RIGHT);
        let steering = |play: &Play| {
            let drawing = play.posed();
            drawing
                .get(id)
                .unwrap()
                .shape
                .model()
                .unwrap()
                .ridden()
                .steering
        };
        assert!(steering(&play).abs() < 6.0);
        run(&mut play, 0.3, LEFT);
        assert!(steering(&play) > 25.0, "{}", steering(&play));
        run(&mut play, 4.0, NONE);
        let press = Controls { jump: true, ..NONE };
        for _ in 0..4 {
            run(&mut play, 0.1, press);
            run(&mut play, 0.4, NONE);
        }
        // To one side, then to the other.
        let (mut most, mut least) = (0.0_f64, 0.0_f64);
        for _ in 0..80 {
            run(&mut play, 0.05, NONE);
            most = most.max(steering(&play));
            least = least.min(steering(&play));
        }
        assert!(most > 30.0 && least < -30.0, "{least} {most}");
    }

    #[test]
    fn a_bicycle_swings_round_with_who_rides_it() {
        let (mut play, id) = beside("bicycle", 300.0);
        run(&mut play, 1.5, ACT);
        run(&mut play, 2.0, RIGHT);
        let model = |play: &Play| play.posed().get(id).unwrap().shape.model().unwrap().clone();
        let hip = |play: &Play| {
            let figure = play.figures[0].as_ref().unwrap();
            play.placed(figure).unwrap()(Pt::default()).x - model(play).foot().x
        };
        let is_mirrored = model(&play).is_mirrored();
        let (rode, mut was) = (hip(&play), (model(&play).heading(), hip(&play)));
        assert!(rode < -100.0, "{rode}");
        let mut passed = 0;
        for _ in 0..120 {
            run(&mut play, 1.0 / STEPS, LEFT);
            let now = (model(&play).heading(), hip(&play));
            // Past who looks, never in a mirror, and none of it at once.
            assert!((0.0..=180.0).contains(&now.0), "{now:?}");
            assert_eq!(model(&play).is_mirrored(), is_mirrored);
            assert!((now.0 - was.0).abs() < 30.0, "{was:?} {now:?}");
            assert!((now.1 - was.1).abs() < 0.4 * rode.abs(), "{was:?} {now:?}");
            passed += u32::from((20.0..160.0).contains(&now.0));
            was = now;
        }
        assert!(passed >= 8, "{passed}");
        run(&mut play, 1.0, LEFT);
        assert_eq!(model(&play).heading(), 180.0);
        assert!((hip(&play) + rode).abs() < 1.0);
    }

    #[test]
    fn who_rides_a_bicycle_has_a_leg_on_each_side_of_it() {
        for way in [RIGHT, LEFT] {
            let (mut play, id) = beside("bicycle", 300.0);
            run(&mut play, 1.5, ACT);
            run(&mut play, 2.0, way);
            let who = play.figures[0].as_ref().unwrap().seen_as;
            let own = play.view();
            let other = if own == View::Back {
                View::Front
            } else {
                View::Back
            };
            let there = play.seen_from(other, &play.before, None, &Elsewhere::default());
            let sides = [
                (play.posed(), play.pieces(who), play.pieces(id)),
                (there.drawing.clone(), there.pieces(who), there.pieces(id)),
            ];
            for (drawing, near, behind) in sides {
                let (near, behind) = (near.unwrap(), behind.unwrap());
                let frame = drawing.get(id).unwrap().shape.pieces();
                // The bicycle hides the far leg, which hides what's farther.
                assert!(behind.len() > frame.len());
                let lines = drawing.get(who).unwrap().shape.lines();
                let middles = lines.iter().flat_map(|line| line.windows(2));
                let mut middles = middles.map(|w| w[0].lerp(w[1], 0.5));
                let is_in = |pieces: &[Vec<Pt>], p| pieces.iter().any(|piece| is_in(piece, p));
                let beside = |p: Pt| {
                    let sides = near.iter().flat_map(|piece| {
                        let next = piece.iter().cycle().skip(1);
                        piece.iter().zip(next)
                    });
                    let mut far = sides.map(|(a, b)| segment_distance(p, *a, *b));
                    far.any(|far| far < 5.0)
                };
                let is_hidden = |p: Pt| is_in(&frame, p) && !is_in(&near, p) && !beside(p);
                assert!(!middles.any(is_hidden), "a line of the far leg is over it");
            }
        }
    }

    #[test]
    fn a_cars_wheels_roll_as_far_as_it_goes() {
        let (mut play, id) = beside("car", 500.0);
        run(&mut play, 1.0, ACT);
        let car = |play: &Play| play.posed().get(id).unwrap().shape.model().unwrap().clone();
        let rolled = |play: &Play| play.movers.iter().find(|m| m.id == id).unwrap().rolled;
        assert_eq!(rolled(&play), 0.0);
        // To the right it's turned round first, so either way it goes ahead.
        let left = Controls {
            across: -1.0,
            ..NONE
        };
        for way in [RIGHT, left] {
            let (from, was) = (car(&play).at()[0], rolled(&play));
            run(&mut play, 2.0, way);
            run(&mut play, 3.0, NONE);
            let gone = (car(&play).at()[0] - from).abs();
            let ahead = rolled(&play) - was;
            assert!(gone > 4000.0, "{gone}");
            assert!((ahead - gone).abs() < 60.0, "{ahead}, not {gone}");
        }
        // Standing still they do too, and they're drawn as far round as they went.
        let still = rolled(&play);
        run(&mut play, 1.0, NONE);
        assert!((rolled(&play) - still).abs() < 1.0);
        let before = play.before.get(id).unwrap().shape.clone();
        let there = play.rolled(id, &before).unwrap();
        assert_ne!(there.lines(), before.lines());
        // What's kept of how it looked isn't taken for it.
        assert!(there != before);
        // A drawing keeps none of it.
        let kept = play.kept();
        let kept = kept.get(id).unwrap().shape.lines();
        assert_ne!(kept, play.posed().get(id).unwrap().shape.lines());
    }

    #[test]
    fn a_second_player_comes_beside_the_first_and_leaves() {
        let (mut play, _) = beside("chair", 4000.0);
        assert!(!play.has_figure(1));
        play.join(STYLE);
        run(&mut play, 1.0, NONE);
        assert!(play.has_figure(1));
        assert_eq!(play.presence(GUEST), 1.0);
        let (a, b) = (play.figure_at(0).unwrap(), play.figure_at(1).unwrap());
        assert!((a.dist(b) - 900.0).abs() < 60.0);
        assert!(play.posed().get(GUEST).is_some());
        assert!(play.kept().get(GUEST).is_none());
        play.leave(1);
        assert!(!play.has_figure(1));
        run(&mut play, LEAVES + 0.1, NONE);
        assert!(play.posed().get(GUEST).is_none());
        assert!(play.has_figure(0));
    }

    #[test]
    fn who_is_held_floats_up_and_bursts_or_comes_down() {
        let (mut play, _) = beside("chair", 4000.0);
        play.fill(0, true);
        run(&mut play, 2.0, NONE);
        let up = -foot(&play).y;
        assert!((150.0..900.0).contains(&up), "{up}");
        // They hide what's behind all of them, however their lines are joined.
        for _ in 0..8 {
            run(&mut play, 0.1, NONE);
            let figure = play.figures[0].as_ref().unwrap();
            let all = play.drawn(figure).unwrap().bounds();
            let pieces = play.hides(figure).unwrap();
            let hidden = Bounds::around(pieces.into_iter().flatten()).unwrap();
            assert!((all.width() - hidden.width()).abs() < all.width() * 0.05);
            assert!((all.height() - hidden.height()).abs() < all.height() * 0.05);
        }
        play.fill(0, false);
        run(&mut play, 3.0, NONE);
        assert!(foot(&play).y.abs() < 40.0);
        play.fill(0, true);
        run(&mut play, FILLS + LEAVES + 0.2, NONE);
        assert!(!play.has_anyone());
    }

    #[test]
    fn who_left_comes_back_where_they_were() {
        let (mut play, _) = beside("chair", 4000.0);
        let person = play.walker.unwrap();
        run(&mut play, 2.0, RIGHT);
        play.leave(0);
        run(&mut play, LEAVES + 0.1, NONE);
        assert_eq!(play.presence(person), 0.0);
        play.come_back();
        run(&mut play, 1.0, NONE);
        assert_eq!(play.presence(person), 1.0);
        assert!(foot(&play).dist(pt(0.0, 0.0)) < 60.0);
    }

    #[test]
    fn a_bicycle_left_in_the_air_falls() {
        let (mut play, id) = beside("bicycle", 300.0);
        run(&mut play, 1.5, ACT);
        run(&mut play, 0.2, NONE);
        for _ in 0..12 {
            let rider = play.figures[0].as_mut().unwrap();
            (rider.is_grounded, rider.rising) = (false, 3.0);
            play.step([NONE; 2], &Forces::default());
        }
        let low = |play: &Play| play.posed().get(id).unwrap().shape.bounds().max.y;
        assert!(low(&play) < -50.0, "{}", low(&play));
        play.leave(0);
        run(&mut play, 2.0, NONE);
        assert!(low(&play) > -30.0, "{}", low(&play));
    }

    #[test]
    fn who_drives_honks_and_who_cycles_rings() {
        for (name, horn) in [("car", Horn::Car), ("bicycle", Horn::Bicycle)] {
            let (mut play, _) = beside(name, 300.0);
            assert_eq!(play.call().0, 0);
            run(&mut play, 1.5, ACT);
            run(&mut play, 3.0, NONE);
            let top = |play: &Play| {
                let drawn = play.drawn(play.figures[0].as_ref().unwrap());
                -drawn.unwrap().bounds().min.y
            };
            let head = top(&play);
            // Held, it sounds once.
            run(&mut play, 0.5, Controls { jump: true, ..NONE });
            assert_eq!(play.call(), (1, Call::Horn(horn)));
            let words = play.words();
            assert!(!words.is_empty(), "{name}");
            for (_, said) in words {
                assert!(-said.at.y > head && said.size > 20.0, "{name}: {said:?}");
            }
            run(&mut play, 1.4, NONE);
            assert_eq!(play.words(), [], "{name}");
        }
    }

    #[test]
    fn after_three_horns_they_show_off() {
        for name in ["car", "bicycle"] {
            let (mut play, id) = beside(name, 300.0);
            run(&mut play, 1.5, ACT);
            run(&mut play, 3.0, NONE);
            let of = |play: &Play| play.posed().get(id).unwrap().shape.bounds();
            let still = of(&play);
            let press = Controls { jump: true, ..NONE };
            for _ in 0..3 {
                run(&mut play, 0.1, press);
                run(&mut play, 0.5, NONE);
                assert!((of(&play).height() - still.height()).abs() < 5.0, "{name}");
            }
            run(&mut play, 0.1, press);
            assert_eq!(play.call().0, 3, "{name}");
            let (mut thinnest, mut highest) = (still.width(), still.height());
            for _ in 0..60 {
                run(&mut play, 0.05, NONE);
                let now = of(&play);
                thinnest = thinnest.min(now.width());
                highest = highest.max(now.height());
                assert!(now.max.y < still.max.y + 20.0, "{name}: {}", now.max.y);
            }
            if name == "car" {
                // Seen from the front.
                assert!(thinnest < still.width() * 0.45, "{thinnest}");
            } else {
                assert!(highest > still.height() * 1.3, "{highest}");
            }
            run(&mut play, 4.0, NONE);
            assert!((of(&play).width() - still.width()).abs() < 5.0, "{name}");
        }
    }

    #[test]
    fn who_sits_there_is_the_second_player() {
        for is_plan in [false, true] {
            let view = View::of(is_plan);
            let mut d = Drawing::default();
            let mut add = |id: &str, x: f64| {
                let thing = THINGS.iter().find(|t| t.id == id).unwrap();
                let (shape, traits) = thing.placed_as(pt(x, 0.0), None, 0, view).remove(0);
                d.add_with(STYLE, shape, traits)
            };
            let sitter = add("thing-sitting", 2000.0);
            // Too far off to be waved at.
            let person = add("thing-person", -1000.0);
            let other = Style {
                width: 9.0,
                ..STYLE
            };
            let mut play = Play::new(&d, is_plan, Some(person));
            run(&mut play, 0.1, NONE);
            play.join(other);
            run(&mut play, 0.1, NONE);
            let now = play.posed();
            // They're drawn as they were, and their chair is empty.
            assert_eq!(now.get(GUEST).unwrap().style, STYLE);
            let of = |d: &Drawing, id| d.get(id).unwrap().shape.bounds();
            let chair = of(&now, sitter);
            assert!(chair.width() < of(&d, sitter).width() - 200.0);
            if !is_plan {
                let seated = of(&now, GUEST);
                assert!((seated.min.y + 1350.0).abs() < 90.0, "{seated:?}");
            }
            run(&mut play, 3.0, NONE);
            let up = play.figures[1].as_ref().unwrap();
            assert!(up.using.is_none() && up.is_grounded);
            let stood = play.foot(up).unwrap();
            assert!((2000.0..2900.0).contains(&stood.x), "{stood:?}");
            // Kept, they sit there again.
            assert_eq!(of(&play.kept(), sitter), of(&d, sitter));
            // They come back to their chair.
            play.leave(1);
            run(&mut play, 2.0, NONE);
            play.join(other);
            assert_eq!(play.figures[1].as_ref().unwrap().on().is_some(), !is_plan);
        }
    }

    /// Presses the button and waits.
    fn press(play: &mut Play, seconds: f64) {
        run(play, 0.1, ACT);
        run(play, seconds, NONE);
    }

    #[test]
    fn the_third_time_a_box_is_kicked() {
        let (mut play, id) = beside("box", 600.0);
        let at = |play: &Play| play.posed().get(id).unwrap().shape.bounds().center();
        for _ in 0..2 {
            press(&mut play, 2.5);
            assert!(play.figures[0].as_ref().unwrap().carries.is_some());
            // Put down again.
            let down = Controls {
                crouch: true,
                ..ACT
            };
            run(&mut play, 0.1, down);
            run(&mut play, 2.5, NONE);
            assert!(play.figures[0].as_ref().unwrap().carries.is_none());
        }
        let from = at(&play);
        press(&mut play, 3.0);
        assert!(play.figures[0].as_ref().unwrap().carries.is_none());
        assert!(
            (at(&play).x - from.x).abs() > 500.0,
            "{from:?} {:?}",
            at(&play)
        );
    }

    #[test]
    fn the_third_time_a_ball_is_a_balloon_that_pops_and_comes_back() {
        let (mut play, id) = beside("ball", 400.0);
        let of = |play: &Play| play.posed().get(id).unwrap().shape.bounds();
        let home = of(&play);
        for m in &mut play.movers {
            m.taken = 2;
        }
        press(&mut play, 6.5);
        let up = of(&play);
        assert!(
            up.center().y < -1900.0 && up.width() > home.width() * 1.5,
            "{up:?}"
        );
        // What's kept is the ball, where it was.
        let kept = play.kept().get(id).unwrap().shape.bounds();
        assert!(kept.center().dist(home.center()) < 5.0);
        run(&mut play, 4.5, NONE);
        assert_eq!(play.presence(id), 0.0);
        run(&mut play, 2.0, NONE);
        assert_eq!(play.presence(id), 1.0);
        assert!(
            of(&play).center().dist(home.center()) < 30.0,
            "{:?}",
            of(&play)
        );
        assert!(play.balloons.is_empty());
    }

    #[test]
    fn the_monitor_goes_up_and_down_on_its_lift() {
        let (mut play, id) = beside("monitor", 300.0);
        let top = |play: &Play| play.posed().get(id).unwrap().shape.bounds().min.y;
        let low = top(&play);
        press(&mut play, 14.0);
        assert!(
            (top(&play) - low + 980.0).abs() < 1.0,
            "{}",
            top(&play) - low
        );
        assert_eq!(
            play.kept().get(id).unwrap().shape.bounds().min.y,
            top(&play)
        );
        press(&mut play, 14.0);
        assert!((top(&play) - low).abs() < 1.0);
    }

    /// A straight line from the floor up to the right, so steep, and someone before it.
    fn beside_a_slope(degrees: f64) -> Play {
        let up = 1500.0;
        let across = up / degrees.to_radians().tan();
        let slope = Shape::Line {
            a: pt(1000.0, 0.0),
            b: pt(1000.0 + across, -up),
        };
        let mut d = Drawing::default();
        d.add(STYLE, slope);
        let thing = THINGS.iter().find(|t| t.words.contains(&"person")).unwrap();
        let (shape, traits) = thing.placed(pt(0.0, 0.0), None).remove(0);
        let person = d.add_with(STYLE, shape, traits);
        Play::new(&d, false, Some(person))
    }

    #[test]
    fn a_steep_slope_is_walked_up_and_two_presses_down_drop_through_it() {
        let mut play = beside_a_slope(52.0);
        run(&mut play, 0.5, NONE);
        let right = Controls {
            across: 1.0,
            ..NONE
        };
        run(&mut play, 2.0, right);
        let figure = play.figures[0].as_ref().unwrap();
        assert!(figure.is_grounded);
        let high = foot(&play).y;
        assert!(high < -400.0, "{high}");
        run(&mut play, 0.5, NONE);
        assert!((foot(&play).y - high).abs() < 40.0, "they don't slide");
        let down = Controls {
            crouch: true,
            ..NONE
        };
        for controls in [down, NONE, down, NONE] {
            run(&mut play, 0.1, controls);
        }
        run(&mut play, 1.0, NONE);
        assert!(foot(&play).y.abs() < 40.0, "{:?}", foot(&play));
    }

    #[test]
    fn a_stair_is_walked_up_and_down() {
        for (tall, to) in [(1.0, 2400.0), (0.65, 2400.0), (1.0, -2400.0)] {
            let stair = crate::recognize::stair(pt(0.0, 0.0), pt(to, -1700.0)).unwrap();
            let Shape::Stroke { points } = &stair else {
                panic!("a stair is a stroke");
            };
            let top = *points.last().unwrap();
            let mut d = Drawing::default();
            d.add(STYLE, stair);
            let ends = top + pt(to.signum() * 3000.0, 0.0);
            d.add(STYLE, Shape::Line { a: top, b: ends });
            let thing = THINGS.iter().find(|t| t.words.contains(&"person")).unwrap();
            let at = pt(-to.signum() * 600.0, 0.0);
            let (shape, traits) = thing.placed(at, None).remove(0);
            let shape = shape.map(|p| at + (p - at) * tall);
            let id = d.add_with(STYLE, shape, traits);
            let mut play = Play::new(&d, false, Some(id));
            let across = Controls {
                across: to.signum(),
                ..NONE
            };
            run(&mut play, 4.0, across);
            assert!(
                (foot(&play).y - top.y).abs() < 60.0,
                "{tall}: {:?}",
                foot(&play)
            );
            let back = Controls {
                across: -to.signum(),
                ..NONE
            };
            run(&mut play, 7.0, back);
            assert!(foot(&play).y > -60.0, "{tall}: {:?}", foot(&play));
        }
    }

    #[test]
    fn someone_from_above_is_as_tall_as_from_the_front() {
        let mut play = Play::new(&Drawing::default(), true, None);
        let thing = THINGS.iter().find(|t| t.id == "thing-person").unwrap();
        let person = thing.placed_as(pt(0.0, 0.0), None, 0, View::Above);
        let (shape, traits) = person.into_iter().next().unwrap();
        let mut d = Drawing::default();
        let id = d.add_with(STYLE, shape, traits);
        let figure = play.figure(d.get(id).unwrap()).unwrap();
        assert!((figure.height - TALL).abs() < 0.15, "{}", figure.height);
    }

    /// What a file from someone else could hold: nothing of it may stop the app.
    #[test]
    fn odd_things_to_use_do_no_harm() {
        let far = crate::drawing::REACH;
        let shapes = [
            vec![pt(0.0, 0.0), pt(0.0, 0.0)],
            vec![pt(-500.0, 0.0), pt(500.0, 0.0)],
            vec![pt(0.0, 0.0), pt(0.0, -900.0)],
            vec![pt(0.0, 0.0), pt(300.0, -500.0), pt(0.0, -1e-9)],
            vec![pt(-far, 0.0), pt(far, -far)],
            vec![pt(far, far), pt(far, far - 1.0)],
        ];
        let lines = [
            (0.0, 0.0, 0.0, 0.0),
            (-far, far, far, -far),
            (0.0, -400.0, 1e-9, -400.0),
            (300.0, -400.0, -300.0, -400.0),
        ];
        let uses = [
            Use::Behind,
            Use::Tree,
            Use::Stand,
            Use::Sit,
            Use::Perch,
            Use::SitFront,
            Use::Lie,
            Use::Drive,
            Use::Ride,
            Use::Walk,
        ];
        let motions = [Motion::Fixed, Motion::Loose, Motion::Slider];
        let b = Symbol::Person.standing_at(0.0);
        let person = Shape::Symbol {
            symbol: Symbol::Person,
            a: b.min,
            b: b.max,
            turn: 0.0,
            mirrored: false,
        };
        let mut n = 0;
        for shape in &shapes {
            for (x0, y0, x1, y1) in lines {
                for what in uses {
                    n += 1;
                    let role = Role {
                        what,
                        from: pt(x0, y0),
                        to: pt(x1, y1),
                    };
                    let traits = Traits {
                        role: Some(role),
                        motion: motions[n % motions.len()],
                        ..Traits::default()
                    };
                    let is_plan = n % 4 == 0;
                    let mut d = Drawing::default();
                    let figure = Shape::Figure {
                        lines: vec![shape.clone()],
                    };
                    let odd = d.add_with(STYLE, figure, traits);
                    let id = d.add(STYLE, person.clone());
                    let walker = if n % 8 == 0 { odd } else { id };
                    let mut play = Play::new(&d, is_plan, Some(walker));
                    play.keep_within(
                        Bounds::of(pt(-5000.0, -4000.0), pt(5000.0, 1000.0)),
                        Some(-3000.0),
                    );
                    play.join(STYLE);
                    for (seconds, does) in [(0.1, NONE), (0.7, ACT), (0.4, RIGHT), (0.1, ACT)] {
                        run(&mut play, seconds, does);
                    }
                    play.fill(0, true);
                    play.leave(1);
                    run(&mut play, 0.2, NONE);
                    for now in [play.posed(), play.kept()] {
                        for o in now.objects() {
                            let b = o.shape.bounds();
                            let is_real = [b.min, b.max].iter().all(|p| p.is_within(1e12));
                            assert!(is_real, "{what:?} {shape:?} {b:?}");
                        }
                    }
                }
            }
        }
    }
}
