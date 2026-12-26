//! What the animals do by themselves while a drawing plays: they walk a little to and fro, go to
//! who looks at them, and greet each other. They're stroked and picked up in `deeds.rs`.

use rapier2d::prelude::{Collider, QueryFilter, Ray};

use super::*;
use crate::body::during;

/// How long an animal is glad, seconds.
const GLAD: f64 = 1.6;
/// How far they go from where they were put, metres, and how fast, metres a second.
const ROAMS: f64 = 0.8;
const PACE: f64 = 0.42;
/// How near someone who looks at them, or another animal, must be to be noticed, metres.
const NOTICES: f64 = 1.7;
/// Where they stop before someone, from the middle of both, besides half their own length.
const BEFORE: f64 = 0.42;
/// How far above or below others are still with them, metres.
const LEVEL: f64 = 0.4;
/// How long two of them greet, and don't mind each other after that, seconds.
const GREETS: f64 = 3.4;
const IGNORES: f64 = 12.0;
/// How many times one is stroked before it's picked up, and how long that counts, seconds.
const STROKED: u32 = 2;
const COUNTS: f64 = 20.0;
/// How long the feet of one that was put down are still before it goes on by itself, seconds.
const RESTS: f64 = 0.2;
/// How far they step in a turn of their legs, in parts of their height.
const STEP: f64 = 0.7;
/// The part of their height that's legs, and the part from which on it's a tail behind them.
const LEGS: f64 = 0.42;
const TAIL: f64 = 0.6;

#[derive(Debug)]
pub(super) struct Animal {
    pub(super) id: ObjectId,
    pub(super) body: RigidBodyHandle,
    /// Half its size, metres.
    pub(super) half: Vector,
    /// It was drawn looking to the right.
    is_drawn_right: bool,
    looks_right: bool,
    /// From -1, to the left, to 1.
    facing: f64,
    /// Around where it walks and where it goes now, metres.
    home: f64,
    to: Option<f64>,
    /// Seconds since the start, and when it does something next.
    time: f64,
    next: f64,
    /// How often it did something: what comes next depends on it.
    count: u64,
    /// Turns of its legs, and how much they move, from 0 to 1.
    steps: f64,
    moves: f64,
    /// Seconds since it was glad, since it was stroked, and how often it was.
    glad: f64,
    since: f64,
    stroked: u32,
    /// How long it has greeted another, and until when it doesn't mind any.
    greets: f64,
    ignores: f64,
    /// How long it has lain still since it was let go of.
    rests: f64,
}

/// Someone it looks at.
#[derive(Debug, Clone, Copy)]
struct Met {
    /// Metres.
    x: f64,
    /// How far from there it stops.
    off: f64,
    is_animal: bool,
}

impl Animal {
    pub(super) fn new(o: &Object, role: Role, body: RigidBodyHandle) -> Self {
        let b = o.shape.bounds();
        // Its role is at its back.
        let is_drawn_right = role.from.x <= b.center().x;
        let half = Vector::new(real(b.width() / 2000.0), real(b.height() / 2000.0));
        Self {
            id: o.id,
            body,
            half,
            is_drawn_right,
            looks_right: is_drawn_right,
            facing: if is_drawn_right { 1.0 } else { -1.0 },
            home: b.center().x / 1000.0,
            to: None,
            time: 0.0,
            next: 1.0 + 3.0 * hash(o.id.0),
            count: 0,
            steps: 0.0,
            moves: 0.0,
            glad: GLAD,
            since: COUNTS,
            stroked: 0,
            greets: 0.0,
            ignores: 0.0,
            rests: 0.0,
        }
    }

    /// Strokes it; `false` if it wants to be picked up now.
    pub(super) fn is_stroked(&mut self) -> bool {
        if self.since >= COUNTS {
            self.stroked = 0;
        }
        self.since = 0.0;
        if self.stroked >= STROKED {
            self.stroked = 0;
            return false;
        }
        self.stroked += 1;
        self.glad = 0.0;
        self.to = None;
        true
    }

    /// The next of its random numbers, from 0 to 1.
    fn any(&mut self) -> f64 {
        self.count += 1;
        hash(self.id.0 << 20 ^ self.count)
    }

