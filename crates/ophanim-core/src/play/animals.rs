//! What the animals do by themselves while a drawing plays: they walk a little to and fro, go to
//! who looks at them, and greet each other. They're stroked and picked up in `deeds.rs`.

use rapier2d::prelude::{Collider, QueryFilter, Ray};

use super::*;
use crate::beast::{self, LANDS, Leap, STEP, Seen, Stance, TAKES_OFF};
use crate::body::{Rising, eased, mix};
use crate::fear::Fear;
use crate::solid::{Layer, Solid};

/// How long an animal is glad, seconds.
pub(super) const GLAD: f64 = 1.6;
/// How soon it begins to hop then.
const HOPS: f64 = 0.5;
/// How far they go from where they were put, metres, and how fast, metres a second.
const ROAMS: f64 = 0.8;
const PACE: f64 = 0.42;
/// How soon one that runs is as fast as it means to be, and how much quicker it turns.
const SPEEDS_UP: f64 = 5.0;
const WHIRLS: f64 = 2.2;
/// How long a bark or a hiss is seen, seconds.
const SAYS: f64 = crate::body::HEARD;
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
/// How long one takes to turn round, seconds, and how often it lifts a paw meanwhile, steps a
/// second.
const TURNS: f64 = 0.55;
const TREADS: f64 = 1.9;
/// How long one stands before it sits down, seconds.
const SITS_AFTER: f64 = 2.2;
/// How often a cat that could jumps onto something, of 1, how high and how far that is at
/// most, metres, and how much room it needs there, in parts of how long it is.
const JUMPS: f64 = 0.6;
const HIGHEST: f64 = 1.25;
const FARTHEST: f64 = 1.5;
const ROOM: f64 = 0.62;
/// How long it's getting ready for that, and is landing, seconds.
const GATHERS: f64 = 0.5;
const SETTLES: f64 = 0.4;
/// How long it stays up there, seconds: at least that, and up to so much more.
const STAYS: [f64; 2] = [6.0, 10.0];
/// How often a dog lies down when it could walk on, of 1, for how long, and after how long its
/// head goes down too, seconds.
const LIES: f64 = 0.45;
const LONG: [f64; 2] = [9.0, 9.0];
const NAPS: f64 = 4.0;
/// What hangs from someone's hands: how hard it swings back, how soon it's still, and how far
/// it lags behind when it's carried on, degrees.
const SWINGS_BACK: f64 = 34.0;
const SWINGS_LESS: f64 = 2.6;
const LAGS: f64 = 190.0;

/// How far a scared one ducks at least, of 1.
const DUCKS: f64 = 0.45;

#[derive(Debug)]
pub(super) struct Animal {
    pub(super) id: ObjectId,
    pub(super) body: RigidBodyHandle,
    /// Half its size, metres.
    pub(super) half: Vector,
    /// It was drawn looking to the right.
    is_drawn_right: bool,
    pub(super) looks_right: bool,
    /// From -1, to the left, to 1.
    facing: f64,
    /// Around where it walks and where it goes now, metres.
    home: f64,
    pub(super) to: Option<f64>,
    /// Seconds since the start, and when it does something next.
    pub(super) time: f64,
    pub(super) next: f64,
    /// How often it did something: what comes next depends on it.
    count: u64,
    /// Turns of its legs, and how much they move, from 0 to 1.
    steps: f64,
    moves: f64,
    /// How much it lifts its paws because it turns, from 0 to 1.
    treads: f64,
    /// Whether it has left how it was drawn, and how far a cat's head has turned with that,
    /// from 0 to 1.
    is_stirred: bool,
    stirred: f64,
    /// Seconds since it was glad, since it was stroked, and how often it was.
    pub(super) glad: f64,
    pub(super) since: f64,
    stroked: u32,
    /// How long it has greeted another, and until when it doesn't mind any.
    pub(super) greets: f64,
    pub(super) ignores: f64,
    /// How long it has lain still since it was let go of.
    rests: f64,
    /// Cats jump onto things, and dogs lie down.
    pub(super) kind: Kind,
    pub(super) leap: Option<Jump>,
    pub(super) perch: Option<Perch>,
    /// Until when it lies, how far it does, with its head up and down, and since when.
    pub(super) lies_until: f64,
    lies: [f64; 2],
    lain: f64,
    /// How glad it is to be stroked, from 0 to 1.
    purrs: f64,
    /// How long it has been jumping for joy, seconds: once it began it goes on to the end.
    pub(super) hops: f64,
    /// How long it has stood, seconds, how far it has sat down, and how much it hangs in
    /// someone's hands, from 0 to 1.
    pub(super) stood: f64,
    sits: f64,
    hangs: f64,
    pub(super) is_held: bool,
    /// How far what hangs swings, degrees, and how fast, and how fast it's carried, metres a
    /// second.
    swing: f64,
    swings: f64,
    /// How much it wags its tail, from 0 to 1, and how far on it is with that, radians.
    wags: f64,
    wagged: f64,
    /// It's up to something in `antics.rs`, which tells it where to go and what to do.
    pub(super) is_busy: bool,
    /// How fast it's to run, or 0 for a walk, how fast it does, metres a second, and how much
    /// of a run that is, from 0 to 1.
    pub(super) fast: f64,
    speed: f64,
    runs: f64,
    /// Whether it's angry, and how much, from 0 to 1.
    pub(super) is_angry: bool,
    angry: f64,
    fear: Fear,
    /// Seconds since it barked or hissed.
    said: f64,
    /// Whose legs it rubs against, and where the middle between them is, millimetres.
    pub(super) rubs: Option<(ObjectId, f64)>,
}

