//! What the animals are up to now and then: a dog barks at a cat, which hisses at it, and is
//! after it until the cat is up on something or both have had enough. A dog jumps up before
//! someone and barks, and a cat rubs against someone's legs, in and out between them.

use super::animals::{GLAD, Jump};
use super::*;
use crate::outline::is_in;
use crate::solid::{Solid, cut};

/// When the first of all that is, and how long after one the next: at least that, and up to so
/// much more, seconds.
pub(super) const FIRST: f64 = 6.0;
const EVERY: [f64; 2] = [9.0, 14.0];
/// How near each other they must be for that, and how far off the floor of the other, metres.
const NEAR: f64 = 3.2;
const LEVEL: f64 = 0.4;
/// When the dog barks and the cat hisses before the chase, and when that begins, seconds.
const BARKS: [f64; 3] = [0.3, 0.9, 2.3];
const HISSES: f64 = 1.4;
const WARNS: f64 = 2.9;
/// How fast a cat runs away, and a dog after it, metres a second, and how much later.
const FLEES: f64 = 2.5;
const FOLLOWS: f64 = 2.35;
const LATER: f64 = 0.3;
/// How long they run, at least and up to so much more, seconds, how far from where it began,
/// metres, and how soon the cat may be up on something, seconds.
const RUNS: [f64; 2] = [4.5, 3.0];
const REACH: f64 = 2.8;
const JUMPS: f64 = 1.2;
/// When the dog barks below and the cat hisses from up there, and when it's over, seconds.
const BELOW: [f64; 2] = [0.2, 1.0];
const ABOVE: f64 = 1.8;
const LEAVES: f64 = 2.8;
/// When a dog barks at someone and when it jumps, and when that's over, seconds.
const CALLS: [f64; 4] = [0.2, 1.4, 2.5, 3.6];
const HOPS: [f64; 2] = [0.8, 3.0];
const CALMS: f64 = 5.0;
/// How many times a cat goes through between someone's legs, and how far beyond their middle
/// it turns, besides half its length, metres for someone as tall as they are mostly.
const PASSES: u32 = 4;
const BEYOND: f64 = 0.42;
/// How far before and behind the legs a cat's ends are then, millimetres, and how far from the
/// middle they get there.
const WEAVES: f64 = 260.0;
const SLANTS: f64 = 130.0;
/// The longest any of it takes, seconds, whatever comes between.
const LONGEST: f64 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    /// A dog is after this cat: since when it runs, seconds, which way, around where, metres,
    /// and until when.
    Chases {
        cat: ObjectId,
        runs: Option<f64>,
        way: f64,
        around: f64,
        ends: f64,
        /// How long the cat has been up on something.
        above: f64,
    },
    /// It jumps up before them, once it's there.
    Greets { person: ObjectId, there: f64 },
    /// It goes to and fro between their legs: how often it did, and which way it does.
    Rubs {
        person: ObjectId,
        passes: u32,
        way: f64,
    },
}

/// What an animal is up to.
#[derive(Debug, Clone, Copy)]
pub(super) struct Antic {
    who: ObjectId,
    what: What,
    /// How long already, seconds.
    since: f64,
}

/// Whether a moment falls into the step that ends at `now`.
fn is_now(moment: f64, now: f64) -> bool {
    moment <= now && now < moment + 1.0 / STEPS
}

/// The dog and the cat, or whichever two.
fn two(animals: &mut [Animal], a: ObjectId, b: ObjectId) -> Option<[(usize, &mut Animal); 2]> {
    let at = |id| animals.iter().position(|x| x.id == id);
    let (i, k) = (at(a)?, at(b)?);
    let [one, other] = animals.get_disjoint_mut([i, k]).ok()?;
    Some([(i, one), (k, other)])
}

impl Play {
    /// Lets the animals be up to something, for one step.
    pub(super) fn antics(
        &mut self,
        animals: &mut [Animal],
        places: &[Option<Vector>],
        taken: &[(ObjectId, Vector)],
    ) {
        let time = self.steps as f64 / STEPS;
        let Some(mut antic) = self.antic.take() else {
            if !self.is_scary && time >= self.antics_at {
                self.antic = self.next_antic(animals, places);
                self.antics_at = time + 2.0;
            }
            return;
        };
        antic.since += 1.0 / STEPS;
        let goes_on = antic.since < LONGEST
            && !self.is_scary
            && match antic.what {
                What::Chases { .. } => self.chase(&mut antic, animals, places, taken),
                What::Greets { .. } => self.greet(&mut antic, animals, places),
                What::Rubs { .. } => self.rub(&mut antic, animals, places),
            };
        if goes_on {
            self.antic = Some(antic);
            return;
        }
        self.antics_at = time + EVERY[0] + EVERY[1] * hash(self.steps);
        for animal in animals.iter_mut().filter(|a| a.is_busy) {
            (animal.is_busy, animal.is_angry) = (false, false);
            (animal.fast, animal.to, animal.rubs) = (0.0, None, None);
            animal.ignores = animal.time + 5.0;
            animal.next = animal.next.max(animal.time + 2.5);
        }
    }

