//! The round map: a second camera in the same room, which goes along with whoever is played or
//! what's selected.
//!
//! It draws the outlines of all that stands there and the few lines that say what a thing is,
//! each behind what's nearer.

use std::collections::HashMap;

use crate::drawing::{Drawing, Object, ObjectId, Shape};
use crate::geom::{Bounds, Pt, pt};
use crate::mesh::View;
use crate::model::{Kind, Model};
use crate::outline::is_in;
use crate::scene::{self, Covered, Seen};

/// How far the map goes from its middle, millimetres of the room.
pub const REACH: f64 = 3000.0;
/// How fast it glides, a second, and how near is there, of how far the map goes.
const GLIDES: f64 = 8.0;
const THERE: f64 = 1e-3;
/// Beside the room there's this much of nothing at its edge, of how far the map goes.
const ROOM: f64 = 0.12;
/// The shortest stroke that's worth drawing, of the way from the middle to the edge.
const FINEST: f64 = 0.01;
/// The most parts one stroke of a thing is looked at in, however large it is.
const MOST_PARTS: f64 = 60.0;
/// How far from a thing a click still is on it, of how far the map goes.
const BESIDE: f64 = 0.03;

/// A thing's lines and what it hides, from its foot.
type Outline = (Vec<Vec<Pt>>, Vec<Vec<Pt>>);

/// The lines of what's in the room as they are from there, kept from one frame to the next, as
/// working them out takes a while.
#[derive(Debug, Default)]
pub struct Minimap {
    known: HashMap<ObjectId, (Model, Outline)>,
    /// All that's there, as it was looked at last, from the farthest to the nearest.
    was: Vec<(ObjectId, Model)>,
    /// The lines of each.
    lines: Vec<(ObjectId, Vec<Vec<Pt>>)>,
    /// From where: a model counts as the same one from any side.
    from: Option<View>,
    /// Its middle, and what's around all that's there.
    middle: Option<Pt>,
    around: Option<Bounds>,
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
    /// Who's on or at something, and what: they're where that is.
    pub on: Vec<(ObjectId, ObjectId)>,
}

/// What the map looks at.
#[derive(Debug, Clone, Copy, Default)]
pub struct Towards<'a> {
    /// The point in the room it goes along with, or else it stays in the room's middle.
    pub after: Option<[f64; 3]>,
    /// Where it was dragged to, in place of that.
    pub held: Option<Pt>,
    /// What's selected.
    pub chosen: &'a [ObjectId],
}

/// The map as it is now, in millimetres of the room.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    pub middle: Pt,
    /// The lines of all that's there, cut off where the map ends.
    pub lines: Vec<Vec<Pt>>,
    /// Those of what's selected.
    pub chosen: Vec<Vec<Pt>>,
    /// It still glides to what it goes along with.
    pub is_moving: bool,
}

