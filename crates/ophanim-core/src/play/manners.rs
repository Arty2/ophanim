//! Keeping off those who sit: nobody stands on their feet, reaches over them, or stops right
//! before them. Whoever does takes a step aside, and they greet each other from there.

use rapier2d::prelude::{QueryFilter, Ray};

use super::walker::seats_two;
use super::*;

/// How far from who sits someone's middle is while they do something with their arms the other
/// way, and while they only stand there: an arm goes that far when it's let down. Metres.
const BUSY: f64 = 0.34;
const STANDS: f64 = 1.1;
/// How long someone stands there before they step aside, and for how long they try, seconds.
const WAITS: f64 = 0.3;
const TRIES: f64 = 2.4;
/// How near its place that is, metres.
const NEARLY: f64 = 0.03;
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

    /// Has a player who stopped before someone who sits step aside, and look at them.
    pub(super) fn step_aside(&self, figure: &mut Figure, controls: &Controls) {
        let is_told = controls.across != 0.0 || controls.jump || controls.crouch;
        if is_told || !figure.is_free() {
            figure.aside = Some(0.0);
            return;
        }
        // Who's where they were drawn stays there.
        let Some(since) = figure.aside.filter(|_| !figure.idles.is_about()) else {
            return;
        };
        let since = since + 1.0 / STEPS;
        figure.aside = Some(since).filter(|since| *since < WAITS + TRIES);
        let (Some(x), true) = (self.x_of(figure), since > WAITS) else {
            return;
        };
        let off = STANDS * figure.scale();
        let sitters = self.sitting_near(figure);
        let is_clear = |x: f64| !sitters.iter().any(|s| s.is_near(x, off - NEARLY));
        if is_clear(x) {
            figure.aside = None;
            return;
        }
        let sides = sitters
            .iter()
            .flat_map(|s| [(s.from - off, false), (s.to + off, true)]);
        let free = sides.filter(|(to, _)| is_clear(*to) && self.has_ground(figure, *to));
        let nearest = free.min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()));
        if let Some((x, looks_left)) = nearest {
            figure.spot = Some(deeds::Spot { x, looks_left });
        } else {
            figure.aside = None;
        }
    }

    /// Whether there's something to stand on at `x`, metres, as high as someone stands.
    fn has_ground(&self, figure: &Figure, x: f64) -> bool {
        /// From how far above their feet to how far below them.
        const ABOVE: f32 = 0.1;
        const BELOW: f32 = 0.25;
        let Some(foot) = self.foot(figure).map(to_metres) else {
            return false;
        };
        let filter = QueryFilter::default().exclude_rigid_body(figure.body);
        let pipeline = self.world.query_pipeline_with_filter(filter);
        let from = Ray::new(Vector::new(real(x), foot.y + ABOVE), -Vector::Y);
        pipeline.cast_ray(&from, ABOVE + BELOW, true).is_some()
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
    fn who_stops_before_someone_who_sits_steps_aside_and_never_touches_them() {
        for x in [-1300.0, 1300.0] {
            // How long they walk, to stop anywhere before them.
            for walks in [0.5, 0.7, 0.9, 1.1] {
                let things = [("person", x), ("sitter", 0.0), ("strelitzia", -700.0)];
                let (mut play, _) = scene(&things, None);
                run(&mut play, 0.5, NONE);
                let to = Controls {
                    across: -x.signum(),
                    ..NONE
                };
                run(&mut play, walks, to);
                run(&mut play, 1.5, NONE);
                // They talk now, too.
                for act in [false, true] {
                    run(&mut play, 0.1, Controls { act, ..NONE });
                    run(&mut play, 2.0, NONE);
                    for _ in 0..20 {
                        run(&mut play, 0.2, NONE);
                        let off = between(&play);
                        assert!(off > 20.0, "{x} {walks} {act}: {off}");
                    }
                }
            }
        }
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
