//! What happens to a box and a ball the third time someone takes them, and what goes up and
//! down on a lift.

use super::deeds::Spot;
use super::walker::{BURSTS, burst};
use super::*;
use crate::body::{REACHES, eased, mix};
use crate::mesh::View;

/// What's carried twice before something else is done with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Toy {
    Box,
    Ball,
}

/// How often it's taken for that to be the third time.
const TIMES: u32 = 3;
/// How long someone goes at most to where they kick something, and how long after they begin
/// to the foot meets it, seconds.
const GOES: f64 = 0.9;
const MEETS: f64 = 0.12;
/// From where the foot reaches it, in parts of their height.
const FOOT: f64 = 0.2;
/// How far off they may be at most, metres.
const NEARLY: f64 = 0.15;
/// How fast a box goes ahead and up, metres a second.
const KICK: (f64, f64) = (3.4, 2.0);
/// How long it takes to blow up a ball, seconds, how wide it's then, of what it was, and how
/// often one breathes for it.
const BLOWS: f64 = 2.4;
const WIDER: f64 = 1.7;
const BREATHS: f64 = 4.0;
/// How long a balloon is up, and how fast it rises, metres a second.
const FLOATS: f64 = 6.0;
const RISES: f64 = 0.6;
/// How far it goes from side to side as it does, metres a second, and how long that takes.
const DRIFTS: f64 = 0.12;
const EVERY: f64 = 3.1;
/// How fast it goes before a fan, metres a second.
const BLOWN: f64 = 1.3;
/// How quickly it does what it's to, in a second.
const YIELDS: f64 = 2.5;
/// How long nothing's there once it popped, and how long it takes to be back, seconds.
const AWAY: f64 = 1.4;
const APPEARS: f64 = 0.5;
/// The balloon of the catalog: how wide it is, and its middle above the end of its string, of
/// its height.
const MIDDLE: f64 = 85.0 / 104.0;
/// How fast a lift is, millimetres a second at its real size: as Vogel's says of its own.
const LIFTS: f64 = 80.0;

impl Toy {
    pub(super) fn of(o: &Object) -> Option<Self> {
        match &o.shape {
            Shape::Model(m) if m.kind() == Kind::Ball => Some(Self::Ball),
            Shape::Rect { .. } => Some(Self::Box),
            Shape::Ellipse { .. } => {
                let b = o.shape.frame();
                ((b.width() - b.height()).abs() < 1.0).then_some(Self::Ball)
            }
            _ => None,
        }
    }
}

/// A box someone's about to kick.
#[derive(Debug, Clone, Copy)]
pub(super) struct Kicked {
    body: RigidBodyHandle,
    /// Since they went there, and since they began to kick, seconds.
    goes: f64,
    since: Option<f64>,
}

/// A ball that's a balloon for a while.
#[derive(Debug)]
pub(super) struct Balloon {
    pub(super) id: ObjectId,
    body: RigidBodyHandle,
    now: Air,
    /// As physics knew it before.
    was: Option<SharedShape>,
}

/// What it does, since how many seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Air {
    /// Someone blows it up.
    Fills(f64),
    Floats(f64),
    Pops(f64),
    /// It's a ball again, where it was at first.
    Returns(f64),
}

/// Something on its way up or down.
#[derive(Debug, Clone, Copy)]
pub(super) struct Lift {
    id: ObjectId,
    is_up: bool,
    now: f64,
    /// Of the whole way, in a second.
    speed: f64,
}

impl Mover {
    /// Whether something else is done with it than to carry it, now that it's taken.
    pub(super) fn is_third(&self) -> bool {
        self.toy.is_some() && self.taken % TIMES == TIMES - 1
    }
}

impl Play {
    /// Counts that something's taken; gives what's done with it if that's the third time.
    pub(super) fn take(&mut self, body: RigidBodyHandle) -> Option<Toy> {
        let mover = self.movers.iter_mut().find(|m| m.body == body)?;
        let toy = mover.toy.filter(|_| mover.is_third());
        mover.taken += 1;
        toy
    }

