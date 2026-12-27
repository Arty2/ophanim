//! A small map of the room from the other side, a rectangle as wide and as high as what's there.
//!
//! It's from above while the drawing is seen from the front, and from the front while it's seen from above. It has the outlines of all
//! that stands there, as far as the map goes.

use std::collections::HashMap;

use crate::drawing::{Drawing, Object, ObjectId, Shape};
use crate::geom::{Bounds, Pt, pt};
use crate::mesh::View;
use crate::model::{Kind, Model};
use crate::outline::is_in;

/// How fast it glides, a second, and how near is there, of how far
/// the map goes.
const GLIDES: f64 = 8.0;
const THERE: f64 = 1e-3;
/// How much further it goes than what's there, of its longer side, on each side.
const ROOM: f64 = 0.04;
/// How long its shorter side is at least, of its longer one, so that it's never a mere strip.
const NARROWEST: f64 = 0.35;
/// How far the map goes at least, millimetres, so that there's always one.
const LEAST: f64 = 1.0;
/// The shortest stroke that's worth drawing, of the way from the middle to the farther edge.
const FINEST: f64 = 0.01;
/// The most parts one stroke of a thing is looked at in, however large it is.
const MOST_PARTS: f64 = 60.0;

/// The lines of what's in the room as they are from the other side, kept from one frame to the
/// next, as working them out takes a while.
#[derive(Debug, Default)]
pub struct Minimap {
    known: HashMap<ObjectId, (Model, Vec<Vec<Pt>>)>,
    /// From where: a model counts as the same one from either side.
    from: Option<View>,
    /// Its middle, across and down, and how far it goes from there, across and down.
    fit: Option<[f64; 4]>,
}

/// What's played, for the map.
#[derive(Debug, Clone, Default)]
pub struct Played<'a> {
    /// The drawing before it was played.
    pub room: Option<&'a Drawing>,
    /// Who walks about, and is shown in another way.
    pub walker: Option<ObjectId>,
    /// Who still sits on their chair.
    pub sitters: Vec<ObjectId>,
}

/// The map as it is now, in millimetres of the room.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    pub middle: Pt,
    /// How far it goes from there, across and down.
    pub reach: Pt,
    /// The lines of all that's there, cut off where the map ends.
    pub lines: Vec<Vec<Pt>>,
    /// It still glides to the middle of what's there.
    pub is_moving: bool,
}

impl Minimap {
    /// How wide it is, of its height, as it was looked at last.
    pub fn proportion(&self) -> Option<f64> {
        self.fit.map(|[_, _, wide, high]| wide / high)
    }

    /// Of what's drawn `now`, seen from above if it `is_plan`, and from the front on the map
    /// then. `sight` is the part of the drawing in the window, and `dt` how long ago it was
    /// looked at last, seconds.
    ///
    /// All of the room is on it, in its middle. It glides there as things come and go.
    pub fn look(
        &mut self,
        now: &Drawing,
        played: &Played,
        is_plan: bool,
        sight: Bounds,
        dt: f64,
    ) -> Map {
        let view = View::of(!is_plan);
        if self.from.replace(view) != Some(view) {
            self.known.clear();
            self.fit = None;
        }
        let mut all: Vec<Vec<Pt>> = Vec::new();
        let mut known = HashMap::new();
        for o in now.objects().iter().filter(|o| is_there(o)) {
            let was = match played.room {
                // Whoever came later is no part of the room.
                Some(room) => match room.get(o.id) {
                    Some(was) if played.walker != Some(o.id) => was,
                    _ => continue,
                },
                None => o,
            };
            let Some(model) = standing(o, was, &played.sitters) else {
                // Flat on the wall, or on the floor, it's a line along it.
                let b = o.shape.bounds();
                all.push(vec![pt(b.min.x, 0.0), pt(b.max.x, 0.0)]);
                continue;
            };
            let model = model.aimed(view);
            let foot = model.foot();
            // As it is wherever it stands.
            let model = model.at_rest();
            let lines = match self.known.remove(&o.id) {
                Some((same, lines)) if same == model => lines,
                _ => around(&model),
            };
            all.extend(lines.iter().map(|l| l.iter().map(|p| *p + foot).collect()));
            known.insert(o.id, (model, lines));
        }
        self.known = known;
        let to = match self.fit {
            // Things that fly about while it's played don't take the map along.
            Some(kept) if played.room.is_some() => kept,
            _ => fit(&all, is_plan, sight),
        };
        let was = self.fit.unwrap_or(to);
        let is_moving = (0..4).any(|i| (to[i] - was[i]).abs() > THERE * to[2].max(to[3]));
        let part = 1.0 - (-dt.max(0.0) * GLIDES).exp();
        let now = if is_moving {
            std::array::from_fn(|i| was[i] + (to[i] - was[i]) * part)
        } else {
            to
        };
        self.fit = Some(now);
        let [x, y, wide, high] = now;
        let mut map = Map {
            middle: pt(x, y),
            reach: pt(wide, high),
            lines: Vec::new(),
            is_moving,
        };
        if is_plan {
            let end = pt(map.reach.x, 0.0);
            let floor = pt(map.middle.x, 0.0);
            map.draw(&[floor - end, floor + end]);
        }
        all.iter().for_each(|line| map.draw(line));
        map
    }
}

