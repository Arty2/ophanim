//! What someone paints at an easel: one line after the other, each as long as it takes.

use super::deeds::Spot;
use super::*;
use crate::body::TAKES_OUT;

/// How fast the brush goes, metres a second, and between two lines.
const PAINTS: f64 = 0.42;
const GOES: f64 = 0.9;
/// How far beside the canvas they stand, in parts of their height.
const BESIDE: f64 = 0.07;
/// How long they go there at most, seconds, and how far off they may be, metres.
const REACHES: f64 = 1.4;
const NEARLY: f64 = 0.03;
/// The narrowest canvas one can paint on, millimetres.
const NARROWEST: f64 = 40.0;
/// How high the canvas is, of its width: circles are round on that.
const HIGH: f64 = 98.0 / 60.0;
/// Paintings go by numbers from here down.
const FIRST: u64 = GUEST.0 - 1000;

/// A line of a painting: across and up, from 0 to 1.
#[derive(Debug, Clone, Copy)]
enum Line {
    Through(&'static [(f64, f64)]),
    /// Around a middle, so large.
    Round(f64, f64, f64),
}
use Line::{Round, Through};

/// What there is to paint, one after the other.
const PICTURES: [&[Line]; 3] = [
    // A house before hills.
    &[
        Through(&[
            (0.1, 0.42),
            (0.24, 0.55),
            (0.34, 0.5),
            (0.52, 0.66),
            (0.7, 0.5),
            (0.8, 0.54),
            (0.9, 0.46),
        ]),
        Round(0.72, 0.78, 0.09),
        Through(&[(0.1, 0.27), (0.9, 0.25)]),
        Through(&[(0.3, 0.27), (0.3, 0.4)]),
        Through(&[(0.58, 0.4), (0.58, 0.27)]),
        Through(&[(0.25, 0.4), (0.44, 0.51), (0.63, 0.4), (0.25, 0.4)]),
        Through(&[(0.4, 0.27), (0.4, 0.35), (0.48, 0.35), (0.48, 0.27)]),
    ],
    // A flower in a pot.
    &[
        Through(&[
            (0.36, 0.42),
            (0.4, 0.24),
            (0.6, 0.24),
            (0.64, 0.42),
            (0.36, 0.42),
        ]),
        Through(&[(0.5, 0.42), (0.47, 0.54), (0.51, 0.67)]),
        Through(&[(0.48, 0.5), (0.3, 0.58), (0.26, 0.51), (0.48, 0.5)]),
        Through(&[(0.48, 0.55), (0.68, 0.62), (0.7, 0.54), (0.48, 0.55)]),
        Round(0.52, 0.76, 0.06),
        Round(0.52, 0.76, 0.15),
    ],
    // A cat.
    &[
        Round(0.5, 0.55, 0.24),
        Through(&[(0.29, 0.62), (0.27, 0.78), (0.42, 0.69)]),
        Through(&[(0.58, 0.69), (0.73, 0.78), (0.71, 0.62)]),
        Round(0.41, 0.58, 0.03),
        Round(0.59, 0.58, 0.03),
        Through(&[(0.47, 0.52), (0.53, 0.52), (0.5, 0.49), (0.47, 0.52)]),
        Through(&[
            (0.42, 0.46),
            (0.46, 0.45),
            (0.5, 0.48),
            (0.54, 0.45),
            (0.58, 0.46),
        ]),
        Through(&[(0.36, 0.5), (0.14, 0.53)]),
        Through(&[(0.64, 0.5), (0.86, 0.53)]),
    ],
];

impl Line {
    fn points(self) -> Vec<Pt> {
        match self {
            Through(points) => points.iter().map(|(x, y)| pt(*x, *y)).collect(),
            Round(x, y, r) => {
                let at = |i: u32| {
                    let (sin, cos) = (f64::from(i % 28) / 28.0 * std::f64::consts::TAU).sin_cos();
                    pt(x + r * sin, y + r * cos / HIGH)
                };
                (0..=28).map(at).collect()
            }
        }
    }
}

/// Something that's painted, or has been.
#[derive(Debug)]
pub(super) struct Painting {
    easel: ObjectId,
    /// By what the painting goes in what's shown.
    seen_as: ObjectId,
    /// As who paints it is drawn.
    style: crate::drawing::Style,
    number: usize,
    /// The lower left corner of the canvas and its upper right one, millimetres, before the
    /// easel was pushed.
    canvas: [Pt; 2],
    /// How far the brush went so far, seconds.
    since: f64,
}

/// Where a painting is so far.
struct SoFar {
    lines: Vec<Vec<Pt>>,
    tip: Pt,
    is_done: bool,
}

impl Painting {
    fn so_far(&self) -> SoFar {
        let [low, high] = self.canvas;
        let place = |p: Pt| {
            pt(
                low.x + (high.x - low.x) * p.x,
                low.y + (high.y - low.y) * p.y,
            )
        };
        let mut left = self.since * 1000.0;
        let mut lines: Vec<Vec<Pt>> = Vec::new();
        let mut tip: Option<Pt> = None;
        for line in PICTURES[self.number % PICTURES.len()] {
            let points: Vec<Pt> = line.points().into_iter().map(place).collect();
            let first = points[0];
            if let Some(from) = tip {
                let takes = from.dist(first) / GOES;
                if left < takes {
                    return SoFar {
                        lines,
                        tip: from.lerp(first, left / takes),
                        is_done: false,
                    };
                }
                left -= takes;
            }
            let mut drawn = vec![first];
            for w in points.windows(2) {
                let takes = w[0].dist(w[1]) / PAINTS;
                if left < takes {
                    let tip = w[0].lerp(w[1], left / takes);
                    drawn.push(tip);
                    lines.push(drawn);
                    return SoFar {
                        lines,
                        tip,
                        is_done: false,
                    };
                }
                left -= takes;
                drawn.push(w[1]);
            }
            tip = drawn.last().copied();
            lines.push(drawn);
        }
        SoFar {
            lines,
            tip: tip.unwrap_or(low),
            is_done: true,
        }
    }
}

/// Someone at a canvas.
#[derive(Debug, Clone, Copy)]
pub(super) struct Paints {
    easel: ObjectId,
    /// Since they went there, and since they took out their brush, seconds.
    goes: f64,
    since: Option<f64>,
}

impl Paints {
    pub(super) fn easel(&self) -> ObjectId {
        self.easel
    }

