//! What people do when nobody tells them anything: mostly nothing, but by chance they go to
//! something near them, use it, and go back to where they were.

use super::deeds::Spot;
use super::paintings::stop_painting;
use super::petting::stop_petting;
use super::*;

/// How long someone does nothing before they may do something, seconds: at least that, and up
/// to so much more.
const QUIET: f64 = 6.0;
const LONGER: f64 = 11.0;
/// How long a player isn't told anything before they do things by themselves, seconds.
const UNTOLD: f64 = 9.0;
/// How often they go on doing nothing instead, of 1.
const RESTS: f64 = 0.35;
/// How often they take a picture of an animal instead of stroking it, of 1.
const SNAPS: f64 = 1.0 / 3.0;
/// How far they go for something, and wave at someone, metres.
const FAR: f64 = 2.6;
const WAVES_AT: f64 = 4.0;
/// How far off they may stand, metres, and how far from a thing's edge they use it.
const NEARLY: f64 = 0.05;
const AT_HOME: f64 = 0.004;
const BESIDE: f64 = 0.12;
/// How long they go there at most, and sit there, seconds.
const GOES: f64 = 6.0;
const SITS: f64 = 24.0;
/// How long they stand at what's done at once, as at a fan, seconds.
const STANDS: f64 = 0.9;
/// The largest ball they kick, metres, and how far above or below them something may stand.
const BALL: f32 = 0.6;
const LEVEL: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    /// They use something that's there, as a player would.
    Use(ObjectId),
    Sit(ObjectId),
    Kick(ObjectId),
    /// They wave at someone, by their place among the figures.
    Wave(usize),
    /// They go back to where they were.
    Home,
}

#[derive(Debug, Clone, Copy)]
struct Goal {
    what: What,
    /// How long they've been going there, or are there, seconds.
    since: f64,
    is_there: bool,
}

/// What someone does by themselves.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Idles {
    goal: Option<Goal>,
    /// How long they've done nothing, and will, seconds.
    quiet: f64,
    until: Option<f64>,
    count: u64,
    /// Where they were, metres, and whether they looked to the left.
    home: Option<(f64, bool)>,
}

impl Idles {
    /// Whether they're about something, and shouldn't be sent elsewhere.
    pub(super) fn is_about(&self) -> bool {
        self.goal.is_some()
    }

    /// They were told something: that comes first.
    pub(super) fn stop(&mut self) {
        *self = Self {
            count: self.count,
            ..Self::default()
        };
    }
}

impl Play {
    /// Has a figure do something by themselves now and then, for one step. Players only do
    /// once they haven't been told anything for a while.
    pub(super) fn idle(&mut self, figure: &mut Figure, is_player: bool) {
        let dt = 1.0 / STEPS;
        // Who sat there when it began only looks at their phone and talks.
        if self.is_plan || figure.id.is_none() && !is_player {
            return;
        }
        let Some(x) = self.x_of(figure) else { return };
        if self.is_scary {
            self.leave_it(figure);
        }
        if let Some(mut goal) = figure.idles.goal {
            goal.since += dt;
            figure.idles.goal = Some(goal);
            self.go_after(figure, goal, x);
            return;
        }
        if self.is_scary || !figure.is_free() || figure.is_moving || figure.looks.is_waving() {
            figure.idles.quiet = 0.0;
            return;
        }
        figure.idles.quiet += dt;
        let own = figure.seen_as.0;
        let count = figure.idles.count;
        let until = *figure.idles.until.get_or_insert_with(|| {
            let least = if is_player { UNTOLD } else { QUIET };
            least + LONGER * hash(own ^ count << 24)
        });
        if figure.idles.quiet < until {
            return;
        }
        figure.idles.count += 1;
        (figure.idles.quiet, figure.idles.until) = (0.0, None);
        if hash(own ^ count << 24 ^ 1 << 60) < RESTS {
            return;
        }
        let could = self.could_do(figure, x);
        let which = hash(own ^ count << 24 ^ 2 << 60) * could.len() as f64;
        let Some(what) = could.get(which as usize) else {
            return;
        };
        figure.idles.home = Some((x, figure.looks_left));
        figure.idles.goal = Some(Goal {
            what: *what,
            since: 0.0,
            is_there: false,
        });
    }