    /// Something one of them could be up to now.
    fn next_antic(&self, animals: &mut [Animal], places: &[Option<Vector>]) -> Option<Antic> {
        let mut could = Vec::new();
        let free = |i: usize| places[i].filter(|_| animals[i].is_free());
        let is_near = |a: Vector, b: Vector| {
            f64::from((a.x - b.x).abs()) < NEAR && f64::from((a.y - b.y).abs()) < LEVEL
        };
        for (i, animal) in animals.iter().enumerate() {
            let Some(at) = free(i) else {
                continue;
            };
            let is_dog = animal.kind == Kind::Dog;
            for (k, cat) in animals.iter().enumerate() {
                if is_dog
                    && cat.kind == Kind::Cat
                    && let Some(there) = free(k).filter(|there| is_near(at, *there))
                {
                    could.push(Antic {
                        who: animal.id,
                        what: What::Chases {
                            cat: cat.id,
                            runs: None,
                            way: 1.0,
                            around: f64::from(there.x),
                            ends: RUNS[0] + RUNS[1] * hash(self.steps ^ 5),
                            above: 0.0,
                        },
                        since: 0.0,
                    });
                }
            }
            for figure in self.figures.iter().flatten() {
                let person = figure.seen_as;
                let there = self.legs(person).filter(|foot| is_near(at, *foot));
                let Some(there) = there else {
                    continue;
                };
                let what = if is_dog {
                    What::Greets { person, there: 0.0 }
                } else {
                    let way = f64::from((there.x - at.x).signum());
                    What::Rubs {
                        person,
                        passes: 0,
                        way,
                    }
                };
                could.push(Antic {
                    who: animal.id,
                    what,
                    since: 0.0,
                });
            }
        }
        let which = hash(self.steps ^ 0x5eed) * could.len() as f64;
        could.get(which as usize).copied()
    }

    /// Where someone stands who does nothing else, and looks at us with their legs apart.
    fn legs(&self, person: ObjectId) -> Option<Vector> {
        let mut figures = self.figures.iter().flatten();
        let figure = figures.find(|f| f.seen_as == person)?;
        let stands = figure.is_there() && figure.using.is_none() && figure.above.is_none();
        if !stands || figure.looks.drawn() < 0.99 {
            return None;
        }
        Some(to_metres(self.foot(figure)?))
    }

    fn call_out(&mut self, animal: &mut Animal) {
        self.calls = (self.calls.0 + 1, animal.say());
    }