    /// Where it goes and looks, seeing `met`.
    fn decide(&mut self, x: f64, met: Option<Met>) {
        if self.glad < GLAD && met.is_none_or(|m| !m.is_animal) {
            self.to = None;
            return;
        }
        let Some(met) = met else {
            self.greets = 0.0;
            if self.to.is_none() && self.time > self.next {
                let to = self.home + (self.any() * 2.0 - 1.0) * ROAMS;
                self.to = ((to - x).abs() > 0.15).then_some(to);
                self.next = self.time + 1.0;
            }
            return;
        };
        self.looks_right = met.x > x;
        let off = (met.x - x).abs() - met.off;
        let is_far = off > 0.12 || self.to.is_some() && off > 0.02;
        self.to = is_far.then(|| x + if self.looks_right { off } else { -off });
        if self.to.is_some() {
            return;
        }
        if met.is_animal {
            self.greets += 1.0 / STEPS;
        }
        if self.time > self.next {
            self.glad = 0.0;
            let every = if met.is_animal { 1.7 } else { 3.0 };
            self.next = self.time + every + self.any();
        }
    }

    /// How far it goes in this step, metres.
    fn step(&mut self, x: f64) -> f64 {
        let dt = 1.0 / STEPS;
        self.time += dt;
        self.glad += dt;
        self.since += dt;
        let mut gone = 0.0;
        if let Some(to) = self.to {
            self.looks_right = to > x;
            let way = if self.looks_right { 1.0 } else { -1.0 };
            // Once it has turned there.
            if self.facing * way > 0.6 {
                gone = way * (PACE * dt).min((to - x).abs());
            }
            if (to - x).abs() < 0.01 {
                self.to = None;
                self.next = self.time + 1.5 + 4.0 * self.any();
            }
        }
        let faces = if self.looks_right { 1.0 } else { -1.0 };
        self.facing += (faces - self.facing) * (1.0 - (-dt * 12.0).exp());
        let walks = f64::from(u8::from(gone != 0.0));
        self.moves += (walks - self.moves) * (1.0 - (-dt * 10.0).exp());
        self.steps += gone.abs() / (2.0 * f64::from(self.half.y) * STEP);
        gone
    }

    fn stays(&mut self) {
        self.to = None;
        self.next = self.time + 1.0;
    }

    /// Whether it's drawn the other way round.
    fn is_mirrored(&self) -> bool {
        (self.facing >= 0.0) != self.is_drawn_right
    }

    /// It as it is now: `shape` is where it is, and looks the way it does.
    pub(super) fn seen(&self, shape: &Shape) -> Shape {
        let b = shape.bounds();
        let (high, wide) = (b.height().max(1.0), b.width().max(1.0));
        let turns = self.steps * std::f64::consts::TAU;
        let glad = during(self.glad, 0.3, 0.5, GLAD - 0.3, GLAD);
        let hops = (self.glad * std::f64::consts::TAU * 1.3).sin().abs();
        let up = high * (0.16 * hops * glad + 0.02 * turns.sin().abs() * self.moves);
        // Where its feet are, to know which leg is which.
        let mut feet: Vec<f64> = shape
            .lines()
            .iter()
            .flatten()
            .filter(|p| p.y > b.max.y - 0.02 * high)
            .map(|p| p.x)
            .collect();
        feet.sort_by(f64::total_cmp);
        feet.dedup_by(|a, b| (*a - *b).abs() < 0.01 * wide);
        let way = self.facing.signum();
        let middle = b.center().x;
        let narrow = self.facing.abs().max(0.1);
        let wags = ((2.0 + 9.0 * glad) * self.time).sin() * (0.03 + 0.05 * glad);
        shape.flat().map(|p| {
            let above = (b.max.y - p.y) / high;
            let mut to = p;
            if above < LEGS {
                let off = |x: &f64| (x - p.x).abs();
                let leg = (0..feet.len()).min_by(|a, b| off(&feet[*a]).total_cmp(&off(&feet[*b])));
                // One in front goes with one behind on the other side.
                let is_other = leg.is_some_and(|i| i % 2 == 1);
                let turn = turns + if is_other { std::f64::consts::PI } else { 0.0 };
                let much = high * (1.0 - above / LEGS) * self.moves;
                to = to + pt(0.13 * turn.sin() * way, -0.05 * turn.cos().max(0.0)) * much;
            }
            let behind = (middle - p.x) * way / wide;
            if above > TAIL && behind > 0.33 {
                to.x += wags * high * (above - TAIL) / (1.0 - TAIL);
            }
            pt(middle + (to.x - middle) * narrow, to.y - up)
        })
    }
}

impl Play {
    pub(super) fn is_animal(&self, body: RigidBodyHandle) -> bool {
        self.animals.iter().any(|a| a.body == body)
    }

