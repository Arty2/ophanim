//! Petting the leaves of a plant: a hand goes along one of them and back, and the leaf gives way
//! and swings back once it's let go.

use super::*;
use crate::body::eased;

/// How long the hand takes along a leaf, seconds, how often it goes there and back, and how
/// long someone goes to the plant at most.
const ALONG: f64 = 1.7;
const TIMES: f64 = 3.0;
const GOES: f64 = 1.8;
/// How far off their place they may be, metres.
const NEARLY: f64 = 0.03;
/// The part of a leaf the hand goes along.
const FROM: f64 = 0.12;
const TO: f64 = 0.82;
/// Which heights one reaches, in parts of theirs, and the one that's easiest.
const LOWEST: f64 = 0.3;
const HIGHEST: f64 = 0.98;
const EASY: f64 = 0.74;
/// The longest part of a leaf one pets, in parts of their height, and in how many pieces it's
/// looked for.
const LONGEST: f64 = 0.27;
const PIECES: u32 = 24;
/// How far from a leaf's middle one stands, in parts of their height.
const BESIDE: f64 = 0.27;
/// How far a leaf gives way, and how large the part of the plant is that does, of its size.
const GIVES: f64 = 0.022;
const LARGE: f64 = 0.17;
/// How a leaf swings: how hard it's pulled back, and how soon it's still.
const PULLS: f64 = 95.0;
const CALMS: f64 = 4.2;
/// Swinging less than this, of 1, it's still again.
const STILL: f64 = 0.004;
/// How far from a plant's edge someone seen from above pets it, millimetres, and how far their
/// arm reaches, in parts of their height.
const NEAR_ABOVE: f64 = 450.0;
const REACHES_ABOVE: f64 = 0.36;

/// Someone who pets a plant.
#[derive(Debug, Clone)]
pub(super) struct Pets {
    pub(super) plant: ObjectId,
    /// The line of the leaf from its stem to its tip, millimetres.
    leaf: Vec<Pt>,
    goes: f64,
    /// Since when their hand is on it, seconds.
    since: Option<f64>,
}

impl Pets {
    /// Where the hand is on the leaf as it was still; `None` once they've had enough.
    fn hand(&self) -> Option<Pt> {
        let part = self.since.unwrap_or(0.0) / ALONG;
        if part >= TIMES * 2.0 {
            return None;
        }
        let there = part.rem_euclid(2.0);
        let there = eased(if there > 1.0 { 2.0 - there } else { there });
        Some(point_at(&self.leaf, there))
    }

    /// Whether they've got there.
    pub(super) fn is_at_it(&self) -> bool {
        self.since.is_some()
    }
}

/// A plant whose leaves were touched.
#[derive(Debug, Clone, Copy)]
pub(super) struct Petted {
    id: ObjectId,
    /// Where the hand is, or was last, millimetres.
    at: Pt,
    /// How far the leaf is out of its way, of 1, and how fast that changes a second.
    gives: f64,
    speed: f64,
    is_touched: bool,
}

impl Petted {
    /// Where something of a plant goes that's `large`, millimetres.
    pub(super) fn bends(&self, large: f64) -> impl Fn(Pt) -> Pt + use<> {
        let (at, by) = (self.at, pt(0.35, 1.0) * (large * GIVES * self.gives));
        let around = (large * LARGE).max(1.0);
        move |p| {
            let near = p.dist(at) / around;
            p + by * (-near * near).exp()
        }
    }
}

/// The point at a part of a line's length.
fn point_at(line: &[Pt], part: f64) -> Pt {
    let long: f64 = line.windows(2).map(|w| w[0].dist(w[1])).sum();
    let mut left = long * part;
    for w in line.windows(2) {
        let piece = w[0].dist(w[1]);
        if left <= piece && piece > 0.0 {
            return w[0].lerp(w[1], left / piece);
        }
        left -= piece;
    }
    line.last().copied().unwrap_or_default()
}

pub(super) fn stop_petting(figure: &mut Figure) {
    if figure.pets.take().is_some() {
        figure.looks.touch(None);
        figure.spot = None;
        if let Some(above) = &mut figure.above {
            above.reaches = None;
        }
    }
}