    /// Whether the chase goes on.
    fn chase(
        &mut self,
        antic: &mut Antic,
        animals: &mut [Animal],
        places: &[Option<Vector>],
        taken: &[(ObjectId, Vector)],
    ) -> bool {
        let What::Chases {
            cat,
            runs,
            way,
            around,
            ends,
            above,
        } = &mut antic.what
        else {
            return false;
        };
        let Some([(i, dog), (k, cat)]) = two(animals, antic.who, *cat) else {
            return false;
        };
        (dog.is_busy, cat.is_busy) = (true, true);
        let (Some(at), Some(there)) = (places[i], places[k]) else {
            return false;
        };
        if dog.since < GLAD || cat.since < GLAD {
            // Someone strokes one of them.
            return false;
        }
        for animal in [&mut *dog, &mut *cat] {
            (animal.greets, animal.lies_until) = (0.0, 0.0);
        }
        let (x, cat_x) = (f64::from(at.x), f64::from(there.x));
        let Some(since) = runs else {
            (dog.to, cat.to) = (None, None);
            (dog.looks_right, cat.looks_right) = (cat_x > x, x > cat_x);
            (dog.is_angry, cat.is_angry) = (true, antic.since > BARKS[0]);
            if antic.since < BARKS[0] && !(dog.is_ready() && cat.is_ready()) {
                // They get up and turn to each other first.
                antic.since = 0.0;
            }
            if BARKS.iter().any(|m| is_now(*m, antic.since)) {
                self.call_out(dog);
            }
            if is_now(HISSES, antic.since) {
                self.call_out(cat);
            }
            if antic.since >= WARNS {
                *runs = Some(0.0);
                *way = if cat_x >= x { 1.0 } else { -1.0 };
            }
            return true;
        };
        *since += 1.0 / STEPS;
        dog.is_angry = false;
        if cat.leap.is_some() || cat.perch.is_some() {
            // The dog stays below, and has its say.
            let side = if x < cat_x { -1.0 } else { 1.0 };
            let below = cat_x + side * (f64::from(dog.half.x) + 0.12);
            let is_far = (below - x).abs() > 0.1 && self.can_go(dog, at, (below - x).signum());
            dog.fast = FOLLOWS;
            dog.to = (is_far && *above == 0.0).then_some(below);
            if cat.leap.is_some() || dog.to.is_some() {
                return true;
            }
            dog.looks_right = cat_x > x;
            cat.looks_right = x > cat_x;
            cat.fast = 0.0;
            cat.is_angry = *above > ABOVE - 0.4;
            dog.is_angry = true;
            *above += 1.0 / STEPS;
            if BELOW.iter().any(|m| is_now(*m, *above)) {
                self.call_out(dog);
            }
            if is_now(ABOVE, *above) {
                self.call_out(cat);
            }
            return *above < LEAVES;
        }
        if *above > 0.0 || *since > *ends {
            return false;
        }
        cat.is_angry = false;
        cat.fast = FLEES;
        if *since > JUMPS && cat.is_ready() {
            let ways = self.ways_up(cat, there, taken);
            let ahead = |(to, _): &&(Vector, _)| f64::from(to.x - there.x) * *way > 0.0;
            if let Some((to, onto)) = ways.iter().find(ahead) {
                cat.to = None;
                cat.leap = Some(Jump::running(there, *to, *onto));
                return true;
            }
        }
        let is_out = (cat_x - *around) * *way > REACH;
        if is_out || !self.can_go(cat, there, way.signum()) {
            // Back, past the dog.
            *way = -*way;
        }
        cat.to = Some(cat_x + *way);
        if *since > LATER {
            // Right behind it, wherever it goes.
            let to = cat_x - *way * (f64::from(dog.half.x) + 0.1);
            dog.fast = FOLLOWS.min(0.6 + 4.0 * (to - x).abs());
            dog.to = ((to - x).abs() > 0.15).then_some(to);
        }
        true
    }

    /// Whether a dog goes on with greeting someone.
    fn greet(
        &mut self,
        antic: &mut Antic,
        animals: &mut [Animal],
        places: &[Option<Vector>],
    ) -> bool {
        let What::Greets { person, there } = &mut antic.what else {
            return false;
        };
        let Some(i) = animals.iter().position(|a| a.id == antic.who) else {
            return false;
        };
        let dog = &mut animals[i];
        dog.is_busy = true;
        let (Some(at), Some(foot)) = (places[i], self.legs(*person)) else {
            return false;
        };
        if dog.since < GLAD {
            return false;
        }
        (dog.greets, dog.lies_until) = (0.0, 0.0);
        let (x, foot) = (f64::from(at.x), f64::from(foot.x));
        let side = if x < foot { -1.0 } else { 1.0 };
        let to = foot + side * (f64::from(dog.half.x) + 0.5);
        if *there == 0.0 && (to - x).abs() > 0.06 {
            let is_free = self.can_go(dog, at, (to - x).signum());
            dog.fast = 1.5_f64.min(0.5 + 3.0 * (to - x).abs());
            dog.to = Some(to);
            return is_free || antic.since < 1.0;
        }
        dog.to = None;
        dog.fast = 0.0;
        dog.looks_right = foot > x;
        if *there == 0.0 && !dog.is_ready() {
            return true;
        }
        *there += 1.0 / STEPS;
        // Its tail goes all the while.
        dog.glad = 0.6;
        if CALLS.iter().any(|m| is_now(*m, *there)) {
            self.call_out(dog);
        }
        if HOPS.iter().any(|m| is_now(*m, *there)) {
            dog.hops = 0.0;
        }
        *there < CALMS
    }