/// The middle of the smallest map with all of these `lines` on it, and how far it goes across
/// and down. The floor, seen from the front, is there too.
fn fit(lines: &[Vec<Pt>], is_front: bool, sight: Bounds) -> [f64; 4] {
    let Some(mut all) = Bounds::around(lines.iter().flatten().copied()) else {
        let wide = (sight.width() / 2.0).max(LEAST);
        return [sight.center().x, 0.0, wide, wide * NARROWEST];
    };
    if is_front {
        let x = all.center().x;
        all = all.union(Bounds::of(pt(x, 0.0), pt(x, 0.0)));
    }
    let middle = all.center();
    let far = [all.width() / 2.0, all.height() / 2.0];
    let longer = far[0].max(far[1]).max(LEAST);
    let [wide, high] = far.map(|v| (v + longer * 2.0 * ROOM).max(longer * NARROWEST));
    [middle.x, middle.y, wide, high]
}

/// A thing's outline: of the lines that are seen, what has the floor on one side. Most of those
/// inside it are too fine for a map; the few that say what it is are drawn with it.
fn around(model: &Model) -> Vec<Vec<Pt>> {
    /// How finely a line is looked along, and how far to its sides, millimetres.
    const PART: f64 = 60.0;
    const ASIDE: f64 = 12.0;
    let shape = Shape::Model(model.clone());
    let pieces: Vec<_> = shape
        .pieces()
        .into_iter()
        .filter_map(|piece| Some((Bounds::around(piece.iter().copied())?, piece)))
        .collect();
    let is_on = |p: Pt| {
        let mut near = pieces.iter().filter(|(b, _)| b.contains(&Bounds::of(p, p)));
        near.any(|(_, piece)| is_in(piece, p))
    };
    let mut kept: Vec<Vec<Pt>> = Vec::new();
    for line in shape.lines() {
        // Whether the last part was kept, so that the next goes on from it.
        let mut goes_on = false;
        for (a, b) in line.iter().zip(line.iter().skip(1)) {
            let long = a.dist(*b);
            if long <= 0.0 {
                continue;
            }
            let along = (*b - *a) * (1.0 / long);
            let aside = pt(-along.y, along.x) * ASIDE;
            let parts = (long / PART).ceil().clamp(1.0, MOST_PARTS);
            for i in 0..parts as u32 {
                let at = |i: f64| a.lerp(*b, i / parts);
                let (from, to) = (at(f64::from(i)), at(f64::from(i + 1)));
                let middle = from.lerp(to, 0.5);
                if is_on(middle + aside) && is_on(middle - aside) {
                    goes_on = false;
                    continue;
                }
                match kept.last_mut() {
                    Some(last) if goes_on => {
                        if i > 0 {
                            // Straight on.
                            last.pop();
                        }
                        last.push(to);
                    }
                    _ => kept.push(vec![from, to]),
                }
                goes_on = true;
            }
        }
    }
    if model.view() == View::Front {
        return kept;
    }
    kept.extend(model.marks().into_iter().map(|line| {
        let foot = model.foot();
        line.into_iter().map(|p| foot + p).collect()
    }));
    kept
}

/// Whether it's something in the room, and not laid under the drawing or written on it.
fn is_there(o: &Object) -> bool {
    match o.shape {
        Shape::Measure { .. } | Shape::Text { .. } | Shape::Note { .. } => false,
        Shape::Picture { .. } => !o.traits.locked,
        _ => true,
    }
}

/// The model that stands where `o` is now: while it's played, moved from where it `was`.
fn standing(o: &Object, was: &Object, sitters: &[ObjectId]) -> Option<Model> {
    let before = was.shape.model()?;
    match o.shape.model() {
        // Only their chair is drawn as they were.
        Some(now) if before.kind() != Kind::Sitting || !sitters.contains(&o.id) => {
            Some(now.clone())
        }
        Some(_) => Some(before.clone()),
        // Its lines are drawn as it moves.
        None => {
            let by = o.shape.bounds().center() - was.shape.bounds().center();
            // On the wall they only go aside.
            let deep = if before.view() == View::Above {
                by.y
            } else {
                0.0
            };
            Some(before.map(|p| p + pt(by.x, deep)))
        }
    }
}

