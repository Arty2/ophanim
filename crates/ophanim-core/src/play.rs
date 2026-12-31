//! What happens when a drawing plays: things fall, roll, turn and are pushed, and a person
//! walks among them. The drawing itself stays as it was.
//!
//! Inside, lengths are metres and up is up; the drawing's are millimetres and down. Physics
//! is [Rapier](https://rapier.rs)'s.

use std::sync::Arc;

use rapier2d::prelude::{
    ColliderBuilder, ColliderHandle, Group, InteractionGroups, InteractionTestMode, PhysicsWorld,
    Pose, RevoluteJointBuilder, RigidBodyBuilder, RigidBodyHandle, RigidBodyType, RopeJointBuilder,
    SharedShape, SpringJointBuilder, Vector,
};

use crate::body::Said;
use crate::drawing::{Drawing, Motion, Object, ObjectId, Role, Shape, Traits, Use, carried};
use crate::eye::{Eye, looked_at};
use crate::geom::{Bounds, Pt, polyline_distance, pt, simplify};
use crate::hand::hash;
use crate::model::{Kind, Model};
use crate::outline::hull;
use crate::paint::Paint;
use crate::sound::Call;
use crate::symbol::Symbol;

mod animals;
mod antics;
mod bodies;

mod bystanders;
mod cameras;
mod deeds;
mod fans;
mod idling;
mod liven;
mod manners;
mod paintings;
mod petting;
mod pulls;
mod riding;
mod settling;
mod tilting;
mod touching;
mod toys;
mod walker;

use animals::Animal;
use antics::Antic;

use bystanders::Talk;
pub use cameras::Elsewhere;
use deeds::Door;
use fans::Fan;
pub use liven::Liven;
use paintings::Painting;
use petting::Petted;
pub use pulls::{Pull, Pulls};
use riding::Bicycle;
use touching::Grab;
use toys::{Balloon, Lift, Toy};
use walker::Figure;
pub use walker::can_walk;

/// Steps of the physics in a second: what Rapier's own settings are made for.
const STEPS: f64 = 60.0;
/// The most steps for one picture. A computer that can't keep up shows it slower rather than
/// falling further behind.
const MOST_STEPS: u32 = 4;
const GRAVITY: f64 = 9.81;
/// Kilograms in a square metre: a crate of half a metre weighs 25 kg.
const DENSITY: f64 = 100.0;
/// The thinnest a line is to walk on, metres from its middle.
const THIN: f64 = 0.01;
/// How far a stroke may be straightened, millimetres.
const STRAIGHTENED: f64 = 5.0;
/// The most pieces of line in all of it: a drawing with more would only crawl.
const MOST_PIECES: usize = 20_000;
/// Marks what the figure stood in front of at the start: that doesn't stop them.
const BEHIND: u128 = 1;
/// Turns this near to a quarter count as one, degrees: a pixel over the longest thing.
const NEARLY: f64 = 0.05;
/// What's this near to where it was hasn't moved, millimetres.
const UNMOVED: f64 = 0.01;
/// The most corners of what one stands on.
const MOST_CORNERS: usize = 500;
/// What covers less than this is only lines, square millimetres.
const FLAT: f64 = 1.0;
/// How near a pivot or a spring's end must be to what it holds, millimetres.
const HOLDS: f64 = 30.0;
/// Who's moved less than this stays where they were drawn, millimetres.
const STAYED: f64 = 1.0;
/// How far above the floor they were drawn on people walk at most, as the physics need it,
/// millimetres.
const HOVERS: f64 = 25.0;
/// The group of the ceiling alone.
const CEILING: Group = Group::GROUP_2;
/// The second player's figure, which isn't in the drawing. Others are numbered from 1.
pub const GUEST: ObjectId = ObjectId(u64::MAX);

/// A motor's speed, radians a second: a turn in four seconds.
const MOTOR: f64 = -std::f64::consts::FRAC_PI_2;
/// The strength of a motor and of a slider's return, enough for whatever hangs on it.
const MOTOR_FACTOR: f64 = 100.0;
/// How long a slider takes there and back, seconds.
const SLIDES: f64 = 4.0;
/// How near someone comes beside a rocket to set it off, metres.
const REACHES: f64 = 0.3;
/// A balloon's and a rocket's push, of its weight.
const THRUST: f64 = 1.4;
/// What slows it: how strongly the air holds on, a second.
const AIR: f64 = 1.5;
/// What levitates is hardly slowed, and leaves the floor so fast, metres a second.
const FLOATS: f64 = 0.35;
const LEAVES: f64 = 0.25;
/// How near the mouse pushes, metres, how fast at most, metres a second, and how much of that
/// at once.
const PUSHES: f64 = 0.06;
const SHOVES: f64 = 4.0;
const SHOVED: f64 = 0.5;
/// How strongly the floor holds on to what's pushed over it, seen from above.
const DRAG: f64 = 3.0;
/// A spring's strength, N/m, and what calms it.
const STIFFNESS: f64 = 800.0;
const CALMS: f64 = 20.0;

/// How near lightning must strike to kick something, metres, and how fast that is then, aside
/// and up, metres a second.
const STRUCK: f64 = 0.4;
const KICKED: (f64, f64) = (1.6, 4.5);

/// What the figure is told to do.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Controls {
    /// -1 is left, 1 right.
    pub across: f64,
    /// Seen from above, and in a tree: -1 is up, 1 down.
    pub along: f64,
    pub run: bool,
    pub jump: bool,
    pub crouch: bool,
    /// Sits down, lies down, gets in or on, or up again.
    pub act: bool,
}

/// The most people who do something of their own besides the players: every one of them is
/// drawn anew for each picture.
const MOST_OTHERS: usize = 24;

/// How many can play.
pub const PLAYERS: usize = 2;

/// What an event does to things while they play.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Forces {
    /// Of the usual gravity.
    pub gravity: f64,
    /// How strongly the ground shakes, 1 being an earthquake's usual.
    pub quake: f64,
    pub wind: f64,
    /// The height of the water above the floor, millimetres.
    pub water: f64,
    pub is_slippery: bool,
    /// Lightning strikes here, millimetres from the drawing's zero, and which strike it is.
    pub strike: Option<(u64, f64)>,
    /// How fast the figure gets on, of the usual.
    pub pace: f64,
    /// It's so terrible that people and animals are scared.
    pub is_scary: bool,
}

impl Default for Forces {
    fn default() -> Self {
        Self {
            gravity: 1.0,
            quake: 0.0,
            wind: 0.0,
            water: 0.0,
            is_slippery: false,
            strike: None,
            pace: 1.0,
            is_scary: false,
        }
    }
}

/// An object that moves.
#[derive(Debug)]
struct Mover {
    id: ObjectId,
    body: RigidBodyHandle,
    /// Where its middle was, millimetres.
    home: Pt,
    motion: Motion,
    /// How large it is, metres.
    size: Vector,
    /// It goes up by itself.
    rises: bool,
    /// A rocket that nobody has set off yet.
    waits: bool,
    /// It was turned round since, by who drives it.
    is_mirrored: bool,
    /// How far ahead it was driven, and back if less than 0, millimetres: its wheels turn by it.
    rolled: f64,
    /// What's special about it, and how often someone took it.
    toy: Option<Toy>,
    taken: u32,
}

/// A line that only holds up the figures that come onto it from above.
#[derive(Debug)]
struct Top {
    collider: ColliderHandle,
    body: RigidBodyHandle,
    /// From left to right, as its body sees it.
    line: Vec<Vector>,
}

/// A line that only cats go on.
#[derive(Debug)]
struct Ledge {
    body: RigidBodyHandle,
    /// As its body sees it.
    line: [Vector; 2],
}

/// A spring or rope, with what each end is on and where.
#[derive(Debug)]
struct Link {
    id: ObjectId,
    ends: [Pt; 2],
    /// The body each end is on and the place on it; `None` for the wall behind.
    on: [Option<(RigidBodyHandle, Vector)>; 2],
}

/// A drawing that plays.
pub struct Play {
    world: PhysicsWorld,
    before: Drawing,
    /// Whose eye it's seen from, in perspective.
    eye: Option<Eye>,
    is_plan: bool,
    movers: Vec<Mover>,
    links: Vec<Link>,
    tops: Vec<Top>,
    ledges: Vec<Ledge>,
    /// The players, then everyone else who's there.
    figures: Vec<Option<Figure>>,
    /// Whom the first player walks about.
    walker: Option<ObjectId>,
    /// What there is to use, with its role as it's drawn.
    uses: Vec<(ObjectId, RigidBodyHandle, Role, Bounds)>,
    /// The doors that were opened.
    doors: Vec<Door>,
    animals: Vec<Animal>,
    balloons: Vec<Balloon>,
    lifts: Vec<Lift>,
    /// Those who sit there, and who of them got up as the second player.
    sitters: Vec<(ObjectId, RigidBodyHandle)>,
    sitter: Option<ObjectId>,
    /// Whose chairs are drawn empty, as they're figures now.
    emptied: Vec<ObjectId>,
    /// Who talks with whom.
    talks: Vec<Talk>,
    fans: Vec<Fan>,
    /// Those that were ridden.
    bicycles: Vec<Bicycle>,
    paintings: Vec<Painting>,
    /// The plants whose leaves were touched.
    petted: Vec<Petted>,
    /// Where a guest comes, if nobody else is there.
    middle: Pt,
    /// The ceiling and its height, millimetres.
    ceiling: Option<(ColliderHandle, f64)>,
    /// Time that wasn't enough for a step yet, seconds.
    left: f64,
    steps: u64,
    was_slippery: bool,
    /// Whether people and animals are scared.
    is_scary: bool,
    /// The last strike of lightning.
    struck: Option<u64>,
    /// How many times something called out, and the last of that.
    calls: (u32, Call),
    /// What an animal is up to with another or with someone, and when the next one is.
    antic: Option<Antic>,
    antics_at: f64,
    /// What the mouse has hold of.
    grab: Option<Grab>,
    /// What has leaves that the mouse touched, and for how long they still move, seconds.
    stirred: Vec<(ObjectId, f64)>,
    /// What only stands there, but is loose while it plays, as it's on a seesaw.
    boarded: Vec<ObjectId>,
}