    /// Whether a cat goes on between someone's legs.
    fn rub(&self, antic: &mut Antic, animals: &mut [Animal], places: &[Option<Vector>]) -> bool {
        let What::Rubs {
            person,
            passes,
            way,
        } = &mut antic.what
        else {
            return false;
        };
        let Some(i) = animals.iter().position(|a| a.id == antic.who) else {
            return false;
        };
        let cat = &mut animals[i];
        cat.is_busy = true;
        let (Some(at), Some(foot)) = (places[i], self.legs(*person)) else {
            return false;
        };
        (cat.greets, cat.lies_until) = (0.0, 0.0);
        let (x, foot) = (f64::from(at.x), f64::from(foot.x));
        cat.rubs = Some((*person, foot * 1000.0));
        let to = foot + *way * (BEYOND + f64::from(cat.half.x));
        if (to - x) * *way < 0.02 {
            *passes += 1;
            *way = -*way;
        }
        cat.to = Some(to);
        *passes < PASSES && (cat.facing() * *way < 0.6 || self.can_go(cat, at, *way))
    }

    /// Of an animal's pieces those that are before the legs it goes through between.
    pub(super) fn before_legs(&self, animal: &Animal, pieces: Vec<Vec<Pt>>) -> Vec<Vec<Pt>> {
        let Some((_, middle)) = animal.rubs else {
            return pieces;
        };
        let pieces = pieces.iter();
        let before = pieces.map(|piece| cut(piece, |p| (middle - p.x) * animal.facing()));
        before.filter(|piece| piece.len() > 2).collect()
    }

    /// Takes away what of an animal's lines is behind the legs it goes through between.
    pub(super) fn behind_legs(&self, animal: &Animal, lines: &mut Vec<Vec<Pt>>) {
        /// How far apart the places are that are looked at, millimetres.
        const FINE: f64 = 3.0;
        let Some((who, middle)) = animal.rubs else {
            return;
        };
        let mut figures = self.figures.iter().flatten();
        let legs = figures.find(|f| f.seen_as == who);
        let Some(legs) = legs.and_then(|f| self.hides(f)) else {
            return;
        };
        let is_hidden = |p: Pt| {
            (middle - p.x) * animal.facing() < 0.0 && legs.iter().any(|piece| is_in(piece, p))
        };
        let mut left = Vec::with_capacity(lines.len());
        for line in lines.iter() {
            let mut now = Vec::new();
            for ends in line.windows(2) {
                let many = (ends[0].dist(ends[1]) / FINE).ceil().max(1.0) as u32;
                for i in 0..=many {
                    let p = ends[0].lerp(ends[1], f64::from(i) / f64::from(many));
                    if is_hidden(p) {
                        if now.len() > 1 {
                            left.push(std::mem::take(&mut now));
                        }
                        now.clear();
                    } else if now.last() != Some(&p) {
                        now.push(p);
                    }
                }
            }
            if now.len() > 1 {
                left.push(simplify(&now, 0.05));
            }
        }
        *lines = left;
    }