    /// Whether it's a balloon now, or was one until just now.
    pub(super) fn is_balloon(&self, body: RigidBodyHandle) -> bool {
        self.balloons.iter().any(|b| b.body == body)
    }

    /// Has someone go up to a box to kick it.
    pub(super) fn aim_at(&mut self, figure: &mut Figure, body: RigidBodyHandle, half: Vector) {
        let bodies = &self.world.bodies;
        let Some((x, at)) = bodies.get(figure.body).zip(bodies.get(body)) else {
            return;
        };
        let (x, at) = (f64::from(x.translation().x), f64::from(at.translation().x));
        let is_right = x > at;
        let off = f64::from(half.x) + FOOT * figure.height();
        figure.spot = Some(Spot {
            x: at + if is_right { off } else { -off },
            looks_left: is_right,
        });
        figure.kicks = Some(Kicked {
            body,
            goes: 0.0,
            since: None,
        });
    }

    /// Lets who's about to kick something go on, for one step.
    pub(super) fn kick_away(&mut self, figure: &mut Figure) {
        let dt = 1.0 / STEPS;
        let Some(mut kicked) = figure.kicks else {
            return;
        };
        let x = self.world.bodies.get(figure.body);
        let x = x.map_or(0.0, |b| f64::from(b.translation().x));
        let off = figure.spot.map_or(0.0, |spot| (spot.x - x).abs());
        kicked.goes += dt;
        kicked.since = match kicked.since {
            Some(since) => Some(since + dt),
            None if off < 0.03 || kicked.goes > GOES => {
                figure.looks.kick();
                Some(0.0)
            }
            None => None,
        };
        figure.kicks = Some(kicked);
        if kicked.since.is_none_or(|t| t < MEETS) {
            return;
        }
        figure.kicks = None;
        // Something was in the way.
        if off > NEARLY * figure.scale().max(1.0) {
            return;
        }
        let way = if figure.looks_left { -1.0 } else { 1.0 };
        let k = figure.scale().sqrt();
        if let Some(body) = self.world.bodies.get_mut(kicked.body)
            && body.is_dynamic()
        {
            body.set_linvel(Vector::new(real(way * KICK.0 * k), real(KICK.1 * k)), true);
            body.set_angvel(real(-way * 4.0), true);
        }
    }

    /// Someone begins to blow up what they hold.
    pub(super) fn blow(&mut self, body: RigidBodyHandle) {
        let Some(mover) = self.movers.iter().find(|m| m.body == body) else {
            return;
        };
        if !self.is_balloon(body) {
            self.balloons.push(Balloon {
                id: mover.id,
                body,
                now: Air::Fills(0.0),
                was: None,
            });
        }
    }

    /// How wide what they blow up is by now, of what it was.
    pub(super) fn blown(&self, body: RigidBodyHandle) -> f64 {
        let balloon = self.balloons.iter().find(|b| b.body == body);
        balloon.map_or(1.0, Balloon::wider)
    }

    /// Whether what they blow up is full.
    pub(super) fn is_full(&self, body: RigidBodyHandle) -> bool {
        let balloon = self.balloons.iter().find(|b| b.body == body);
        balloon.is_none_or(|b| !matches!(b.now, Air::Fills(t) if t < BLOWS))
    }

    /// Lets go of a balloon, if it's one: it goes up.
    pub(super) fn let_rise(&mut self, body: RigidBodyHandle) -> bool {
        let Some(balloon) = self.balloons.iter_mut().find(|b| b.body == body) else {
            return false;
        };
        let wide = real(balloon.wider());
        balloon.now = Air::Floats(0.0);
        let Some(body) = self.world.bodies.get_mut(body) else {
            return false;
        };
        body.set_body_type(RigidBodyType::Dynamic, true);
        body.set_gravity_scale(0.0, true);
        body.set_position(Pose::from_translation(body.translation()), true);
        body.set_linvel(Vector::ZERO, true);
        body.set_angvel(0.0, true);
        body.lock_rotations(true, true);
        let collider = body.colliders().first().copied();
        if let Some(c) = collider.and_then(|c| self.world.colliders.get_mut(c)) {
            let was = c.shared_shape().clone();
            if let Some(ball) = was.as_ball() {
                c.set_shape(SharedShape::ball(ball.radius * wide));
            }
            balloon.was = Some(was);
        }
        true
    }