    /// Has someone who's scared leave what they're about, and go back. Who sits stays there.
    fn leave_it(&self, figure: &mut Figure) {
        let is_out = figure.idles.goal.is_some_and(|g| g.what != What::Home);
        if !is_out || figure.using.is_some() || figure.is_busy() {
            return;
        }
        stop_painting(figure);
        stop_petting(figure);
        self.go_home(figure);
    }

    /// Has a figure be scared, or calm down, for one step.
    pub(super) fn frighten(&self, figure: &mut Figure) {
        let is_scared = self.is_scary && !figure.leaving_or_full();
        let own = figure.seen_as.0;
        figure.looks.scare(is_scared, own);
        let may = figure.is_free() && !figure.is_moving;
        if let Some(above) = &mut figure.above {
            above.fear.set(is_scared, own);
            above.fear.advance(1.0 / STEPS, may);
        }
    }

    /// What's near someone that they could do something with.
    fn could_do(&self, figure: &Figure, x: f64) -> Vec<What> {
        let mut could = Vec::new();
        let Some(foot) = self.foot(figure).map(to_metres) else {
            return could;
        };
        let k = figure.scale();
        let is_near = |middle: Vector, half: Vector| {
            let off = (f64::from(middle.x) - x).abs() - f64::from(half.x);
            let up = f64::from(middle.y - half.y - foot.y);
            off < FAR * k && up.abs() < LEVEL * k
        };
        for (id, body, role, bounds) in &self.uses {
            let Some(there) = self.world.bodies.get(*body) else {
                continue;
            };
            let half = pt(bounds.width(), bounds.height()) * 0.0005;
            let half = Vector::new(real(half.x), real(half.y));
            if there.is_dynamic() || self.is_held(*body) || !is_near(there.translation(), half) {
                continue;
            }
            let is_used = |f: &Figure| f.on() == Some(*id) || f.idles.is_after(*id);
            if self.figures.iter().flatten().any(is_used) {
                continue;
            }
            match role.what {
                Use::Sit | Use::Perch | Use::SitFront => could.push(What::Sit(*id)),
                Use::Blow | Use::Paint | Use::Pet => could.push(What::Use(*id)),
                Use::Stroke if self.lets_stroke(*id) => could.push(What::Use(*id)),
                _ => {}
            }
        }
        for mover in self.movers.iter().filter(|m| m.toy == Some(Toy::Ball)) {
            let is_small = mover.size.max_element() <= BALL * real(k);
            let there = self.world.bodies.get(mover.body);
            let there = there.filter(|b| b.is_dynamic()).map(|b| b.translation());
            if is_small
                && !self.is_balloon(mover.body)
                && there.is_some_and(|at| is_near(at, mover.size * 0.5))
            {
                could.push(What::Kick(mover.id));
            }
        }
        for (i, other) in self.figures.iter().enumerate() {
            let there = other.as_ref().and_then(|f| self.foot(f)).map(to_metres);
            if there.is_some_and(|at| f64::from((at.x - foot.x).abs()) < WAVES_AT * k) {
                could.push(What::Wave(i));
            }
        }
        // Not where someone sits.
        could.retain(|what| {
            let spot = self.spot_for(figure, *what, x);
            let is_near = matches!(what, What::Use(_) | What::Kick(_));
            !is_near || spot.is_none_or(|spot| !self.would_touch(figure, spot.x))
        });
        could
    }

    /// Where someone stands to do that, and which way they look then.
    fn spot_for(&self, figure: &Figure, what: What, x: f64) -> Option<Spot> {
        let looks_to = |middle: f64| Spot {
            x,
            looks_left: middle < x,
        };
        let beside = |middle: f64, half: f64| {
            let off = half + BESIDE * figure.scale();
            let is_right = x > middle;
            Spot {
                x: if (x - middle).abs() < off {
                    x
                } else {
                    middle + if is_right { off } else { -off }
                },
                looks_left: is_right,
            }
        };
        let at = |id: ObjectId| {
            let body = self.uses.iter().find(|u| u.0 == id)?.1;
            let half = self.uses.iter().find(|u| u.0 == id)?.3.width() / 2000.0;
            Some((
                f64::from(self.world.bodies.get(body)?.translation().x),
                half,
            ))
        };
        match what {
            What::Sit(id) => at(id).map(|(middle, _)| Spot {
                x: middle,
                looks_left: figure.looks_left,
            }),
            What::Use(id) => at(id).map(|(middle, half)| beside(middle, half)),
            What::Kick(id) => {
                let mover = self.movers.iter().find(|m| m.id == id)?;
                let at = self.world.bodies.get(mover.body)?.translation();
                Some(beside(f64::from(at.x), f64::from(mover.size.x) / 2.0))
            }
            What::Wave(i) => {
                let other = self.figures.get(i)?.as_ref()?;
                Some(looks_to(self.foot(other)?.x / 1000.0))
            }
            What::Home => figure
                .idles
                .home
                .map(|(x, looks_left)| Spot { x, looks_left }),
        }
    }