impl std::fmt::Debug for Play {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Play")
            .field("movers", &self.movers.len())
            .field("links", &self.links.len())
            .field("figures", &self.figures)
            .field("steps", &self.steps)
            .finish_non_exhaustive()
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "physics is in f32, precise to a tenth of a millimetre"
)]
fn real(v: f64) -> f32 {
    v as f32
}

/// Whether something is of no use to who walks past it.
fn is_only_seen(what: Use) -> bool {
    matches!(
        what,
        Use::Behind
            | Use::Tree
            | Use::Walk
            | Use::Open
            | Use::Stroke
            | Use::Push
            | Use::Lift
            | Use::Paint
            | Use::Blow
            | Use::Pet
    )
}

fn to_metres(p: Pt) -> Vector {
    Vector::new(real(p.x / 1000.0), real(-p.y / 1000.0))
}

fn to_mm(v: Vector) -> Pt {
    pt(f64::from(v.x) * 1000.0, f64::from(v.y) * -1000.0)
}

impl Play {
    /// Where what was drawn at `p`, on something, is now that this moved, millimetres.
    fn gone_to(&self, id: ObjectId, p: Pt) -> Pt {
        let mover = self.movers.iter().find(|m| m.id == id);
        mover.map_or(p, |m| to_mm(self.now(id, m.body, Bounds::of(p, p), p)))
    }
}

/// How much a ball on the floor is held back: it comes to rest, as a heavy one does.
const ROLLS: f64 = 1.2;

impl Play {
    /// Starts to play `drawing`. Seen from above there's no gravity. The first player walks
    /// `walker` about, if that's a standing person. What's locked takes no part.
    pub fn new(drawing: &Drawing, is_plan: bool, walker: Option<ObjectId>) -> Self {
        let mut world = PhysicsWorld::new();
        world.integration_parameters.dt = real(1.0 / STEPS);
        world.gravity = Vector::ZERO;
        if !is_plan {
            let floor = ColliderBuilder::new(SharedShape::halfspace(Vector::Y));
            world.insert_collider(floor.friction(0.7), None);
        }
        // Who's drawn in the air comes down.
        let mut settled = (!is_plan).then(|| settling::settled(drawing));
        let mut boarded = Vec::new();
        if let Some(settled) = &mut settled {
            boarded = tilting::on_boards(settled);
            for id in &boarded {
                if let Some(traits) = settled.get(*id).map(|o| o.traits) {
                    let motion = Motion::Loose;
                    settled.set_traits(*id, Traits { motion, ..traits });
                }
            }
        }
        let drawing = settled.as_ref().unwrap_or(drawing);
        let mut play = Self {
            world,
            before: drawing.clone(),
            eye: None,
            is_plan,
            movers: Vec::new(),
            links: Vec::new(),
            tops: Vec::new(),
            ledges: Vec::new(),
            figures: (0..PLAYERS).map(|_| None).collect(),
            uses: Vec::new(),
            walker: None,
            doors: Vec::new(),
            animals: Vec::new(),
            balloons: Vec::new(),
            lifts: Vec::new(),
            sitters: Vec::new(),
            sitter: None,
            emptied: Vec::new(),
            talks: Vec::new(),
            fans: Vec::new(),
            bicycles: Vec::new(),
            paintings: Vec::new(),
            petted: Vec::new(),
            middle: Pt::default(),
            ceiling: None,
            left: 0.0,
            steps: 0,
            was_slippery: false,
            is_scary: false,
            struck: None,
            calls: (0, Call::Bark),
            antic: None,
            antics_at: antics::FIRST,
            grab: None,
            stirred: Vec::new(),
            boarded,
        };
        let mut bodies = Vec::with_capacity(drawing.objects().len());
        let mut room = MOST_PIECES;
        let mut walks = None;
        let mut others = Vec::new();
        for o in drawing.objects() {
            if Some(o.id) == walker && can_walk(o, is_plan) {
                walks = Some(&**o);
            } else if others.len() < MOST_OTHERS && bystanders::stands(o, is_plan) {
                others.push(&**o);
            } else if let Some(body) = play.add_body(o, &mut room) {
                bodies.push((&**o, body));
            }
        }
        if let Some(o) = walks {
            play.world.detect_collisions(&(), &());
            play.figures[0] = play.figure(o);
            play.walker = play.figures[0].as_ref().and_then(|f| f.id);
            if let Some(f) = play.figures[0].take() {
                play.stand_before(&f);
                play.figures[0] = Some(f);
            }
        }
        for o in others {
            play.stand(o);
        }
        if !is_plan {
            for (o, _) in &bodies {
                play.sit(o);
            }
        }
        for (o, body) in &bodies {
            play.hang(o, *body, &bodies);
        }
        for o in drawing.objects().iter().filter(|o| !o.traits.locked) {
            play.link(o, &bodies);
            // Fans run when it starts, but for those that are turned off.
            let is_fan = o.traits.role.is_some_and(|r| r.what == Use::Blow);
            let is_off = o.traits.paused;
            if is_fan && !is_off && !is_plan && o.traits.motion == Motion::Fixed {
                play.turn_on(o.id);
            }
        }
        play
    }

    /// How many times something called out so far, and what the last one was.
    pub fn call(&self) -> (u32, Call) {
        self.calls
    }

    /// Puts walls around what's in `sight`, and around everything drawn, so that nobody walks
    /// off the picture. Upwards it stays open, unless it's seen from above or there's a
    /// `ceiling`. That holds all but what starts above it, hangs on something or is higher
    /// than the room.
    pub fn keep_within(&mut self, sight: Bounds, ceiling: Option<f64>) {
        let drawn = self.before.objects().iter().map(|o| o.shape.bounds());
        let all = drawn.fold(sight, Bounds::union);
        let mut sides = vec![(all.min, Vector::X), (all.max, -Vector::X)];
        if self.is_plan {
            sides.extend([(all.min, -Vector::Y), (all.max, Vector::Y)]);
        }
        if let Some(y) = ceiling.filter(|_| !self.is_plan) {
            let is_free = |m: &&Mover| {
                let hangs = matches!(m.motion, Motion::Hinge(_) | Motion::Motor(_));
                hangs || m.home.y < y || f64::from(m.size.y) * -1000.0 < y
            };
            let but = InteractionGroups::new(Group::ALL, !CEILING, InteractionTestMode::And);
            for m in self.movers.iter().filter(is_free) {
                let body = self.world.bodies.get(m.body);
                for handle in body.map_or(&[][..], |b| b.colliders()) {
                    if let Some(c) = self.world.colliders.get_mut(*handle) {
                        c.set_solver_groups(but);
                    }
                }
            }
            let only = InteractionGroups::new(CEILING, Group::ALL, InteractionTestMode::And);
            let ceiling = ColliderBuilder::new(SharedShape::halfspace(-Vector::Y))
                .solver_groups(only)
                .translation(to_metres(pt(0.0, y)));
            self.ceiling = Some((self.world.insert_collider(ceiling, None), y));
        }
        self.middle = sight.center();
        if !self.is_plan {
            self.middle.y = 0.0;
        }
        for (at, inwards) in sides {
            let wall = ColliderBuilder::new(SharedShape::halfspace(inwards));
            self.world
                .insert_collider(wall.translation(to_metres(at)), None);
        }
    }

    fn add_body(&mut self, o: &Object, room: &mut usize) -> Option<RigidBodyHandle> {
        let is_line = matches!(o.traits.motion, Motion::Spring | Motion::Rope);
        if o.traits.locked
            || is_line
            || matches!(o.shape, Shape::Measure { .. } | Shape::Note { .. })
        {
            return None;
        }
        let home = o.shape.frame().center();
        let moves = o.traits.motion != Motion::Fixed;
        let half = real((o.style.width / 2000.0).max(THIN));
        let shape = solid(o, home, half, moves, room)?;
        // A rocket only stands there, or falls, until someone sets it off.
        let motion = match o.traits.motion {
            Motion::Propeller if is_rocket(o) => Motion::Loose,
            motion => motion,
        };
        let damping = match motion {
            Motion::Propeller if rises(o) => (AIR, 4.0),
            Motion::Propeller => (FLOATS, FLOATS),
            _ if self.is_plan => (DRAG, DRAG),
            _ if is_round(&o.shape) => (0.0, ROLLS),
            _ => (0.0, 0.1),
        };
        let kind = match motion {
            Motion::Fixed => RigidBodyType::Fixed,
            Motion::Slider => RigidBodyType::KinematicPositionBased,
            _ => RigidBodyType::Dynamic,
        };
        let body = RigidBodyBuilder::new(kind)
            .translation(to_metres(home))
            .linear_damping(real(damping.0))
            .angular_damping(real(damping.1))
            .linvel(if motion == Motion::Propeller && !self.is_plan {
                Vector::new(0.0, real(LEAVES))
            } else {
                Vector::ZERO
            })
            // Something small and quick mustn't pass through a line.
            .ccd_enabled(kind == RigidBodyType::Dynamic);
        // Furniture and what's in the background is only in the figures' way from above.
        let role = o.traits.role.filter(|_| !self.is_plan);
        let is_someone = o.shape.person().is_some();
        let is_still = o.traits.motion == Motion::Fixed && !self.is_plan;
        // From above, a tree's crown is over everyone's head.
        let is_crown = o.traits.role.is_some_and(|r| r.what == Use::Tree) && self.is_plan;
        let is_behind = is_still && (role.is_some() || is_someone) || is_crown;
        let is_background =
            is_crown || is_still && role.map_or(is_someone, |r| is_only_seen(r.what));
        let is_round = is_round(&o.shape);
        let collider = ColliderBuilder::new(shape)
            .density(real(DENSITY))
            .friction(real(if self.is_plan { 0.2 } else { 0.6 }))
            .restitution(real(if is_round { 0.6 } else { 0.1 }))
            .user_data(if is_behind { BEHIND } else { 0 })
            .collision_groups(if is_background {
                InteractionGroups::none()
            } else {
                InteractionGroups::all()
            });
        let (body, _) = self.world.insert(body, collider);
        if is_still && is_someone {
            self.sitters.push((o.id, body));
        }
        let role = role.and_then(|r| match r.what {
            Use::Tree => trunk(o),
            Use::Behind | Use::Walk => None,
            _ => Some(r),
        });
        if let Some(role) = role {
            self.uses.push((o.id, body, role, o.shape.bounds()));
            if is_still && !is_only_seen(role.what) {
                self.add_top(o, body, role, home);
            }
        }
        let is_driven = role.is_some_and(|r| matches!(r.what, Use::Drive | Use::Ride));
        let is_pushed =
            !moves && !self.is_plan && o.shape.model().is_some_and(|m| m.is_pushed().is_some());
        // One that's drawn as loose only falls.
        let is_animal = !moves && role.is_some_and(|r| r.what == Use::Stroke);
        if let Some(role) = role.filter(|_| is_animal) {
            self.animals.push(Animal::new(o, role, body));
            if let Some(body) = self.world.bodies.get_mut(body) {
                body.set_body_type(RigidBodyType::KinematicPositionBased, true);
                // It lands on its feet.
                body.lock_rotations(true, true);
            }
        }
        if moves || is_driven || is_pushed || is_animal {
            let b = o.shape.bounds();
            self.movers.push(Mover {
                id: o.id,
                body,
                home,
                motion: match o.traits.motion {
                    Motion::Propeller if is_rocket(o) => Motion::Loose,
                    motion => motion,
                },
                waits: o.traits.motion == Motion::Propeller && is_rocket(o),
                size: Vector::new(real(b.width() / 1000.0), real(b.height() / 1000.0)),
                rises: rises(o) && !is_rocket(o),
                is_mirrored: false,
                rolled: 0.0,
                toy: Toy::of(o).filter(|_| o.traits.motion == Motion::Loose),
                taken: 0,
            });
        }
        Some(body)
    }

