//! What happens when a drawing plays: things fall, roll, turn and are pushed, and a person
//! walks among them. The drawing itself stays as it was.
//!
//! Inside, lengths are metres and up is up; the drawing's are millimetres and down. Physics
//! is [Rapier](https://rapier.rs)'s.

use rapier2d::control::{CharacterAutostep, CharacterLength, KinematicCharacterController};
use rapier2d::prelude::{
    Collider, ColliderBuilder, ColliderHandle, PhysicsWorld, Pose, QueryFilter,
    RevoluteJointBuilder, RigidBodyBuilder, RigidBodyHandle, RigidBodyType, RopeJointBuilder,
    SharedShape, SpringJointBuilder, Vector,
};

use crate::drawing::{Drawing, Motion, Object, ObjectId, Shape, Traits};
use crate::geom::{Bounds, Pt, polyline_distance, pt, simplify};
use crate::hand::hash;
use crate::symbol::Symbol;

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
/// How near a pivot or a spring's end must be to what it holds, millimetres.
const HOLDS: f64 = 30.0;

/// A motor's speed, radians a second: a turn in four seconds.
const MOTOR: f64 = -std::f64::consts::FRAC_PI_2;
/// The strength of a motor and of a slider's return, enough for whatever hangs on it.
const MOTOR_FACTOR: f64 = 100.0;
/// How long a slider takes there and back, seconds.
const SLIDES: f64 = 4.0;
/// A propeller's push, of its weight.
const THRUST: f64 = 1.4;
/// What slows it: how strongly the air holds on, a second.
const AIR: f64 = 1.5;
/// How strongly the floor holds on to what's pushed over it, seen from above.
const DRAG: f64 = 3.0;
/// A spring's strength, N/m, and what calms it.
const STIFFNESS: f64 = 800.0;
const CALMS: f64 = 20.0;

/// How fast someone walks, metres a second, and how much faster they run.
const WALKS: f64 = 1.4;
const RUNS: f64 = 2.5;
/// How high a person 1.83 m tall steps and jumps, metres.
const STEP: f64 = 0.2;
const JUMP: f64 = 0.5;
const TALL: f64 = 1.83;
/// A grown person, kilograms.
const WEIGHT: f64 = 75.0;
/// The part of their height left when crouching.
const CROUCHED: f64 = 0.6;
/// The part of a standing person's drawing that's below the raised hand.
const TO_HEAD: f64 = 1.83 / 2.26;

/// What the figure is told to do.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Controls {
    /// -1 is left, 1 right.
    pub across: f64,
    /// Only seen from above: -1 is up, 1 down.
    pub along: f64,
    pub run: bool,
    pub jump: bool,
    pub crouch: bool,
}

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
    /// How fast the figure gets on, of the usual.
    pub pace: f64,
}