    pub(super) fn is_held(&self, body: RigidBodyHandle) -> bool {
        let mut figures = self.figures.iter().flatten();
        figures.any(|f| f.carries.is_some_and(|c| c.body() == body))
    }

    /// Lets the animals live, for one step.
    pub(super) fn roam(&mut self) {
        let mut animals = std::mem::take(&mut self.animals);
        let places: Vec<Option<Vector>> = animals.iter().map(|a| self.stands(a)).collect();
        // Who greets whom: only two who both stand there and mind each other.
        let mut met = vec![None; animals.len()];
        for i in 0..animals.len() {
            for k in i + 1..animals.len() {
                let (Some(a), Some(b)) = (places[i], places[k]) else {
                    continue;
                };
                let minds = |a: &Animal| a.time > a.ignores && a.glad >= GLAD || a.greets > 0.0;
                let far = f64::from((a.x - b.x).abs());
                let is_level = f64::from((a.y - b.y).abs()) < LEVEL;
                let is_free = met[i].is_none() && met[k].is_none();
                if is_free && is_level && far < NOTICES && minds(&animals[i]) && minds(&animals[k])
                {
                    let off = f64::from(animals[i].half.x + animals[k].half.x) + 0.05;
                    let of = |x: f32| Met {
                        x: f64::from(x),
                        off,
                        is_animal: true,
                    };
                    met[i] = Some(of(b.x));
                    met[k] = Some(of(a.x));
                }
            }
        }
        for ((animal, at), met) in animals.iter_mut().zip(places).zip(met) {
            let Some(at) = at else {
                self.wait(animal);
                continue;
            };
            let x = f64::from(at.x);
            let met = met.or_else(|| self.looked_at(animal, at));
            animal.decide(x, met);
            if animal.greets > GREETS {
                // They part.
                animal.greets = 0.0;
                animal.ignores = animal.time + IGNORES;
                let away = if animal.looks_right { -1.0 } else { 1.0 };
                animal.to = Some(x + away * (0.4 + 0.5 * animal.any()));
            }
            let mut gone = animal.step(x);
            if gone != 0.0 && !self.can_go(animal, at, gone.signum()) {
                gone = 0.0;
                animal.stays();
            }
            if let Some(body) = self.world.bodies.get_mut(animal.body) {
                let by = Vector::new(real(gone), 0.0);
                body.set_next_kinematic_translation(body.translation() + by);
            }
        }
        for animal in &animals {
            if let Some(mover) = self.movers.iter_mut().find(|m| m.id == animal.id) {
                mover.is_mirrored = animal.is_mirrored();
            }
        }
        self.animals = animals;
    }

    /// Where an animal's feet are, metres, if it goes about by itself.
    fn stands(&self, animal: &Animal) -> Option<Vector> {
        let body = self.world.bodies.get(animal.body)?;
        let is_free = !body.is_dynamic() && !self.is_held(animal.body);
        is_free.then(|| body.translation() - Vector::new(0.0, animal.half.y))
    }

    /// One that's held, or falls since it was let go of.
    fn wait(&mut self, animal: &mut Animal) {
        animal.stays();
        animal.greets = 0.0;
        let holds = |f: &&Figure| f.carries.is_some_and(|c| c.body() == animal.body);
        if let Some(figure) = self.figures.iter().flatten().find(holds) {
            animal.looks_right = !figure.looks_left;
            animal.rests = 0.0;
        }
        animal.step(0.0);
        let Some(body) = self.world.bodies.get_mut(animal.body) else {
            return;
        };
        if !body.is_dynamic() {
            return;
        }
        let is_still = body.linvel().length() < 0.1;
        animal.rests = if is_still {
            animal.rests + 1.0 / STEPS
        } else {
            0.0
        };
        if animal.rests > RESTS {
            body.set_body_type(RigidBodyType::KinematicPositionBased, true);
            animal.home = f64::from(body.translation().x);
            // Everyone passes in front of it again.
            self.let_touch(animal.body, false);
        }
    }

    /// The nearest person who stands and looks at an animal.
    fn looked_at(&self, animal: &Animal, at: Vector) -> Option<Met> {
        let figures = self.figures.iter().flatten();
        let near = figures.filter_map(|f| {
            let foot = to_metres(self.foot(f)?);
            let far = f64::from((foot.x - at.x).abs());
            let is_level = f64::from((foot.y - at.y).abs()) < LEVEL;
            let looks = f.looks_left == (at.x < foot.x) && f.is_there();
            (looks && is_level && far < NOTICES).then(|| {
                let met = Met {
                    x: f64::from(foot.x),
                    off: BEFORE * f.scale() + f64::from(animal.half.x),
                    is_animal: false,
                };
                (far, met)
            })
        });
        let nearest = near.min_by(|a, b| a.0.total_cmp(&b.0));
        nearest.map(|(_, met)| met)
    }