impl Minimap {
    /// Of what's drawn `now`, seen from `view`. It goes along with what's
    /// asked for, and never leaves the room. `dt` is how long ago it was
    /// looked at last, seconds; `None` has it be there at once.
    pub fn look(
        &mut self,
        now: &Drawing,
        played: &Played,
        view: View,
        towards: Towards,
        dt: Option<f64>,
    ) -> Map {
        if self.from.replace(view) != Some(view) {
            *self = Self {
                from: Some(view),
                ..Self::default()
            };
        }
        let mut all: Vec<(ObjectId, Model)> = Vec::new();
        let mut walls: Vec<(ObjectId, Vec<Vec<Pt>>)> = Vec::new();
        for o in now.objects().iter().filter(|o| is_there(o)) {
            let was = match played.room {
                // Whoever came later is no part of the room.
                Some(room) => match room.get(o.id) {
                    Some(was) if played.walker != Some(o.id) => was,
                    _ => continue,
                },
                None => o,
            };
            if let Some(mut model) = standing(o, was, &played.sitters) {
                let on = played.on.iter().find(|(who, _)| *who == o.id);
                let on = on.and_then(|(_, what)| now.get(*what)?.shape.model());
                if let Some(on) = on.filter(|_| model.view().is_level()) {
                    model = model.put_from_wall(on.from_wall());
                }
                all.push((o.id, model.aimed(view)));
            } else if now.view().is_drawn_on() {
                // Flat on the wall, or on the floor, it's a line along it.
                let b = o.shape.bounds();
                let line = [b.min.x, b.max.x].map(|x| view.see([x, 0.0, 0.0]).0);
                walls.push((o.id, vec![line.to_vec()]));
            }
        }
        all.sort_by(|a, b| {
            a.1.nearness()
                .total_cmp(&b.1.nearness())
                .then(a.0.0.cmp(&b.0.0))
        });
        if self.was != all {
            self.lines = self.outlines(&all);
            self.was = all;
        }
        let there = self.lines.iter().chain(&walls);
        let there = there.flat_map(|(_, lines)| lines).flatten().copied();
        let around = Bounds::around(there);
        if played.room.is_none() || self.around.is_none() {
            // Things that fly about while it's played don't make the room larger.
            self.around = around;
        }
        let to = towards.after.map(|spot| view.see(spot).0);
        let to = self
            .around
            .map_or(Pt::default(), |room| match towards.held {
                // As far as the room goes.
                Some(p) => pt(
                    p.x.clamp(room.min.x, room.max.x),
                    p.y.clamp(room.min.y, room.max.y),
                ),
                None => within(room, to, pt(REACH, REACH)),
            });
        let was = self.middle.unwrap_or(to);
        // Dragged, it's there at once.
        let dt = dt.filter(|_| towards.held.is_none());
        let is_moving = dt.is_some() && was.dist(to) > THERE * REACH;
        let part = 1.0 - (-dt.unwrap_or_default().max(0.0) * GLIDES).exp();
        let middle = if is_moving { was.lerp(to, part) } else { to };
        self.middle = Some(middle);
        let mut map = Map {
            middle,
            lines: Vec::new(),
            chosen: Vec::new(),
            is_moving,
        };
        let (chosen, others): (Vec<_>, Vec<_>) = self
            .lines
            .iter()
            .chain(&walls)
            .partition(|(id, _)| towards.chosen.contains(id));
        for line in chosen.into_iter().flat_map(|(_, lines)| lines) {
            map.draw(line);
        }
        map.chosen = std::mem::take(&mut map.lines);
        for line in others.into_iter().flat_map(|(_, lines)| lines) {
            map.draw(line);
        }
        map
    }

    /// The lines that are seen of these, from the farthest to the nearest.
    fn outlines(&mut self, all: &[(ObjectId, Model)]) -> Vec<(ObjectId, Vec<Vec<Pt>>)> {
        let mut known = HashMap::new();
        for (id, model) in all {
            // As it is wherever it stands.
            let model = model.at_rest();
            let outline = match self.known.remove(id) {
                Some((same, outline)) if same == model => outline,
                _ => around(&model),
            };
            known.insert(*id, (model, outline));
        }
        self.known = known;
        let placed: Vec<_> = all
            .iter()
            .filter_map(|(id, model)| {
                let (lines, pieces) = &self.known.get(id)?.1;
                let foot = model.foot();
                let to = |all: &Vec<Vec<Pt>>| -> Vec<Vec<Pt>> {
                    let move_all = |l: &Vec<Pt>| l.iter().map(|p| *p + foot).collect();
                    all.iter().map(move_all).collect()
                };
                let shape = Shape::Figure { lines: to(lines) };
                Some((*id, shape, to(pieces)))
            })
            .collect();
        let seen: Vec<_> = placed
            .iter()
            .map(|(id, shape, pieces)| Seen {
                id: *id,
                shape,
                pieces: pieces.clone(),
                is_ghost: false,
                is_painted: false,
            })
            .collect();
        let mut covered = scene::cover(&seen);
        let shown = placed.iter().map(|(id, shape, _)| {
            let shown = covered.remove(id).map(|c: Covered| c.shown);
            (*id, shown.as_ref().unwrap_or(shape).lines())
        });
        shown.collect()
    }