impl Default for Forces {
    fn default() -> Self {
        Self {
            gravity: 1.0,
            quake: 0.0,
            wind: 0.0,
            water: 0.0,
            is_slippery: false,
            pace: 1.0,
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
}

/// A spring or rope, with what each end is on and where.
#[derive(Debug)]
struct Link {
    id: ObjectId,
    ends: [Pt; 2],
    /// The body each end is on and the place on it; `None` for the wall behind.
    on: [Option<(RigidBodyHandle, Vector)>; 2],
}

#[derive(Debug)]
struct Figure {
    id: ObjectId,
    body: RigidBodyHandle,
    /// Metres.
    height: f64,
    /// Upwards, metres a second.
    rising: f64,
    is_grounded: bool,
    is_crouched: bool,
    looks_left: bool,
    /// How far they walked, for the legs.
    walked: f64,
    is_moving: bool,
}

/// A drawing that plays.
pub struct Play {
    world: PhysicsWorld,
    before: Drawing,
    is_plan: bool,
    movers: Vec<Mover>,
    links: Vec<Link>,
    figure: Option<Figure>,
    /// Time that wasn't enough for a step yet, seconds.
    left: f64,
    steps: u64,
    was_slippery: bool,
}

impl std::fmt::Debug for Play {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Play")
            .field("movers", &self.movers.len())
            .field("links", &self.links.len())
            .field("figure", &self.figure)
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

fn to_metres(p: Pt) -> Vector {
    Vector::new(real(p.x / 1000.0), real(-p.y / 1000.0))
}

fn to_mm(v: Vector) -> Pt {
    pt(f64::from(v.x) * 1000.0, f64::from(v.y) * -1000.0)
}

impl Play {
    /// Starts to play `drawing`. Seen from above there's no gravity, and `walker`, if it's a
    /// standing person, can be walked about. What's locked takes no part.
    pub fn new(drawing: &Drawing, is_plan: bool, walker: Option<ObjectId>) -> Self {
        let mut world = PhysicsWorld::new();
        world.integration_parameters.dt = real(1.0 / STEPS);
        world.gravity = Vector::ZERO;
        if !is_plan {
            let floor = ColliderBuilder::new(SharedShape::halfspace(Vector::Y));
            world.insert_collider(floor.friction(0.7), None);
        }
        let mut play = Self {
            world,
            before: drawing.clone(),
            is_plan,
            movers: Vec::new(),
            links: Vec::new(),
            figure: None,
            left: 0.0,
            steps: 0,
            was_slippery: false,
        };
        let mut bodies = Vec::with_capacity(drawing.objects().len());
        let mut room = MOST_PIECES;
        let mut walks = None;
        for o in drawing.objects() {
            if Some(o.id) == walker && can_walk(o) {
                walks = Some(&**o);
            } else if let Some(body) = play.add_body(o, &mut room) {
                bodies.push((&**o, body));
            }
        }
        if let Some(o) = walks {
            play.world.detect_collisions(&(), &());
            play.add_figure(o);
        }
        for (o, body) in &bodies {
            play.hang(o, *body, &bodies);
        }
        for o in drawing.objects().iter().filter(|o| !o.traits.locked) {
            play.link(o, &bodies);
        }
        play
    }

    /// Puts walls around what's in `sight`, and around everything drawn, so that nobody walks
    /// off the picture. Upwards it stays open, unless it's seen from above.
    pub fn keep_within(&mut self, sight: Bounds) {
        let drawn = self.before.objects().iter().map(|o| o.shape.bounds());
        let all = drawn.fold(sight, Bounds::union);
        let mut sides = vec![(all.min, Vector::X), (all.max, -Vector::X)];
        if self.is_plan {
            sides.extend([(all.min, -Vector::Y), (all.max, Vector::Y)]);
        }
        for (at, inwards) in sides {
            let wall = ColliderBuilder::new(SharedShape::halfspace(inwards));
            self.world
                .insert_collider(wall.translation(to_metres(at)), None);
        }
    }

    /// Whether someone can be walked about.
    pub fn has_figure(&self) -> bool {
        self.figure.is_some()
    }

    /// Where the figure is, millimetres.
    pub fn figure_at(&self) -> Option<Pt> {
        let figure = self.figure.as_ref()?;
        Some(to_mm(self.world.bodies.get(figure.body)?.translation()))
    }

    fn add_body(&mut self, o: &Object, room: &mut usize) -> Option<RigidBodyHandle> {
        let is_line = matches!(o.traits.motion, Motion::Spring | Motion::Rope);
        if o.traits.locked || is_line || matches!(o.shape, Shape::Measure { .. }) {
            return None;
        }
        let home = o.shape.frame().center();
        let moves = o.traits.motion != Motion::Fixed;
        let half = real((o.style.width / 2000.0).max(THIN));
        let shape = solid(o, home, half, moves, room)?;
        let damping = match o.traits.motion {
            Motion::Propeller => (AIR, 4.0),
            _ if self.is_plan => (DRAG, DRAG),
            _ => (0.0, 0.1),
        };
        let kind = match o.traits.motion {
            Motion::Fixed => RigidBodyType::Fixed,
            Motion::Slider => RigidBodyType::KinematicPositionBased,
            _ => RigidBodyType::Dynamic,
        };
        let body = RigidBodyBuilder::new(kind)
            .translation(to_metres(home))
            .linear_damping(real(damping.0))
            .angular_damping(real(damping.1))
            // Something small and quick mustn't pass through a line.
            .ccd_enabled(kind == RigidBodyType::Dynamic);
        let is_round = matches!(o.shape, Shape::Ellipse { .. });
        let collider = ColliderBuilder::new(shape)
            .density(real(DENSITY))
            .friction(real(if self.is_plan { 0.2 } else { 0.6 }))
            .restitution(real(if is_round { 0.6 } else { 0.1 }));
        let (body, _) = self.world.insert(body, collider);
        if moves {
            let b = o.shape.bounds();
            self.movers.push(Mover {
                id: o.id,
                body,
                home,
                motion: o.traits.motion,
                size: Vector::new(real(b.width() / 1000.0), real(b.height() / 1000.0)),
            });
        }
        Some(body)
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

    fn add_figure(&mut self, o: &Object) {
        let b = o.shape.frame();
        let height = b.height() / 1000.0 * TO_HEAD;
        if !(0.05..100.0).contains(&height) {
            return;
        }
        let foot = pt(b.center().x, b.max.y);
        // A little above the line they stand on, as inside it they couldn't walk.
        let middle = to_metres(foot) + Vector::new(0.0, real(height / 2.0 + THIN * 2.0));
        let body = RigidBodyBuilder::kinematic_position_based().translation(middle);
        let collider = ColliderBuilder::new(person_shape(height, false)).friction(0.0);
        let (body, _) = self.world.insert(body, collider);
        // Smaller, so that what they stand on or beside still counts.
        let shape = person_shape(height * 0.9, false);
        let at = Pose::from_translation(middle);
        let filter = QueryFilter::only_fixed();
        let pipeline = self.world.query_pipeline_with_filter(filter);
        let met = pipeline.intersect_shape(at, &*shape);
        // The floor and the walls around have no body.
        let behind = met.filter(|(_, c)| c.parent().is_some());
        let behind: Vec<_> = behind.map(|(handle, _)| handle).collect();
        for handle in behind {
            if let Some(c) = self.world.colliders.get_mut(handle) {
                c.user_data = BEHIND;
            }
        }
        self.figure = Some(Figure {
            id: o.id,
            body,
            height,
            rising: 0.0,
            is_grounded: true,
            is_crouched: false,
            looks_left: false,
            walked: 0.0,
            is_moving: false,
        });
    }

    /// Lets `seconds` pass.
    pub fn advance(&mut self, seconds: f64, controls: Controls, forces: &Forces) {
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

    fn step(&mut self, controls: Controls, forces: &Forces) {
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
        self.push(gravity, forces);
        if let Some(mut figure) = self.figure.take() {
            self.walk(&mut figure, controls, gravity, forces);
            self.figure = Some(figure);
        }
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
            let mass = f64::from(body.mass());
            let mut force = Vector::ZERO;
            if mover.motion == Motion::Propeller {
                let up = body.position().rotation * Vector::Y;
                force += up * real(THRUST * mass * GRAVITY);
            }
            if forces.wind > 0.0 {
                // By how much of it the wind meets.
                let meets = f64::from(mover.size.y).min(10.0);
                force += Vector::new(real(90.0 * meets * forces.wind), 0.0);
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
            let must_wake = forces.wind > 0.0 || forces.quake > 0.0 || forces.water > 0.0;
            body.add_force(force, must_wake || mover.motion == Motion::Propeller);
        }
        if (forces.gravity - 1.0).abs() > f64::EPSILON {
            self.world.wake_up_all(false);
        }
    }

    fn walk(&mut self, figure: &mut Figure, controls: Controls, gravity: f64, forces: &Forces) {
        let Some(at) = self.world.bodies.get(figure.body).map(|b| *b.position()) else {
            return;
        };
        let dt = 1.0 / STEPS;
        // A child walks slower than a grown person, and jumps less high.
        let k = figure.height / TALL;
        let mut at = at;
        if figure.is_crouched != controls.crouch && !self.is_plan {
            let by = figure.height * (1.0 - CROUCHED) / 2.0;
            let to =
                at.translation + Vector::new(0.0, real(if controls.crouch { -by } else { by }));
            if controls.crouch || self.has_room(figure, to) {
                figure.is_crouched = controls.crouch;
                at.translation = to;
                let shape = person_shape(figure.height, controls.crouch);
                let body = self.world.bodies.get_mut(figure.body);
                let collider = body.and_then(|b| {
                    b.set_translation(to, true);
                    b.colliders().first().copied()
                });
                if let Some(c) = collider.and_then(|c| self.world.colliders.get_mut(c)) {
                    c.set_shape(shape);
                }
            }
        }
        let mut speed = WALKS * k.sqrt() * forces.pace;
        if controls.run && !figure.is_crouched {
            speed *= RUNS;
        }
        if figure.is_crouched {
            speed *= 0.5;
        }
        let across = controls.across.clamp(-1.0, 1.0) * speed;
        let mut wanted = Vector::new(real(across * dt), 0.0);
        if self.is_plan {
            wanted.y = real(-controls.along.clamp(-1.0, 1.0) * speed * dt);
        } else {
            if figure.is_grounded {
                figure.rising = if controls.jump {
                    (2.0 * GRAVITY * JUMP * k).sqrt()
                } else {
                    0.0
                };
            }
            figure.rising -= gravity.max(GRAVITY * 0.05) * dt;
            wanted.y = real(figure.rising * dt);
        }
        let shape = person_shape(figure.height, figure.is_crouched);
        let walker = KinematicCharacterController {
            autostep: (!self.is_plan).then(|| CharacterAutostep {
                max_height: CharacterLength::Absolute(real(STEP * k)),
                min_width: CharacterLength::Absolute(real(0.1 * k)),
                include_dynamic_bodies: true,
            }),
            snap_to_ground: (!self.is_plan && figure.rising <= 0.0)
                .then(|| CharacterLength::Absolute(real(STEP * k))),
            ..KinematicCharacterController::default()
        };
        let filter = QueryFilter::default()
            .exclude_rigid_body(figure.body)
            .predicate(&is_met);
        let mut met = Vec::new();
        let moved = {
            let pipeline = self.world.query_pipeline_with_filter(filter);
            let dt = real(dt);
            walker.move_shape(dt, &pipeline, &*shape, &at, wanted, |c| met.push(c))
        };
        let world = &mut self.world;
        let mut pipeline = world.broad_phase.as_query_pipeline_mut(
            world.narrow_phase.query_dispatcher(),
            &mut world.bodies,
            &mut world.colliders,
            filter,
        );
        let mass = real(WEIGHT * k * k * k);
        walker.solve_character_collision_impulses(real(dt), &mut pipeline, &*shape, mass, &met);
        figure.is_grounded = moved.grounded || self.is_plan;
        // The head hit something.
        if figure.rising > 0.0 && moved.translation.y < wanted.y * 0.5 {
            figure.rising = 0.0;
        }
        // Seen from above, they're always on the ground, and walk any way.
        let gone = if self.is_plan {
            f64::from(moved.translation.length())
        } else {
            f64::from(moved.translation.x).abs()
        };
        figure.walked += gone;
        figure.is_moving = gone > speed * dt * 0.05;
        if across != 0.0 {
            figure.looks_left = across < 0.0;
        }
        if let Some(body) = self.world.bodies.get_mut(figure.body) {
            body.set_next_kinematic_translation(at.translation + moved.translation);
        }
    }

    /// Whether someone crouching could stand up there.
    fn has_room(&self, figure: &Figure, middle: Vector) -> bool {
        let filter = QueryFilter::default()
            .exclude_rigid_body(figure.body)
            .predicate(&is_met);
        let pipeline = self.world.query_pipeline_with_filter(filter);
        // Slightly smaller, as they touch the ground.
        let shape = person_shape(figure.height * 0.95, false);
        let there = Pose::from_translation(middle);
        pipeline.intersect_shape(there, &*shape).next().is_none()
    }

    /// The drawing as it is now.
    pub fn posed(&self) -> Drawing {
        let mut drawing = self.before.clone();
        let mut moved = std::collections::HashMap::with_capacity(self.movers.len());
        for mover in &self.movers {
            if let Some(body) = self.world.bodies.get(mover.body) {
                moved.insert(mover.id, (mover.home, *body.position()));
            }
        }
        let links = self.links.iter().map(|link| (link.id, link));
        let links: std::collections::HashMap<_, _> = links.collect();
        drawing.repose(|o| {
            if let Some((home, pose)) = moved.get(&o.id) {
                return posed(o, *home, pose);
            }
            if let Some(link) = links.get(&o.id) {
                return Some((self.linked(link, &o.shape), o.traits));
            }
            let figure = self.figure.as_ref().filter(|f| f.id == o.id)?;
            let at = to_mm(self.world.bodies.get(figure.body)?.translation());
            Some((figure.drawn(at), o.traits))
        });
        drawing
    }

    /// The drawing with everything where it is now, but for the figure's pose: they stand
    /// there as they were drawn.
    pub fn kept(&self) -> Drawing {
        let mut drawing = self.posed();
        let Some((figure, at)) = self.figure.as_ref().zip(self.figure_at()) else {
            return drawing;
        };
        drawing.repose(|o| {
            let o = self.before.get(o.id).filter(|o| o.id == figure.id)?;
            let b = o.shape.frame();
            let half = figure.tall() * 500.0;
            let by = pt(at.x, at.y + half) - pt(b.center().x, b.max.y);
            Some((o.shape.map(|p| p + by), o.traits))
        });
        drawing
    }

    /// A spring or rope between where its ends are now.
    fn linked(&self, link: &Link, shape: &Shape) -> Shape {
        let now = [0, 1].map(|i| {
            let place = link.on[i].and_then(|(body, at)| {
                let body = self.world.bodies.get(body)?;
                Some(to_mm(body.position().transform_point(at)))
            });
            place
                .filter(|p| p.is_within(crate::drawing::REACH))
                .unwrap_or(link.ends[i])
        });
        between(shape, link.ends, now)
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

fn posed(o: &Object, home: Pt, pose: &Pose) -> Option<(Shape, Traits)> {
    let at = to_mm(pose.translation);
    let turn = upright(-f64::from(pose.rotation.angle()).to_degrees());
    // What went out of the world stays at its edge.
    if !at.is_within(crate::drawing::REACH / 2.0) || !turn.is_finite() {
        return None;
    }
    let f = |p: Pt| p.turned(turn, home) + at - home;
    Some((
        o.shape.turned(turn, home).map(|p| p + at - home),
        o.traits.map(f),
    ))
}

/// Whether it's someone who can be walked about.
pub fn can_walk(o: &Object) -> bool {
    let person = Symbol::Person;
    !o.traits.locked && matches!(o.shape, Shape::Symbol { symbol, .. } if symbol == person)
}

/// Whether the figure is stopped by it.
fn is_met(_: ColliderHandle, c: &Collider) -> bool {
    c.user_data != BEHIND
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

/// An object as physics sees it, about its middle; `None` if nothing's left of it.
fn solid(o: &Object, home: Pt, half: f32, moves: bool, room: &mut usize) -> Option<SharedShape> {
    let local = |p: &Pt| to_metres(*p - home);
    let frame = o.shape.frame();
    let size = Vector::new(real(frame.width() / 2000.0), real(frame.height() / 2000.0));
    let hull = |points: &[Pt]| {
        let points: Vec<Vector> = points.iter().map(local).collect();
        SharedShape::convex_hull(&points)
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
        Shape::Ellipse { .. } if (size.x - size.y).abs() < 1e-3 => {
            Some(SharedShape::ball(size.x.max(half)))
        }
        Shape::Ellipse { .. } => lines.first().and_then(|l| hull(l)),
        Shape::Polygon { points } if is_convex(points) => hull(points),
        // What moves is one lump: its lines alone would weigh nothing.
        Shape::Figure { .. } | Shape::Symbol { .. } if moves => {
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

impl Figure {
    fn tall(&self) -> f64 {
        if self.is_crouched {
            self.height * CROUCHED
        } else {
            self.height
        }
    }

    /// The figure walking, with its middle at `at`.
    fn drawn(&self, at: Pt) -> Shape {
        let tall = self.tall() * 1000.0;
        let foot = at.y + tall / 2.0;
        let side = if self.looks_left { -1.0 } else { 1.0 };
        // Its own coordinates: up from the floor, and forward, as parts of its height.
        let size = self.height * 1000.0;
        let place = |x: f64, y: f64| pt(at.x + side * x * size, foot - y * size);
        let up = tall / size;
        let hip = (0.0, 0.5 * up);
        let neck = (0.02 + 0.12 * (1.0 - up), 0.83 * up);
        // Two steps are about as long as someone is tall.
        let phase = self.walked / self.height * std::f64::consts::TAU / 0.85;
        let stride = if !self.is_grounded {
            0.6
        } else if self.is_moving {
            1.0
        } else {
            0.12
        };
        let phase = if self.is_moving { phase } else { 0.0 };
        let mut lines = Vec::with_capacity(6);
        for turn in [0.0, std::f64::consts::PI] {
            let (sin, cos) = (phase + turn).sin_cos();
            let swings = if self.is_moving { cos } else { turn.cos() };
            let lifts = if self.is_moving && sin < 0.0 {
                -sin
            } else {
                0.0
            };
            let ankle = (0.21 * stride * swings, 0.02 + 0.07 * lifts * stride);
            let knee = joint(hip, ankle, 0.26, 1.0);
            let toe = (ankle.0 + 0.09, ankle.1 - 0.02 + 0.02 * lifts);
            lines.push([hip, knee, ankle, toe].map(|(x, y)| place(x, y)).to_vec());
            let hand = (neck.0 - 0.16 * stride * swings + 0.02, neck.1 - 0.33);
            let elbow = joint(neck, hand, 0.18, -1.0);
            lines.push([neck, elbow, hand].map(|(x, y)| place(x, y)).to_vec());
        }
        lines.push([hip, neck].map(|(x, y)| place(x, y)).to_vec());
        let head = place(neck.0 + 0.015, neck.1 + 0.1);
        let circle = (0..=16).map(|i| {
            let turn = f64::from(i % 16) / 16.0 * std::f64::consts::TAU;
            head + pt(turn.cos() * 0.055, turn.sin() * 0.07) * size
        });
        lines.push(circle.collect());
        Shape::Figure { lines }
    }
}

/// The knee or elbow between two ends of a limb whose halves are `half` long, bent forward if
/// `way` is 1.
fn joint(a: (f64, f64), b: (f64, f64), half: f64, way: f64) -> (f64, f64) {
    let (a, b) = (pt(a.0, a.1), pt(b.0, b.1));
    let d = b - a;
    let far = d.len().max(1e-6);
    let out = (half * half - far * far / 4.0).max(0.0).sqrt() * way;
    let bent = a.lerp(b, 0.5) + pt(-d.y, d.x) * (out / far);
    (bent.x, bent.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::THINGS;
    use crate::drawing::{Rgb, Style};

    const STYLE: Style = Style {
        color: Rgb::WHITE,
        width: 5.0,
        dash: crate::dash::Dash::Solid,
        hand: crate::hand::Hand::Clean,
    };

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
            play.step(controls, &Forces::default());
        }
    }

    fn middle(drawing: &Drawing, id: ObjectId) -> Pt {
        drawing.get(id).unwrap().shape.bounds().center()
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
        assert!(play.has_figure());
        let right = Controls {
            across: 1.0,
            ..Controls::default()
        };
        run(&mut play, 0.5, right);
        let x = play.figure_at().unwrap().x;
        assert!((x - 700.0).abs() < 50.0, "{x}");
        run(&mut play, 6.0, right);
        let at = play.figure_at().unwrap();
        assert!((4500.0..5000.0).contains(&at.x), "{at:?}");
        assert!((at.y + 915.0).abs() < 60.0, "{at:?}");
        let jump = Controls {
            jump: true,
            ..Controls::default()
        };
        run(&mut play, 0.3, jump);
        let up = at.y - play.figure_at().unwrap().y;
        assert!((400.0..600.0).contains(&up), "{up}");
        let kept = play.kept();
        assert!(can_walk(kept.get(id).unwrap()));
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
        let at = play.figure_at().unwrap();
        assert!((2500.0..3000.0).contains(&at.x), "to the wall: {at:?}");
        assert!((middle(&play.posed(), ball).y + 110.0).abs() < 20.0);
        let mut d = Drawing::default();
        let locked = Traits {
            locked: true,
            ..Traits::default()
        };
        let id = d.add_with(STYLE, person, locked);
        assert!(!Play::new(&d, false, Some(id)).has_figure());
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
        let at = play.figure_at().unwrap();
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
            play.figure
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
            play.keep_within(sight);
            for _ in 0..600 {
                play.advance(1.0 / 60.0, controls, &Forces::default());
            }
            let at = play.figure_at().unwrap();
            assert!(sight.contains(&Bounds::of(at, at)), "{at:?}");
            assert!(at.x.abs() > 1000.0, "{at:?}");
        }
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
            play.step(Controls::default(), &floats);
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
            play.step(Controls::default(), &quake);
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
}
