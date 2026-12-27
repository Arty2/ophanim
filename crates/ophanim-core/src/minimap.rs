//! A small round map of the room from above, whatever the drawing is seen from: the outlines
//! of all that stands there, as far as the map goes.

use std::collections::HashMap;

use crate::drawing::{Drawing, Object, ObjectId, Shape};
use crate::geom::{Bounds, Pt, pt};
use crate::model::{Kind, Model};
use crate::outline::is_in;

/// Where the wall is when that's what is looked at: so far up from the middle, of the way to
/// the edge.
const WALL: f64 = 0.6;
/// How far the map goes at least, millimetres, so that there's always one.
const LEAST: f64 = 1.0;
/// The shortest stroke that's worth drawing, of the way from the middle to the edge.
const FINEST: f64 = 0.01;
/// The most parts one stroke of a thing is looked at in, however large it is.
const MOST_PARTS: f64 = 60.0;

/// The lines of what stands on the wall as they are from above, kept from one frame to the
/// next, as working them out takes a while.
#[derive(Debug, Default)]
pub struct Minimap {
    known: HashMap<ObjectId, (Model, Vec<Vec<Pt>>)>,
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
    /// The wall, when that's what is looked at: a click then only goes along it.
    pub wall: Option<[Pt; 2]>,
}

impl Minimap {
    /// Of what's drawn `now`. `sight` is the part of the drawing in the window.
    pub fn look(&mut self, now: &Drawing, played: &Played, is_plan: bool, sight: Bounds) -> Map {
        let at = sight.center();
        let reach = if is_plan {
            // All of the window's part is on it, also its corners.
            sight.width().hypot(sight.height()) / 2.0
        } else {
            // The wall on the map is as long as what's in sight of it.
            sight.width() / 2.0 / (1.0 - WALL * WALL).sqrt()
        };
        let reach = reach.max(LEAST);
        let mut map = Map {
            middle: pt(at.x, if is_plan { at.y } else { reach * WALL }),
            reach,
            lines: Vec::new(),
            wall: None,
        };
        if !is_plan {
            map.wall = map.cut([pt(at.x - reach, 0.0), pt(at.x + reach, 0.0)]);
        }
        let mut known = HashMap::new();
        for o in now.objects().iter().filter(|o| is_there(o)) {
            let model = if is_plan {
                o.shape.model().cloned()
            } else {
                let was = match played.room {
                    // Whoever came later is no part of the room.
                    Some(room) => match room.get(o.id) {
                        Some(was) if played.walker != Some(o.id) => was,
                        _ => continue,
                    },
                    None => o,
                };
                standing(o, was, &played.sitters)
            };
            let Some(model) = model else {
                if is_plan {
                    let lines = o.shape.lines();
                    lines.iter().for_each(|l| map.draw(l, Pt::default()));
                } else {
                    // Flat on the wall, it's a line along it.
                    let b = o.shape.bounds();
                    map.draw(&[pt(b.min.x, 0.0), pt(b.max.x, 0.0)], Pt::default());
                }
                continue;
            };
            let foot = pt(model.foot().x, model.from_wall());
            // As it is wherever it stands and however far it's lifted or tumbled over.
            let model = model.at_rest();
            let lines = match self.known.remove(&o.id) {
                Some((same, lines)) if same == model => lines,
                _ => around(&model),
            };
            for line in &lines {
                map.draw(line, foot);
            }
            known.insert(o.id, (model, lines));
        }
        self.known = known;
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
            let by = o.shape.bounds().center().x - was.shape.bounds().center().x;
            Some(before.map(|p| p + pt(by, 0.0)))
        }
    }
}

impl Map {
    /// What a click on the map brings to the middle of the window, where `now` is: `at` is
    /// from the map's middle, of the way to its edge. On the wall it only goes aside: the
    /// floor stays where it is.
    pub fn goes_to(&self, at: Pt, now: Pt) -> Pt {
        let to = self.middle + at * self.reach;
        if self.wall.is_some() {
            pt(to.x, now.y)
        } else {
            to
        }
    }

    fn draw(&mut self, line: &[Pt], from: Pt) {
        let least = self.reach * FINEST;
        let mut points = line.iter().map(|p| *p + from);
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
    use crate::mesh::View;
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
        let map = minimap.look(&drawing, &Played::default(), false, sight());
        // From the wall on, and all of what's in sight.
        assert!(bounds(&map).min.y > -100.0 && bounds(&map).max.y > 1500.0);
        // The wall is as long as what's in sight of it.
        let [left, right] = map.wall.unwrap();
        assert!(left.dist(pt(0.0, 0.0)) < 1.0 && right.dist(pt(5600.0, 0.0)) < 1.0);
        assert_eq!(minimap.known.len(), drawing.objects().len());
        // The same again, from what's kept.
        assert_eq!(
            map,
            minimap.look(&drawing, &Played::default(), false, sight())
        );
    }

    #[test]
    fn it_is_the_same_room_from_above() {
        let mut drawing = start::scene().versions.remove(0);
        let mut minimap = Minimap::default();
        let wall = minimap.look(&drawing, &Played::default(), false, sight());
        drawing.aim(View::Above);
        let above = Bounds::of(pt(0.0, -500.0), pt(5600.0, 2500.0));
        let floor = minimap.look(&drawing, &Played::default(), true, above);
        let (a, b) = (bounds(&wall), bounds(&floor));
        assert!(a.min.dist(b.min) < 1.0 && a.max.dist(b.max) < 1.0);
        assert_eq!(floor.wall, None);
        // It goes to the window's corners and no farther, however near one looks.
        assert!((floor.middle.dist(above.min) - floor.reach).abs() < 1e-6);
        let close = Bounds::of(pt(1000.0, 200.0), pt(1300.0, 600.0));
        let map = minimap.look(&drawing, &Played::default(), true, close);
        assert_eq!((map.middle, map.reach), (close.center(), 250.0));
    }

    #[test]
    fn a_click_goes_there() {
        let drawing = start::scene().versions.remove(0);
        let look = |is_plan| {
            let mut minimap = Minimap::default();
            minimap.look(&drawing, &Played::default(), is_plan, sight())
        };
        let now = sight().center();
        for is_plan in [true, false] {
            let map = look(is_plan);
            // A thing's place on the map, clicked.
            let ball = pt(4000.0, 900.0);
            let at = (ball - map.middle) * (1.0 / map.reach);
            let to = map.goes_to(at, now);
            let wanted = if is_plan { ball } else { pt(4000.0, now.y) };
            assert!(to.dist(wanted) < 1e-6, "{to:?}");
        }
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
            let map = Minimap::default().look(&drawing, &Played::default(), is_plan, near);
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
                let model = model.at_rest();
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
        let map = Minimap::default().look(&drawing, &Played::default(), true, sight());
        assert!(map.lines.is_empty());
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
            Minimap::default().look(now, &played, false, sight())
        };
        let before = look(&room, vec![]);
        assert_eq!(look(&now, vec![sitter.id]), before);
        // Without them there's only their chair.
        assert_ne!(look(&now, vec![]), before);
    }
}
