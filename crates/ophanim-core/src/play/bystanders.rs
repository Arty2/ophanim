//! Those who aren't players: they wait as people do, look at who comes near and wave, and talk
//! with whoever stands before them.

use super::walker::is_there_already;
use super::*;
use crate::body::{Doing, during};

/// How near a player comes before someone waves at them, and how far they go before they'd do
/// it again, metres.
const NEAR: f64 = 2.2;
const GONE: f64 = 3.2;
/// How far apart in height two are at most who take note of each other, metres.
const LEVEL: f64 = 0.6;
/// How near two stand to talk, metres, and how long before they begin, seconds.
const TALKS: f64 = 1.8;
const BEGINS: f64 = 1.0;
/// How often two begin to talk who aren't both players, and for how long they do, seconds.
const EVERY: f64 = 26.0;
const FOR: f64 = 12.0;
/// Who's shorter than this is a child, metres: the shortest of the others is 1.57.
const CHILD: f64 = 1.4;
/// Two whose heights differ by less than this part look straight at each other.
const LOOKS_LEVEL: f64 = 0.15;
/// How often someone seen from above looks about, seconds, and how far, degrees.
const GLANCES: f64 = 8.0;
const FAR: f64 = 24.0;
/// Between two looks whether something loose is still where they are, steps.
const LOOKS: u64 = 30;
/// Who sits there goes by numbers from here down, apart from their chair.
const FIRST: u64 = GUEST.0 - 100;

/// What only those need who aren't players.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Other {
    /// They went somewhere, and are held up by the floor since.
    has_gone: bool,
    /// A player's near, whom they took note of.
    is_met: bool,
}

/// Two who are near and look at each other, by their places among the figures, and since when,
/// seconds.
#[derive(Debug, Clone, Copy)]
pub(super) struct Talk {
    who: [usize; 2],
    since: f64,
}

/// Whether it's a child.
pub(super) fn is_child(o: &Object) -> bool {
    o.shape.model().is_some_and(|m| m.kind() == Kind::Child)
}

/// Whether it's someone who stands there by themselves.
pub(super) fn stands(o: &Object, is_plan: bool) -> bool {
    let is_someone = can_walk(o, is_plan) || is_child(o) && !o.traits.locked && !is_plan;
    is_someone && is_still(o)
}

/// Whether it's upright and nothing moves it.
fn is_still(o: &Object) -> bool {
    let is_upright = match &o.shape {
        Shape::Model(m) => m.tilt() == 0.0,
        Shape::Symbol { turn, .. } => *turn == 0.0,
        _ => true,
    };
    is_upright && o.traits.motion == Motion::Fixed && !o.traits.locked
}

impl Play {
    /// Has someone in the drawing stand there by themselves.
    pub(super) fn stand(&mut self, o: &Object) {
        let Some(mut figure) = self.figure(o) else {
            return;
        };
        // Exactly as the physics keep them, so that nobody sees them move.
        self.raise(&figure, -1.0);
        self.be_airy(&mut figure, true);
        self.figures.push(Some(figure));
    }

    /// Players stand a little above the floor, as inside it they couldn't walk: that far up.
    fn raise(&mut self, figure: &Figure, part: f64) {
        if self.is_plan {
            return;
        }
        if let Some(body) = self.world.bodies.get_mut(figure.body) {
            let up = Vector::new(0.0, real((THIN * 2.0 - figure.sinks() / 1000.0) * part));
            body.set_translation(body.translation() + up, true);
        }
    }

    /// Has someone who's drawn on a chair sit there by themselves, if they're seen from the
    /// side or the front.
    pub(super) fn sit(&mut self, o: &Object) {
        let others = self.figures.len() - PLAYERS;
        let is_from_behind = |chair: &Shape| chair.role().is_some_and(|r| r.what == Use::Perch);
        if others >= MOST_OTHERS
            || !is_still(o)
            || o.shape.emptied().as_ref().is_none_or(is_from_behind)
        {
            return;
        }
        if let Some(figure) = self.seated(o) {
            let mut figure = is_there_already(figure, ObjectId(FIRST - others as u64));
            self.be_airy(&mut figure, true);
            self.figures.push(Some(figure));
        }
    }

    /// Lets everyone who isn't a player go on, for one step.
    pub(super) fn live(&mut self, gravity: f64, forces: &Forces) {
        for i in PLAYERS..self.figures.len() {
            if let Some(mut figure) = self.figures[i].take() {
                self.idle(&mut figure, false);
                self.frighten(&mut figure);
                self.go_on(&mut figure, gravity, forces);
                self.take_note(&mut figure);
                self.figures[i] = Some(figure);
            }
        }
    }