    /// Whether they've been there for a moment.
    pub(super) fn is_at_it(&self) -> bool {
        self.since.is_some()
    }
}

/// Has someone put their brush away. The painting stays as it is.
pub(super) fn stop_painting(figure: &mut Figure) {
    if figure.paints.take().is_some() {
        figure.spot = None;
        figure.looks.paint(None);
    }
}

impl Play {
    /// Has someone go up to an easel, to go on with what's there or, if that's done, to paint
    /// something else.
    pub(super) fn begin_painting(&mut self, figure: &mut Figure, easel: ObjectId, role: Role) {
        let Some(body) = self.world.bodies.get(figure.body) else {
            return;
        };
        let canvas = [role.from, role.to];
        let wide = canvas[1].x - canvas[0].x;
        if !(NARROWEST..crate::drawing::REACH).contains(&wide) {
            return;
        }
        let x = f64::from(body.translation().x);
        // It may have been pushed since.
        let ends = canvas.map(|p| self.gone_to(easel, p).x);
        let (left, right) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        let is_right = x * 1000.0 > f64::midpoint(left, right);
        let off = BESIDE * figure.height();
        figure.spot = Some(Spot {
            x: if is_right {
                right / 1000.0 + off
            } else {
                left / 1000.0 - off
            },
            looks_left: is_right,
        });
        figure.paints = Some(Paints {
            easel,
            goes: 0.0,
            since: None,
        });
        let seen_as = ObjectId(FIRST - self.paintings.len() as u64);
        let style = figure.style;
        if let Some(there) = self.paintings.iter_mut().find(|p| p.easel == easel) {
            if there.so_far().is_done {
                (there.number, there.since, there.style) = (there.number + 1, 0.0, style);
            }
        } else {
            self.paintings.push(Painting {
                easel,
                seen_as,
                style,
                number: 0,
                canvas,
                since: 0.0,
            });
        }
    }

    /// Lets everyone who's at an easel paint, for one step.
    pub(super) fn paint(&mut self) {
        let dt = 1.0 / STEPS;
        for i in 0..self.figures.len() {
            let Some(mut figure) = self.figures[i].take() else {
                continue;
            };
            if let Some(paints) = figure.paints {
                self.paint_on(&mut figure, paints, dt);
            }
            self.figures[i] = Some(figure);
        }
    }

    fn paint_on(&mut self, figure: &mut Figure, mut paints: Paints, dt: f64) {
        let foot = self.foot(figure);
        let painting = self.paintings.iter_mut().find(|p| p.easel == paints.easel);
        let Some(((painting, foot), spot)) = painting.zip(foot).zip(figure.spot) else {
            stop_painting(figure);
            return;
        };
        paints.goes += dt;
        let is_there = (spot.x - foot.x / 1000.0).abs() < NEARLY;
        paints.since = match paints.since {
            Some(since) => Some(since + dt),
            None if is_there => Some(0.0),
            // Something's in the way.
            None if paints.goes > REACHES => {
                stop_painting(figure);
                return;
            }
            None => None,
        };
        figure.paints = Some(paints);
        let Some(since) = paints.since else {
            return;
        };
        if since > TAKES_OUT {
            painting.since += dt;
        }
        let now = painting.so_far();
        let tip = self.gone_to(paints.easel, now.tip);
        if now.is_done {
            stop_painting(figure);
            return;
        }
        let way = if figure.looks_left { -1.0 } else { 1.0 };
        let off = tip - foot;
        let part = 1.0 / (figure.height() * 1000.0);
        figure
            .looks
            .paint(Some(pt(off.x * way * part, -off.y * part)));
    }