impl Play {
    /// Has someone pet a plant, at a leaf they can reach. `false` if there's none.
    pub(super) fn begin_petting(&mut self, figure: &mut Figure, id: ObjectId) -> bool {
        let Some(foot) = self.stands_at(figure) else {
            return false;
        };
        let Some(model) = self.before.get(id).and_then(|o| o.shape.model()) else {
            return false;
        };
        let leaves = model.leaves();
        let leaves = leaves.into_iter();
        let tall = figure.height() * 1000.0;
        // The part of a leaf that's in reach, and how easy that is: less is easier.
        let is_plan = self.is_plan;
        let easy = |leaf: Vec<Pt>| -> (f64, Vec<Pt>) {
            let points = (0..=PIECES).map(|i| {
                let part = f64::from(i) / f64::from(PIECES);
                point_at(&leaf, FROM + (TO - FROM) * part)
            });
            let points: Vec<Pt> = points.collect();
            if is_plan {
                return (points[points.len() / 2].dist(foot) / tall, points);
            }
            let up = |p: &Pt| (foot.y - p.y) / tall;
            let runs = points.split(|p| !(LOWEST..HIGHEST).contains(&up(p)));
            let Some(run) = runs.max_by_key(|r| r.len()).filter(|r| r.len() > 1) else {
                // What's lowest of it, on the tips of their toes.
                let lowest = points.iter().min_by(|a, b| up(a).total_cmp(&up(b)));
                let lowest = lowest.copied().unwrap_or_default();
                return (10.0 + up(&lowest), vec![lowest; 2]);
            };
            // No farther than the arm goes along.
            let mut run = run.to_vec();
            let long = |run: &[Pt]| run.windows(2).map(|w| w[0].dist(w[1])).sum::<f64>();
            while run.len() > 2 && long(&run) > LONGEST * tall {
                run.pop();
            }
            let middle = run[run.len() / 2];
            let short = (1.0 - long(&run) / (LONGEST * tall)).max(0.0);
            let far = (middle.x - foot.x).abs() / tall;
            ((up(&middle) - EASY).abs() + 0.6 * short + 0.4 * far, run)
        };
        let mut leaves: Vec<_> = leaves.map(easy).collect();
        leaves.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The first of them that isn't over someone who sits there.
        let off = BESIDE * figure.height();
        let spot = |leaf: &[Pt]| {
            let middle = point_at(leaf, 0.5).x;
            [foot.x > middle, foot.x <= middle].map(|is_right| super::deeds::Spot {
                x: middle / 1000.0 + if is_right { off } else { -off },
                looks_left: is_right,
            })
        };
        let found = leaves.into_iter().find_map(|(_, leaf)| {
            if is_plan {
                return Some((leaf, None));
            }
            let mut spots = spot(&leaf).into_iter();
            let spot = spots.find(|s| self.may_pet_from(figure, s.x))?;
            Some((leaf, Some(spot)))
        });
        let Some((leaf, spot)) = found else {
            return false;
        };
        figure.spot = spot.or(figure.spot);
        figure.pets = Some(Pets {
            plant: id,
            leaf,
            goes: 0.0,
            since: self.is_plan.then_some(0.0),
        });
        true
    }

    /// Where someone's feet are; seen from above, their middle.
    fn stands_at(&self, figure: &Figure) -> Option<Pt> {
        if self.is_plan {
            return Some(to_mm(self.world.bodies.get(figure.body)?.translation()));
        }
        self.foot(figure)
    }

    /// The plant that someone seen from above is beside.
    pub(super) fn plant_beside(&self, figure: &Figure) -> Option<ObjectId> {
        let at = self.stands_at(figure)?;
        let plants = self
            .before
            .objects()
            .iter()
            .filter(|o| !o.traits.locked && o.shape.model().is_some_and(|m| m.pot().is_some()));
        let near = plants.map(|o| {
            let b = o.shape.bounds();
            let off = pt(
                (b.min.x - at.x).max(at.x - b.max.x).max(0.0),
                (b.min.y - at.y).max(at.y - b.max.y).max(0.0),
            );
            (off.len(), o.id)
        });
        let nearest = near.min_by(|a, b| a.0.total_cmp(&b.0));
        nearest
            .filter(|(off, _)| *off < NEAR_ABOVE)
            .map(|(_, id)| id)
    }

