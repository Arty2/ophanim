//! What the figures do with things and with each other, besides sitting and driving: carry
//! and throw, open doors, stroke animals and slap hands.

use rapier2d::prelude::{Collider, QueryFilter, Ray};

use super::toys::{AHEAD, MOUTH};
use super::walker::TALL;
use super::*;
use crate::body::{BENDS, GRASPS, REACHES, eased};
use crate::furniture::DOOR_LEAF;

/// How near something must be to reach it, metres.
const NEAR: f64 = 0.45;
/// The largest thing one carries, metres.
const LARGEST: f64 = 0.7;
/// How long someone goes at most to where they pick something up, and a door takes to open,
/// seconds.
const GOES: f64 = 0.6;
const OPENS: f64 = 0.6;
/// How far a door opens, degrees.
const AJAR: f64 = 74.0;
/// How fast things are thrown, ahead and up, metres a second.
const THROWN: (f64, f64) = (3.4, 2.6);
/// How far from another player's someone stands to slap hands, and how far at most, metres.
const APART: f64 = 0.95;
const MEETS: f64 = 1.3;

/// Something in someone's hands.
#[derive(Debug, Clone, Copy)]
pub(super) struct Carried {
    body: RigidBodyHandle,
    /// Half its size, metres.
    half: Vector,
    /// Where it was picked up, or is put.
    at: Vector,
    now: Held,
    /// They'll blow it up, rather than carry it.
    is_blown: bool,
}

/// What's done with it now, for how many seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    /// They go to it.
    Goes(f64),
    /// They bend down, take it, and come up.
    Lifts(f64),
    Carries,
    /// They blow it up.
    Blows,
    /// They bend down with it.
    Lowers(f64),
}

/// Where someone goes and which way they look while they're busy with something.
#[derive(Debug, Clone, Copy)]
pub(super) struct Spot {
    /// Metres.
    pub(super) x: f64,
    pub(super) looks_left: bool,
}

#[derive(Debug)]
pub(super) struct Door {
    pub(super) id: ObjectId,
    is_open: bool,
    /// From 0 to 1.
    pub(super) open: f64,
}

/// What's there to do.
#[derive(Debug, Clone, Copy)]
pub(super) enum Deed {
    Carry(Carried),
    /// With the other player.
    Greet(usize),
    /// A box, half as large as that.
    Kick(RigidBodyHandle, Vector),
}

impl Carried {
    pub(super) fn body(&self) -> RigidBodyHandle {
        self.body
    }

    /// How much farther from it one stands, metres: a large thing is taken by its near side.
    fn wider(&self) -> f64 {
        (f64::from(self.half.x) - 0.12).max(0.0)
    }

    /// Whether it's in their hands, and they're free to walk with it.
    pub(super) fn is_held(&self) -> bool {
        self.now == Held::Carries
    }

    /// Whether they've got hold of it.
    pub(super) fn is_taken(&self) -> bool {
        match self.now {
            Held::Goes(_) => false,
            Held::Lifts(t) => t >= GRASPS,
            Held::Carries | Held::Blows | Held::Lowers(_) => true,
        }
    }
}

impl Play {
    /// Lets the doors go on, for one step.
    pub(super) fn pass_time(&mut self) {
        let dt = 1.0 / STEPS;
        for door in &mut self.doors {
            let by = if door.is_open { dt } else { -dt } / OPENS;
            door.open = (door.open + by).clamp(0.0, 1.0);
        }
        self.doors.retain(|d| d.is_open || d.open > 0.0);
    }

    /// An open door, or an animal as it is now.
    pub(super) fn changed(&self, o: &Object) -> Option<Shape> {
        if let Some(door) = self.doors.iter().find(|d| d.id == o.id) {
            return opened(o, eased(door.open));
        }
        if self.emptied.contains(&o.id) {
            return o.shape.emptied();
        }
        if let Some(fan) = self.fans.iter().find(|f| f.id == o.id) {
            return fan.seen(&o.shape);
        }
        if let Some(bicycle) = self.bicycle(o.id) {
            return bicycle.seen(&o.shape);
        }
        if let Some(car) = self.rolled(o.id, &o.shape) {
            return Some(car);
        }
        if self.is_away(o.id) {
            return self.balloon(o);
        }
        if let Some(to) = self.petted(o.id) {
            return Some(o.shape.flat().map(to));
        }
        let animal = self.animals.iter().find(|a| a.id == o.id)?;
        let Shape::Figure { mut lines } = animal.seen(&o.shape)? else {
            return None;
        };
        self.behind_legs(animal, &mut lines);
        Some(Shape::Figure { lines })
    }