    fn go_after(&mut self, figure: &mut Figure, mut goal: Goal, x: f64) {
        let is_over = |f: &Figure| {
            goal.since > STANDS
                && f.paints.is_none()
                && f.pets.is_none()
                && f.kicks.is_none()
                && !f.looks.is_busy()
                && !f.looks.is_waving()
        };
        if goal.is_there {
            if let Some(using) = figure.using {
                if goal.since > SITS {
                    self.get_off(figure, using);
                    self.go_home(figure);
                }
            } else if is_over(figure) {
                self.go_home(figure);
            }
            return;
        }
        if figure.looks.is_busy() {
            // Someone slaps hands with them.
            return;
        }
        let Some(spot) = self.spot_for(figure, goal.what, x) else {
            self.go_home(figure);
            return;
        };
        figure.spot = Some(spot);
        let near = match goal.what {
            What::Home => AT_HOME,
            _ => NEARLY,
        };
        if (spot.x - x).abs() > near {
            if goal.since > GOES {
                if goal.what == What::Home {
                    self.be_home(figure);
                } else {
                    // Something's in the way.
                    self.go_home(figure);
                }
            }
            return;
        }
        (goal.is_there, goal.since) = (true, 0.0);
        figure.idles.goal = Some(goal);
        match goal.what {
            What::Home => self.be_home(figure),
            What::Wave(_) => {
                figure.looks_left = spot.looks_left;
                figure.looks.wave();
            }
            What::Kick(id) => {
                let mover = self.movers.iter().find(|m| m.id == id);
                if let Some((body, half)) = mover.map(|m| (m.body, m.size * 0.5)) {
                    self.aim_at(figure, body, half);
                }
            }
            What::Use(id) | What::Sit(id) => {
                figure.spot = None;
                figure.looks_left = spot.looks_left;
                let is_animal = self.animals.iter().any(|a| a.id == id);
                let which = figure.seen_as.0 ^ figure.idles.count << 24 ^ 4 << 60;
                if is_animal && hash(which) < SNAPS {
                    figure.looks.photograph();
                    return;
                }
                if !self.use_that(figure, id) {
                    self.go_home(figure);
                }
            }
        }
    }

    fn go_home(&self, figure: &mut Figure) {
        figure.spot = None;
        figure.idles.goal = Some(Goal {
            what: What::Home,
            since: 0.0,
            is_there: false,
        });
    }

    fn be_home(&mut self, figure: &mut Figure) {
        if let Some((x, looks_left)) = figure.idles.home {
            figure.looks_left = looks_left;
            let body = self.world.bodies.get_mut(figure.body);
            if let Some(body) = body.filter(|b| (f64::from(b.translation().x) - x).abs() < NEARLY) {
                let at = body.translation();
                body.set_translation(Vector::new(real(x), at.y), true);
            }
        }
        figure.spot = None;
        figure.idles.stop();
    }
}

