//! A small round map of the room from the other side.
//!
//! It's from above while the drawing is seen from the front, and from the front while it's seen from above. It has the outlines of all
//! that stands there, as far as the map goes.

use std::collections::HashMap;

use crate::drawing::{Drawing, Object, ObjectId, Shape};
use crate::geom::{Bounds, Pt, pt};
use crate::mesh::View;
use crate::model::{Kind, Model};
use crate::outline::is_in;

/// How fast it glides, a second, and how near is there, millimetres.
const GLIDES: f64 = 8.0;
const THERE: f64 = 1.0;
/// How far the map goes at least, millimetres, so that there's always one.
const LEAST: f64 = 1.0;
/// The shortest stroke that's worth drawing, of the way from the middle to the edge.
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
    /// The middle of what's there, up or down, and how far that goes from it.
    heights: Option<[f64; 2]>,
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
    /// How far it goes from there.
    pub reach: f64,
    /// The lines of all that's there, cut off where the map ends.
    pub lines: Vec<Vec<Pt>>,
    /// It still glides to the middle of what's there.
    pub is_moving: bool,
}

impl Minimap {
    /// Of what's drawn `now`, seen from above if it `is_plan`, and from the front on the map
    /// then. `sight` is the part of the drawing in the window, and `dt` how long ago it was
    /// looked at last, seconds.
    ///
    /// What's there is in its middle, which glides as things come into sight and leave it.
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
            self.heights = None;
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
        // The floor's own line, seen from the front, is always there.
        let floor = is_plan.then(|| Bounds::of(pt(sight.min.x, 0.0), pt(sight.max.x, 0.0)));
        let in_sight = all
            .iter()
            .filter_map(|line| Bounds::around(line.iter().copied()))
            .filter(|b| b.max.x >= sight.min.x && b.min.x <= sight.max.x)
            .chain(floor)
            .reduce(Bounds::union);
        let to = in_sight.map_or([0.0; 2], |b| [b.center().y, b.height() / 2.0]);
        let was = self.heights.unwrap_or(to);
        let part = 1.0 - (-dt.max(0.0) * GLIDES).exp();
        let is_there = |i: usize| (to[i] - was[i]).abs() < THERE;
        let is_moving = !(is_there(0) && is_there(1));
        let [middle, high] = if is_moving {
            [0, 1].map(|i| was[i] + (to[i] - was[i]) * part)
        } else {
            to
        };
        self.heights = Some([middle, high]);
        // As wide as what's in sight, also where that's highest, unless that's very high.
        let wide = sight.width() / 2.0;
        let mut map = Map {
            middle: pt(sight.center().x, middle),
            reach: wide.hypot(high.min(wide)).max(LEAST),
            lines: Vec::new(),
            is_moving,
        };
        if is_plan {
            let end = pt(map.reach, 0.0);
            let floor = pt(map.middle.x, 0.0);
            map.draw(&[floor - end, floor + end]);
        }
        all.iter().for_each(|line| map.draw(line));
        map
    }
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
        Shape::Measure { .. } | Shape::Text { .. } => false,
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
    fn draw(&mut self, line: &[Pt]) {
        let least = self.reach * FINEST;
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
        let long = along.x * along.x + along.y * along.y;
        let much = from.x * along.x + from.y * along.y;
        let off = from.x * from.x + from.y * from.y - self.reach * self.reach;
        if long <= 0.0 {
            return None;
        }
        let root = (much * much - long * off).max(0.0).sqrt();
        let [first, last] = [-much - root, -much + root].map(|t| (t / long).clamp(0.0, 1.0));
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
        // From the wall on, all of what's in sight, in the middle.
        let seen = bounds(&map);
        assert!(seen.min.y > -100.0 && seen.max.y > 1500.0);
        assert!((seen.center().y - map.middle.y).abs() < 1.0);
        assert!(map.middle.dist(pt(0.0, seen.max.y)) < map.reach + 1.0);
        assert_eq!(minimap.known.len(), drawing.objects().len());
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
            assert!(p.y == 0.0 && (map.middle.dist(*p) - map.reach).abs() < 1.0);
        }
        // Panned away, it glides to the floor, and gets there.
        let away = Bounds::of(pt(90_000.0, -500.0), pt(95_600.0, 2500.0));
        let mut look = || minimap.look(&above, &Played::default(), true, away, 0.05);
        let first = look();
        assert!(first.is_moving && first.middle.y < 0.0 && first.middle.y > map.middle.y);
        let last = (0..200).map(|_| look()).last().unwrap();
        assert!(!last.is_moving && last.middle.y == 0.0);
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
                assert!(p.dist(map.middle) < map.reach + 1.0, "{p:?}");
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