    /// A car that was driven, with its wheels as far round as it went.
    pub(super) fn rolled(&self, id: ObjectId, shape: &Shape) -> Option<Shape> {
        let mover = self.movers.iter().find(|m| m.id == id)?;
        let model = shape.model().filter(|_| mover.rolled != 0.0)?;
        model.clone().rolled(mover.rolled).map(Shape::Model)
    }

    /// A tree that rustles, as someone climbs it.
    pub(super) fn rustled(&self, o: &Object) -> Option<Shape> {
        Some(o.shape.flat().map(self.rustles(o)?))
    }

    /// Where its leaves are then.
    pub(super) fn rustles(&self, o: &Object) -> Option<impl Fn(Pt) -> Pt + use<>> {
        let mut figures = self.figures.iter().flatten();
        let f = figures.find(|f| f.climbs() == Some(o.id))?;
        let much = 0.9 * f.looks.moves();
        let time = self.steps as f64 / STEPS;
        let leaves = crate::grown::Leaves::of(o).filter(|_| much > 0.01)?;
        Some(leaves.sway(much, 0.0, time * 2.0))
    }

    pub(super) fn open(&mut self, id: ObjectId) {
        if let Some(door) = self.doors.iter_mut().find(|d| d.id == id) {
            door.is_open = !door.is_open;
        } else {
            self.doors.push(Door {
                id,
                is_open: true,
                open: 0.0,
            });
        }
    }

    /// Strokes an animal, or picks it up if it was stroked before.
    pub(super) fn stroke(&mut self, figure: &mut Figure, id: ObjectId) {
        let animal = self.animals.iter().find(|a| a.id == id);
        let Some((x, animal)) = self
            .world
            .bodies
            .get(figure.body)
            .map(|b| f64::from(b.translation().x))
            .zip(animal)
        else {
            return;
        };
        let Some(at) = self.world.bodies.get(animal.body).map(|b| b.translation()) else {
            return;
        };
        let middle = f64::from(at.x);
        // At the side where they are, close enough for the hand to be on its head.
        let off = f64::from(animal.half.x) * 0.9 + 0.24 * figure.scale();
        let (body, half) = (animal.body, animal.half);
        let Some(is_right) = self.free_side(figure, middle, off, x > middle) else {
            self.greet_sitter(figure);
            return;
        };
        let animal = self.animals.iter_mut().find(|a| a.id == id);
        if !animal.is_some_and(Animal::is_stroked) {
            let carried = Carried {
                body,
                half,
                at,
                now: Held::Goes(0.0),
                is_blown: false,
            };
            self.act(figure, Deed::Carry(carried));
            return;
        }
        figure.spot = Some(Spot {
            x: middle + if is_right { off } else { -off },
            looks_left: is_right,
        });
        figure.looks.stroke();
    }

    /// Whether an animal is glad to be stroked, rather than wanting to be picked up.
    pub(super) fn lets_stroke(&self, id: ObjectId) -> bool {
        let animal = self.animals.iter().find(|a| a.id == id);
        animal.is_some_and(Animal::lets_stroke)
    }

    pub(super) fn x_of(&self, figure: &Figure) -> Option<f64> {
        let body = self.world.bodies.get(figure.body)?;
        Some(f64::from(body.translation().x))
    }