    /// What's there to stand on of a thing.
    fn add_top(&mut self, o: &Object, body: RigidBodyHandle, role: Role, home: Pt) {
        if let Some(ledge) = o.shape.model().and_then(Model::ledge) {
            let line = ledge.map(|p| to_metres(p - home));
            self.ledges.push(Ledge { body, line });
        }
        let mut line = match role.what {
            Use::Ride => return,
            // Over the whole of it.
            Use::Drive => {
                let around = hull(&o.shape.lines().concat());
                let middle = o.shape.bounds().center().y;
                around
                    .into_iter()
                    .filter(|p| p.y < middle)
                    .take(MOST_CORNERS)
                    .collect()
            }
            _ => match o.shape.model().and_then(Model::stairs) {
                Some(stairs) => stairs,
                None => vec![role.from, role.to],
            },
        };
        line.sort_by(|a, b| a.x.total_cmp(&b.x));
        let line: Vec<Vector> = line.iter().map(|p| to_metres(*p - home)).collect();
        let pieces: Vec<_> = line
            .windows(2)
            .map(|w| {
                let piece = SharedShape::capsule(w[0], w[1], real(THIN));
                (Pose::IDENTITY, piece)
            })
            .collect();
        if pieces.is_empty() {
            return;
        }
        let collider = ColliderBuilder::new(SharedShape::compound(pieces))
            .density(0.0)
            .collision_groups(InteractionGroups::none());
        let collider = self.world.insert_collider(collider, Some(body));
        self.tops.push(Top {
            collider,
            body,
            line,
        });
    }

    /// Hangs what turns on what's behind its pivot, or on the wall.
    fn hang(&mut self, o: &Object, body: RigidBodyHandle, bodies: &[(&Object, RigidBodyHandle)]) {
        let (Motion::Hinge(at) | Motion::Motor(at)) = o.traits.motion else {
            return;
        };
        let others = bodies.iter().filter(|(other, _)| other.id != o.id);
        let mut held: Vec<_> = others.filter(|(other, _)| holds(other, at)).collect();
        // A wheel turns on its cart, not on the floor line the cart stands on.
        if let Some(loose) = held.iter().rposition(|(other, _)| {
            matches!(
                other.traits.motion,
                Motion::Loose | Motion::Propeller | Motion::Slider
            )
        }) {
            held = vec![held[loose]];
        }
        let mut on: Vec<_> = held.iter().map(|(_, body)| *body).collect();
        if on.is_empty() {
            on.push(self.wall(at));
        }
        for behind in on {
            let mut joint = RevoluteJointBuilder::new()
                .local_anchor1(self.anchor(behind, at))
                .local_anchor2(self.anchor(body, at))
                .contacts_enabled(false);
            if matches!(o.traits.motion, Motion::Motor(_)) {
                joint = joint.motor_velocity(real(MOTOR), real(MOTOR_FACTOR));
            }
            self.world.insert_impulse_joint(behind, body, joint);
        }
    }

    /// Something that never moves, to hang things on.
    fn wall(&mut self, at: Pt) -> RigidBodyHandle {
        let wall = RigidBodyBuilder::fixed().translation(to_metres(at));
        self.world.insert_body(wall)
    }

    /// A place as `body` sees it.
    fn anchor(&self, body: RigidBodyHandle, at: Pt) -> Vector {
        let at = to_metres(at);
        let place = self.world.bodies.get(body);
        place.map_or(at, |b| b.position().inverse_transform_point(at))
    }

    fn link(&mut self, o: &Object, bodies: &[(&Object, RigidBodyHandle)]) {
        if !matches!(o.traits.motion, Motion::Spring | Motion::Rope) {
            return;
        }
        let Some(ends) = ends_of(&o.shape) else {
            return;
        };
        let on = ends.map(|end| {
            let mut front = bodies.iter().rev();
            let (_, body) = front.find(|(other, _)| holds(other, end))?;
            Some((*body, self.anchor(*body, end)))
        });
        if let [Some((a, _)), Some((b, _))] = on
            && a == b
        {
            return;
        }
        let is_loose = |body: Option<(RigidBodyHandle, Vector)>| {
            body.and_then(|(b, _)| self.world.bodies.get(b))
                .is_some_and(|b| !b.is_fixed())
        };
        if !on.iter().any(|b| is_loose(*b)) {
            return;
        }
        let place = [0, 1].map(|i| on[i].unwrap_or_else(|| (self.wall(ends[i]), Vector::ZERO)));
        let length = ends[0].dist(ends[1]) / 1000.0;
        let [(a, at_a), (b, at_b)] = place;
        if o.traits.motion == Motion::Rope {
            let joint = RopeJointBuilder::new(real(length))
                .local_anchor1(at_a)
                .local_anchor2(at_b);
            self.world.insert_impulse_joint(a, b, joint);
        } else {
            let joint = SpringJointBuilder::new(real(length), real(STIFFNESS), real(CALMS))
                .local_anchor1(at_a)
                .local_anchor2(at_b);
            self.world.insert_impulse_joint(a, b, joint);
        }
        self.links.push(Link { id: o.id, ends, on });
    }

    /// Lets `seconds` pass.
    pub fn advance(&mut self, seconds: f64, controls: [Controls; PLAYERS], forces: &Forces) {
        self.left += seconds.clamp(0.0, 1.0);
        for _ in 0..MOST_STEPS {
            if self.left < 1.0 / STEPS {
                return;
            }
            self.left -= 1.0 / STEPS;
            self.step(controls, forces);
        }
        self.left = 0.0;
    }

    fn step(&mut self, controls: [Controls; PLAYERS], forces: &Forces) {
        self.steps += 1;
        let gravity = if self.is_plan {
            0.0
        } else {
            GRAVITY * forces.gravity
        };
        self.world.gravity = Vector::new(0.0, real(-gravity));
        if forces.is_slippery != self.was_slippery {
            self.was_slippery = forces.is_slippery;
            for (_, c) in self.world.colliders.iter_mut() {
                let times = if forces.is_slippery { 0.1 } else { 10.0 };
                c.set_friction(c.friction() * times);
            }
            // What rests may slide now.
            for (_, body) in self.world.bodies.iter_mut() {
                body.wake_up(true);
            }
        }
        self.is_scary = forces.is_scary;
        self.meet_rockets();
        self.push(gravity, forces);
        self.strike(forces.strike);
        for (i, controls) in controls.into_iter().enumerate() {
            if let Some(mut figure) = self.figures[i].take() {
                if controls != Controls::default() || figure.leaving_or_full() {
                    figure.idles.stop();
                } else {
                    self.idle(&mut figure, true);
                }
                self.frighten(&mut figure);
                self.move_on(&mut figure, controls, gravity, forces);
                self.figures[i] = (!figure.is_gone()).then_some(figure);
            }
        }
        self.live(gravity, forces);
        self.chat();
        self.paint();
        self.pet();
        self.blow_on();
        self.pass_time();
        self.lift();
        self.roam(gravity);
        self.drag_on(gravity);
        self.calm();
        self.world.step();
    }