    /// Lets the balloons and lifts go on, for one step.
    pub(super) fn lift(&mut self) {
        let dt = 1.0 / STEPS;
        for lift in &mut self.lifts {
            let by = if lift.is_up { lift.speed } else { -lift.speed };
            lift.now = (lift.now + by * dt).clamp(0.0, 1.0);
        }
        let mut balloons = std::mem::take(&mut self.balloons);
        let wind = |play: &Self, body: RigidBodyHandle| {
            let at = play.world.bodies.get(body).map(|b| to_mm(b.translation()));
            at.map_or(Pt::default(), |at| {
                super::fans::blown_at(&play.fans, at) * BLOWN
            })
        };
        for balloon in &mut balloons {
            match &mut balloon.now {
                Air::Fills(t) | Air::Returns(t) => *t += dt,
                Air::Floats(t) => {
                    *t += dt;
                    let (since, is_over) = (*t, *t > FLOATS);
                    let wind = wind(self, balloon.body);
                    if let Some(body) = self.world.bodies.get_mut(balloon.body) {
                        let turn = since / EVERY * std::f64::consts::TAU;
                        let to =
                            Vector::new(real(DRIFTS * turn.sin() + wind.x), real(RISES - wind.y));
                        let now = body.linvel();
                        body.set_linvel(now.lerp(to, real(YIELDS * dt)), true);
                    }
                    if is_over {
                        balloon.now = Air::Pops(0.0);
                        self.let_touch(balloon.body, false);
                        if let Some(body) = self.world.bodies.get_mut(balloon.body) {
                            body.set_body_type(RigidBodyType::KinematicPositionBased, true);
                            body.set_linvel(Vector::ZERO, true);
                        }
                    }
                }
                Air::Pops(t) => {
                    *t += dt;
                    if *t > BURSTS + AWAY {
                        balloon.now = Air::Returns(0.0);
                        self.put_back(balloon);
                    }
                }
            }
        }
        balloons.retain(|b| !matches!(b.now, Air::Returns(t) if t > APPEARS));
        self.balloons = balloons;
    }

    /// Has a ball that was a balloon lie where it was drawn.
    fn put_back(&mut self, balloon: &Balloon) {
        let home = self.movers.iter().find(|m| m.body == balloon.body);
        let home = home.map_or(Vector::ZERO, |m| to_metres(m.home));
        self.let_touch(balloon.body, true);
        let Some(body) = self.world.bodies.get_mut(balloon.body) else {
            return;
        };
        body.set_body_type(RigidBodyType::Dynamic, true);
        body.set_position(Pose::from_translation(home), true);
        body.set_linvel(Vector::ZERO, true);
        body.set_angvel(0.0, true);
        body.set_gravity_scale(1.0, true);
        body.lock_rotations(false, true);
        let collider = body.colliders().first().copied();
        if let Some((c, was)) = collider
            .and_then(|c| self.world.colliders.get_mut(c))
            .zip(balloon.was.clone())
        {
            c.set_shape(was);
        }
    }

    /// How much of a ball is seen that was a balloon until just now.
    pub(super) fn fades(&self, id: ObjectId) -> f64 {
        match self.balloons.iter().find(|b| b.id == id).map(|b| b.now) {
            Some(Air::Pops(t)) => 1.0 - eased(t / BURSTS),
            Some(Air::Returns(t)) => eased(t / APPEARS),
            _ => 1.0,
        }
    }