    /// The nearest thing to pick up, or the other player to greet, and how far that is.
    pub(super) fn deed(&self, figure: &Figure, foot: Vector) -> Option<(f64, Deed)> {
        let k = figure.scale();
        let mut best: Option<(f64, Deed)> = None;
        let mut offer = |far: f64, deed: Deed| {
            if best.as_ref().is_none_or(|(least, _)| far < *least) {
                best = Some((far, deed));
            }
        };
        for mover in self.movers.iter().filter(|m| m.motion == Motion::Loose) {
            // An animal that's loose is picked up instead of stroked.
            let is_of_use = |(id, _, role, _): &(ObjectId, _, Role, _)| {
                *id == mover.id && role.what != Use::Stroke
            };
            let is_of_use = self.uses.iter().any(is_of_use);
            let is_tied = |link: &Link| link.on.iter().flatten().any(|(b, _)| *b == mover.body);
            let size = f64::from(mover.size.x.max(mover.size.y));
            let is_tied = self.links.iter().any(is_tied) || self.is_balloon(mover.body);
            if is_of_use || size > LARGEST * k || is_tied {
                continue;
            }
            let Some(body) = self.world.bodies.get(mover.body) else {
                continue;
            };
            let at = body.translation();
            let up = f64::from(at.y - foot.y);
            let off = f64::from((at.x - foot.x).abs() - mover.size.x / 2.0).max(0.0);
            // What isn't dynamic now is in someone's hands.
            if !body.is_dynamic() || off > NEAR * k || !(-0.2 * k..1.7 * k).contains(&up) {
                continue;
            }
            let carried = Carried {
                body: mover.body,
                half: mover.size * 0.5,
                at,
                now: Held::Goes(0.0),
                is_blown: mover.is_third(),
            };
            offer(
                off,
                if mover.is_third() && mover.toy == Some(Toy::Box) {
                    Deed::Kick(mover.body, mover.size * 0.5)
                } else {
                    Deed::Carry(carried)
                },
            );
        }
        for (i, other) in self.figures.iter().enumerate() {
            let Some(other) = other.as_ref().filter(|f| f.is_free()) else {
                continue;
            };
            let Some(there) = self.foot(other).map(to_metres) else {
                continue;
            };
            let off = f64::from((there.x - foot.x).abs());
            let is_level = f64::from((there.y - foot.y).abs()) < 0.3 * k;
            if is_level && off < MEETS * k {
                // What's at hand comes first.
                offer(NEAR * k + off, Deed::Greet(i));
            }
        }
        best
    }

    /// Does what there's to do.
    pub(super) fn act(&mut self, figure: &mut Figure, deed: Deed) {
        match deed {
            Deed::Kick(body, half) => {
                self.take(body);
                self.aim_at(figure, body, half);
            }
            Deed::Carry(carried) => {
                self.take(carried.body);
                if let Some(body) = self.world.bodies.get_mut(carried.body) {
                    body.set_body_type(RigidBodyType::KinematicPositionBased, true);
                }
                self.let_touch(carried.body, false);
                figure.carries = Some(carried);
                if let Some(x) = self.x_of(figure) {
                    // As far as the arms reach, on the side where they are.
                    let middle = f64::from(carried.at.x);
                    let off = REACHES * figure.height() + carried.wider();
                    let is_right = x > middle;
                    let free = self.free_side(figure, middle, off, is_right);
                    let is_right = free.unwrap_or(is_right);
                    figure.spot = Some(Spot {
                        x: middle + if is_right { off } else { -off },
                        looks_left: is_right,
                    });
                }
            }
            Deed::Greet(i) => {
                let Some(x) = self.x_of(figure) else {
                    return;
                };
                let Some(mut other) = self.figures[i].take() else {
                    return;
                };
                if let Some(there) = self.x_of(&other) {
                    let middle = (x + there) / 2.0;
                    let is_left = x < there;
                    let off = APART * (figure.scale() + other.scale()) / 4.0;
                    for (f, is_left) in [(&mut *figure, is_left), (&mut other, !is_left)] {
                        f.spot = Some(Spot {
                            x: middle + if is_left { -off } else { off },
                            looks_left: !is_left,
                        });
                        f.looks.greet();
                    }
                }
                self.figures[i] = Some(other);
            }
        }
    }

    /// Whether a thing touches others.
    pub(super) fn let_touch(&mut self, body: RigidBodyHandle, touches: bool) {
        let colliders = self.world.bodies.get(body);
        let colliders: Vec<_> = colliders.map_or(Vec::new(), |b| b.colliders().to_vec());
        for handle in colliders {
            if let Some(c) = self.world.colliders.get_mut(handle) {
                c.set_collision_groups(if touches {
                    InteractionGroups::all()
                } else {
                    InteractionGroups::none()
                });
            }
        }
    }