/// A jump to somewhere else.
#[derive(Debug, Clone, Copy)]
pub(super) struct Jump {
    /// From where to where its feet go, metres.
    from: Vector,
    to: Vector,
    /// How long it's been jumping, seconds: that begins once it has turned there.
    since: f64,
    onto: Option<Perch>,
}

/// What it's on: a thing, and where on that its feet are, metres.
#[derive(Debug, Clone, Copy)]
pub(super) struct Perch {
    body: RigidBodyHandle,
    at: Vector,
}

/// What an animal turns about, on the floor under its middle, and how large it is, of one in
/// centimetres.
#[derive(Debug, Clone, Copy)]
pub(super) struct About {
    pub(super) at: Pt,
    pub(super) wide: f64,
    pub(super) high: f64,
}

impl Animal {
    /// What it sits or lies on.
    pub(super) fn perched(&self) -> Option<RigidBodyHandle> {
        self.perch.map(|p| p.body)
    }
}

impl Jump {
    /// One in the middle of a run, which needs little getting ready.
    pub(super) fn running(from: Vector, to: Vector, onto: Option<Perch>) -> Self {
        let since = GATHERS * 0.55;
        Self {
            from,
            to,
            since,
            onto,
        }
    }

    /// How far it goes above the higher end, metres.
    const OVER: f64 = 0.1;

    /// How long it's in the air, and how fast it goes up at first.
    fn flight(&self) -> (f64, f64) {
        let up = f64::from(self.to.y - self.from.y);
        let top = up.max(0.0) + Self::OVER;
        let falls = |far: f64| (2.0 * far / GRAVITY).sqrt();
        (falls(top) + falls(top - up), (2.0 * GRAVITY * top).sqrt())
    }

    /// How far on it is, as a part of the whole; more than 1 once it's over.
    fn part(&self) -> f64 {
        let (flies, _) = self.flight();
        let since = self.since - GATHERS;
        if since < 0.0 {
            TAKES_OFF * self.since / GATHERS
        } else if since < flies {
            TAKES_OFF + (LANDS - TAKES_OFF) * since / flies
        } else {
            LANDS + (1.0 - LANDS) * (since - flies) / SETTLES
        }
    }