impl Idles {
    fn is_after(&self, id: ObjectId) -> bool {
        self.goal
            .is_some_and(|g| g.what == What::Use(id) || g.what == What::Sit(id))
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

    #[test]
    fn people_do_something_now_and_then_and_go_back() {
        let things = [
            ("person", -9000.0),
            ("person", 0.0),
            ("chair", 900.0),
            ("monstera", -1200.0),
            ("cat", 1800.0),
        ];
        let (mut play, ids) = scene(&things, None);
        let was = play.before.get(ids[1]).unwrap().shape.clone();
        let (mut busy, mut quiet) = (0, 0);
        let (mut sat, mut petted) = (false, false);
        // Six minutes.
        for _ in 0..360 {
            for _ in 0..60 {
                play.step(NONE, &Forces::default());
            }
            let f = play.figures[PLAYERS].as_ref().unwrap();
            sat |= f.using.is_some();
            petted |= f.pets.is_some();
            if f.idles.is_about() {
                busy += 1;
            } else {
                quiet += 1;
                // Exactly where they're drawn.
                assert_eq!(play.kept().get(ids[1]).unwrap().shape, was);
            }
        }
        assert!(busy > 30 && quiet > 60, "{busy} {quiet}");
        assert!(sat && petted, "{sat} {petted}");
    }

    #[test]
    fn a_player_who_is_told_something_does_that_at_once() {
        let (mut play, _) = scene(&[("person", 0.0), ("chair", 1500.0)], None);
        let is_about = |play: &Play| play.figures[0].as_ref().unwrap().idles.is_about();
        let mut steps = 0;
        while !is_about(&play) {
            play.step(NONE, &Forces::default());
            steps += 1;
            assert!(steps < 60 * 300);
        }
        // Not as soon as they stand still.
        assert!(steps > 60 * 8, "{steps}");
        let mut left = NONE;
        left[0].across = -1.0;
        for _ in 0..60 {
            play.step(left, &Forces::default());
        }
        assert!(!is_about(&play));
        let x = play.figure_at(0).unwrap().x;
        assert!(x < -900.0, "{x}");
    }

    /// Seconds with something terrible going on, or nothing.
    fn wait(play: &mut Play, seconds: f64, is_scary: bool) {
        let forces = Forces {
            is_scary,
            ..Forces::default()
        };
        for _ in 0..(seconds * STEPS) as u32 {
            play.step(NONE, &forces);
        }
    }

    #[test]
    fn everyone_covers_themselves_and_trembles_until_it_is_over() {
        let things = [
            ("person", 0.0),
            ("person", 3000.0),
            ("child", 6000.0),
            ("sitter", -3000.0),
            ("cat", 9000.0),
            ("dog", 12000.0),
        ];
        let (mut play, ids) = scene(&things, None);
        wait(&mut play, 4.0, false);
        let was = play.posed();
        wait(&mut play, 1.0, true);
        // From one step to the next they're never still.
        let mut before = play.posed();
        for _ in 0..30 {
            wait(&mut play, 1.0 / STEPS, true);
            let now = play.posed();
            for id in [ids[0], ids[1], ids[2], ids[4], ids[5]] {
                let lines = |d: &Drawing| d.get(id).unwrap().shape.lines();
                assert_ne!(lines(&now), lines(&before), "{id:?}");
                assert_ne!(lines(&now), lines(&was), "{id:?}");
            }
            before = now;
        }
        // Only children cry.
        let mut cried = Vec::new();
        for _ in 0..80 {
            wait(&mut play, 0.1, true);
            let words = play.words().into_iter();
            cried.extend(words.filter(|(_, s)| s.text == "WAH").map(|(id, _)| id));
        }
        assert!(!cried.is_empty() && cried.iter().all(|id| *id == ids[2]));
        assert!(play.talks.is_empty() && play.antic.is_none());
        assert!(!play.figures.iter().flatten().any(|f| f.idles.is_about()));
        wait(&mut play, 5.0, false);
        let kept = play.kept();
        for id in &ids[1..3] {
            assert_eq!(
                kept.get(*id).unwrap().shape,
                play.before.get(*id).unwrap().shape
            );
        }
    }

    #[test]
    fn who_is_about_something_goes_back_when_scared() {
        let things = [("person", -9000.0), ("person", 0.0), ("monstera", -1200.0)];
        let (mut play, ids) = scene(&things, None);
        let mut steps = 0;
        while !play.figures[PLAYERS]
            .as_ref()
            .is_some_and(|f| f.pets.is_some())
        {
            play.step(NONE, &Forces::default());
            steps += 1;
            assert!(steps < 60 * 600);
        }
        wait(&mut play, 8.0, true);
        let figure = play.figures[PLAYERS].as_ref().unwrap();
        assert!(figure.pets.is_none() && !figure.idles.is_about());
        let shape = |d: &Drawing| d.get(ids[1]).unwrap().shape.clone();
        assert_eq!(shape(&play.kept()), shape(&play.before));
    }

    #[test]
    fn a_scared_player_still_walks_where_they_are_told() {
        let (mut play, _) = scene(&[("person", 0.0)], None);
        let forces = Forces {
            is_scary: true,
            ..Forces::default()
        };
        wait(&mut play, 4.0, true);
        let mut right = NONE;
        right[0].across = 1.0;
        for _ in 0..60 {
            play.step(right, &forces);
        }
        let x = play.figure_at(0).unwrap().x;
        assert!(x > 900.0, "{x}");
    }
}