    /// Everything that pushes besides gravity and other things.
    fn push(&mut self, gravity: f64, forces: &Forces) {
        let time = self.steps as f64 / STEPS;
        for (i, mover) in self.movers.iter().enumerate() {
            let Some(body) = self.world.bodies.get_mut(mover.body) else {
                continue;
            };
            if mover.motion == Motion::Slider {
                let far = f64::from(mover.size.x.max(mover.size.y)) / 2.0;
                let far = real(far * (time / SLIDES * std::f64::consts::TAU).sin());
                let by = if mover.size.x >= mover.size.y {
                    Vector::new(far, 0.0)
                } else {
                    Vector::new(0.0, far)
                };
                body.set_next_kinematic_translation(to_metres(mover.home) + by);
                continue;
            }
            if mover.motion == Motion::Fixed {
                continue;
            }
            let mass = f64::from(body.mass());
            let mut force = Vector::ZERO;
            if mover.motion == Motion::Propeller {
                force += if mover.rises {
                    body.position().rotation * Vector::Y * real(THRUST * mass * GRAVITY)
                } else {
                    Vector::Y * real(mass * gravity)
                };
            }
            if forces.wind > 0.0 {
                // By how much of it the wind meets.
                let meets = f64::from(mover.size.y).min(10.0);
                force += Vector::new(real(90.0 * meets * forces.wind), 0.0);
            }
            let blown = fans::blown_at(&self.fans, to_mm(body.translation()));
            if blown != Pt::default() {
                force += fans::push(mover, blown) * real(mass);
            }
            if forces.quake > 0.0 {
                let random = |k: u64| hash(self.steps ^ (i as u64) << 32 ^ k << 60) * 2.0 - 1.0;
                let hard = 40.0 * forces.quake.min(3.0) * mass;
                force += Vector::new(real(random(1) * hard), real(random(2) * hard * 0.5));
            }
            if forces.water > 0.0 && gravity > 0.0 {
                let half = f64::from(mover.size.y) / 2.0;
                let bottom = f64::from(body.translation().y) - half;
                let under = (forces.water / 1000.0 - bottom) / (2.0 * half).max(THIN);
                let under = under.clamp(0.0, 1.0);
                // As heavy as half its water: it floats half out of it.
                force += Vector::new(0.0, real(2.0 * mass * gravity * under));
                force -= body.linvel() * real(2.0 * mass * under);
            }
            body.reset_forces(false);
            let must_wake = blown != Pt::default()
                || forces.wind > 0.0
                || forces.quake > 0.0
                || forces.water > 0.0;
            body.add_force(force, must_wake || mover.motion == Motion::Propeller);
        }
        if (forces.gravity - 1.0).abs() > f64::EPSILON {
            self.world.wake_up_all(false);
        }
    }

    /// A rocket that someone has used goes off.
    fn set_off(&mut self, id: ObjectId) {
        let Some(mover) = self.movers.iter_mut().find(|m| m.id == id && m.waits) else {
            return;
        };
        (mover.waits, mover.rises, mover.motion) = (false, true, Motion::Propeller);
        let is_plan = self.is_plan;
        if let Some(body) = self.world.bodies.get_mut(mover.body) {
            body.set_linear_damping(real(AIR));
            body.set_angular_damping(real(4.0));
            if !is_plan {
                body.set_linvel(Vector::new(0.0, real(LEAVES)), true);
            }
            body.wake_up(true);
        }
    }

    /// Whoever comes up to a rocket sets it off.
    fn meet_rockets(&mut self) {
        let figures = self.figures.iter().flatten();
        let at: Vec<_> = figures
            .filter_map(|f| {
                let body = self.world.bodies.get(f.body)?;
                Some((body.translation(), real(f.height / 2.0)))
            })
            .collect();
        let met: Vec<_> = self
            .movers
            .iter()
            .filter(|m| m.waits)
            .filter(|m| {
                let Some(body) = self.world.bodies.get(m.body) else {
                    return false;
                };
                let there = body.translation();
                at.iter().any(|(someone, half)| {
                    let off = *someone - there;
                    off.x.abs() <= m.size.x / 2.0 + real(REACHES)
                        && off.y.abs() <= m.size.y / 2.0 + *half
                })
            })
            .map(|m| m.id)
            .collect();
        for id in met {
            self.set_off(id);
        }
    }

    /// Where every rocket that's off throws its gas out, and where that goes, millimetres.
    pub fn tails(&self) -> Vec<[Pt; 2]> {
        let off = self.movers.iter().filter(|m| m.rises && !m.waits);
        off.filter_map(|m| {
            let o = self.before.get(m.id)?;
            let body = self.world.bodies.get(m.body).filter(|_| is_rocket(o))?;
            let down = body.position().rotation * -Vector::Y;
            let tail = body.translation() + down * (m.size.y / 2.0);
            let to = tail + down * m.size.y;
            Some([to_mm(tail), to_mm(to)])
        })
        .collect()
    }

    /// The pointer goes to `at`, this far in `seconds`: what levitates there is pushed along.
    pub fn push_at(&mut self, at: Pt, by: Pt, seconds: f64) {
        let fast = Vector::new(real(by.x), real(-by.y)) / real(1000.0 * seconds.max(1e-3));
        let fast = fast.clamp_length_max(real(SHOVES));
        let [to, from] = [at, at - by].map(to_metres);
        for mover in self.movers.iter() {
            if mover.motion != Motion::Propeller {
                continue;
            }
            let Some(body) = self.world.bodies.get_mut(mover.body) else {
                continue;
            };
            let half = mover.size / 2.0 + Vector::splat(real(PUSHES));
            let is_on = |p: Vector| {
                let p = body.position().inverse_transform_point(p);
                p.x.abs() <= half.x && p.y.abs() <= half.y
            };
            // Also where a quick pointer was in between.
            let met = (0..=8)
                .map(|i| from.lerp(to, i as f32 / 8.0))
                .find(|p| is_on(*p));
            if let Some(met) = met {
                let more = fast - body.velocity_at_point(met);
                body.apply_impulse_at_point(more * body.mass() * real(SHOVED), met, true);
            }
        }
    }

    /// Lightning kicks the loose things it hits, once.
    fn strike(&mut self, strike: Option<(u64, f64)>) {
        let Some((number, x)) = strike.filter(|(number, _)| self.struck != Some(*number)) else {
            return;
        };
        self.struck = Some(number);
        for mover in self.movers.iter().filter(|m| m.motion == Motion::Loose) {
            let Some(body) = self.world.bodies.get_mut(mover.body) else {
                continue;
            };
            let off = f64::from(body.translation().x) - x / 1000.0;
            if !body.is_dynamic() || off.abs() > STRUCK + f64::from(mover.size.x) / 2.0 {
                continue;
            }
            let aside = if off < 0.0 { -1.0 } else { 1.0 };
            let kick = Vector::new(real(aside * KICKED.0), real(KICKED.1));
            body.set_linvel(body.linvel() + kick, true);
            body.set_angvel(real(-aside * 6.0), true);
        }
    }

    /// The drawing as it is now.
    pub fn posed(&self) -> Drawing {
        let mut drawing = self.moved();
        // Only while it plays: a door is drawn closed again.
        let stunts = self.figures.iter().flatten();
        let stunts: Vec<_> = stunts.filter_map(|f| self.stunt(f)).collect();
        if !stunts.is_empty() {
            drawing.repose(|o| {
                let (_, stunt) = stunts.iter().find(|(id, _)| *id == o.id)?;
                Some((stunt.shape(&o.shape), o.traits, o.painted(|p| stunt.at(p))))
            });
        }
        let mut figures = self.figures.iter().flatten();
        let is_climbed = figures.any(|f| f.climbs().is_some());
        let is_changed = !self.doors.is_empty()
            || !self.animals.is_empty()
            || !self.balloons.is_empty()
            || !self.emptied.is_empty()
            || !self.fans.is_empty()
            || !self.bicycles.is_empty()
            || !self.petted.is_empty()
            || self.movers.iter().any(|m| m.rolled != 0.0)
            || is_climbed;
        if is_changed {
            drawing.repose(|o| {
                let shape = self.changed(o).or_else(|| self.rustled(o))?;
                let is_balloon = self.balloons.iter().any(|b| b.id == o.id);
                let paint = if is_balloon {
                    o.painted(|p| carried(&o.shape, &shape, p))
                } else {
                    o.paint.clone()
                };
                Some((shape, o.traits, paint))
            });
        }
        for figure in self.figures.iter().flatten().filter(|f| f.id.is_none()) {
            if let Some(shape) = self.drawn(figure) {
                drawing.add_guest(figure.seen_as, figure.style, shape);
            }
        }
        for figure in self.figures.iter().flatten() {
            let Some((on, astride)) = self.astride(figure) else {
                continue;
            };
            let bicycle = drawing.get(on).map(|o| o.shape.pieces());
            let bicycle = bicycle.unwrap_or_default();
            drawing.repose(|o| {
                let lines = (o.id == figure.seen_as).then(|| o.shape.lines())?;
                let lines = astride.shown(&lines, &bicycle);
                Some((Shape::Figure { lines }, o.traits, o.paint.clone()))
            });
        }
        self.arrange(&mut drawing);
        self.hang_paintings(&mut drawing);
        drawing
    }

    /// Has it seen from there: only how it looks changes.
    pub fn look_from(&mut self, eye: Option<Eye>) {
        if self.eye != eye {
            self.eye = eye;
            // What stands still is then worked out once and not at every step.
            self.before.replace_each(|o| looked_at(o, eye));
        }
    }

    /// The words that are heard now, each with who or what says it: they're written over the
    /// drawing.
    pub fn words(&self) -> Vec<(ObjectId, Said)> {
        let mut words = Vec::new();
        for figure in self.figures.iter().flatten() {
            let is_whole = figure.above.is_none() && figure.air == 0.0 && figure.leaving.is_none();
            let Some(place) = self.placed(figure).filter(|_| is_whole) else {
                continue;
            };
            let said = figure.looks.says().into_iter();
            let said = said.filter_map(|word| word.said(&place));
            words.extend(said.map(|said| (figure.seen_as, said)));
        }
        for animal in &self.animals {
            let o = self.one_moved(animal.id);
            let said = o.and_then(|o| animal.says(&o.shape));
            words.extend(said.map(|said| (animal.id, said)));
        }
        words
    }

    /// Puts who's on something right in front of it, and what they carry in front of them.
    fn arrange(&self, drawing: &mut Drawing) {
        for figure in self.figures.iter().flatten() {
            let id = figure.seen_as;
            // A guest came from their chair, or beside the first player.
            let first = self.figures[0].as_ref().and_then(|f| f.id);
            let came = self.sitter.or(first).filter(|_| id == GUEST);
            if let Some(behind) = figure.on().or(came) {
                drawing.put_after(id, behind);
            }
            let held = figure.carries.map(|c| c.body());
            if let Some(held) = self.movers.iter().find(|m| Some(m.body) == held) {
                drawing.put_after(held.id, id);
            }
        }
        for animal in &self.animals {
            if let Some((who, _)) = animal.rubs {
                drawing.put_after(animal.id, who);
            }
        }
    }