    /// Where its feet are.
    fn at(&self) -> Vector {
        let (flies, fast) = self.flight();
        let since = (self.since - GATHERS).clamp(0.0, flies);
        if since >= flies {
            return self.to;
        }
        let up = fast * since - GRAVITY * since * since / 2.0;
        let x = f64::from(self.from.x) + f64::from(self.to.x - self.from.x) * since / flies;
        Vector::new(real(x), self.from.y + real(up))
    }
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

/// A cat or a dog; one that's drawn is what it looks like more.
fn kind(shape: &Shape) -> Kind {
    let b = shape.bounds();
    match shape.model() {
        Some(model) => model.kind(),
        None if b.width() > b.height() * 1.2 => Kind::Dog,
        None => Kind::Cat,
    }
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
            treads: 0.0,
            is_stirred: false,
            stirred: 0.0,
            glad: GLAD,
            since: COUNTS,
            stroked: 0,
            greets: 0.0,
            ignores: 0.0,
            rests: 0.0,
            kind: kind(&o.shape),
            leap: None,
            perch: None,
            lies_until: 0.0,
            lies: [0.0; 2],
            lain: 0.0,
            purrs: 0.0,
            hops: GLAD,
            stood: SITS_AFTER * hash(o.id.0 ^ 7),
            sits: 0.0,
            hangs: 0.0,
            is_held: false,
            swing: 0.0,
            swings: 0.0,
            wags: 0.0,
            wagged: 0.0,
            is_busy: false,
            fast: 0.0,
            speed: 0.0,
            runs: 0.0,
            is_angry: false,
            angry: 0.0,
            fear: Fear::default(),
            said: SAYS,
            rubs: None,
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

    /// Whether it's glad to be stroked, rather than wanting to be picked up.
    pub(super) fn lets_stroke(&self) -> bool {
        self.since >= COUNTS || self.stroked < STROKED
    }

    /// The next of its random numbers, from 0 to 1.
    fn any(&mut self) -> f64 {
        self.count += 1;
        hash(self.id.0 << 20 ^ self.count)
    }

    /// Where it goes and looks, seeing `met`.
    fn decide(&mut self, x: f64, met: Option<Met>) {
        if self.fear.is_on() {
            // It stays where it is.
            (self.to, self.greets, self.lies_until) = (None, 0.0, 0.0);
            return;
        }
        if self.glad < GLAD && met.is_none_or(|m| !m.is_animal) {
            self.to = None;
            return;
        }
        let Some(met) = met else {
            self.greets = 0.0;
            if self.to.is_none() && self.time > self.next {
                if self.kind == Kind::Dog && self.lies_until < self.time && self.any() < LIES {
                    self.lies_until = self.time + LONG[0] + LONG[1] * self.any();
                    self.next = self.lies_until + 0.5;
                    return;
                }
                let to = self.home + (self.any() * 2.0 - 1.0) * ROAMS;
                self.to = ((to - x).abs() > 0.15).then_some(to);
                self.next = self.time + 1.0;
            }
            return;
        };
        self.lies_until = 0.0;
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
        self.said += dt;
        let mut gone = 0.0;
        if let Some(to) = self.to {
            self.looks_right = to > x;
            let way = if self.looks_right { 1.0 } else { -1.0 };
            // Once it has turned there, and got up.
            if self.facing * way > 0.6 && self.is_up() && self.hops >= GLAD {
                let pace = if self.fast > 0.0 {
                    self.speed.max(PACE)
                } else {
                    PACE
                };
                gone = way * (pace * dt).min((to - x).abs());
            }
            if (to - x).abs() < 0.01 {
                self.to = None;
                self.next = self.time + 1.5 + 4.0 * self.any();
            }
        }
        // Glad to see someone, it only wags its tail while it sits.
        let is_stroked = self.since < GLAD;
        // Who strokes it calms it down.
        let may = self.to.is_none() && self.leap.is_none() && !is_stroked && !self.is_held;
        self.fear.advance(dt, may);
        let is_scared = self.fear.is_on() && may;
        self.stood = if self.to.is_some()
            || self.leap.is_some()
            || is_stroked
            || self.greets > 0.0
            || self.is_held
            || self.is_busy
            || is_scared
        {
            0.0
        } else {
            self.stood + dt
        };
        let nears = |now: &mut f64, is: bool, rate: f64| {
            *now += (f64::from(u8::from(is)) - *now) * (1.0 - (-dt * rate).exp());
        };
        if is_stroked || self.is_held {
            self.lies_until = 0.0;
        }
        let lies = self.time < self.lies_until;
        // It sits down first.
        nears(&mut self.sits, self.stood > SITS_AFTER || lies, 6.0);
        nears(&mut self.lies[0], lies && self.sits > 0.8, 3.5);
        self.lain = if self.lies[0] > 0.9 {
            self.lain + dt
        } else {
            0.0
        };
        nears(&mut self.lies[1], self.lain > NAPS, 2.5);
        let purrs = (is_stroked || self.rubs.is_some()) && self.kind == Kind::Cat;
        nears(&mut self.purrs, purrs, 7.0);
        nears(&mut self.hangs, self.is_held, 4.0);
        self.hops += dt;
        // Stroked, a cat puts its back up instead.
        let is_free = !self.is_held && self.leap.is_none() && !purrs && !is_scared;
        if self.glad < HOPS && self.hops >= GLAD && self.is_up() && is_free {
            self.hops = 0.0;
        }
        let is_glad = self.glad < GLAD;
        let wags = !is_scared && (is_glad || self.is_content() && self.lies[1] < 0.5);
        nears(&mut self.wags, wags, 5.0);
        // Slowly when it only stands there, and quicker the gladder it is.
        self.wagged += dt * (1.8 + if is_glad { 9.0 } else { 5.5 * self.wags });
        self.swings += (-self.swing * SWINGS_BACK - self.swings * SWINGS_LESS) * dt;
        self.swing = (self.swing + self.swings * dt).clamp(-40.0, 40.0);
        let faces = if self.looks_right { 1.0 } else { -1.0 };
        let off = faces - self.facing;
        let turn = 2.0 * dt / TURNS * if self.fast > 0.0 { WHIRLS } else { 1.0 };
        self.facing += off.clamp(-turn, turn);
        let turns = off != 0.0 && self.sits < 0.5;
        nears(&mut self.treads, turns, 14.0);
        self.steps += TREADS * self.treads * dt;
        let walks = f64::from(u8::from(gone != 0.0));
        self.moves += (walks - self.moves) * (1.0 - (-dt * 10.0).exp());
        let is_running = gone != 0.0 && self.fast > 0.0;
        // It starts from a walk each time, as after each turn.
        let wanted = if is_running { self.fast } else { 0.0 };
        self.speed += (wanted - self.speed) * (1.0 - (-dt * SPEEDS_UP).exp());
        nears(&mut self.runs, is_running && self.speed > 2.0 * PACE, 9.0);
        nears(&mut self.angry, self.is_angry, 8.0);
        let jumps = self.leap.is_some();
        self.is_stirred |= gone != 0.0 || turns || jumps || self.is_held || self.is_angry;
        nears(&mut self.stirred, self.is_stirred, 8.0);
        let stride = beast::stride(self.kind).unwrap_or(STEP);
        let step = mix(STEP, stride, self.runs);
        self.steps += gone.abs() / (2.0 * f64::from(self.half.y) * step);
        gone
    }

    /// Has it sit down, hop or only wag its tail where it is, and nothing else.
    pub(super) fn begin(&mut self, sits: bool, hops: bool) {
        self.next = f64::INFINITY;
        self.stood = if sits { SITS_AFTER } else { 0.0 };
        // It hops for joy at first, and wags its tail for a while then.
        self.glad = if hops {
            0.0
        } else if sits {
            GLAD
        } else {
            HOPS
        };
    }

    /// Has it stand still again.
    pub(super) fn finish(&mut self) {
        self.stood = f64::NEG_INFINITY;
        self.glad = GLAD;
    }

    /// Whether it wags its tail by itself: a while now and then.
    fn is_content(&self) -> bool {
        /// Each so many seconds it may, for so long, and this often it does, of 1.
        const EACH: f64 = 4.5;
        const LONG: f64 = 2.0;
        const OFTEN: f64 = 0.95;
        let turn = self.time / EACH + hash(self.id.0 ^ 3);
        turn.fract() * EACH < LONG && hash(self.id.0 ^ turn as u64 ^ 0x7a11) < OFTEN
    }

    /// Whether it's on its feet, and not about to sit or lie.
    fn is_up(&self) -> bool {
        self.sits < 0.25 && self.lies[0] < 0.2
    }

    fn stays(&mut self) {
        self.to = None;
        self.next = self.time + 1.0;
    }

    pub(super) fn is_running(&self) -> bool {
        self.runs > 0.1
    }

    /// Whether it could be up to something: it goes about by itself, and isn't at anything.
    pub(super) fn is_free(&self) -> bool {
        let is_glad = self.glad < GLAD || self.since < GLAD;
        self.leap.is_none() && self.perch.is_none() && !is_glad && !self.is_held
    }

    /// Has it bark, or hiss.
    pub(super) fn say(&mut self) -> Call {
        self.said = 0.0;
        if self.kind == Kind::Dog {
            Call::Bark
        } else {
            Call::Hiss
        }
    }

    /// Whether it looks where it's to look, and stands.
    pub(super) fn is_ready(&self) -> bool {
        let way = if self.looks_right { 1.0 } else { -1.0 };
        self.is_up() && self.facing * way > 0.9
    }

    /// From -1, to the left, to 1.
    pub(super) fn facing(&self) -> f64 {
        self.facing
    }

    /// What it says, rising from its head at the end of its body: `shape` is where it is.
    pub(super) fn says(&self, shape: &Shape) -> Option<Said> {
        let b = shape.bounds();
        let ahead = f64::from(self.half.x) * 1000.0 * self.facing;
        let word = Rising {
            text: match self.kind {
                Kind::Dog => "WOOF",
                _ => "HISS",
            },
            from: pt(b.center().x + ahead, b.min.y),
            part: self.said / SAYS,
            aside: 0.0,
            over: 0.0,
            much: 1.0,
        };
        word.said(|p| p)
    }

    /// Whether it's drawn the other way round.
    fn is_mirrored(&self) -> bool {
        (self.facing >= 0.0) != self.is_drawn_right
    }

    /// It as it is now, and where a point of it is in the drawing: `shape` is where it is.
    fn posed(&self, shape: &Shape) -> Option<(Seen, impl Fn(Pt) -> Pt + use<>)> {
        let (now, about) = self.stance(shape)?;
        let kind = self.kind;
        let middle = beast::middle(kind)?;
        let place = move |p: Pt| about.at + pt((p.x - middle) * about.wide, -p.y * about.high);
        Some((beast::seen(kind, &now)?, place))
    }

    /// How it holds itself, and what it turns about: `shape` is where it is.
    pub(super) fn stance(&self, shape: &Shape) -> Option<(Stance, About)> {
        /// How far from its back end, where it stood, the hands are that hold it, millimetres.
        const HANDS: f64 = 250.0;
        let b = shape.bounds();
        let kind = self.kind;
        let drawn = beast::standing(kind)?;
        let whole = Bounds::around(drawn.lines.into_iter().flatten())?;
        // How large it is, not how much of it shows once it's pivoted.
        let square = match shape.model() {
            Some(m) if m.yaw() != 0.0 => Shape::Model(m.clone().spun(-m.yaw())).bounds(),
            _ => b,
        };
        let (across, up) = (
            square.width() / whole.width(),
            square.height() / whole.height(),
        );
        let leaps = match &self.leap {
            Some(jump) => Some((jump.part().min(1.0), Leap::Away)),
            None => (self.hops < GLAD).then(|| (self.hops / GLAD, Leap::Here)),
        };
        let now = Stance {
            // Slowly at first and at the end.
            way: 180.0 * eased((1.0 - self.facing) / 2.0),
            heeds: 1.0 - self.stirred,
            steps: self.steps,
            walks: self.moves,
            treads: self.treads,
            runs: self.runs,
            angry: self.angry,
            // Some duck lower than others.
            scared: self.fear.much() * mix(DUCKS, 1.0, self.fear.any(3)),
            trembles: self.fear.trembles() * self.fear.much(),
            // The head goes up with it.
            barks: (std::f64::consts::PI * (self.said / 0.26).min(1.0)).sin(),
            lies: self.lies,
            glad: self.purrs,
            leaps,
            sits: self.sits,
            hangs: self.hangs,
            hands: HANDS / across.max(1e-6),
            swing: self.swing,
            wags: self.wags,
            wagged: self.wagged,
        };
        // Looking left it's as far from its middle as looking right.
        let (from, to) = (whole.center().x, pt(b.center().x, b.max.y));
        let middle = beast::middle(kind)?;
        let aside = (middle - from) * (now.way.to_radians().cos() - 1.0);
        let about = About {
            at: to + pt((middle - from + aside) * across, 0.0),
            wide: across,
            high: up,
        };
        Some((now, about))
    }

    /// It as it is now: `shape` is where it is, and looks the way it does.
    pub(super) fn seen(&self, shape: &Shape) -> Option<Shape> {
        let (seen, place) = self.posed(shape)?;
        let mut lines = seen.lines;
        for p in lines.iter_mut().flatten() {
            *p = place(*p);
        }
        Some(Shape::Figure { lines })
    }

    /// What it hides now.
    pub(super) fn pieces(&self, shape: &Shape) -> Vec<Vec<Pt>> {
        let Some((seen, place)) = self.posed(shape) else {
            return Vec::new();
        };
        let pieces = seen.parts.iter().flat_map(|p| &p.pieces);
        pieces
            .map(|piece| hull(&piece.iter().map(|p| place(*p)).collect::<Vec<_>>()))
            .filter(|piece| piece.len() > 2)
            .collect()
    }

    /// Its body as it is now.
    pub(super) fn solid(&self, shape: &Shape) -> Option<Solid> {
        let model = shape.model()?;
        let (seen, place) = self.posed(shape)?;
        let mut lines = seen.lines;
        for p in lines.iter_mut().flatten() {
            *p = place(*p);
        }
        let [_, deep, high] = model.size();
        let (near, k) = (model.stands()[2], high / beast::high(model.kind())?);
        let layers = seen.parts.into_iter().map(|part| Layer {
            near: near + part.near * k,
            deep: deep / 2.0,
            pieces: part
                .pieces
                .iter()
                .map(|piece| hull(&piece.iter().map(|p| place(*p)).collect::<Vec<_>>()))
                .filter(|piece| piece.len() > 2)
                .collect(),
            skin: Vec::new(),
        });
        Some(Solid::of_layers(&layers.collect::<Vec<_>>(), lines))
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
    pub(super) fn roam(&mut self, gravity: f64) {
        let mut animals = std::mem::take(&mut self.animals);
        let places: Vec<Option<Vector>> = animals.iter().map(|a| self.stands(a)).collect();
        // Where others are up on something, or jump to.
        let up = animals.iter().zip(&places);
        let taken: Vec<_> = up
            .filter_map(|(a, at)| {
                let to = a.leap.map(|l| l.to).or(at.filter(|_| a.perch.is_some()));
                Some((a.id, to?))
            })
            .collect();
        self.antics(&mut animals, &places, &taken);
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
                let is_busy = animals[i].is_busy || animals[k].is_busy;
                let is_free = met[i].is_none() && met[k].is_none() && !is_busy;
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
            animal.is_held = false;
            animal.fear.set(self.is_scary, animal.id.0);
            let x = f64::from(at.x);
            let met = met.or_else(|| self.looked_at(animal, at));
            if animal.leap.is_none() && !animal.is_busy {
                animal.decide(x, met);
            }
            if animal.greets > GREETS {
                // They part.
                animal.greets = 0.0;
                animal.ignores = animal.time + IGNORES;
                let away = if animal.looks_right { -1.0 } else { 1.0 };
                animal.to = Some(x + away * (0.4 + 0.5 * animal.any()));
            }
            if let Some(perch) = animal.perch
                && self.world.bodies.get(perch.body).is_none()
            {
                animal.perch = None;
                self.let_touch(animal.body, true);
                if let Some(body) = self.world.bodies.get_mut(animal.body) {
                    body.set_body_type(RigidBodyType::Dynamic, true);
                }
                continue;
            }
            if !animal.is_busy {
                self.go_up(animal, at, &taken);
            }
            if animal.leap.is_some() || animal.perch.is_some() {
                animal.to = None;
            }
            let mut gone = animal.step(x);
            if let Some(to) = self.leaps(animal) {
                if let Some(body) = self.world.bodies.get_mut(animal.body) {
                    let up = Vector::new(0.0, animal.half.y);
                    body.set_next_kinematic_translation(to + up);
                }
                continue;
            }
            if gone != 0.0 && !self.can_go(animal, at, gone.signum()) {
                gone = 0.0;
                animal.stays();
            }
            let mut by = Vector::new(real(gone), 0.0);
            if let Some((board, up)) = self.board_at(at + by) {
                // It goes up and down with what it's on, and presses on it.
                by.y = up - at.y;
                let mass = 4.0 * animal.half.x * animal.half.y * real(DENSITY);
                self.press(board, at + by, mass, gravity);
            }
            if let Some(body) = self.world.bodies.get_mut(animal.body) {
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
        (animal.leap, animal.perch) = (None, None);
        let holds = |f: &&Figure| f.carries.is_some_and(|c| c.body() == animal.body);
        let holder = self.figures.iter().flatten().find(holds);
        let is_taken = |f: &Figure| f.carries.is_some_and(|c| c.is_taken());
        let is_dragged = self.is_dragged(animal.body);
        animal.is_held = is_dragged || holder.is_some_and(is_taken);
        if let Some(figure) = holder {
            animal.looks_right = !figure.looks_left;
            animal.rests = 0.0;
            // It lags behind when it's carried on.
            let way = if animal.looks_right { 1.0 } else { -1.0 };
            let speed = self.world.bodies.get(animal.body);
            let speed = speed.map_or(0.0, |b| f64::from(b.linvel().x)) * way;
            let time = animal.time * 2.3;
            animal.swings += (speed.clamp(-3.0, 3.0) * LAGS + 14.0 * time.sin()) / STEPS;
        }
        animal.step(0.0);
        let Some(body) = self.world.bodies.get_mut(animal.body) else {
            return;
        };
        if !body.is_dynamic() {
            return;
        }
        let is_still = body.linvel().length() < 0.1 && !is_dragged;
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

    /// Has a cat that has nothing else to do jump onto something near it, or down again.
    fn go_up(&self, animal: &mut Animal, at: Vector, taken: &[(ObjectId, Vector)]) {
        if animal.kind != Kind::Cat || animal.leap.is_some() {
            return;
        }
        let is_taken = animal.perch.is_some() && self.is_taken(animal, at);
        let is_due = animal.to.is_none() && animal.time + 1.0 / STEPS > animal.next;
        let is_busy = animal.glad < GLAD || animal.greets > 0.0;
        if !is_taken && (!is_due || is_busy || self.is_scary) {
            return;
        }
        let could = if animal.perch.is_some() {
            self.ways_down(animal, at)
        } else if animal.any() < JUMPS {
            self.ways_up(animal, at, taken)
        } else {
            return;
        };
        let which = animal.any() * could.len() as f64;
        let Some((to, onto)) = could.get(which as usize).copied() else {
            if animal.perch.is_some() {
                animal.next = animal.time + 1.0;
            }
            return;
        };
        animal.looks_right = to.x > at.x;
        (animal.to, animal.perch) = (None, None);
        animal.leap = Some(Jump {
            from: at,
            to,
            since: 0.0,
            onto,
        });
    }

    /// All lines a cat can be on, and the bodies they're on.
    fn perches(&self) -> impl Iterator<Item = (RigidBodyHandle, &[Vector])> {
        let tops = self.tops.iter().map(|t| (t.body, &*t.line));
        tops.chain(self.ledges.iter().map(|l| (l.body, l.line.as_slice())))
    }

    /// Where a cat can jump up to: flat, with room for it, and nobody there.
    pub(super) fn ways_up(
        &self,
        animal: &Animal,
        at: Vector,
        taken: &[(ObjectId, Vector)],
    ) -> Vec<(Vector, Option<Perch>)> {
        let room = animal.half.x * real(ROOM);
        let mut ways = Vec::new();
        for (on, line) in self.perches() {
            let Some(body) = self.world.bodies.get(on) else {
                continue;
            };
            let is_car = |(_, body, role, _): &&(ObjectId, RigidBodyHandle, Role, Bounds)| {
                *body == on && role.what == Use::Drive
            };
            if self.uses.iter().any(|u| is_car(&u)) {
                continue;
            }
            for ends in line.windows(2) {
                let [a, b] = [ends[0], ends[1]].map(|p| body.position().transform_point(p));
                let (from, to) = (a.x.min(b.x) + room, a.x.max(b.x) - room);
                // A seat may be a little lower at its back.
                let slope = (b.y - a.y) / (b.x - a.x);
                let is_flat = slope.abs() < 0.12;
                let x = at.x.clamp(from.min(to), to.max(from));
                let feet = Vector::new(x, a.y + slope * (x - a.x));
                let up = f64::from(feet.y - at.y);
                if !is_flat || from > to || !(0.15..HIGHEST).contains(&up) {
                    continue;
                }
                // Not straight up: from where it is to the nearest place there.
                let far = f64::from((feet.x - at.x).abs());
                let is_beside = |(id, to): &(ObjectId, Vector)| {
                    *id != animal.id && (to.x - feet.x).abs() < 2.0 * animal.half.x
                };
                let is_free = !taken.iter().any(is_beside)
                    && !self.is_taken(animal, feet)
                    && self.is_clear(animal, at, feet);
                if (0.2..FARTHEST).contains(&far) && is_free {
                    let perch = Perch {
                        body: on,
                        at: body.position().inverse_transform_point(feet),
                    };
                    ways.push((feet, Some(perch)));
                }
            }
        }
        ways
    }

    /// Where it can jump down to from what it's on: the ground beside that.
    fn ways_down(&self, animal: &Animal, at: Vector) -> Vec<(Vector, Option<Perch>)> {
        let on = animal.perch.map(|p| p.body);
        let Some(body) = on.and_then(|b| self.world.bodies.get(b)) else {
            return Vec::new();
        };
        let lines = self.perches().filter(|(of, _)| Some(*of) == on);
        let ends = lines
            .flat_map(|(_, line)| line)
            .map(|p| body.position().transform_point(*p).x);
        let (from, to) = ends.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
        if from > to {
            return Vec::new();
        }
        let off = animal.half.x * 1.3;
        let mut ways = Vec::new();
        for x in [from - off, to + off] {
            let above = Vector::new(x, at.y + 0.05);
            let down = Ray::new(above, -Vector::Y);
            let Some(far) = self.meets(animal, &down, real(HIGHEST) * 2.0) else {
                continue;
            };
            let feet = above - Vector::new(0.0, far);
            if self.is_clear(animal, at, feet) {
                ways.push((feet, None));
            }
        }
        ways
    }

    /// Whether someone sits or lies where its feet would be.
    fn is_taken(&self, animal: &Animal, feet: Vector) -> bool {
        let at = to_mm(feet);
        let (wide, high) = (
            f64::from(animal.half.x) * 800.0,
            f64::from(animal.half.y) * 2000.0,
        );
        let around = Bounds::of(at - pt(wide, high), at + pt(wide, -20.0));
        let users = self.figures.iter().flatten().filter(|f| f.using.is_some());
        let mut filled = users.filter_map(|f| self.filled(f));
        let meets = |b: Bounds| {
            b.min.x < around.max.x
                && b.max.x > around.min.x
                && b.min.y < around.max.y
                && b.max.y > around.min.y
        };
        filled.any(meets)
    }

    /// Whether nothing's in the way from there up, over and down.
    fn is_clear(&self, animal: &Animal, from: Vector, to: Vector) -> bool {
        let top = from.y.max(to.y) + animal.half.y;
        let up = Ray::new(from + Vector::new(0.0, animal.half.y), Vector::Y);
        let across = Vector::new((to.x - from.x).signum(), 0.0);
        let over = Ray::new(Vector::new(from.x, top), across);
        let far = (to.x - from.x).abs() + animal.half.x;
        self.meets(animal, &up, top + animal.half.y - from.y)
            .is_none()
            && self.meets(animal, &over, far).is_none()
    }

    /// How far from its start a ray meets something that's in an animal's way.
    fn meets(&self, animal: &Animal, ray: &Ray, far: f32) -> Option<f32> {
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
        pipeline.cast_ray(ray, far, true).map(|(_, far)| far)
    }

    /// Goes on with a jump, or along with what it's on: where its feet are then, metres.
    fn leaps(&self, animal: &mut Animal) -> Option<Vector> {
        let Some(mut jump) = animal.leap else {
            let perch = animal.perch?;
            let on = self.world.bodies.get(perch.body);
            return on.map(|b| b.position().transform_point(perch.at));
        };
        let way = if animal.looks_right { 1.0 } else { -1.0 };
        if jump.since > 0.0 || animal.facing * way > 0.9 && animal.is_up() {
            jump.since += 1.0 / STEPS;
        }
        if let Some(to) = jump.onto
            && let Some(on) = self.world.bodies.get(to.body)
        {
            jump.to = on.position().transform_point(to.at);
        }
        animal.leap = Some(jump);
        if jump.part() >= 1.0 {
            animal.leap = None;
            animal.perch = jump.onto;
            let stays = if jump.onto.is_some() {
                STAYS
            } else {
                animal.home = f64::from(jump.to.x);
                [1.5, 3.0]
            };
            animal.next = animal.time + stays[0] + stays[1] * animal.any();
        }
        Some(jump.at())
    }

    /// Whether an animal at `at` can go on that way: nothing's in front of it, and there's
    /// ground.
    pub(super) fn can_go(&self, animal: &Animal, at: Vector, way: f64) -> bool {
        let ahead = Vector::new(real(way), 0.0);
        let front = Ray::new(at + Vector::new(0.0, animal.half.y), ahead);
        let is_blocked = self.meets(animal, &front, animal.half.x + 0.06).is_some();
        let foot = at + ahead * (animal.half.x * 0.7) + Vector::new(0.0, 0.05);
        let ground = Ray::new(foot, -Vector::Y);
        !is_blocked && self.meets(animal, &ground, 0.1).is_some()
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
    fn one_that_waits_sits_and_gets_up_to_be_stroked_and_hangs_when_held() {
        for word in ["cat", "dog"] {
            let (mut play, ids) = scene(&[("person", 0.0), (word, 700.0)], None);
            let high = |play: &Play| play.posed().get(ids[1]).unwrap().shape.bounds();
            let stood = high(&play);
            run(&mut play, 6.0);
            assert!(play.animals[0].sits > 0.9, "{word}");
            assert!(high(&play).max.y < 20.0);
            // Its back end is on the floor and not in the air.
            let lines = play.posed().get(ids[1]).unwrap().shape.lines().concat();
            let b = high(&play);
            for is_left in [true, false] {
                let end = lines.iter().filter(|p| {
                    let at = (p.x - b.min.x) / b.width();
                    if is_left { at < 0.6 } else { at > 0.4 }
                });
                let low = end.map(|p| p.y).fold(f64::MIN, f64::max);
                let is_back = play.animals[0].facing > 0.0;
                assert!(low > -30.0 || is_left != is_back, "{word}: {low}");
            }
            let mut act = NONE;
            act[0].act = true;
            for i in 0..3 {
                for _ in 0..6 {
                    play.step(act, &Forces::default());
                }
                run(&mut play, 1.0);
                assert!(play.animals[0].sits < 0.3, "{word} {i}");
                run(&mut play, 1.0);
            }
            assert!(play.animals[0].hangs > 0.9, "{word}");
            let hangs = high(&play);
            assert!(hangs.max.y < -300.0, "{word}: {hangs:?}");
            assert!(hangs.height() > stood.height(), "{word}: {hangs:?}");
        }
    }

    #[test]
    fn a_cat_jumps_onto_a_chair_and_down_again_and_a_dog_does_not() {
        for word in ["cat", "dog"] {
            let (mut play, _) = scene(&[("chair", 900.0), (word, 0.0)], None);
            let foot = |play: &Play| {
                let a = &play.animals[0];
                let y = play.world.bodies[a.body].translation().y;
                f64::from(y - a.half.y)
            };
            let (mut was, mut ups, mut is_up) = (foot(&play), 0, false);
            for _ in 0..(240.0 * STEPS) as u32 {
                run(&mut play, 1.5 / STEPS);
                let now = foot(&play);
                assert!((now - was).abs() < 0.12, "{word}: from {was} to {now}");
                assert!((-0.02..0.8).contains(&now), "{word}: {now}");
                let is_there = play.animals[0].perch.is_some();
                if is_there {
                    assert!((0.35..0.6).contains(&now), "{word}: {now}");
                }
                ups += u32::from(is_there && !is_up);
                (was, is_up) = (now, is_there);
            }
            assert_eq!(ups > 1, word == "cat", "{word}: {ups}");
        }
    }

    #[test]
    fn a_cat_jumps_onto_a_sofas_seats_and_its_back() {
        let (mut play, _) = scene(&[("sofa", 1500.0), ("cat", 0.0)], None);
        let (mut on_seat, mut on_back) = (false, false);
        for _ in 0..(600.0 * STEPS) as u32 {
            run(&mut play, 1.5 / STEPS);
            let a = &play.animals[0];
            if a.perch.is_some() && a.leap.is_none() {
                let foot = play.world.bodies[a.body].translation().y - a.half.y;
                on_seat |= (foot - 0.38).abs() < 0.03;
                on_back |= (foot - 0.836).abs() < 0.03;
            }
            if on_seat && on_back {
                break;
            }
        }
        assert!(on_seat && on_back, "{on_seat} {on_back}");
    }

    #[test]
    fn a_cat_falls_when_what_it_is_on_is_gone() {
        let (mut play, _) = scene(&[("chair", 900.0), ("cat", 0.0)], None);
        for _ in 0..3000 {
            run(&mut play, 0.1);
            if play.animals[0].perch.is_some() {
                break;
            }
        }
        let on = play.animals[0].perch.unwrap().body;
        play.world.remove_body(on);
        play.tops.clear();
        run(&mut play, 2.0);
        let a = &play.animals[0];
        let foot = play.world.bodies[a.body].translation().y - a.half.y;
        assert!(a.perch.is_none() && foot.abs() < 0.05, "{foot}");
    }

    #[test]
    fn a_dog_lies_down_now_and_then_and_a_cat_does_not() {
        for word in ["dog", "cat"] {
            let (mut play, ids) = scene(&[(word, 0.0)], None);
            let (mut lay, mut slept) = (false, false);
            for _ in 0..1200 {
                run(&mut play, 0.1);
                let [lies, naps] = play.animals[0].lies;
                (lay, slept) = (lay || lies > 0.9, slept || naps > 0.9);
                let b = play.posed().get(ids[0]).unwrap().shape.bounds();
                assert!(b.max.y < 20.0, "{word}: {b:?}");
                assert!(naps < 0.95 || b.height() < 330.0, "{word}: {b:?}");
            }
            assert_eq!((lay, slept), (word == "dog", word == "dog"), "{word}");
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
    fn an_animal_wags_its_tail_now_and_then_by_itself() {
        let (mut play, _) = scene(&[("dog", 0.0)], None);
        let mut much = 0;
        for _ in 0..600 {
            run(&mut play, 0.1);
            much += u32::from(play.animals[0].wags > 0.5);
        }
        assert!((60..480).contains(&much), "{much}");
    }

    #[test]
    fn every_drawn_line_of_an_animal_stays_with_it() {
        let (mut play, ids) = scene(&[("dog", 0.0)], None);
        for _ in 0..300 {
            run(&mut play, 0.1);
            let b = play.posed().get(ids[0]).unwrap().shape.bounds();
            assert!(b.width() < 1150.0 && b.height() < 1050.0, "{b:?}");
            assert!(b.max.y < 30.0, "{b:?}");
        }
    }

    #[test]
    fn an_animal_hides_what_is_behind_it_as_it_stands_and_sits() {
        let (mut play, ids) = scene(&[("cat", 0.0)], None);
        let mut has_sat = false;
        for _ in 0..200 {
            run(&mut play, 0.1);
            has_sat |= play.animals[0].sits > 0.9;
            let pieces = play.pieces(ids[0]).unwrap();
            let hides = Bounds::around(pieces.into_iter().flatten()).unwrap();
            let is = play.posed().get(ids[0]).unwrap().shape.bounds();
            // All of it but its tail, which is only a line.
            // But for a hair, millimetres: a side that's seen from its edge has no line.
            let by = pt(0.5, 0.5);
            let is_around = Bounds::of(is.min - by, is.max + by);
            assert!(is_around.contains(&hides), "{hides:?} {is:?}");
            assert!(hides.width() > 0.55 * is.width(), "{hides:?} {is:?}");
            assert!(hides.height() > 0.7 * is.height(), "{hides:?} {is:?}");
        }
        assert!(has_sat);
    }
}