    fn go_on(&mut self, figure: &mut Figure, gravity: f64, forces: &Forces) {
        let dt = 1.0 / STEPS;
        figure.here += dt;
        if let Some(using) = figure.using {
            self.stay_on(figure, using, Controls::default(), gravity, forces);
            return;
        }
        // Loose things bounce off them, once none is where they are.
        if figure.is_airy
            && self.steps.is_multiple_of(LOOKS)
            && let Some(at) = self.world.bodies.get(figure.body).map(|b| b.translation())
            && !self.is_among(figure, at)
        {
            self.be_airy(figure, false);
        }
        if let Some(above) = &mut figure.above {
            let own = hash(figure.seen_as.0) * GLANCES;
            let at = (figure.here + own).rem_euclid(GLANCES);
            let looks = during(at, 0.0, 0.6, 1.6, 2.2) - during(at, 2.0, 2.8, 3.8, 4.4);
            above.glance = FAR * looks * (1.0 - above.fear.much());
            above.way = above.from + above.glance;
            return;
        }
        let sways = !figure.other.has_gone
            && !self.is_plan
            && self.steps.is_multiple_of(LOOKS)
            && self
                .foot(figure)
                .is_some_and(|foot| self.board_at(to_metres(foot)).is_some());
        let must_go = figure.spot.is_some() || sways || self.is_carried_along(figure);
        if must_go && !figure.other.has_gone {
            figure.other.has_gone = true;
            self.raise(figure, 1.0);
        }
        let is_about = figure.idles.is_about() || figure.paints.is_some() || figure.pets.is_some();
        if !figure.is_busy() && !is_about {
            figure.spot = None;
        }
        if figure.other.has_gone {
            self.walk(figure, Controls::default(), gravity, forces);
            return;
        }
        figure.looks.advance(
            dt,
            Doing {
                is_grounded: true,
                looks_left: figure.looks_left,
                ..Doing::default()
            },
        );
    }

    /// Has someone turn to a player who comes near, and wave.
    fn take_note(&self, figure: &mut Figure) {
        if figure.above.is_some() || self.is_scary {
            return;
        }
        let Some(at) = self.foot(figure).map(to_metres) else {
            return;
        };
        let k = figure.scale();
        let players = self.figures.iter().take(PLAYERS).flatten();
        let off = players
            .filter_map(|f| self.foot(f))
            .map(|p| to_metres(p) - at);
        let off = off.filter(|off| f64::from(off.y.abs()) < LEVEL * k);
        let Some(off) = off.min_by(|a, b| a.x.abs().total_cmp(&b.x.abs())) else {
            figure.other.is_met = false;
            return;
        };
        let far = f64::from(off.x.abs());
        if far > GONE * k {
            figure.other.is_met = false;
        } else if far < NEAR * k && !figure.other.is_met && !figure.looks.is_busy() {
            figure.other.is_met = true;
            if figure.using.is_none() && figure.spot.is_none() {
                figure.looks_left = off.x < 0.0;
            }
            // At the start everyone waves already.
            if !figure.looks.is_waving() {
                figure.looks.wave();
            }
        }
    }