    /// Lets everyone pet who does, and the leaves swing, for one step.
    pub(super) fn pet(&mut self) {
        let dt = 1.0 / STEPS;
        for plant in &mut self.petted {
            plant.is_touched = false;
        }
        for i in 0..self.figures.len() {
            let Some(mut figure) = self.figures[i].take() else {
                continue;
            };
            if let Some(pets) = figure.pets.take() {
                self.pet_on(&mut figure, pets, dt);
            }
            self.figures[i] = Some(figure);
        }
        for plant in &mut self.petted {
            let to = f64::from(u8::from(plant.is_touched));
            plant.speed += ((to - plant.gives) * PULLS - plant.speed * CALMS) * dt;
            plant.gives += plant.speed * dt;
        }
        self.petted
            .retain(|p| p.is_touched || p.gives.abs() + p.speed.abs() * 0.1 > STILL);
    }

    fn pet_on(&mut self, figure: &mut Figure, mut pets: Pets, dt: f64) {
        let Some(foot) = self.foot(figure) else {
            return;
        };
        pets.goes += dt;
        let is_there = figure
            .spot
            .is_none_or(|spot| (spot.x - foot.x / 1000.0).abs() < NEARLY);
        pets.since = match pets.since {
            Some(since) => Some(since + dt),
            None if is_there || pets.goes > GOES => Some(0.0),
            None => None,
        };
        let hand = pets.hand();
        let (plant, is_at_it) = (pets.plant, pets.is_at_it());
        figure.pets = Some(pets);
        let Some(hand) = hand else {
            stop_petting(figure);
            return;
        };
        if !is_at_it {
            return;
        }
        if !self.petted.iter().any(|p| p.id == plant) {
            self.petted.push(Petted {
                id: plant,
                at: hand,
                gives: 0.0,
                speed: 0.0,
                is_touched: true,
            });
        }
        let large = self.large(plant);
        let Some(petted) = self.petted.iter_mut().find(|p| p.id == plant) else {
            return;
        };
        (petted.at, petted.is_touched) = (hand, true);
        // The leaf went a little out of the hand's way.
        let hand = petted.bends(large)(hand);
        let part = 1.0 / (figure.height() * 1000.0);
        let below = figure.below();
        if let Some(above) = &mut figure.above {
            let to = hand - (foot - pt(0.0, below));
            above.looks_to(to, dt);
            let far = to.len() * part;
            let to = pt(to.x, -to.y) * part;
            above.reaches = Some(to * (REACHES_ABOVE / far.max(REACHES_ABOVE)));
            return;
        }
        let way = if figure.looks_left { -1.0 } else { 1.0 };
        let off = hand - foot;
        figure
            .looks
            .touch(Some(pt(off.x * way * part, -off.y * part)));
    }

    /// How large a plant is, millimetres.
    fn large(&self, id: ObjectId) -> f64 {
        let o = self.before.get(id);
        o.map_or(0.0, |o| {
            let b = o.shape.bounds();
            b.width().max(b.height())
        })
    }