    /// Has a body, which is `near`, go in between the legs: one end is before them and the
    /// other one behind.
    pub(super) fn weave(&self, animal: &Animal, near: f64, solid: &mut Solid) {
        let Some((who, middle)) = animal.rubs else {
            return;
        };
        let mut figures = self.figures.iter().flatten();
        let Some(figure) = figures.find(|f| f.seen_as == who) else {
            return;
        };
        let to = self.depth(figure) - near;
        for corner in &mut solid.corners {
            let part = ((middle - f64::from(corner.at[0])) / SLANTS).clamp(-1.0, 1.0);
            corner.at[2] += real(to + WEAVES * part * animal.facing());
        }
        self.behind_legs(animal, &mut solid.lines);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scene;
    use super::*;

    /// Lets it play until `is`, or for so many seconds: whether it was.
    fn until(play: &mut Play, seconds: f64, mut is: impl FnMut(&Play) -> bool) -> bool {
        (0..(seconds * STEPS) as u32).any(|_| {
            play.step([Controls::default(); PLAYERS], &Forces::default());
            is(play)
        })
    }

    fn x(play: &Play, i: usize) -> f64 {
        f64::from(play.world.bodies[play.animals[i].body].translation().x)
    }

    #[test]
    fn a_dog_barks_at_a_cat_that_hisses_and_runs_until_both_have_had_enough() {
        let (mut play, _) = scene(&[("dog", 0.0), ("cat", 1800.0)], None);
        assert!(until(&mut play, 40.0, |p| p.antic.is_some()));
        let mut calls = Vec::new();
        let mut was = play.calls.0;
        let is_running = |p: &Play| p.animals.iter().all(Animal::is_running);
        assert!(until(&mut play, 8.0, |p| {
            if p.calls.0 != was {
                was = p.calls.0;
                calls.push(p.calls.1);
            }
            is_running(p)
        }));
        assert_eq!(calls, [Call::Bark, Call::Bark, Call::Hiss, Call::Bark]);
        assert!(play.is_quick());
        let (mut least, mut most) = (x(&play, 1), x(&play, 1));
        let mut last = [x(&play, 0), x(&play, 1)];
        assert!(until(&mut play, 20.0, |p| {
            let now = [x(p, 0), x(p, 1)];
            for (a, b) in now.iter().zip(&last) {
                assert!((a - b).abs() < 0.05, "{now:?} {last:?}");
            }
            last = now;
            (least, most) = (least.min(now[1]), most.max(now[1]));
            p.antic.is_none()
        }));
        assert!(most - least > 2.0 && most - least < 7.0, "{least} {most}");
        assert!(play.animals.iter().all(|a| !a.is_busy && a.to.is_none()));
        // It sits down again before long.
        assert!(!until(&mut play, 5.0, |p| p.antic.is_some()));
        assert!(!play.is_quick());
    }

    #[test]
    fn a_cat_that_is_chased_gets_up_on_a_chair_and_the_dog_stays_below() {
        let things = [("dog", 0.0), ("cat", 1200.0), ("chair", 3200.0)];
        let (mut play, _) = scene(&things, None);
        // It isn't up there already.
        play.animals[1].next = 60.0;
        assert!(until(&mut play, 60.0, |p| {
            let chases = p.antic.is_some_and(
                |a| matches!(a.what, What::Chases { above, .. } if above > LEAVES - 0.1),
            );
            chases && p.animals[1].perch.is_some()
        }));
        let up = |i: usize| {
            let animal = &play.animals[i];
            play.world.bodies[animal.body].translation().y - animal.half.y
        };
        assert!(up(1) > 0.35 && up(0) < 0.05, "{} {}", up(0), up(1));
    }

    #[test]
    fn a_dog_barks_and_jumps_before_someone() {
        let (mut play, _) = scene(&[("person", 0.0), ("dog", 2000.0)], None);
        assert!(until(&mut play, 60.0, |p| p.antic.is_some()));
        let was = play.calls.0;
        let mut hops = 0;
        assert!(until(&mut play, 14.0, |p| {
            hops += u32::from(p.animals[0].hops < 1.0 / STEPS + 1e-9);
            p.antic.is_none()
        }));
        assert_eq!(play.calls, (was + CALLS.len() as u32, Call::Bark));
        assert_eq!(hops, 2);
        // Before them, not in them.
        assert!((0.7..1.4).contains(&x(&play, 0).abs()), "{}", x(&play, 0));
    }

    #[test]
    fn a_cat_goes_in_and_out_between_the_legs() {
        let (mut play, ids) = scene(&[("person", 0.0), ("cat", 1500.0)], None);
        assert!(until(&mut play, 60.0, |p| p.animals[0].rubs.is_some()));
        let mut ways = Vec::new();
        assert!(until(&mut play, 25.0, |p| {
            let cat = &p.animals[0];
            if let Some((who, middle)) = cat.rubs
                && (x(p, 0) * 1000.0 - middle).abs() < 5.0
                && ways.last() != Some(&cat.looks_right)
            {
                ways.push(cat.looks_right);
                assert_eq!(who, ids[0]);
                // Less of it is seen, and it hides less, than if it was before them.
                let o = p.one_moved(cat.id).unwrap();
                let area = |pieces: &[Vec<Pt>]| -> f64 {
                    pieces
                        .iter()
                        .map(|q| Bounds::around(q.iter().copied()).unwrap().width())
                        .sum()
                };
                let all = cat.pieces(&o.shape);
                assert!(area(&p.pieces(cat.id).unwrap()) < 0.8 * area(&all));
                let Shape::Figure { lines } = cat.seen(&o.shape).unwrap() else {
                    panic!("not lines");
                };
                let long = |lines: &[Vec<Pt>]| -> f64 {
                    lines
                        .iter()
                        .flat_map(|l| l.windows(2))
                        .map(|w| w[0].dist(w[1]))
                        .sum()
                };
                let mut left = lines.clone();
                p.behind_legs(cat, &mut left);
                assert!(long(&left) > 0.4 * long(&lines));
            }
            p.antic.is_none()
        }));
        assert_eq!(ways.len() as u32, PASSES, "{ways:?}");
        assert!(play.animals[0].rubs.is_none());
    }
}