    /// Where something's held, metres: in front of the chest.
    fn hands(&self, figure: &Figure, carried: &Carried) -> Option<Vector> {
        let foot = to_metres(self.foot(figure)?);
        let way = if figure.looks_left { -1.0 } else { 1.0 };
        let ahead = 0.12 * figure.tall() + f64::from(carried.half.x);
        let up = 0.61 * figure.tall() + f64::from(carried.half.y) * 0.3;
        let (ahead, up) = if carried.now == Held::Blows {
            // At the mouth, and farther away the larger it is.
            let wide = f64::from(carried.half.x) * self.blown(carried.body);
            (AHEAD * figure.tall() + wide, MOUTH * figure.tall())
        } else {
            (ahead, up)
        };
        Some(foot + Vector::new(real(way * ahead), real(up)))
    }

    /// Moves what someone carries along with them, by as far as they go in this step.
    pub(super) fn carry(&mut self, figure: &mut Figure, gone: Vector) {
        let Some(mut carried) = figure.carries else {
            return;
        };
        let dt = 1.0 / STEPS;
        let Some(to) = self.hands(figure, &carried) else {
            return;
        };
        // How far it's from where it lies to their hands.
        let up = match &mut carried.now {
            Held::Goes(t) => {
                *t += dt;
                let far = figure.spot.zip(self.x_of(figure));
                if *t > GOES || far.is_none_or(|(spot, x)| (spot.x - x).abs() < 0.03) {
                    let up = self.foot(figure).map(to_metres);
                    let up = up.map_or(0.0, |foot| f64::from(carried.at.y - foot.y));
                    figure.looks.bend(1.2 - up / figure.height() * 1.5);
                    carried.now = Held::Lifts(0.0);
                }
                0.0
            }
            Held::Lifts(t) => {
                *t += dt;
                let up = eased((*t - GRASPS) / (BENDS - GRASPS));
                if *t >= BENDS && carried.is_blown {
                    carried.now = Held::Blows;
                    self.blow(carried.body);
                } else if *t >= BENDS {
                    carried.now = Held::Carries;
                }
                up
            }
            Held::Blows if self.is_full(carried.body) => {
                self.release(figure, false, 0.0);
                return;
            }
            Held::Carries | Held::Blows => 1.0,
            Held::Lowers(t) => {
                *t += dt;
                if *t >= GRASPS {
                    self.release(figure, false, 0.0);
                    return;
                }
                1.0 - eased(*t / GRASPS)
            }
        };
        figure.carries = Some(carried);
        let Some(body) = self.world.bodies.get_mut(carried.body) else {
            return;
        };
        // From one side to the other when they turn, rather than at once.
        let now = body.translation();
        let to = if up < 1.0 {
            carried.at.lerp(to, real(up))
        } else {
            // And up to the mouth.
            let rises = if carried.now == Held::Blows { 0.1 } else { 1.0 };
            Vector::new(
                now.x + (to.x - now.x) * 0.35,
                now.y + (to.y - now.y) * rises,
            )
        };
        body.set_next_kinematic_translation(to + gone);
    }

    /// Bends down to put what's carried on the floor.
    pub(super) fn put_down(&mut self, figure: &mut Figure) {
        let Some(foot) = self.foot(figure).map(to_metres) else {
            return;
        };
        let way = if figure.looks_left { -1.0 } else { 1.0 };
        let ahead = real(way * REACHES * figure.height());
        if let Some(carried) = &mut figure.carries {
            let ahead = ahead + real(way * carried.wider());
            let up = carried.half.y + real(THIN);
            carried.at = foot + Vector::new(ahead, up);
            carried.now = Held::Lowers(0.0);
            figure.looks.bend(1.0);
        }
    }

