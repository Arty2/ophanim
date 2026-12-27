//! Keeping off those who sit: nobody does something over them or reaches past them, and who
//! comes near to do so greets them instead. Walking goes on as told.

use super::walker::seats_two;
use super::*;

/// How far from who sits someone's middle is while they do something with their arms the other
/// way. Metres.
const BUSY: f64 = 0.34;
/// How far apart in height two are at most who are in each other's way, metres.
const LEVEL: f64 = 0.6;
/// How far off someone who sits is greeted at most, metres.
const GREETS: f64 = 1.3;
/// How far a hand is from its shoulder when a plant is petted: farther, they don't go for it
/// past someone who sits. Metres.
const PASSES: f64 = 0.8;

/// Someone who sits: from where to where, metres.
#[derive(Debug, Clone, Copy)]
struct Sitter {
    who: usize,
    from: f64,
    to: f64,
}

impl Sitter {
    fn is_near(&self, x: f64, off: f64) -> bool {
        x > self.from - off && x < self.to + off
    }
}

impl Play {
    /// Those who sit as high as someone stands. On a sofa there's room beside them.
    fn sitting_near(&self, figure: &Figure) -> Vec<Sitter> {
        let Some(foot) = self.foot(figure).filter(|_| !self.is_plan) else {
            return Vec::new();
        };
        let k = figure.scale();
        let sits = |f: &Figure| {
            f.using.is_some_and(|u| {
                let is_seat = matches!(u.role.what, Use::Sit | Use::Perch | Use::SitFront);
                is_seat && !seats_two(&u.role, k)
            })
        };
        let all = self.figures.iter().enumerate();
        let all = all.filter_map(|(who, f)| Some((who, f.as_ref().filter(|f| sits(f))?)));
        all.filter_map(|(who, f)| {
            let up = (self.foot(f)?.y - foot.y) / 1000.0;
            let b = self.filled(f).filter(|_| up.abs() < LEVEL * k)?;
            Some(Sitter {
                who,
                from: b.min.x / 1000.0,
                to: b.max.x / 1000.0,
            })
        })
        .collect()
    }

    /// Where someone's body is, without what they say, millimetres.
    pub(super) fn filled(&self, figure: &Figure) -> Option<Bounds> {
        let place = self.placed(figure)?;
        let parts = figure.looks.parts();
        let points = parts.iter().flat_map(|(pieces, _)| pieces).flatten();
        Bounds::around(points.map(|p| place(*p)))
    }

    /// Whether someone who does something at `x`, metres, would touch who sits there.
    pub(super) fn would_touch(&self, figure: &Figure, x: f64) -> bool {
        let sitters = self.sitting_near(figure);
        sitters.iter().any(|s| s.is_near(x, BUSY * figure.scale()))
    }

    /// Whether someone can pet a leaf from `x`, metres, without going past or touching who
    /// sits there.
    pub(super) fn may_pet_from(&self, figure: &Figure, x: f64) -> bool {
        let sitters = self.sitting_near(figure);
        let Some(now) = self.x_of(figure).filter(|_| !sitters.is_empty()) else {
            return true;
        };
        let is_far = (x - now).abs() > PASSES * figure.scale();
        let is_past = |s: &Sitter| (s.from + s.to) / 2.0 > x.min(now) && s.from < x.max(now);
        !self.would_touch(figure, x) && !(is_far && sitters.iter().any(is_past))
    }

    /// On which side of `middle` someone does something, `off` from it, metres: where they
    /// are, or else on the other one. `None` if they'd touch who sits there on both.
    pub(super) fn free_side(
        &self,
        figure: &Figure,
        middle: f64,
        off: f64,
        is_right: bool,
    ) -> Option<bool> {
        let sides = [is_right, !is_right];
        sides.into_iter().find(|is_right| {
            let x = middle + if *is_right { off } else { -off };
            !self.would_touch(figure, x)
        })
    }

    /// Has someone and who sits near them wave at each other.
    pub(super) fn greet_sitter(&mut self, figure: &mut Figure) {
        let Some(x) = self.x_of(figure) else { return };
        let k = figure.scale();
        let sitters = self.sitting_near(figure);
        let mut near = sitters.iter().filter(|s| s.is_near(x, GREETS * k));
        let Some(other) = near.next().and_then(|s| self.figures[s.who].as_mut()) else {
            return;
        };
        figure.looks.wave();
        other.looks.wave();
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

    fn run(play: &mut Play, seconds: f64, first: Controls) {
        for _ in 0..(seconds * STEPS) as u32 {
            play.step([first, NONE], &Forces::default());
        }
    }

    /// How far a player's body is from that of who sits, millimetres: 0 if one is before the
    /// other.
    fn between(play: &Play) -> f64 {
        let sits = |f: &&Figure| f.using.is_some();
        let sitter = play.figures.iter().flatten().find(sits).unwrap();
        let [a, b] = [play.figures[0].as_ref().unwrap(), sitter].map(|f| play.filled(f).unwrap());
        (a.min.x - b.max.x).max(b.min.x - a.max.x).max(0.0)
    }

    #[test]
    fn who_stops_before_someone_who_sits_stays_where_they_stopped() {
        let (mut play, _) = scene(&[("person", -1300.0), ("sitter", 0.0)], None);
        run(&mut play, 0.5, NONE);
        let right = Controls {
            across: 1.0,
            ..NONE
        };
        run(&mut play, 0.9, right);
        run(&mut play, 0.5, NONE);
        let was = play.figure_at(0).unwrap().x;
        run(&mut play, 2.0, NONE);
        assert!((play.figure_at(0).unwrap().x - was).abs() < 5.0);
    }

    #[test]
    fn who_is_drawn_before_someone_who_sits_stays_there() {
        let (mut play, _) = scene(&[("person", 100.0), ("sitter", 0.0)], None);
        run(&mut play, 4.0, NONE);
        assert!((play.figure_at(0).unwrap().x - 100.0).abs() < 5.0);
    }

    #[test]
    fn both_wave_when_there_is_nothing_else_to_do() {
        let (mut play, _) = scene(&[("person", 1250.0), ("sitter", 0.0)], None);
        run(&mut play, 6.0, NONE);
        run(&mut play, 0.1, Controls { act: true, ..NONE });
        run(&mut play, 0.5, NONE);
        let waving = play.figures.iter().flatten();
        assert_eq!(waving.filter(|f| f.looks.is_waving()).count(), 2);
        assert!(between(&play) > 0.0);
    }
}