    /// Lets those talk who are near and look at each other, two and two, once they've been for
    /// a bit. Who isn't a player turns to the other for it.
    pub(super) fn chat(&mut self) {
        let was = std::mem::take(&mut self.talks);
        let free: Vec<Option<Vector>> = self
            .figures
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let f = f.as_ref()?;
                let is_waving = i >= PLAYERS && f.looks.is_waving();
                // Nobody chats while they're scared.
                let is_free = f.is_idle() && !is_waving && !self.is_scary;
                is_free.then(|| self.foot(f).map(to_metres))?
            })
            .collect();
        let mut talks: Vec<Talk> = Vec::new();
        for (i, a) in free.iter().enumerate() {
            let is_taken = |i: usize| talks.iter().any(|t| t.who.contains(&i));
            let Some(p) = a.filter(|_| !is_taken(i)) else {
                continue;
            };
            let others = free.iter().enumerate().skip(i + 1);
            let near = others.filter_map(|(j, b)| {
                let q = b.filter(|_| !is_taken(j) && self.would_talk([i, j]))?;
                self.faces([i, j], [p, q]).then(|| (j, (q.x - p.x).abs()))
            });
            if let Some((j, _)) = near.min_by(|a, b| a.1.total_cmp(&b.1)) {
                let who = [i, j];
                let since = was.iter().find(|t| t.who == who).map_or(0.0, |t| t.since);
                talks.push(Talk {
                    who,
                    since: since + 1.0 / STEPS,
                });
            }
        }
        for talk in &talks {
            let [p, q] = talk.who.map(|i| free[i].unwrap_or_default());
            for (i, to_the_left) in talk.who.into_iter().zip([q.x < p.x, p.x < q.x]) {
                if let Some(f) = &mut self.figures[i]
                    && i >= PLAYERS
                    && f.using.is_none()
                {
                    f.looks_left = to_the_left;
                }
            }
        }
        let tall: Vec<_> = self
            .figures
            .iter()
            .map(|f| f.as_ref().map(Figure::height))
            .collect();
        for (i, figure) in self.figures.iter_mut().enumerate() {
            let Some(f) = figure else { continue };
            let talk = talks.iter().find(|t| t.who.contains(&i));
            let since = talk.map(|t| (t.since - BEGINS, t.who[0] == i));
            // Two players have as much to say as they like.
            let is_told = talk.is_some_and(|t| t.who[1] >= PLAYERS);
            let since = since
                .filter(|(since, _)| *since > 0.0 && (!is_told || since.rem_euclid(EVERY) < FOR));
            f.looks.chat(since);
            // To a child one gets down, unless one sits.
            let other = talk.map(|t| t.who[usize::from(t.who[0] == i)]);
            let child = other.and_then(|i| tall[i]).filter(|tall| *tall < CHILD);
            let is_down = since.is_some() && f.using.is_none() && f.height() >= CHILD;
            let level = child.filter(|_| is_down).map(|child| child / f.height());
            f.looks.stoop(level);
            // They look at each other's face.
            let other = other.and_then(|i| tall[i]).filter(|_| since.is_some());
            let is_other = |tall: &f64| (tall / f.height() - 1.0).abs() > LOOKS_LEVEL;
            let is_shorter = other.filter(is_other).map(|tall| tall < f.height());
            f.looks.look_at(is_shorter);
        }
        self.talks = talks;
    }

    /// Whether these two would talk now: with a player anyone does, others now and then.
    fn would_talk(&self, who: [usize; 2]) -> bool {
        let time = self.steps as f64 / STEPS;
        let own = hash((who[0] * 64 + who[1]) as u64) * FOR;
        who[0] < PLAYERS || (time + own).rem_euclid(EVERY) > EVERY - FOR
    }

    /// Whether two are near enough to talk, and look at each other or would.
    fn faces(&self, who: [usize; 2], at: [Vector; 2]) -> bool {
        let [Some(a), Some(b)] = who.map(|i| self.figures[i].as_ref()) else {
            return false;
        };
        let k = (a.scale() + b.scale()) / 2.0;
        let (across, up) = (f64::from(at[1].x - at[0].x), f64::from(at[1].y - at[0].y));
        let looks = |f: &Figure, i: usize, to_the_left: bool| {
            f.looks_left == to_the_left || i >= PLAYERS && f.using.is_none()
        };
        across.abs() < TALKS * k
            && up.abs() < LEVEL * k
            && looks(a, who[0], across < 0.0)
            && looks(b, who[1], across > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scene;
    use super::*;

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
    fn who_is_not_played_stays_there_and_lives() {
        let things = [
            ("person", 0.0),
            ("person", 5000.0),
            ("child", 8000.0),
            ("sitter", -5000.0),
        ];
        let (mut play, ids) = scene(&things, None);
        let before = play.before.clone();
        let mut seen = Vec::new();
        for _ in 0..12 {
            run(&mut play, 1.0, NONE);
            let now = play.posed();
            let lines = |id| now.get(id).unwrap().shape.lines();
            seen.push([lines(ids[1]), lines(ids[2]), lines(ObjectId(FIRST - 2))]);
            for id in &ids[1..3] {
                let foot = now.get(*id).unwrap().shape.bounds().max.y;
                assert!(foot.abs() < 25.0, "{foot}");
            }
        }
        for i in 0..3 {
            assert!(seen.windows(2).any(|w| w[0][i] != w[1][i]), "{i}");
        }
        let kept = play.kept();
        for id in &ids[1..] {
            assert_eq!(kept.get(*id).unwrap().shape, before.get(*id).unwrap().shape);
        }
        assert_eq!(kept.objects().len(), before.objects().len());
    }

    #[test]
    fn someone_waves_at_who_comes_and_talks_and_slaps_hands() {
        let (mut play, ids) = scene(&[("person", 0.0), ("person", 4000.0)], None);
        run(&mut play, 4.0, NONE);
        assert!(!play.figures[PLAYERS].as_ref().unwrap().looks.is_waving());
        let right = Controls {
            across: 1.0,
            ..NONE
        };
        run(&mut play, 2.0, right);
        assert!(play.figures[PLAYERS].as_ref().unwrap().looks.is_waving());
        assert!(play.figures[PLAYERS].as_ref().unwrap().looks_left);
        run(&mut play, 4.5, NONE);
        assert_eq!(play.talks.len(), 1);
        run(&mut play, 0.1, ACT);
        assert!(play.figures[PLAYERS].as_ref().unwrap().looks.is_busy());
        run(&mut play, 3.0, NONE);
        let foot = bounds(&play, ids[1]).max.y;
        assert!(foot.abs() < 40.0, "{foot}");
    }

    #[test]
    fn who_sits_there_waves_too_and_the_next_player_is_them() {
        let (mut play, ids) = scene(&[("person", 0.0), ("sitter", -3500.0)], None);
        run(&mut play, 1.0, NONE);
        let left = Controls {
            across: -1.0,
            ..NONE
        };
        assert!(!play.figures[PLAYERS].as_ref().unwrap().looks.is_waving());
        run(&mut play, 1.6, left);
        assert!(play.figures[PLAYERS].as_ref().unwrap().looks.is_waving());
        play.join(STYLE_OF_ANYONE);
        assert!(play.figures[PLAYERS].is_none());
        assert_eq!(play.figures[1].as_ref().unwrap().on(), Some(ids[1]));
        run(&mut play, 3.0, NONE);
        assert_eq!(play.figures[1].as_ref().unwrap().on(), None);
        let now = play.posed();
        assert_eq!(now.objects().len(), 3);
    }

    const STYLE_OF_ANYONE: crate::drawing::Style = crate::drawing::Style {
        color: crate::drawing::Rgb::WHITE,
        width: 5.0,
        dash: crate::dash::Dash::Solid,
        heads: crate::heads::Heads::None,
    };

    #[test]
    fn who_talks_with_a_child_gets_down_to_them_until_they_walk_on() {
        let things = [("person", 0.0), ("child", 1100.0)];
        let (mut play, ids) = scene(&things, None);
        // Without the words over them.
        let high = |play: &Play| {
            let pieces = play.pieces(ids[0]).unwrap();
            let all = Bounds::around(pieces.into_iter().flatten()).unwrap();
            all.height()
        };
        // Turned to the child, by a step.
        let right = Controls {
            across: 1.0,
            ..NONE
        };
        run(&mut play, 4.0, NONE);
        run(&mut play, 0.1, right);
        let stands = high(&play);
        let mut lowest = stands;
        for _ in 0..20 {
            run(&mut play, 0.2, NONE);
            lowest = lowest.min(high(&play));
        }
        let child = bounds(&play, ids[1]).height();
        assert!(
            lowest < 0.9 * stands && lowest < 1.35 * child,
            "{lowest} {stands} {child}"
        );
        run(
            &mut play,
            0.6,
            Controls {
                across: -1.0,
                ..NONE
            },
        );
        assert!(high(&play) > 0.93 * stands);
    }

    #[test]
    fn who_is_seen_from_above_looks_about() {
        let mut d = Drawing::default();
        let ids = [0.0, 3000.0].map(|x| {
            let model =
                crate::model::Model::new(Kind::Person, crate::mesh::View::Above, pt(x, 0.0), 0);
            d.add(STYLE_OF_ANYONE, Shape::Model(model))
        });
        let mut play = Play::new(&d, true, Some(ids[0]));
        let was = bounds(&play, ids[1]);
        let mut most = 0.0_f64;
        for _ in 0..40 {
            run(&mut play, 0.2, NONE);
            let now = bounds(&play, ids[1]);
            most = most.max(now.height() - was.height());
            assert!(now.center().dist(was.center()) < 60.0);
            // They're kept as they were drawn, also while they look aside.
            let kept = play.kept();
            assert_eq!(
                kept.get(ids[1]).unwrap().shape,
                d.get(ids[1]).unwrap().shape
            );
        }
        assert!(most > 20.0, "{most}");
        // Loose things bounce off them.
        assert!(!play.figures[PLAYERS].as_ref().unwrap().is_airy);
        assert_eq!(
            play.kept().get(ids[1]).unwrap().shape,
            d.get(ids[1]).unwrap().shape
        );
    }
}