    /// Whether an animal at `at` can go on that way: nothing's in front of it, and there's
    /// ground.
    fn can_go(&self, animal: &Animal, at: Vector, way: f64) -> bool {
        let tops: Vec<_> = self.tops.iter().map(|t| t.collider).collect();
        let figures: Vec<_> = self.figures.iter().flatten().map(|f| f.body).collect();
        let is_met = |handle: ColliderHandle, c: &Collider| {
            let is_someone = c.parent().is_some_and(|b| figures.contains(&b));
            c.user_data != BEHIND && !tops.contains(&handle) && !is_someone
        };
        let filter = QueryFilter::default()
            .exclude_rigid_body(animal.body)
            .predicate(&is_met);
        let pipeline = self.world.query_pipeline_with_filter(filter);
        let ahead = Vector::new(real(way), 0.0);
        let front = Ray::new(at + Vector::new(0.0, animal.half.y), ahead);
        let is_blocked = pipeline
            .cast_ray(&front, animal.half.x + 0.06, true)
            .is_some();
        let foot = at + ahead * (animal.half.x * 0.7) + Vector::new(0.0, 0.05);
        let ground = Ray::new(foot, -Vector::Y);
        !is_blocked && pipeline.cast_ray(&ground, 0.1, true).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scene;
    use super::*;

    const NONE: [Controls; PLAYERS] = [Controls {
        across: 0.0,
        along: 0.0,
        run: false,
        jump: false,
        crouch: false,
        act: false,
    }; PLAYERS];

    fn run(play: &mut Play, seconds: f64) {
        for _ in 0..(seconds * STEPS) as u32 {
            play.step(NONE, &Forces::default());
        }
    }

    fn at(play: &Play, i: usize) -> f64 {
        let body = &play.world.bodies[play.animals[i].body];
        f64::from(body.translation().x)
    }

    #[test]
    fn an_animal_alone_walks_to_and_fro_but_not_through_a_wall() {
        let (mut play, _) = scene(&[("cat", 0.0)], None);
        let (mut least, mut most) = (0.0_f64, 0.0_f64);
        for _ in 0..600 {
            run(&mut play, 0.1);
            least = least.min(at(&play, 0));
            most = most.max(at(&play, 0));
        }
        assert!(most - least > 0.4, "{least} to {most}");
        assert!(most < ROAMS + 0.1 && least > -ROAMS - 0.1);
        let wall = Shape::Line {
            a: pt(300.0, -1000.0),
            b: pt(300.0, 0.0),
        };
        let (mut play, _) = scene(&[("cat", 0.0)], Some(wall));
        for _ in 0..600 {
            run(&mut play, 0.1);
            assert!(at(&play, 0) < 0.1, "{}", at(&play, 0));
        }
    }

    #[test]
    fn two_animals_go_to_each_other_and_part() {
        let (mut play, _) = scene(&[("cat", 0.0), ("dog", 1500.0)], None);
        let far = |play: &Play| (at(play, 1) - at(play, 0)).abs();
        run(&mut play, 3.5);
        assert!(far(&play) < 0.95, "{}", far(&play));
        assert!(play.animals[0].facing > 0.9 && play.animals[1].facing < -0.9);
        run(&mut play, 5.0);
        assert!(play.animals.iter().all(|a| a.ignores > 0.0));
        assert!(far(&play) > 1.0, "{}", far(&play));
    }

    #[test]
    fn an_animal_comes_to_who_looks_at_it() {
        let (mut play, _) = scene(&[("person", 0.0), ("dog", 1500.0)], None);
        run(&mut play, 3.0);
        assert!((0.5..1.1).contains(&at(&play, 0)), "{}", at(&play, 0));
        assert!(play.animals[0].facing < -0.9, "it looks at them");
    }

    #[test]
    fn every_drawn_line_of_an_animal_stays_with_it() {
        let (mut play, ids) = scene(&[("dog", 0.0)], None);
        for _ in 0..300 {
            run(&mut play, 0.1);
            let b = play.posed().get(ids[0]).unwrap().shape.bounds();
            assert!(b.width() < 1150.0 && b.height() < 900.0, "{b:?}");
            assert!(b.max.y < 30.0, "{b:?}");
        }
    }
}