    /// What someone hides, or what's bent out of its shape, in pieces without hollows; `None` if
    /// it's what its shape tells.
    pub fn pieces(&self, id: ObjectId) -> Option<Vec<Vec<Pt>>> {
        let mut figures = self.figures.iter().flatten();
        if let Some(figure) = figures.find(|f| f.seen_as == id) {
            if let Some((_, astride)) = self.astride(figure) {
                return Some(astride.near);
            }
            return Some(self.hides(figure).unwrap_or_default());
        }
        if self.bicycle(id).is_some() {
            // What's behind it hides what's behind them both.
            let astride = self.figures.iter().flatten();
            let astride = astride.filter_map(|f| self.astride(f));
            let mut pieces = self.bicycle_now(id)?.pieces();
            for (_, astride) in astride.filter(|(on, _)| *on == id) {
                pieces.extend(astride.far);
            }
            return Some(pieces);
        }
        let bent = |o: &Object, to: &dyn Fn(Pt) -> Pt| {
            let mut bent = Vec::new();
            for piece in o.shape.pieces() {
                // In triangles, as a bent piece may have hollows.
                for w in piece.windows(2).skip(1) {
                    bent.push(hull(&[to(piece[0]), to(w[0]), to(w[1])]));
                }
            }
            bent.retain(|piece| piece.len() > 2);
            bent
        };
        if let Some(animal) = self.animals.iter().find(|a| a.id == id) {
            let o = self.one_moved(id)?;
            return Some(self.before_legs(animal, animal.pieces(&o.shape)));
        }
        if let Some(to) = self.petted(id) {
            return Some(bent(&*self.one_moved(id)?, &to));
        }
        let o = self.before.get(id)?;
        let to = self.rustles(o)?;
        Some(bent(o, &to))
    }

    /// Whether this is someone, a guest too.
    pub fn is_someone(&self, id: ObjectId) -> bool {
        self.figures.iter().flatten().any(|f| f.seen_as == id)
    }

    /// Something that isn't someone, where it is now.
    fn one_moved(&self, id: ObjectId) -> Option<Arc<Object>> {
        let o = self.before.get(id)?;
        let Some(mover) = self.movers.iter().find(|m| m.id == id) else {
            return Some(Arc::new(o.clone()));
        };
        let pose = self.world.bodies.get(mover.body)?.position();
        let (shape, traits, paint) = posed(o, mover.home, pose, mover.is_mirrored)?;
        let new = Arc::new(Object {
            shape,
            traits,
            paint,
            ..o.clone()
        });
        Some(looked_at(&new, self.eye).unwrap_or(new))
    }

    fn moved(&self) -> Drawing {
        let mut drawing = self.before.clone();
        let mut moved = std::collections::HashMap::with_capacity(self.movers.len());
        for mover in &self.movers {
            if let Some(body) = self.world.bodies.get(mover.body) {
                moved.insert(mover.id, (mover.home, *body.position(), mover.is_mirrored));
            }
        }
        let links = self.links.iter().map(|link| (link.id, link));
        let links: std::collections::HashMap<_, _> = links.collect();
        drawing.repose(|o| {
            if self.is_away(o.id) {
                return None;
            }
            if let Some((home, pose, is_mirrored)) = moved.get(&o.id) {
                let (shape, traits, paint) = posed(o, *home, pose, *is_mirrored)?;
                let Some(up) = self.lifted(o.id, &shape) else {
                    return Some((shape, traits, paint));
                };
                let paint = paint.map(|p| p.map(|p| carried(&shape, &up, p)));
                return Some((up, traits, paint));
            }
            if let Some(link) = links.get(&o.id) {
                return Some((self.linked(link, &o.shape), o.traits, o.paint.clone()));
            }
            let mut figures = self.figures.iter().flatten();
            let figure = figures.find(|f| f.id == Some(o.id))?;
            // Paint goes with their feet, whatever they do.
            let foot = self.foot(figure)? + pt(0.0, figure.sinks());
            let paint = if let Some(above) = &figure.above {
                let to = foot - pt(0.0, figure.below());
                o.painted(|p| p.turned(above.turned(), above.home) + to - above.home)
            } else {
                let b = o.shape.frame();
                let from = pt(b.center().x, b.max.y);
                o.painted(|p| foot + (p - from) * figure.grown())
            };
            Some((self.drawn(figure)?, o.traits, paint))
        });
        for (id, (home, pose, is_mirrored)) in &moved {
            let is_lifted = |o: &Object| self.lifted(*id, &o.shape).is_some();
            let Some(now) = drawing.get(*id).filter(|o| !is_lifted(o)) else {
                continue;
            };
            // Not what nobody moved, or went out of the world.
            if self.before.get(*id).is_some_and(|o| o.shape != now.shape) {
                let f = |p| goes(*home, pose, *is_mirrored, p);
                drawing.lead_notes(&self.before, *id, f);
            }
        }
        drawing.replace_each(|o| looked_at(o, self.eye));
        drawing
    }

    /// The drawing with everything where it is now, but for the figure's pose: they stand
    /// there as they were drawn.
    pub fn kept(&self) -> Drawing {
        let mut drawing = self.moved();
        drawing.repose(|o| {
            let motion = Motion::Fixed;
            let was_still = self.boarded.contains(&o.id);
            was_still.then(|| {
                (
                    o.shape.clone(),
                    Traits { motion, ..o.traits },
                    o.paint.clone(),
                )
            })
        });
        for figure in self.figures.iter().flatten() {
            let Some((id, foot)) = figure.id.zip(self.foot(figure)) else {
                continue;
            };
            if let Some(above) = &figure.above {
                let (from, turn) = (above.home, above.turned() - above.glance);
                let to = foot - pt(0.0, figure.below());
                let has_stayed = turn.abs() < NEARLY && to.dist(from) < STAYED;
                let (to, turn) = if has_stayed { (from, 0.0) } else { (to, turn) };
                let f = |p: Pt| p.turned(turn, from) + to - from;
                drawing.repose(|o| {
                    let o = self.before.get(o.id).filter(|o| o.id == id)?;
                    let shape = o.shape.turned(turn, from).map(|p| p + to - from);
                    Some((shape, o.traits.map(f), o.painted(f)))
                });
                continue;
            }
            drawing.repose(|o| {
                let o = self.before.get(o.id).filter(|o| o.id == id)?;
                let b = o.shape.frame();
                let mut by = foot + pt(0.0, figure.sinks()) - pt(b.center().x, b.max.y);
                if by.y.abs() < HOVERS {
                    by.y = 0.0;
                }
                if by.len() < STAYED {
                    return Some((o.shape.clone(), o.traits, o.paint.clone()));
                }
                Some((o.shape.map(|p| p + by), o.traits, o.painted(|p| p + by)))
            });
        }
        // Whose eye saw it is no part of the drawing.
        drawing.replace_each(|o| looked_at(o, None));
        drawing
    }

    /// A spring or rope between where its ends are now.
    fn linked(&self, link: &Link, shape: &Shape) -> Shape {
        between(shape, link.ends, self.ends_now(link))
    }

    /// Where the ends of a spring or rope are now.
    fn ends_now(&self, link: &Link) -> [Pt; 2] {
        [0, 1].map(|i| {
            let place = link.on[i].and_then(|(body, at)| {
                let body = self.world.bodies.get(body)?;
                Some(to_mm(body.position().transform_point(at)))
            });
            place
                .filter(|p| p.is_within(crate::drawing::REACH))
                .unwrap_or(link.ends[i])
        })
    }
}

/// `shape` with its two `ends` moved, stretched along but not across.
fn between(shape: &Shape, ends: [Pt; 2], now: [Pt; 2]) -> Shape {
    let (was, is) = (ends[1] - ends[0], now[1] - now[0]);
    let (long, longer) = (was.len().max(1e-6), is.len().max(1e-6));
    let (u, v) = (was * (1.0 / long), is * (1.0 / longer));
    shape.map(|p| {
        let d = p - ends[0];
        let along = (d.x * u.x + d.y * u.y) * longer / long;
        let aside = d.y * u.x - d.x * u.y;
        now[0] + v * along + pt(-v.y, v.x) * aside
    })
}

/// A turn of nearly a quarter, a half or none as exactly that: what lies flat is off by a
/// hair, and could then only be scaled as something askew.
fn upright(turn: f64) -> f64 {
    let quarter = (turn / 90.0).round() * 90.0;
    if (turn - quarter).abs() < NEARLY {
        quarter
    } else {
        turn
    }
}

fn posed(
    o: &Object,
    home: Pt,
    pose: &Pose,
    is_mirrored: bool,
) -> Option<(Shape, Traits, Option<Paint>)> {
    let (at, turn) = pose_of(pose);
    // What went out of the world stays at its edge.
    if !at.is_within(crate::drawing::REACH / 2.0) || !turn.is_finite() {
        return None;
    }
    // What nobody moved is exactly where it was, not where rounding put it.
    if turn == 0.0 && !is_mirrored && at.dist(home) < UNMOVED {
        return Some((o.shape.clone(), o.traits, o.paint.clone()));
    }
    let f = |p: Pt| goes(home, pose, is_mirrored, p);
    let shape = if is_mirrored {
        o.shape.flipped(false, home)
    } else {
        o.shape.clone()
    };
    Some((
        shape.turned(turn, home).map(|p| p + at - home),
        o.traits.map(f),
        o.painted(f),
    ))
}

/// Where a body is, millimetres, and how far it's turned, degrees clockwise.
fn pose_of(pose: &Pose) -> (Pt, f64) {
    let turn = upright(-f64::from(pose.rotation.angle()).to_degrees());
    (to_mm(pose.translation), turn)
}

/// Where a point on something is that was at `home`.
fn goes(home: Pt, pose: &Pose, is_mirrored: bool, p: Pt) -> Pt {
    let (at, turn) = pose_of(pose);
    let p = if is_mirrored {
        pt(2.0 * home.x - p.x, p.y)
    } else {
        p
    };
    p.turned(turn, home) + at - home
}

/// Whether it bounces and rolls.
fn is_round(shape: &Shape) -> bool {
    matches!(shape, Shape::Ellipse { .. }) || shape.model().is_some_and(|m| m.kind().is_round())
}