    /// The nearest thing at `p` on the map, or just beside it.
    pub fn hit(&self, p: Pt) -> Option<ObjectId> {
        let find = |slack: f64| {
            let is_at = |(id, model): &&(ObjectId, Model)| {
                let Some((_, (lines, pieces))) = self.known.get(id) else {
                    return false;
                };
                let p = p - model.foot();
                pieces.iter().any(|piece| is_in(piece, p))
                    || lines
                        .iter()
                        .any(|l| crate::geom::polyline_distance(p, l) < slack)
            };
            self.was.iter().rev().find(is_at).map(|(id, _)| *id)
        };
        find(0.0).or_else(|| find(BESIDE * REACH))
    }
}

/// Where the middle of a view that goes so far is to be to go along with `to`, so that the room
/// fills it: a room that's smaller stays in the middle.
pub fn within(room: Bounds, to: Option<Pt>, reach: Pt) -> Pt {
    let (center, to) = (room.center(), to.unwrap_or(room.center()));
    let go = |to: f64, min: f64, max: f64, center: f64, reach: f64| {
        let [least, most] = [min + reach * (1.0 - ROOM), max - reach * (1.0 - ROOM)];
        if least < most {
            to.clamp(least, most)
        } else {
            center
        }
    };
    pt(
        go(to.x, room.min.x, room.max.x, center.x, reach.x),
        go(to.y, room.min.y, room.max.y, center.y, reach.y),
    )
}

/// A thing's outline: of the lines that are seen, what has the floor on one side. Most of those
/// inside it are too fine for a map; the few that say what it is are drawn with it.
fn around(model: &Model) -> Outline {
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
    let pieces = pieces.into_iter().map(|(_, piece)| piece).collect();
    if model.view() != View::Above {
        return (kept, pieces);
    }
    kept.extend(model.marks().into_iter().map(|line| {
        let foot = model.foot();
        line.into_iter().map(|p| foot + p).collect()
    }));
    (kept, pieces)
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
            // Seen level they only go aside.
            let down = if before.view().is_level() { 0.0 } else { by.y };
            Some(before.map(|p| p + pt(by.x, down)))
        }
    }
}

impl Map {
    /// Whether there's a place for this on it.
    pub fn has(&self, p: Pt) -> bool {
        p.dist(self.middle) <= REACH
    }

    fn draw(&mut self, line: &[Pt]) {
        let least = REACH * FINEST;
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
        let long = along.dot(along);
        if long == 0.0 {
            return None;
        }
        // Where the whole line is at the edge, going in and out.
        let near = -from.dot(along) / long;
        let off = (from + along * near).len();
        let half = ((REACH * REACH - off * off).max(0.0) / long).sqrt();
        let (first, last) = ((near - half).max(0.0), (near + half).min(1.0));
        let to = if last < 1.0 { a.lerp(b, last) } else { b };
        (first < last).then(|| [a.lerp(b, first), to])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;
    use crate::start;

    fn room() -> Drawing {
        start::scene().versions.remove(0)
    }

    fn at(after: Option<[f64; 3]>) -> Towards<'static> {
        Towards {
            after,
            ..Towards::default()
        }
    }

    fn look(drawing: &Drawing, view: View, after: Option<[f64; 3]>) -> Map {
        Minimap::default().look(drawing, &Played::default(), view, at(after), None)
    }

    fn is_near(a: Pt, b: Pt) -> bool {
        a.dist(b) < 1.0
    }

    #[test]
    fn it_can_be_dragged_and_tells_what_is_selected() {
        let drawing = room();
        let o = drawing.objects().iter().find(|o| o.shape.model().is_some());
        let chosen = [o.unwrap().id];
        let far = pt(1e6, 0.0);
        let towards = Towards {
            held: Some(far),
            chosen: &chosen,
            ..Towards::default()
        };
        let mut minimap = Minimap::default();
        let played = Played::default();
        let all = minimap.look(&drawing, &played, View::Above, at(None), None);
        assert!(all.chosen.is_empty());
        let map = minimap.look(&drawing, &played, View::Above, towards, Some(0.01));
        // Never out of the room.
        assert!(map.middle.x < 1e5 && map.middle.x >= all.middle.x && !map.is_moving);
        let towards = Towards {
            held: None,
            ..towards
        };
        let map = minimap.look(&drawing, &played, View::Above, towards, None);
        assert!(!map.chosen.is_empty() && !map.lines.is_empty());
        assert!(map.lines.len() < all.lines.len());
    }