impl Map {
    /// Whether there's a place for this on it.
    pub fn has(&self, p: Pt) -> bool {
        let off = p - self.middle;
        off.x.abs() <= self.reach.x && off.y.abs() <= self.reach.y
    }

    fn draw(&mut self, line: &[Pt]) {
        let least = self.reach.x.max(self.reach.y) * FINEST;
        let mut points = line.iter().copied();
        let Some(mut a) = points.next() else {
            return;
        };
        let last = line.len().saturating_sub(2);
        // Whether the last stroke ended on the map, so that the next goes on from it.
        let mut goes_on = false;
        for (i, b) in points.enumerate() {
            if i == last || a.dist(b) >= least {
                if let Some([from, to]) = self.cut([a, b]) {
                    match self.lines.last_mut() {
                        Some(line) if goes_on => line.push(to),
                        _ => self.lines.push(vec![from, to]),
                    }
                    goes_on = to == b;
                } else {
                    goes_on = false;
                }
                a = b;
            }
        }
    }

    /// The part of a stroke that's on the map.
    fn cut(&self, [a, b]: [Pt; 2]) -> Option<[Pt; 2]> {
        let (from, along) = (a - self.middle, b - a);
        let [mut first, mut last] = [0.0_f64, 1.0_f64];
        for (from, along, reach) in [
            (from.x, along.x, self.reach.x),
            (from.y, along.y, self.reach.y),
        ] {
            if along == 0.0 {
                if from.abs() > reach {
                    return None;
                }
                continue;
            }
            // Where it's at one edge, and at the other.
            let [one, other] = [-reach, reach].map(|edge| (edge - from) / along);
            first = first.max(one.min(other));
            last = last.min(one.max(other));
        }
        let to = if last < 1.0 { a.lerp(b, last) } else { b };
        (first < last).then(|| [a.lerp(b, first), to])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;
    use crate::start;

    fn sight() -> Bounds {
        Bounds::of(pt(0.0, -2400.0), pt(5600.0, 0.0))
    }

    fn bounds(map: &Map) -> Bounds {
        Bounds::around(map.lines.iter().flatten().copied()).unwrap()
    }

    #[test]
    fn the_wall_shows_the_room_from_above() {
        let drawing = start::scene().versions.remove(0);
        let mut minimap = Minimap::default();
        let map = minimap.look(&drawing, &Played::default(), false, sight(), 0.0);
        // From the wall on, all of the room, in the middle.
        let seen = bounds(&map);
        assert!(seen.min.y > -100.0 && seen.max.y > 1500.0);
        assert!((seen.center().y - map.middle.y).abs() < 1.0);
        assert!((seen.center().x - map.middle.x).abs() < 1.0);
        for p in map.lines.iter().flatten() {
            assert!(map.has(*p));
        }
        assert_eq!(minimap.known.len(), drawing.objects().len());
        // It's no larger than that, but for the same margin all around.
        let margin = map.reach - pt(seen.width(), seen.height()) * 0.5;
        assert!((margin.x - margin.y).abs() < 1.0 && margin.x > 0.0);
        assert!(margin.x < map.reach.x * 0.1);
        assert_eq!(minimap.proportion(), Some(map.reach.x / map.reach.y));
        // The same again, from what's kept.
        assert_eq!(
            map,
            minimap.look(&drawing, &Played::default(), false, sight(), 0.0)
        );
    }

    #[test]
    fn the_floor_shows_the_room_from_the_front() {
        let front = start::scene().versions.remove(0);
        let mut above = front.clone();
        above.aim(View::Above);
        let floor = Bounds::of(pt(0.0, -500.0), pt(5600.0, 2500.0));
        let mut minimap = Minimap::default();
        minimap.look(&front, &Played::default(), false, sight(), 0.0);
        let map = minimap.look(&above, &Played::default(), true, floor, 0.0);
        // All of it stands on the floor, and nobody's head is missing.
        let seen = bounds(&map);
        assert!(seen.max.y.abs() < 60.0 && seen.min.y < -1700.0, "{seen:?}");
        assert!((seen.center().y - map.middle.y).abs() < 60.0);
        // The floor goes from edge to edge.
        for p in &map.lines[0] {
            assert!(p.y == 0.0 && ((map.middle.x - p.x).abs() - map.reach.x).abs() < 1.0);
        }
        // Once something else is there, it glides until that's on it too, but not in Play.
        let mut more = above.clone();
        let away = Model::new(Kind::Table, View::Above, pt(12_000.0, 900.0), 0);
        more.add(Board::default().style, Shape::Model(away));
        let played = Played {
            room: Some(&more),
            ..Played::default()
        };
        let still = minimap.look(&more, &played, true, floor, 0.05);
        assert!(!still.is_moving && still.reach == map.reach);
        let mut look = || minimap.look(&more, &Played::default(), true, floor, 0.05);
        assert!(look().is_moving);
        let last = (0..200).map(|_| look()).last().unwrap();
        // Much wider than high now, but no strip.
        assert!((last.reach.y / last.reach.x - NARROWEST).abs() < 0.03);
        assert!(!last.is_moving && last.middle.x + last.reach.x > 12_500.0);
    }

    #[test]
    fn nothing_is_drawn_past_its_edge() {
        let mut drawing = start::scene().versions.remove(0);
        let far = pt(1e8, 1e8);
        let style = Board::default().style;
        for shape in [
            Shape::Rect {
                a: far * -1.0,
                b: far,
                turn: 0.0,
            },
            Shape::Line {
                a: far * -1.0,
                b: far,
            },
        ] {
            drawing.add(style, shape);
        }
        for is_plan in [true, false] {
            let near = Bounds::of(pt(0.0, -900.0), pt(1800.0, 0.0));
            let map = Minimap::default().look(&drawing, &Played::default(), is_plan, near, 0.0);
            assert!(!map.lines.is_empty());
            for p in map.lines.iter().flatten() {
                let off = *p - map.middle;
                assert!(off.x.abs() < map.reach.x + 1.0, "{p:?}");
                assert!(off.y.abs() < map.reach.y + 1.0, "{p:?}");
            }
        }
    }

    #[test]
    fn each_thing_has_its_marks_inside_its_outline() {
        for kind in Kind::ALL {
            for yaw in [0.0, 20.0, 200.0] {
                let model = Model::new(kind, View::Front, Pt::default(), 0).spun(yaw);
                let model = model.aimed(View::Above).at_rest();
                let around = Shape::Model(model.clone()).bounds();
                let marks = model.marks();
                for p in marks.iter().flatten() {
                    assert!(
                        around.meets(&Bounds::of(*p, *p), 1.0),
                        "{kind:?} {yaw}: {p:?}"
                    );
                }
                let is_marked = matches!(
                    kind,
                    Kind::Car
                        | Kind::Person
                        | Kind::Sitting
                        | Kind::Child
                        | Kind::Chair
                        | Kind::Sofa
                        | Kind::Bed
                );
                assert!(!is_marked || !marks.is_empty(), "{kind:?}");
            }
        }
    }

    #[test]
    fn a_plan_under_the_drawing_is_not_on_it() {
        let style = Board::default().style;
        let mut drawing = Drawing::default();
        let text = Shape::Text {
            text: "wall".into(),
            a: pt(0.0, 0.0),
            b: pt(500.0, 100.0),
            turn: 0.0,
        };
        drawing.add(style, text);
        drawing.add(
            style,
            Shape::Measure {
                a: pt(0.0, 0.0),
                b: pt(900.0, 0.0),
            },
        );
        let map = Minimap::default().look(&drawing, &Played::default(), true, sight(), 0.0);
        // Only the floor.
        assert_eq!(map.lines.len(), 1);
    }

    #[test]
    fn while_it_plays_who_sits_is_there_and_who_came_is_not() {
        let room = start::scene().versions.remove(0);
        let kind = |o: &Object| o.shape.model().map(Model::kind);
        let mut objects = room.objects().iter();
        let sitter = objects.find(|o| kind(o) == Some(Kind::Sitting)).unwrap();
        let mut now = room.clone();
        now.set_shape(sitter.id, sitter.shape.emptied().unwrap());
        let person = Shape::Figure {
            lines: vec![vec![pt(0.0, 0.0), pt(100.0, -1800.0)]],
        };
        now.add_guest(ObjectId(u64::MAX - 100), sitter.style, person);
        let look = |now: &Drawing, sitters| {
            let played = Played {
                room: Some(&room),
                walker: None,
                sitters,
            };
            Minimap::default().look(now, &played, false, sight(), 0.0)
        };
        let before = look(&room, vec![]);
        assert_eq!(look(&now, vec![sitter.id]), before);
        // Without them there's only their chair.
        assert_ne!(look(&now, vec![]), before);
    }
}