    /// Lets go of what's carried: thrown ahead, or put down.
    pub(super) fn release(&mut self, figure: &mut Figure, is_thrown: bool, speed: f64) {
        let Some(carried) = figure.carries.take() else {
            return;
        };
        self.let_touch(carried.body, true);
        if self.let_rise(carried.body) {
            self.be_airy(figure, true);
            return;
        }
        // Nobody throws an animal.
        let is_thrown = is_thrown && !self.is_animal(carried.body);
        let Some(at) = self.world.bodies.get(carried.body).map(|b| b.translation()) else {
            return;
        };
        // Not into something it reached through, but where they are themselves.
        let ceiling = self.ceiling.map(|(ceiling, _)| ceiling);
        let is_met =
            |handle: ColliderHandle, c: &Collider| c.user_data != BEHIND && Some(handle) != ceiling;
        let filter = QueryFilter::only_fixed().predicate(&is_met);
        let shape = SharedShape::cuboid(carried.half.x * 0.8, carried.half.y * 0.8);
        let x = self.x_of(figure).unwrap_or(f64::from(at.x));
        let is_stuck = {
            let pipeline = self.world.query_pipeline_with_filter(filter);
            let ahead = at.x - real(x);
            // Nor through something thin that's between them.
            let ray = Ray::new(Vector::new(real(x), at.y), Vector::new(ahead, 0.0));
            if pipeline.cast_ray(&ray, 1.0, true).is_some() {
                true
            } else {
                let mut met = pipeline.intersect_shape(Pose::from_translation(at), &*shape);
                met.next().is_some()
            }
        };
        let way = if figure.looks_left { -1.0 } else { 1.0 };
        let Some(body) = self.world.bodies.get_mut(carried.body) else {
            return;
        };
        body.set_body_type(RigidBodyType::Dynamic, true);
        if is_stuck {
            body.set_translation(Vector::new(real(x), at.y), true);
        }
        if is_thrown {
            figure.looks.throw();
        }
        let k = figure.scale().sqrt();
        let thrown = if is_thrown && !is_stuck {
            Vector::new(real(way * (THROWN.0 * k + speed)), real(THROWN.1 * k))
        } else {
            Vector::ZERO
        };
        body.set_linvel(thrown, true);
        body.set_angvel(real(if is_thrown { -way * 3.0 } else { 0.0 }), true);
        // It doesn't bounce off who threw it.
        self.be_airy(figure, true);
    }
}

/// A door opened by a part from 0 to 1: its leaf turned about its hinges, in its frame.
fn opened(o: &Object, open: f64) -> Option<Shape> {
    let role = o.traits.role?;
    let wide = role.to.dist(role.from);
    let (u, v) = axes(role)?;
    let (sin, cos) = (AJAR * open).to_radians().sin_cos();
    // Nearer to us it looks a little larger.
    let turned = |along: f64, up: f64| {
        role.from + u * (along * cos) + v * (up * (1.0 + 0.07 * sin * along / wide))
    };
    let (frame, leaf) = leaf(o, role)?;
    let leaf = leaf
        .iter()
        .map(|l| l.iter().map(|p| turned(p.x, p.y)).collect());
    Some(Shape::Figure {
        lines: frame.into_iter().chain(leaf).collect(),
    })
}

/// The same from another side of the room: `see` has where something is seen that's there in
/// the drawing, and so much nearer than the door.
pub(super) fn opened_from(o: &Object, open: f64, see: impl Fn(Pt, f64) -> Pt) -> Option<Shape> {
    let role = o.traits.role?;
    let (u, v) = axes(role)?;
    let (sin, cos) = (AJAR * open).to_radians().sin_cos();
    let (frame, leaf) = leaf(o, role)?;
    let frame = frame
        .iter()
        .map(|l| l.iter().map(|p| see(*p, 0.0)).collect());
    let leaf = leaf.iter().map(|l| {
        let turned = |p: &Pt| see(role.from + u * (p.x * cos) + v * p.y, p.x * sin);
        l.iter().map(turned).collect()
    });
    Some(Shape::Figure {
        lines: frame.chain(leaf).collect(),
    })
}

/// Along a door from its hinges, and across that.
fn axes(role: Role) -> Option<(Pt, Pt)> {
    let across = role.to - role.from;
    let wide = across.len();
    let u = across * (1.0 / wide.max(1e-6));
    (wide >= 1e-6).then_some((u, pt(-u.y, u.x)))
}

type Lines = Vec<Vec<Pt>>;