    /// Whether it's away as a balloon, so that a drawing that's kept has it where it was.
    pub(super) fn is_away(&self, id: ObjectId) -> bool {
        let mut balloons = self.balloons.iter();
        balloons.any(|b| b.id == id && !matches!(b.now, Air::Returns(_)))
    }

    /// A ball as the balloon it is now.
    pub(super) fn balloon(&self, o: &Object) -> Option<Shape> {
        let balloon = self.balloons.iter().find(|b| b.id == o.id)?;
        let middle = to_mm(self.world.bodies.get(balloon.body)?.translation());
        let frame = o.shape.frame();
        let wide = balloon.wider();
        let from = frame.center();
        let grown = |p: Pt| middle + (p - from) * wide;
        let (since, is_popped) = match balloon.now {
            Air::Returns(_) => return None,
            Air::Fills(_) => return Some(o.shape.map(grown)),
            Air::Floats(_) => (0.0, false),
            Air::Pops(t) => (t, true),
        };
        let [w, _, h] = Kind::Balloon.size();
        let k = frame.width() * wide / w;
        let foot = middle + pt(0.0, h * MIDDLE * k);
        let model = Model::new(Kind::Balloon, View::Front, foot, 0);
        let shape = Shape::Model(model.map(|p| foot + (p - foot) * k));
        if !is_popped {
            return Some(shape);
        }
        // As someone bursts who's as large.
        let size = frame.width() * wide * 1.5;
        let mut lines = shape.lines();
        for p in lines.iter_mut().flatten() {
            let off = (*p - middle) * (1.0 / size);
            *p = walker::MIDDLE + pt(off.x, -off.y);
        }
        let mut lines = burst(&lines, since, false);
        for p in lines.iter_mut().flatten() {
            let off = *p - walker::MIDDLE;
            *p = middle + pt(off.x, -off.y) * size;
        }
        Some(Shape::Figure { lines })
    }

    /// Sends a lift up, or down if it's up there or on its way.
    pub(super) fn send(&mut self, id: ObjectId) {
        if let Some(lift) = self.lifts.iter_mut().find(|l| l.id == id) {
            lift.is_up = !lift.is_up;
            return;
        }
        let Some(model) = self.before.get(id).and_then(|o| o.shape.model()) else {
            return;
        };
        let Some(now) = model.lift() else {
            return;
        };
        let k = model.size()[2] / model.kind().size()[2];
        let travel = match model.kind() {
            Kind::Stand => crate::furniture::STAND_LIFTS,
            _ => crate::furniture::LIFTS,
        };
        self.lifts.push(Lift {
            id,
            is_up: now < 0.5,
            now,
            // A stand is there at once.
            speed: if model.kind() == Kind::Stand {
                STEPS
            } else {
                LIFTS / (travel * 10.0 * k)
            },
        });
    }

    /// Something on its lift as high as it is now.
    pub(super) fn lifted(&self, id: ObjectId, shape: &Shape) -> Option<Shape> {
        let lift = self.lifts.iter().find(|l| l.id == id)?;
        let model = shape.model()?.clone();
        Some(Shape::Model(model.lifted(lift.now)))
    }
}

impl Balloon {
    /// How wide it is, of the ball.
    fn wider(&self) -> f64 {
        match self.now {
            Air::Fills(t) => {
                // With each breath a little more.
                let breath = t / BLOWS * BREATHS;
                let part = breath.floor() + eased(breath.fract() * 1.6);
                mix(1.0, WIDER, (part / BREATHS).min(1.0))
            }
            Air::Floats(_) | Air::Pops(_) => WIDER,
            Air::Returns(_) => 1.0,
        }
    }
}

/// Where the mouth is above the feet of who blows, and how far ahead of it they hold what
/// they blow up, in parts of their height.
pub(super) const MOUTH: f64 = 0.9;
pub(super) const AHEAD: f64 = REACHES * 0.35;