    /// Where a plant's leaves are now that someone pets it or just did.
    pub(super) fn petted(&self, id: ObjectId) -> Option<impl Fn(Pt) -> Pt + use<>> {
        let plant = self.petted.iter().find(|p| p.id == id)?;
        Some(plant.bends(self.large(id)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scene;
    use super::*;
    use crate::mesh::View;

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

    /// How far a hand, the farthest its person reaches ahead, is from the leaves as they are.
    fn is_on_a_leaf(play: &Play, person: usize, plant: ObjectId) -> bool {
        let figure = play.figures[person].as_ref().unwrap();
        let hand = figure.pets.as_ref().unwrap().hand().unwrap();
        let hand = play.petted(plant).unwrap()(hand);
        let lines = figure.looks.lines();
        let foot = play.foot(figure).unwrap();
        let size = figure.height() * 1000.0;
        let seen = lines.iter().flatten();
        let nearest = seen.map(|p| pt(foot.x + p.x * size, foot.y - p.y * size).dist(hand));
        nearest.fold(f64::MAX, f64::min) < 60.0
    }

    #[test]
    fn a_grown_up_and_a_child_pet_each_plant() {
        for word in ["strelitzia", "monstera"] {
            for number in 0..6 {
                let (_, ids) = scene(&[("person", 0.0), (word, 500.0), ("child", 1000.0)], None);
                let mut d = Drawing::default();
                let (found, _) = scene(&[("person", 0.0), (word, 500.0), ("child", 1000.0)], None);
                let mut made = Vec::new();
                for (o, id) in found.before.objects().iter().zip(&ids) {
                    let shape = match o.shape.model() {
                        Some(m) if m.pot().is_some() => {
                            Shape::Model(Model::new(m.kind(), View::Front, m.foot(), number))
                        }
                        _ => o.shape.clone(),
                    };
                    let traits = o.traits.of(&shape);
                    made.push(d.add_with(o.style, shape, traits));
                    assert_eq!(o.id, *id);
                }
                let mut play = Play::new(&d, false, Some(made[0]));
                let drawn = |play: &Play| play.posed().get(made[1]).unwrap().shape.lines();
                let was = drawn(&play);
                play.step([NONE; 2], &Forces::default());
                run(&mut play, 0.1, ACT);
                for i in [0, PLAYERS] {
                    if i == PLAYERS {
                        let mut child = play.figures[i].take().unwrap();
                        assert!(play.begin_petting(&mut child, made[1]));
                        play.figures[i] = Some(child);
                    }
                    run(&mut play, 2.6, NONE);
                    assert!(is_on_a_leaf(&play, i, made[1]), "{word} {number} {i}");
                    assert_ne!(drawn(&play), was);
                    for _ in 0..140 {
                        run(&mut play, 0.1, NONE);
                        if play.petted.is_empty() {
                            break;
                        }
                    }
                    let figure = play.figures[i].as_ref().unwrap();
                    assert!(figure.pets.is_none(), "{word} {number} {i}");
                    assert_eq!(drawn(&play), was);
                }
            }
        }
    }

    #[test]
    fn who_walks_away_lets_go_of_the_leaf() {
        let (mut play, _) = scene(&[("person", 0.0), ("monstera", 400.0)], None);
        play.step([NONE; 2], &Forces::default());
        run(&mut play, 0.1, ACT);
        run(&mut play, 2.0, NONE);
        assert!(play.figures[0].as_ref().unwrap().pets.is_some());
        run(
            &mut play,
            0.2,
            Controls {
                across: -1.0,
                ..NONE
            },
        );
        assert!(play.figures[0].as_ref().unwrap().pets.is_none());
        run(&mut play, 4.0, NONE);
        assert!(play.petted.is_empty());
    }

    #[test]
    fn a_plant_is_petted_from_above_too() {
        let mut d = Drawing::default();
        let style = crate::board::Board::default().style;
        let mut add = |kind, x| {
            let shape = Shape::Model(Model::new(kind, View::Above, pt(x, 0.0), 0));
            let traits = Traits::default().of(&shape);
            d.add_with(style, shape, traits)
        };
        let plant = add(Kind::Monstera, 0.0);
        let half = Kind::Monstera.size()[0] / 2.0;
        let person = add(Kind::Person, half + 400.0);
        let mut play = Play::new(&d, true, Some(person));
        let was = play.posed();
        play.step([NONE; 2], &Forces::default());
        run(&mut play, 0.1, ACT);
        run(&mut play, 1.5, NONE);
        let figure = play.figures[0].as_ref().unwrap();
        assert!(figure.above.as_ref().unwrap().reaches.is_some());
        let now = play.posed();
        let lines = |d: &Drawing| d.get(plant).unwrap().shape.lines();
        assert_ne!(lines(&now), lines(&was));
        run(&mut play, 0.3, Controls { along: 1.0, ..NONE });
        assert!(play.figures[0].as_ref().unwrap().pets.is_none());
    }
}