/// The lines of a door's frame, and those of its leaf from its hinges on: along it and across.
fn leaf(o: &Object, role: Role) -> Option<(Lines, Lines)> {
    let (u, v) = axes(role)?;
    let wide = role.to.dist(role.from);
    let mut lines = o.shape.lines();
    let (frame, leaf) = if let Some(model) = o.shape.model() {
        // What's on the leaf lies between the sides of the frame. The leaf's own edges are the
        // frame's while it's closed.
        let is_on_leaf = |p: &Pt| {
            let along = {
                let d = *p - role.from;
                d.x * u.x + d.y * u.y
            };
            along > wide * 0.01 && along < wide * 0.99
        };
        let (mut leaf, frame): (Vec<_>, Vec<_>) =
            lines.into_iter().partition(|l| l.iter().all(is_on_leaf));
        let up = pt(u.y, -u.x) * (model.size()[2] * DOOR_LEAF / 210.0);
        let up = if u.x < 0.0 { up * -1.0 } else { up };
        let corners = [role.from, role.to, role.to + up, role.from + up];
        leaf.push(corners.into_iter().chain([role.from]).collect());
        (frame, leaf)
    } else {
        // In an older drawing the first line is the frame and the leaf.
        (
            lines.first().cloned().into_iter().collect(),
            std::mem::take(&mut lines),
        )
    };
    let on_leaf = |p: &Pt| {
        let d = *p - role.from;
        pt(d.x * u.x + d.y * u.y, d.x * v.x + d.y * v.y)
    };
    let leaf = leaf.iter().map(|l| l.iter().map(on_leaf).collect());
    Some((frame, leaf.collect()))
}