    #[test]
    fn it_shows_the_room_from_every_side_and_ends_where_it_ends() {
        let mut drawing = room();
        let style = Board::default().style;
        let far = 1e8;
        for x in [-far, far] {
            let line = Shape::Line {
                a: pt(-x, 0.0),
                b: pt(x, 0.0),
            };
            drawing.add(style, line);
        }
        for side in View::ALL {
            drawing.aim(side);
            for view in View::ALL {
                let map = look(&drawing, view, Some([2000.0, 700.0, 0.0]));
                assert!(map.lines.len() > 10, "{side:?} {view:?}");
                for p in map.lines.iter().flatten() {
                    assert!(p.dist(map.middle) < REACH + 1.0, "{view:?} {p:?}");
                }
            }
        }
    }

    #[test]
    fn it_goes_along_with_something_up_to_the_end_of_the_room() {
        let mut drawing = Drawing::default();
        let style = Board::default().style;
        let mut add = |x: f64| {
            let table = Model::new(Kind::Table, View::Front, pt(x, 0.0), 0);
            drawing.add(style, Shape::Model(table.put_from_wall(800.0)))
        };
        let ids = [add(0.0), add(6000.0), add(12_000.0)];
        let mut minimap = Minimap::default();
        let mut at = |x: f64, dt| {
            let after = Some([x, 800.0, 0.0]);
            minimap.look(&drawing, &Played::default(), View::Above, at(after), dt)
        };
        assert!(is_near(at(6000.0, None).middle, pt(6000.0, 800.0)));
        let gliding = at(7000.0, Some(0.05));
        assert!(gliding.is_moving && gliding.middle.x > 6000.0 && gliding.middle.x < 7000.0);
        for _ in 0..200 {
            at(7000.0, Some(0.05));
        }
        let there = at(7000.0, Some(0.05));
        assert!(!there.is_moving && is_near(there.middle, pt(7000.0, 800.0)));
        // At the end of the room it stops, with a little of nothing beside it.
        let end = at(12_000.0, None).middle.x;
        assert!((10_000.0..11_000.0).contains(&end), "{end}");
        // What's clicked there is found, and nothing beside it.
        assert_eq!(minimap.hit(pt(12_000.0, 800.0)), Some(ids[2]));
        assert_eq!(minimap.hit(pt(9000.0, 800.0)), None);
        // With nothing to follow it's in the middle of the room.
        let map = look(&drawing, View::Above, None);
        assert!((map.middle.x - 6000.0).abs() < 5.0);
    }

    #[test]
    fn what_is_nearer_hides_what_is_behind_it() {
        let style = Board::default().style;
        let there = |kind, near: f64| {
            let model = Model::new(kind, View::Front, pt(0.0, 0.0), 0);
            Shape::Model(model.put_from_wall(near))
        };
        let mut one = Drawing::default();
        one.add(style, there(Kind::Wall, 2000.0));
        let mut two = Drawing::default();
        let behind = two.add(style, there(Kind::Person, 300.0));
        let front = two.add(style, there(Kind::Wall, 2000.0));
        let long = |d: &Drawing, view| -> f64 {
            let lines = look(d, view, None).lines;
            let parts = lines.iter().flat_map(|l| l.windows(2));
            parts.map(|w| w[0].dist(w[1])).sum()
        };
        let more = |view| long(&two, view) - long(&one, view);
        assert!(more(View::Front) < more(View::Left) * 0.25);
        for (view, nearest) in [(View::Front, front), (View::Back, behind)] {
            let mut minimap = Minimap::default();
            minimap.look(&two, &Played::default(), view, Towards::default(), None);
            assert_eq!(minimap.hit(pt(0.0, -1100.0)), Some(nearest));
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
        assert_eq!(look(&drawing, View::Above, None).lines.len(), 0);
    }

    #[test]
    fn while_it_plays_who_sits_is_there_and_who_came_is_not() {
        let room = room();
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
                sitters,
                ..Played::default()
            };
            Minimap::default().look(now, &played, View::Above, at(None), None)
        };
        let before = look(&room, vec![]);
        assert_eq!(look(&now, vec![sitter.id]), before);
        // Without them there's only their chair.
        assert_ne!(look(&now, vec![]), before);
    }
}