/// Where a tree is climbed: from the foot of its trunk up to where one can sit in it.
fn trunk(o: &Object) -> Option<Role> {
    let b = o.shape.bounds();
    let low = b.max.y - b.height() * 0.02;
    let lines = o.shape.lines();
    let foot = Bounds::around(lines.iter().flatten().copied().filter(|p| p.y >= low))?;
    let x = foot.center().x;
    let high = b.height() * walker::TREETOP;
    Some(Role {
        what: Use::Tree,
        from: pt(x, b.max.y),
        to: pt(x, b.max.y - high),
    })
}

/// An object as physics sees it, about its middle; `None` if nothing's left of it.
fn solid(o: &Object, home: Pt, half: f32, moves: bool, room: &mut usize) -> Option<SharedShape> {
    let local = |p: &Pt| to_metres(*p - home);
    let frame = o.shape.frame();
    let size = Vector::new(real(frame.width() / 2000.0), real(frame.height() / 2000.0));
    let hull = |points: &[Pt]| {
        // Rapier's own panics when they're all in one place or on one line.
        let points: Vec<Pt> = points.iter().map(|p| *p - home).collect();
        let around = hull(&points);
        let area: f64 = (0..around.len())
            .map(|i| (around[i], around[(i + 1) % around.len()]))
            .map(|(a, b)| a.x * b.y - b.x * a.y)
            .sum();
        // Upside down here, so the other way round.
        let points = around.iter().rev().map(|p| to_metres(*p)).collect();
        (area.abs() > FLAT)
            .then(|| SharedShape::convex_polyline(points))
            .flatten()
    };
    let lines = o.shape.lines();
    let whole = match &o.shape {
        // Only an outline: a room has space inside.
        Shape::Rect { .. } | Shape::Ellipse { .. } | Shape::Polygon { .. } if !moves => None,
        Shape::Rect { turn, .. }
        | Shape::Picture { turn, .. }
        | Shape::Text { turn, .. }
        | Shape::Screen { turn, .. } => {
            let size = size.max(Vector::splat(half));
            let turned = Pose::new(Vector::ZERO, real(-turn.to_radians()));
            Some(SharedShape::compound(vec![(
                turned,
                SharedShape::cuboid(size.x, size.y),
            )]))
        }
        // Its sides are flat pieces, so it's a hair less wide than high.
        shape if is_round(shape) && moves && (size.x - size.y).abs() < size.x * 0.02 => {
            Some(SharedShape::ball(size.x.max(half)))
        }
        Shape::Ellipse { .. } => lines.first().and_then(|l| hull(l)),
        Shape::Polygon { points } if is_convex(points) => hull(points),
        // What moves is one lump: its lines alone would weigh nothing.
        Shape::Figure { .. } | Shape::Symbol { .. } | Shape::Model(_) if moves => {
            let points: Vec<Pt> = lines.iter().flatten().copied().collect();
            hull(&points)
        }
        // A block, or it would be made of thousands of lines.
        Shape::Model(model) if is_lump(model.kind()) => {
            let points: Vec<Pt> = lines.iter().flatten().copied().collect();
            hull(&points)
        }
        _ => None,
    };
    if whole.is_some() {
        return whole;
    }
    let mut pieces = Vec::new();
    for line in &lines {
        let line = simplify(line, STRAIGHTENED);
        if let [only] = line.as_slice() {
            pieces.push((Pose::from_translation(local(only)), SharedShape::ball(half)));
        }
        for w in line.windows(2).filter(|w| w[0] != w[1]) {
            let piece = SharedShape::capsule(local(&w[0]), local(&w[1]), half);
            pieces.push((Pose::IDENTITY, piece));
        }
    }
    pieces.truncate(*room);
    *room -= pieces.len();
    (!pieces.is_empty()).then(|| SharedShape::compound(pieces))
}

fn is_convex(points: &[Pt]) -> bool {
    let n = points.len();
    let mut turns = (0..n).map(|i| {
        let [a, b, c] = [0, 1, 2].map(|k| points[(i + k) % n]);
        (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x)
    });
    // A star turns one way too, but more than once around.
    let around: f64 = (0..n)
        .map(|i| {
            let [a, b, c] = [0, 1, 2].map(|k| points[(i + k) % n]);
            let (u, v) = (b - a, c - b);
            (u.x * v.y - u.y * v.x).atan2(u.x * v.x + u.y * v.y)
        })
        .sum();
    let first = turns.clone().find(|t| *t != 0.0).unwrap_or(0.0);
    turns.all(|t| t * first >= 0.0) && around.abs() < std::f64::consts::TAU * 1.5
}

/// Whether it's one lump, also while it stands still.
fn is_lump(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Form | Kind::Text | Kind::Block | Kind::Cylinder | Kind::Roll
    )
}

/// Whether what levitates goes up by itself: only a balloon and a rocket.
fn rises(o: &Object) -> bool {
    let kind = o.shape.model().map(Model::kind);
    matches!(kind, Some(Kind::Balloon | Kind::Rocket))
}

fn is_rocket(o: &Object) -> bool {
    o.shape.model().is_some_and(|m| m.kind() == Kind::Rocket)
}

/// Whether something at `at` is held by `o`: on its lines, or inside it.
fn holds(o: &Object, at: Pt) -> bool {
    let near = HOLDS + o.style.width / 2.0;
    let is_solid = o.traits.motion != Motion::Fixed;
    o.shape.lines().iter().any(|line| {
        polyline_distance(at, line) <= near
            || (line.first() == line.last() || is_solid) && is_inside(line, at)
    })
}

/// Whether a line's shape, closed, is around `p`.
fn is_inside(line: &[Pt], p: Pt) -> bool {
    let mut inside = false;
    let mut last = line.last().copied().unwrap_or_default();
    for q in line {
        if (q.y > p.y) != (last.y > p.y)
            && p.x < (last.x - q.x) * (p.y - q.y) / (last.y - q.y) + q.x
        {
            inside = !inside;
        }
        last = *q;
    }
    inside
}