    /// Puts the paintings on their easels, behind who paints them.
    /// The easel that a painting is on, if `id` is one of those that are being painted.
    pub fn painting_on(&self, id: ObjectId) -> Option<ObjectId> {
        let painting = self.paintings.iter().find(|p| p.seen_as == id)?;
        Some(painting.easel)
    }

    /// How near the canvas is that a painting is on, seen in a room that recedes.
    pub(super) fn painted_near(&self, id: ObjectId, drawing: &Drawing) -> Option<f64> {
        let painting = self.paintings.iter().find(|p| p.seen_as == id)?;
        let model = drawing.get(painting.easel)?.shape.model()?;
        let at = model.onto_canvas()?(model.frame().center()).1;
        Some(model.stands()[2] + at)
    }

    pub(super) fn hang_paintings(&self, drawing: &mut Drawing) {
        for figure in self.figures.iter().flatten() {
            if let Some(paints) = figure.paints {
                drawing.put_after(figure.seen_as, paints.easel);
            }
        }
        for painting in &self.paintings {
            let mut lines = painting.so_far().lines;
            lines.retain(|l| l.len() > 1);
            let easel = drawing.get(painting.easel);
            let onto = easel.and_then(|o| o.shape.model()?.onto_canvas());
            for p in lines.iter_mut().flatten() {
                *p = self.gone_to(painting.easel, *p);
                // Where the easel is drawn in perspective, so is what's on it.
                *p = onto.as_ref().map_or(*p, |onto| onto(*p).0);
            }
            if !lines.is_empty() {
                drawing.add_guest(painting.seen_as, painting.style, Shape::Figure { lines });
                drawing.put_after(painting.seen_as, painting.easel);
            }
        }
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
    fn someone_paints_at_an_easel_one_picture_after_the_other() {
        for from in [-700.0, 700.0] {
            let (mut play, ids) = scene(&[("person", from), ("easel", 0.0)], None);
            run(&mut play, 0.2, NONE);
            run(&mut play, 0.1, ACT);
            run(&mut play, 4.0, NONE);
            let painting = ObjectId(FIRST);
            let long = |play: &Play| -> f64 {
                let now = play.posed();
                let lines = now.get(painting).map_or(Vec::new(), |o| o.shape.lines());
                let along = lines.iter().flat_map(|l| l.windows(2));
                along.map(|w| w[0].dist(w[1])).sum()
            };
            let some = long(&play);
            assert!(some > 300.0, "{from}: {some}");
            assert!(play.figures[0].as_ref().unwrap().paints.is_some());
            // It's on the canvas, before the easel and behind who paints.
            let now = play.posed();
            let order: Vec<_> = now.objects().iter().map(|o| o.id).collect();
            assert_eq!(order, [ids[1], painting, ids[0]]);
            let (easel, on) = (bounds(&play, ids[1]), bounds(&play, painting));
            assert!(easel.union(on) == easel, "{on:?} {easel:?}");
            // Whoever goes away leaves it as it is, and it's gone on with.
            let away = Controls {
                across: from.signum(),
                ..NONE
            };
            run(&mut play, 0.12, away);
            let left = long(&play);
            run(&mut play, 1.0, NONE);
            assert!(play.figures[0].as_ref().unwrap().paints.is_none());
            assert_eq!(long(&play), left);
            run(&mut play, 0.1, ACT);
            run(&mut play, 40.0, NONE);
            assert!(play.figures[0].as_ref().unwrap().paints.is_none());
            let all = long(&play);
            assert!(all > left + 500.0);
            run(&mut play, 0.1, ACT);
            run(&mut play, 2.5, NONE);
            assert!(long(&play) < all, "something new");
            assert_eq!(play.kept().objects().len(), 2);
        }
    }

    #[test]
    fn a_painting_goes_along_with_its_easel() {
        let (mut play, ids) = scene(&[("person", 700.0), ("easel", 0.0)], None);
        run(&mut play, 0.2, NONE);
        run(&mut play, 0.1, ACT);
        run(&mut play, 4.0, NONE);
        let away = Controls {
            across: 1.0,
            ..NONE
        };
        run(&mut play, 0.5, away);
        let mover = play.movers.iter().find(|m| m.id == ids[1]).unwrap();
        let body = &mut play.world.bodies[mover.body];
        body.set_translation(body.translation() - Vector::new(1.5, 0.0), true);
        run(&mut play, 0.1, NONE);
        let (easel, on) = (bounds(&play, ids[1]), bounds(&play, ObjectId(FIRST)));
        assert!(
            easel.max.x < 0.0 && easel.union(on) == easel,
            "{on:?} {easel:?}"
        );
    }

    #[test]
    fn a_painting_has_only_lines_on_the_canvas() {
        for lines in PICTURES {
            for p in lines.iter().flat_map(|l| l.points()) {
                assert!((0.08..0.92).contains(&p.x) && (0.2..0.9).contains(&p.y));
            }
        }
    }
}
