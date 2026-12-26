//! A small round map of the room from above, whatever the drawing is seen from: the outlines
//! of all that stands there, as far as the map goes.

use std::collections::HashMap;

use crate::drawing::{Drawing, Object, ObjectId, Shape};
use crate::geom::{Bounds, Pt, pt};
use crate::model::{Kind, Model};

/// How much farther the map goes than what's in sight, and how far it goes at least,
/// millimetres: zoomed in, it still shows what's around.
const FARTHER: f64 = 1.25;
const LEAST: f64 = 2500.0;
/// Where the wall is when that's what is looked at: so far up from the middle, of the way to
/// the edge.
const WALL: f64 = 0.6;
/// The shortest stroke that's worth drawing, of the way from the middle to the edge.
const FINEST: f64 = 0.01;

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
    pub lines: Vec<[Pt; 2]>,
    /// The edges of what's in sight; the wall, when that's what is looked at.
    pub sight: Vec<[Pt; 2]>,
}

impl Minimap {
    /// Of what's drawn `now`. `sight` is the part of the drawing in the window.
    pub fn look(&mut self, now: &Drawing, played: &Played, is_plan: bool, sight: Bounds) -> Map {
        let at = sight.center();
        let seen = if is_plan {
            sight.width().hypot(sight.height())
        } else {
            sight.width()
        };
        let reach = (seen / 2.0 * FARTHER).max(LEAST);
        let mut map = Map {
            middle: pt(at.x, if is_plan { at.y } else { reach * WALL }),
            reach,
            lines: Vec::new(),
            sight: Vec::new(),
        };
        let mut known = HashMap::new();
        for o in now.objects().iter().filter(|o| is_there(o)) {
            if is_plan {
                for line in o.shape.lines() {
                    map.draw(&line, Pt::default());
                }
                continue;
            }
            let was = match played.room {
                // Whoever came later is no part of the room.
                Some(room) => match room.get(o.id) {
                    Some(was) if played.walker != Some(o.id) => was,
                    _ => continue,
                },
                None => o,
            };
            let Some(model) = standing(o, was, &played.sitters) else {
                // Flat on the wall, it's a line along it.
                let b = o.shape.bounds();
                map.draw(&[pt(b.min.x, 0.0), pt(b.max.x, 0.0)], Pt::default());
                continue;
            };
            let foot = pt(model.foot().x, model.from_wall());
            // As it is wherever it stands and however far it's lifted or tumbled over.
            let model = model.at_rest();
            let lines = match self.known.remove(&o.id) {
                Some((same, lines)) if same == model => lines,
                _ => Shape::Model(model.clone()).lines(),
            };
            for line in &lines {
                map.draw(line, foot);
            }
            known.insert(o.id, (model, lines));
        }
        self.known = known;
        map.look_at(is_plan, sight);
        map
    }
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
    fn draw(&mut self, line: &[Pt], from: Pt) {
        let least = self.reach * FINEST;
        let mut points = line.iter().map(|p| *p + from);
        let Some(mut a) = points.next() else {
            return;
        };
        let last = line.len().saturating_sub(2);
        for (i, b) in points.enumerate() {
            if i == last || a.dist(b) >= least {
                self.lines.extend(self.cut([a, b]));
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
        (first < last).then(|| [a.lerp(b, first), a.lerp(b, last)])
    }

    fn look_at(&mut self, is_plan: bool, sight: Bounds) {
        let sides = if is_plan {
            let [a, b, c, d] = sight.corners();
            vec![[a, b], [b, c], [c, d], [d, a]]
        } else {
            vec![[pt(sight.min.x, 0.0), pt(sight.max.x, 0.0)]]
        };
        self.sight = sides.into_iter().filter_map(|s| self.cut(s)).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;
    use crate::mesh::View;
    use crate::start;

    fn sight() -> Bounds {
        Bounds::of(pt(0.0, -2400.0), pt(3840.0, 0.0))
    }

    fn around(map: &Map) -> Bounds {
        Bounds::around(map.lines.iter().flatten().copied()).unwrap()
    }

    #[test]
    fn the_wall_shows_the_room_from_above() {
        let drawing = start::scene().versions.remove(0);
        let mut minimap = Minimap::default();
        let map = minimap.look(&drawing, &Played::default(), false, sight());
        // From the wall on, and all of what's in sight.
        assert!(around(&map).min.y > -100.0 && around(&map).max.y > 1500.0);
        assert_eq!(map.sight, [[pt(0.0, 0.0), pt(3840.0, 0.0)]]);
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
        let above = Bounds::of(pt(0.0, -500.0), pt(3840.0, 2500.0));
        let floor = minimap.look(&drawing, &Played::default(), true, above);
        let (a, b) = (around(&wall), around(&floor));
        assert!(a.min.dist(b.min) < 1.0 && a.max.dist(b.max) < 1.0);
        assert_eq!(floor.sight.len(), 4);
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
            let near = Bounds::of(pt(900.0, 0.0), pt(900.0, 0.0));
            let map = Minimap::default().look(&drawing, &Played::default(), is_plan, near);
            assert!(!map.lines.is_empty() && map.reach == LEAST);
            for p in map.lines.iter().flatten() {
                assert!(p.dist(map.middle) < map.reach + 1.0, "{p:?}");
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
        assert!(look(&now, vec![]).lines.len() < before.lines.len());
    }
}