/// Where a line begins and ends.
fn ends_of(shape: &Shape) -> Option<[Pt; 2]> {
    let lines = shape.lines();
    let line = lines.first()?;
    let ends = [*line.first()?, *line.last()?];
    (ends[0] != ends[1]).then_some(ends)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::THINGS;
    use crate::drawing::{Rgb, Style};
    use crate::mesh::View;

    pub(super) const STYLE: Style = Style {
        color: Rgb::WHITE,
        width: 5.0,
        dash: crate::dash::Dash::Solid,
        heads: crate::heads::Heads::None,
    };

    /// Things of the catalog with their places, and something else. A person walks.
    pub(super) fn scene(things: &[(&str, f64)], also: Option<Shape>) -> (Play, Vec<ObjectId>) {
        let mut d = Drawing::default();
        let ids = things.iter().map(|(word, x)| {
            let thing = THINGS.iter().find(|t| t.words.contains(word));
            // A box is drawn, not taken from the catalog.
            let (shape, traits) = thing.map_or_else(
                || drawn_box(*x),
                |thing| thing.placed(pt(*x, 0.0), None).remove(0),
            );
            d.add_with(STYLE, shape, traits)
        });
        let ids: Vec<_> = ids.collect();
        if let Some(also) = also {
            d.add(STYLE, also);
        }
        let person = things.iter().position(|(word, _)| *word == "person");
        (Play::new(&d, false, person.map(|i| ids[i])), ids)
    }

    /// A loose square of 50 cm on the floor.
    pub(super) fn drawn_box(x: f64) -> (Shape, Traits) {
        (rect(x - 250.0, -500.0, 500.0, 500.0), moving(Motion::Loose))
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Shape {
        Shape::Rect {
            a: pt(x, y),
            b: pt(x + w, y + h),
            turn: 0.0,
        }
    }

    fn moving(motion: Motion) -> Traits {
        Traits {
            motion,
            ..Traits::default()
        }
    }

    fn run(play: &mut Play, seconds: f64, controls: Controls) {
        for _ in 0..(seconds * STEPS) as u32 {
            play.step([controls, Controls::default()], &Forces::default());
        }
    }

    fn middle(drawing: &Drawing, id: ObjectId) -> Pt {
        drawing.get(id).unwrap().shape.bounds().center()
    }

    #[test]
    fn a_rocket_stands_until_someone_uses_it() {
        let mut d = Drawing::default();
        let rocket = Model::new(Kind::Rocket, View::Front, pt(0.0, 0.0), 0);
        let mut traits = moving(Motion::Propeller);
        traits.locked = false;
        let id = d.add_with(STYLE, Shape::Model(rocket), traits);
        let mut play = Play::new(&d, false, None);
        let was = middle(&play.posed(), id);
        run(&mut play, 2.0, Controls::default());
        assert!(middle(&play.posed(), id).dist(was) < 100.0);
        assert!(play.tails().is_empty());
        play.grab(id, was);
        play.drop_it();
        run(&mut play, 1.0, Controls::default());
        assert!(middle(&play.posed(), id).y < was.y - 500.0);
        let [[tail, to]] = play.tails()[..] else {
            panic!("no gas");
        };
        assert!(to.y > tail.y);
    }

    #[test]
    fn what_levitates_hovers_until_it_is_pushed() {
        let mut d = Drawing::default();
        let shape = Shape::Rect {
            a: pt(-200.0, -400.0),
            b: pt(200.0, 0.0),
            turn: 0.0,
        };
        let id = d.add_with(STYLE, shape, moving(Motion::Propeller));
        let mut play = Play::new(&d, false, None);
        let still = [Controls::default(); PLAYERS];
        let wait = |play: &mut Play| {
            for _ in 0..600 {
                play.advance(1.0 / 60.0, still, &Forces::default());
            }
        };
        wait(&mut play);
        let at = middle(&play.posed(), id);
        // Off the floor, and not away.
        assert!(
            at.y < -500.0 && at.y > -1500.0 && at.x.abs() < 50.0,
            "{at:?}"
        );
        play.push_at(at, pt(30.0, 0.0), 1.0 / 60.0);
        wait(&mut play);
        let now = middle(&play.posed(), id);
        assert!(now.x > at.x + 300.0, "{now:?}");
        // Nobody pushes from beside it.
        play.push_at(now + pt(2000.0, 0.0), pt(30.0, 0.0), 1.0 / 60.0);
        let was = middle(&play.posed(), id);
        wait(&mut play);
        assert!((middle(&play.posed(), id).x - was.x).abs() < 100.0);
    }

    #[test]
    fn a_ceiling_holds_what_flies_and_who_jumps() {
        let mut d = Drawing::default();
        let thing = |word: &str, x: f64| {
            let mut things = crate::catalog::THINGS.iter();
            let thing = things.find(|t| t.words.contains(&word)).unwrap();
            thing.placed(pt(x, 0.0), None).remove(0)
        };
        let mut add = |(shape, traits)| d.add_with(STYLE, shape, traits);
        let balloon = add(thing("balloon", 1500.0));
        let person = add(thing("person", 0.0));
        let sight = Bounds::of(pt(-3000.0, -2500.0), pt(3000.0, 0.0));
        for (ceiling, stops) in [(Some(-2000.0), true), (None, false)] {
            let mut play = Play::new(&d, false, Some(person));
            play.keep_within(sight, ceiling);
            let jump = Controls {
                jump: true,
                ..Controls::default()
            };
            let mut top = 0.0_f64;
            for _ in 0..600 {
                play.advance(1.0 / 60.0, [jump, Controls::default()], &Forces::default());
                top = top.min(play.figure_at(0).unwrap().y);
            }
            let y = play.posed().get(balloon).unwrap().shape.bounds().min.y;
            assert_eq!(y > -2050.0, stops, "{y}");
            // The middle of someone 1.83 m tall, with their head there.
            assert_eq!(top > -1100.0, stops, "{top}");
        }
    }

    #[test]
    fn who_is_higher_than_the_room_leaves_the_rest_under_the_ceiling() {
        let mut d = Drawing::default();
        let mut add = |word: &str, x: f64| {
            let mut things = crate::catalog::THINGS.iter();
            let thing = things.find(|t| t.words.contains(&word)).unwrap();
            let (shape, traits) = thing.placed(pt(x, 0.0), None).remove(0);
            d.add_with(STYLE, shape, traits)
        };
        let [balloon, person] = [add("balloon", 1500.0), add("person", 0.0)];
        let mut play = Play::new(&d, false, Some(person));
        let sight = Bounds::of(pt(-3000.0, -2500.0), pt(3000.0, 0.0));
        play.keep_within(sight, Some(-1500.0));
        let start = play.figure_at(0).unwrap();
        let run = |play: &mut Play, controls| {
            for _ in 0..240 {
                let all = [controls, Controls::default()];
                play.advance(1.0 / 60.0, all, &Forces::default());
            }
        };
        // Someone who ducks can get up again, and walk.
        let duck = Controls {
            crouch: true,
            ..Controls::default()
        };
        run(&mut play, duck);
        run(&mut play, Controls::default());
        let at = play.figure_at(0).unwrap();
        assert!(at.dist(start) < 30.0, "{at:?} {start:?}");
        let walk = Controls {
            across: -1.0,
            ..Controls::default()
        };
        run(&mut play, walk);
        assert!(play.figure_at(0).unwrap().x < at.x - 1000.0);
        let top = play.posed().get(balloon).unwrap().shape.bounds().min.y;
        assert!((top + 1500.0).abs() < 50.0, "{top}");
    }

    #[test]
    fn a_ball_falls_to_the_floor_and_rolls_down_a_ramp() {
        let mut d = Drawing::default();
        let ramp = Shape::Line {
            a: pt(0.0, -1000.0),
            b: pt(2000.0, 0.0),
        };
        d.add(STYLE, ramp);
        let ball = Shape::Ellipse {
            a: pt(100.0, -1500.0),
            b: pt(320.0, -1280.0),
            turn: 0.0,
        };
        let ball = d.add_with(STYLE, ball, moving(Motion::Loose));
        let mut play = Play::new(&d, false, None);
        run(&mut play, 3.0, Controls::default());
        let now = play.posed();
        let at = middle(&now, ball);
        assert!(at.x > 2000.0, "{at:?}");
        assert!((at.y + 110.0).abs() < 15.0, "{at:?}");
        assert_eq!(now.objects()[0], d.objects()[0], "the ramp stays");
    }

    #[test]
    fn a_door_hung_on_a_wall_turns_about_its_hinge_and_a_motor_by_itself() {
        let mut d = Drawing::default();
        let wall = Shape::Line {
            a: pt(0.0, -3000.0),
            b: pt(0.0, 0.0),
        };
        d.add(STYLE, wall);
        let hinge = pt(0.0, -2000.0);
        let flap = d.add_with(
            STYLE,
            rect(0.0, -2050.0, 1000.0, 100.0),
            moving(Motion::Hinge(hinge)),
        );
        let wheel = rect(3000.0, -2050.0, 1000.0, 100.0);
        let wheel = d.add_with(STYLE, wheel, moving(Motion::Motor(pt(3500.0, -2000.0))));
        let mut play = Play::new(&d, false, None);
        run(&mut play, 0.4, Controls::default());
        let now = play.posed();
        assert!(middle(&now, flap).y > -1600.0, "it swings down");
        let far = middle(&now, flap).dist(hinge);
        assert!((far - 500.0).abs() < 20.0, "{far}");
        let turned = now.get(wheel).unwrap().shape.turn();
        assert!(
            (turned - 36.0).abs() < 5.0,
            "a turn in four seconds: {turned}"
        );
        assert!(middle(&now, wheel).dist(pt(3500.0, -2000.0)) < 5.0);
    }

    #[test]
    fn a_rope_holds_and_a_spring_carries() {
        for motion in [Motion::Rope, Motion::Spring] {
            let mut d = Drawing::default();
            let line = Shape::Line {
                a: pt(500.0, -3000.0),
                b: pt(500.0, -2000.0),
            };
            let line = d.add_with(STYLE, line, moving(motion));
            let load = rect(400.0, -2000.0, 200.0, 200.0);
            let load = d.add_with(STYLE, load, moving(Motion::Loose));
            let mut play = Play::new(&d, false, None);
            run(&mut play, 4.0, Controls::default());
            let now = play.posed();
            let at = middle(&now, load);
            assert!((-1950.0..-1700.0).contains(&at.y), "{motion:?} {at:?}");
            let ends = ends_of(&now.get(line).unwrap().shape).unwrap();
            assert!((ends[1].y - (at.y - 100.0)).abs() < 10.0, "{ends:?} {at:?}");
        }
    }

    #[test]
    fn feet_touch_the_floor_from_the_start() {
        for id in ["person", "child"] {
            let (mut play, ids) = scene(&[(id, 0.0)], None);
            let low = |play: &Play| play.posed().get(ids[0]).unwrap().shape.bounds().max.y;
            for _ in 0..5 {
                assert!(low(&play).abs() < 3.0, "{id}: {}", low(&play));
                run(&mut play, 0.3, Controls::default());
            }
        }
    }

    #[test]
    fn someone_walks_over_a_step_but_not_through_a_wall() {
        let mut d = Drawing::default();
        let b = Symbol::Person.standing_at(0.0);
        let person = Shape::Symbol {
            symbol: Symbol::Person,
            a: b.min,
            b: b.max,
            turn: 0.0,
            mirrored: false,
        };
        let id = d.add(STYLE, person);
        d.add(STYLE, rect(1500.0, -150.0, 1000.0, 150.0));
        d.add(STYLE, rect(5000.0, -2500.0, 200.0, 2500.0));
        let mut play = Play::new(&d, false, Some(id));
        assert!(play.has_figure(0));
        let right = Controls {
            across: 1.0,
            ..Controls::default()
        };
        run(&mut play, 0.5, right);
        let x = play.figure_at(0).unwrap().x;
        assert!((x - 700.0).abs() < 50.0, "{x}");
        run(&mut play, 6.0, right);
        let at = play.figure_at(0).unwrap();
        assert!((4500.0..5000.0).contains(&at.x), "{at:?}");
        assert!((at.y + 915.0).abs() < 60.0, "{at:?}");
        let jump = Controls {
            jump: true,
            ..Controls::default()
        };
        run(&mut play, 0.3, jump);
        let up = at.y - play.figure_at(0).unwrap().y;
        assert!((400.0..600.0).contains(&up), "{up}");
        let kept = play.kept();
        assert!(can_walk(kept.get(id).unwrap(), false));
    }

    #[test]
    fn a_room_has_space_inside_and_locked_people_stay() {
        let b = Symbol::Person.standing_at(0.0);
        let person = Shape::Symbol {
            symbol: Symbol::Person,
            a: b.min,
            b: b.max,
            turn: 0.0,
            mirrored: false,
        };
        let mut d = Drawing::default();
        d.add(STYLE, rect(-3000.0, -4000.0, 6000.0, 4000.0));
        let id = d.add(STYLE, person.clone());
        let ball = Shape::Ellipse {
            a: pt(-2000.0, -1220.0),
            b: pt(-1780.0, -1000.0),
            turn: 0.0,
        };
        let ball = d.add_with(STYLE, ball, moving(Motion::Loose));
        let right = Controls {
            across: 1.0,
            ..Controls::default()
        };
        let mut play = Play::new(&d, false, Some(id));
        run(&mut play, 3.0, right);
        let at = play.figure_at(0).unwrap();
        assert!((2500.0..3000.0).contains(&at.x), "to the wall: {at:?}");
        assert!((middle(&play.posed(), ball).y + 110.0).abs() < 20.0);
        let mut d = Drawing::default();
        let locked = Traits {
            locked: true,
            ..Traits::default()
        };
        let id = d.add_with(STYLE, person, locked);
        assert!(!Play::new(&d, false, Some(id)).has_figure(0));
    }

    #[test]
    fn someone_in_front_of_a_picture_walks_away_from_it() {
        let b = Symbol::Person.standing_at(0.0);
        let person = Shape::Symbol {
            symbol: Symbol::Person,
            a: b.min,
            b: b.max,
            turn: 0.0,
            mirrored: false,
        };
        let photo = Shape::Picture {
            picture: crate::picture::PictureId::of(b""),
            a: pt(-1500.0, -2500.0),
            b: pt(1500.0, 0.0),
            turn: 0.0,
            mirrored: false,
            inverted: false,
        };
        let mut d = Drawing::default();
        d.add(STYLE, photo);
        let id = d.add(STYLE, person);
        let mut play = Play::new(&d, false, Some(id));
        let right = Controls {
            across: 1.0,
            ..Controls::default()
        };
        run(&mut play, 2.0, right);
        let at = play.figure_at(0).unwrap();
        assert!(at.x > 2500.0 && (at.y + 915.0).abs() < 60.0, "{at:?}");
    }

    #[test]
    fn what_lies_flat_is_kept_upright() {
        let mut d = Drawing::default();
        let shape = rect(0.0, -800.0, 700.0, 500.0);
        let id = d.add_with(STYLE, shape, moving(Motion::Loose));
        let mut play = Play::new(&d, false, None);
        run(&mut play, 3.0, Controls::default());
        assert_eq!(play.kept().get(id).unwrap().shape.turn(), 0.0);
    }

    #[test]
    fn the_catalogs_person_from_above_walks_and_passes_under_trees() {
        let thing = |id: &str| crate::catalog::THINGS.iter().find(|t| t.id == id).unwrap();
        let mut d = Drawing::default();
        let mut add = |id: &str, at: Pt| {
            let (shape, traits) = thing(id).placed_as(at, None, 0, View::Above).remove(0);
            d.add_with(STYLE, shape, traits)
        };
        let id = add("thing-person", pt(0.0, 0.0));
        add("thing-tree", pt(2500.0, 0.0));
        let mut play = Play::new(&d, true, Some(id));
        let right = Controls {
            across: 1.0,
            ..Controls::default()
        };
        run(&mut play, 4.0, right);
        let at = play.figure_at(0).unwrap();
        assert!(at.x > 5000.0 && at.y.abs() < 1.0, "{at:?}");
        // They look the way they went: higher than wide.
        for now in [play.posed(), play.kept()] {
            let b = now.get(id).unwrap().shape.bounds();
            assert!(b.height() > 1.5 * b.width(), "{b:?}");
            assert!(b.center().dist(at) < 120.0, "{b:?} {at:?}");
        }
        play.join(STYLE);
        run(&mut play, 1.0, Controls::default());
        let guest = play.posed().get(GUEST).unwrap().shape.bounds();
        assert!(guest.width() < 900.0 && guest.height() < 900.0, "{guest:?}");
    }

    /// Points in one place, on one line, or nearly: Rapier's own hull panics on those.
    #[test]
    fn loose_things_of_odd_points_do_no_harm() {
        for n in 0..300_u64 {
            let random = |k: u64| hash(n << 8 ^ k) - 0.5;
            let size = 10.0_f64.powf(random(1) * 16.0);
            let flat = 10.0_f64.powf(random(2) * 24.0 - 6.0);
            let at = pt(random(3), random(4)) * 10.0_f64.powf(random(5) * 14.0);
            let points = (0..3 + n % 5).map(|i| {
                let across = random(10 + i) * size;
                at + pt(across, across * 0.3 + random(20 + i) * size * flat.min(1.0))
            });
            let line: Vec<Pt> = points.collect();
            let shape = if n % 2 == 0 {
                Shape::Figure { lines: vec![line] }
            } else {
                Shape::Polygon { points: line }
            };
            let mut d = Drawing::default();
            d.add_with(STYLE, shape, moving(Motion::Loose));
            let mut play = Play::new(&d, n % 3 == 0, None);
            run(&mut play, 0.1, Controls::default());
        }
    }

    #[test]
    fn someone_seen_from_above_walks_any_way() {
        let b = Symbol::Person.standing_at(0.0);
        let person = Shape::Symbol {
            symbol: Symbol::Person,
            a: b.min,
            b: b.max,
            turn: 0.0,
            mirrored: false,
        };
        let mut d = Drawing::default();
        let id = d.add(STYLE, person);
        let mut play = Play::new(&d, true, Some(id));
        let up = Controls {
            along: -1.0,
            ..Controls::default()
        };
        run(&mut play, 0.5, up);
        assert!(
            play.figures[0]
                .as_ref()
                .is_some_and(|f| f.is_moving && f.is_grounded)
        );
    }

    #[test]
    fn nobody_walks_off_the_picture() {
        for (is_plan, controls) in [
            (
                false,
                Controls {
                    across: 1.0,
                    run: true,
                    ..Controls::default()
                },
            ),
            (
                true,
                Controls {
                    across: -1.0,
                    along: -1.0,
                    ..Controls::default()
                },
            ),
        ] {
            let mut d = Drawing::default();
            let b = Symbol::Person.standing_at(0.0);
            let id = d.add(
                STYLE,
                Shape::Symbol {
                    symbol: Symbol::Person,
                    a: b.min,
                    b: b.max,
                    turn: 0.0,
                    mirrored: false,
                },
            );
            let mut play = Play::new(&d, is_plan, Some(id));
            let sight = Bounds::of(pt(-2000.0, -3000.0), pt(2000.0, 1000.0));
            play.keep_within(sight, None);
            for _ in 0..600 {
                play.advance(
                    1.0 / 60.0,
                    [controls, Controls::default()],
                    &Forces::default(),
                );
            }
            let at = play.figure_at(0).unwrap();
            assert!(sight.contains(&Bounds::of(at, at)), "{at:?}");
            assert!(at.x.abs() > 1000.0, "{at:?}");
        }
    }

    #[test]
    fn lightning_kicks_what_it_hits_once() {
        let (mut play, ids) = scene(&[("ball", 0.0), ("box", 3000.0)], None);
        run(&mut play, 0.5, Controls::default());
        let was = ids.clone().into_iter().map(|id| middle(&play.posed(), id));
        let was: Vec<_> = was.collect();
        let forces = Forces {
            strike: Some((3, 100.0)),
            ..Forces::default()
        };
        let mut high = 0.0_f64;
        for _ in 0..90 {
            play.advance(1.0 / 59.0, [Controls::default(); PLAYERS], &forces);
            high = high.max(was[0].y - middle(&play.posed(), ids[0]).y);
        }
        assert!((800.0..1300.0).contains(&high), "{high}");
        assert!((was[1].y - middle(&play.posed(), ids[1]).y).abs() < 5.0);
    }

    #[test]
    fn events_push_float_and_let_go() {
        let mut d = Drawing::default();
        let box_ = d.add_with(
            STYLE,
            rect(0.0, -500.0, 500.0, 500.0),
            moving(Motion::Loose),
        );
        let floats = Forces {
            water: 2000.0,
            ..Forces::default()
        };
        let mut play = Play::new(&d, false, None);
        for _ in 0..600 {
            play.step([Controls::default(); PLAYERS], &floats);
        }
        let y = middle(&play.posed(), box_).y;
        assert!((y + 2000.0).abs() < 100.0, "{y}");
        let quake = Forces {
            quake: 1.0,
            ..Forces::default()
        };
        let mut play = Play::new(&d, false, None);
        let mut moved: f64 = 0.0;
        for _ in 0..300 {
            play.step([Controls::default(); PLAYERS], &quake);
            moved = moved.max(middle(&play.posed(), box_).dist(middle(&d, box_)));
        }
        assert!(moved > 20.0, "{moved}");
    }

    #[test]
    fn everything_in_the_catalog_plays_and_can_be_kept() {
        let mut d = Drawing::default();
        for (i, thing) in THINGS.iter().enumerate() {
            for (shape, traits) in thing.placed(pt(i as f64 * 2500.0, 0.0), None) {
                d.add_with(STYLE, shape, traits);
            }
        }
        for is_plan in [false, true] {
            let mut play = Play::new(&d, is_plan, None);
            run(&mut play, 2.0, Controls::default());
            let kept = play.kept();
            let objects = kept.objects().iter().map(|o| (**o).clone()).collect();
            assert!(Drawing::from_objects(objects).is_some());
        }
    }

    fn note_at(d: &Drawing) -> Pt {
        crate::notes::all(d)[0].at
    }

    #[test]
    fn a_note_has_no_weight_but_goes_with_what_falls() {
        let note = |at, on| Shape::Note {
            text: "x".to_owned(),
            at,
            on,
            side: Default::default(),
        };
        let mut d = Drawing::default();
        let shape = rect(0.0, -3000.0, 500.0, 500.0);
        let boxed = d.add_with(STYLE, shape, moving(Motion::Loose));
        // In the middle, and one by itself in the way.
        let on = d.add(STYLE, note(pt(250.0, -2750.0), Some(boxed)));
        let free = d.add(STYLE, note(pt(260.0, -1500.0), None));
        let mut play = Play::new(&d, false, None);
        for _ in 0..180 {
            play.advance(
                1.0 / 60.0,
                [Controls::default(); PLAYERS],
                &Forces::default(),
            );
        }
        let now = play.posed();
        let all = crate::notes::all(&now);
        assert_eq!((all[0].id, all[1].id), (on, free));
        let middle = now.get(boxed).unwrap().shape.bounds().center();
        assert!(middle.y > -300.0, "{middle:?}");
        assert!(all[0].at.dist(middle) < 0.01, "{:?} {middle:?}", all[0].at);
        assert_eq!(all[1].at, pt(260.0, -1500.0));
        // As it was when it stops, or where it is now if that's kept.
        assert_eq!(note_at(&d), pt(250.0, -2750.0));
        assert!(note_at(&play.kept()).dist(middle) < 0.01);
    }

    #[test]
    fn a_3d_text_falls_in_one_piece() {
        let mut d = Drawing::default();
        let text = Model::of_text("Hi there", View::Front, pt(0.0, -2000.0), 400.0).unwrap();
        let id = d.add_with(STYLE, Shape::Model(text), moving(Motion::Loose));
        let was = d.get(id).unwrap().shape.bounds();
        let mut play = Play::new(&d, false, None);
        for _ in 0..180 {
            play.advance(
                1.0 / 60.0,
                [Controls::default(); PLAYERS],
                &Forces::default(),
            );
        }
        let now = play.posed().get(id).unwrap().shape.bounds();
        assert!(now.max.y.abs() < 10.0, "{now:?}");
        assert!((now.width() - was.width()).abs() < 5.0, "{now:?} {was:?}");
    }
}