impl Figure {
    /// Their height, of a grown person's.
    pub(super) fn scale(&self) -> f64 {
        self.height() / TALL
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::BUILDS;
    use crate::catalog::THINGS;
    use crate::drawing::Style;

    const STYLE: Style = Style {
        color: crate::drawing::Rgb::WHITE,
        width: 5.0,
        dash: crate::dash::Dash::Solid,
        heads: crate::heads::Heads::None,
    };

    /// Someone at 0, and a thing at `x`.
    fn beside(word: &str, x: f64) -> (Play, ObjectId) {
        let mut d = Drawing::default();
        let mut add = |word: &str, x: f64| {
            let thing = THINGS.iter().find(|t| t.words.contains(&word)).unwrap();
            let (shape, traits) = thing.placed(pt(x, 0.0), None).remove(0);
            d.add_with(STYLE, shape, traits)
        };
        let id = add(word, x);
        let person = add("person", 0.0);
        let mut play = Play::new(&d, false, Some(person));
        run(&mut play, 0.1, NONE);
        (play, id)
    }

    const NONE: Controls = Controls {
        across: 0.0,
        along: 0.0,
        run: false,
        jump: false,
        crouch: false,
        act: false,
    };
    const ACT: Controls = Controls { act: true, ..NONE };

    fn run(play: &mut Play, seconds: f64, first: Controls) {
        for _ in 0..(seconds * STEPS) as u32 {
            play.step([first, NONE], &Forces::default());
        }
    }

    fn bounds(play: &Play, id: ObjectId) -> Bounds {
        play.posed().get(id).unwrap().shape.bounds()
    }

    #[test]
    fn a_ball_is_picked_up_carried_and_thrown() {
        let (mut play, ball) = beside("ball", 350.0);
        run(&mut play, 0.1, ACT);
        // It stays on the floor until they've bent down.
        run(&mut play, 0.2, NONE);
        assert!(bounds(&play, ball).max.y > -30.0);
        run(&mut play, 1.8, NONE);
        let held = bounds(&play, ball);
        assert!((-1400.0..-700.0).contains(&held.center().y), "{held:?}");
        let right = Controls {
            across: 1.0,
            ..NONE
        };
        run(&mut play, 2.0, right);
        let at = play.figure_at(0).unwrap();
        let held = bounds(&play, ball).center();
        assert!((100.0..600.0).contains(&(held.x - at.x)), "{held:?} {at:?}");
        run(&mut play, 0.5, NONE);
        run(&mut play, 0.1, ACT);
        run(&mut play, 2.0, NONE);
        let thrown = bounds(&play, ball);
        assert!(thrown.center().x > held.x + 1000.0, "{thrown:?}");
        assert!(play.figures[0].as_ref().unwrap().carries.is_none());
        // It touches the floor again.
        assert!(thrown.max.y < 30.0 && thrown.max.y > -900.0, "{thrown:?}");
    }

    #[test]
    fn nothing_is_thrown_through_a_wall() {
        let mut d = Drawing::default();
        let mut add = |word: &str, x: f64| {
            let thing = THINGS.iter().find(|t| t.words.contains(&word)).unwrap();
            let (shape, traits) = thing.placed(pt(x, 0.0), None).remove(0);
            d.add_with(STYLE, shape, traits)
        };
        let (ball, person) = (add("ball", 350.0), add("person", 0.0));
        let wall = Shape::Line {
            a: pt(700.0, 0.0),
            b: pt(700.0, -2600.0),
        };
        d.add(STYLE, wall);
        let mut play = Play::new(&d, false, Some(person));
        run(&mut play, 0.1, NONE);
        run(&mut play, 0.1, ACT);
        let right = Controls {
            across: 1.0,
            ..NONE
        };
        run(&mut play, 3.0, right);
        run(&mut play, 0.1, ACT);
        run(&mut play, 2.0, NONE);
        let at = bounds(&play, ball);
        assert!(at.max.x < 720.0 && at.max.y > -900.0, "{at:?}");
    }

    #[test]
    fn a_thing_at_hand_comes_before_the_other_player() {
        let (mut play, _) = beside("ball", 350.0);
        play.join(STYLE);
        run(&mut play, 0.5, NONE);
        run(&mut play, 0.1, ACT);
        assert!(play.figures[0].as_ref().unwrap().carries.is_some());
        assert!(!play.figures[1].as_ref().unwrap().looks.is_busy());
    }

    #[test]
    fn what_someone_holds_is_not_in_the_others_way() {
        let (mut play, _) = beside("ball", 350.0);
        run(&mut play, 0.1, ACT);
        run(&mut play, 2.0, NONE);
        play.join(STYLE);
        let step = |play: &mut Play, across: f64| {
            let second = Controls { across, ..NONE };
            play.step([NONE, second], &Forces::default());
        };
        (0..180).for_each(|_| step(&mut play, -1.0));
        assert!(play.figure_at(1).unwrap().x < -500.0);
        (0..400).for_each(|_| step(&mut play, 1.0));
        assert!(play.figure_at(1).unwrap().x > 1000.0);
    }

    #[test]
    fn what_a_leaving_player_holds_falls() {
        let (mut play, ball) = beside("ball", 350.0);
        run(&mut play, 0.1, ACT);
        run(&mut play, 2.0, NONE);
        play.leave(0);
        run(&mut play, 3.0, NONE);
        assert!(bounds(&play, ball).max.y > -30.0);
    }

    #[test]
    fn a_door_opens_and_closes_and_is_kept_closed() {
        let (mut play, door) = beside("door", 200.0);
        let was = play.posed().get(door).unwrap().shape.lines();
        run(&mut play, 0.1, ACT);
        run(&mut play, 1.0, NONE);
        let open = play.posed().get(door).unwrap().shape.lines();
        assert_eq!(open.len(), was.len() + 1);
        let narrow = Bounds::around(open[1].iter().copied()).unwrap();
        assert!(narrow.width() < 300.0, "{narrow:?}");
        assert_eq!(play.kept().get(door).unwrap().shape.lines(), was);
        run(&mut play, 0.1, ACT);
        run(&mut play, 1.0, NONE);
        assert_eq!(play.posed().get(door).unwrap().shape.lines(), was);
    }

    #[test]
    fn two_slap_hands_and_an_animal_is_glad() {
        let (mut play, _) = beside("ball", 5000.0);
        play.join(STYLE);
        run(&mut play, 0.5, NONE);
        run(&mut play, 0.1, ACT);
        for f in play.figures.iter().flatten() {
            assert!(f.looks.is_busy());
        }
        let ways: Vec<_> = play
            .figures
            .iter()
            .flatten()
            .map(|f| f.looks_left)
            .collect();
        assert_eq!(ways, [false, true]);
        run(&mut play, 1.5, NONE);
        assert!(play.figures.iter().flatten().all(|f| !f.looks.is_busy()));

        let (mut play, cat) = beside("cat", 500.0);
        let was = bounds(&play, cat);
        run(&mut play, 0.1, ACT);
        // It puts its back and its tail up, and stays on its feet.
        run(&mut play, 1.0, NONE);
        let is = bounds(&play, cat);
        assert!(is.min.y < was.min.y - 10.0 && is.max.y > -10.0, "{is:?}");
        // Stroked twice, it's picked up the third time, and put down on its feet.
        run(&mut play, 1.6, NONE);
        run(&mut play, 0.1, ACT);
        run(&mut play, 1.6, NONE);
        assert!(play.figures[0].as_ref().unwrap().carries.is_none());
        run(&mut play, 0.1, ACT);
        run(&mut play, 2.0, NONE);
        assert!(play.figures[0].as_ref().unwrap().carries.is_some());
        assert!(bounds(&play, cat).max.y < -500.0);
        run(&mut play, 0.1, ACT);
        run(&mut play, 2.5, NONE);
        assert!(play.figures[0].as_ref().unwrap().carries.is_none());
        let cat = &play.animals[0];
        let feet = play.world.bodies[cat.body].translation().y - cat.half.y;
        assert!(feet < 0.05, "{feet}");
        assert!(!play.world.bodies[play.animals[0].body].is_dynamic());
    }

    #[test]
    fn two_who_face_each_other_talk_until_one_goes() {
        let (mut play, _) = beside("ball", 5000.0);
        play.join(STYLE);
        run(&mut play, 0.5, NONE);
        run(&mut play, 0.1, ACT);
        run(&mut play, 1.6, NONE);
        let talks = |play: &Play| {
            let words = play.words();
            assert!(words.iter().all(|(_, said)| said.text == "BLAH"));
            [0, 1].map(|i| {
                let id = play.figures[i].as_ref().unwrap().seen_as;
                words.iter().any(|(who, _)| *who == id)
            })
        };
        assert_eq!(talks(&play), [false; 2]);
        run(&mut play, 1.6, NONE);
        assert_eq!(talks(&play), [true, false]);
        run(&mut play, 2.8, NONE);
        assert_eq!(talks(&play), [false, true]);
        let walks = Controls {
            across: -1.0,
            ..NONE
        };
        run(&mut play, 0.8, walks);
        assert_eq!(talks(&play), [false; 2]);
    }

    #[test]
    fn everyone_can_become_anyone() {
        let (mut play, _) = beside("ball", 5000.0);
        for (i, build) in BUILDS
            .iter()
            .enumerate()
            .chain([(BUILDS.len(), &BUILDS[0])])
        {
            play.change(0, i);
            run(&mut play, 1.0, NONE);
            let f = play.figures[0].as_ref().unwrap();
            assert!((f.scale() - build.tall).abs() < 1e-6, "{i}");
            assert_eq!(f.looks.build, *build);
            let foot = play.foot(f).unwrap();
            assert!(foot.y.abs() < 40.0, "{i}: {foot:?}");
        }
        // Whoever joins is as they are, beside anyone.
        play.change(0, 3);
        run(&mut play, 1.0, NONE);
        play.join(STYLE);
        play.change(1, 2);
        run(&mut play, 1.0, NONE);
        let f = play.figures[1].as_ref().unwrap();
        assert!((f.scale() - BUILDS[2].tall).abs() < 1e-6);
        // Not through the ceiling.
        let mut d = Drawing::default();
        let thing = THINGS.iter().find(|t| t.id == "thing-person").unwrap();
        let (shape, traits) = thing.placed(pt(0.0, 0.0), None).remove(0);
        let id = d.add_with(STYLE, shape, traits);
        let line = Shape::Line {
            a: pt(-3000.0, -1900.0),
            b: pt(3000.0, -1900.0),
        };
        d.add(STYLE, line);
        let mut play = Play::new(&d, false, Some(id));
        run(&mut play, 0.2, NONE);
        play.change(0, 2);
        run(&mut play, 1.0, NONE);
        let f = play.figures[0].as_ref().unwrap();
        assert!(f.scale() < 1.05, "{}", f.scale());
    }
}
