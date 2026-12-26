//! A small map of the room from above, in squares, whatever the drawing is seen from.

use crate::drawing::{Drawing, Object, Shape};
use crate::geom::{Bounds, Pt, pt};
use crate::mesh::View;
use crate::view::grid_step;

/// The map's squares, across and down.
pub const COLUMNS: usize = 18;
pub const ROWS: usize = 10;
/// How many squares what's in sight takes at most, across and down: the rest is around it.
const SIGHT: [f64; 2] = [10.0, 6.0];
/// How many rows are behind the wall, when that's what is looked at.
const BEHIND: f64 = 1.0;
/// How finely it's looked where something stands, in a square, and the most looks each way.
const LOOKS: f64 = 4.0;
const MOST_LOOKS: f64 = 80.0;

/// The map around what's in sight.
#[derive(Debug, Clone, PartialEq)]
pub struct Minimap {
    /// How long a side of a square is, millimetres.
    pub step: f64,
    /// The top left corner of the first square, from above.
    pub corner: Pt,
    /// Where something stands, row by row.
    pub is_full: [[bool; COLUMNS]; ROWS],
    /// Where people are.
    pub people: Vec<Pt>,
    /// What's in sight, from above.
    pub sight: Bounds,
}

impl Minimap {
    /// Of what's drawn `now`, and was in `room` before it is played. `sight` is the part of
    /// the drawing in the window.
    pub fn new(now: &Drawing, room: Option<&Drawing>, is_plan: bool, sight: Bounds) -> Self {
        let mut step = grid_step(SIGHT[0] / sight.width().max(1.0), 1.0);
        if is_plan {
            step = step.max(grid_step(SIGHT[1] / sight.height().max(1.0), 1.0));
        }
        let middle = sight.center();
        let left = (middle.x / step - COLUMNS as f64 / 2.0).round() * step;
        let (top, sight) = if is_plan {
            let top = (middle.y / step - ROWS as f64 / 2.0).round() * step;
            (top, sight)
        } else {
            // From the wall on, all of the room is in sight.
            let deep = (ROWS as f64 - BEHIND) * step;
            let seen = Bounds::of(pt(sight.min.x, 0.0), pt(sight.max.x, deep));
            (-BEHIND * step, seen)
        };
        let mut map = Self {
            step,
            corner: pt(left, top),
            is_full: [[false; COLUMNS]; ROWS],
            people: Vec::new(),
            sight,
        };
        for o in now.objects() {
            let was = room.and_then(|room| room.get(o.id));
            let foot = foot(o, was, is_plan);
            let is_someone = [Some(o.as_ref()), was]
                .into_iter()
                .flatten()
                .any(is_someone);
            if is_someone {
                map.people.push(foot[0].lerp(foot[2], 0.5));
            } else {
                map.fill(foot);
            }
        }
        map
    }

    /// The square `p` is in, by row and column.
    fn square(&self, p: Pt) -> Option<(usize, usize)> {
        let v = (p - self.corner) * (1.0 / self.step);
        let is_in = (0.0..COLUMNS as f64).contains(&v.x) && (0.0..ROWS as f64).contains(&v.y);
        is_in.then_some((v.y as usize, v.x as usize))
    }

    /// Fills every square that this four-sided foot is in.
    fn fill(&mut self, foot: [Pt; 4]) {
        let looks = |a: Pt, b: Pt| {
            (a.dist(b) / self.step * LOOKS)
                .ceil()
                .clamp(1.0, MOST_LOOKS)
        };
        let (across, down) = (looks(foot[0], foot[1]), looks(foot[0], foot[3]));
        // Not the very edge: what only touches a square isn't in it.
        let part = |i: usize, of: f64| (i as f64 + 0.5) / of;
        for (i, k) in (0..across as usize).flat_map(|i| (0..down as usize).map(move |k| (i, k))) {
            let (u, v) = (part(i, across), part(k, down));
            let p = foot[0].lerp(foot[1], u).lerp(foot[3].lerp(foot[2], u), v);
            if let Some((row, column)) = self.square(p) {
                self.is_full[row][column] = true;
            }
        }
    }
}

fn is_someone(o: &Object) -> bool {
    match o.shape.model() {
        Some(model) => model.kind().is_someone(),
        None => o.shape.person().is_some(),
    }
}

/// Where something stands, from above. What's flat on the wall is a line along it, and what
/// has another shape while it plays stays as far from the wall as it `was`.
fn foot(o: &Object, was: Option<&Object>, is_plan: bool) -> [Pt; 4] {
    if let Shape::Model(model) = &o.shape {
        return model.clone().aimed(View::Above).corners();
    }
    let b = o.shape.bounds();
    if is_plan {
        return b.corners();
    }
    let deep = was
        .and_then(|o| o.shape.model())
        .map_or(0.0, |m| m.from_wall());
    [b.min.x, b.max.x, b.max.x, b.min.x].map(|x| pt(x, deep))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::start;

    fn full(map: &Minimap) -> usize {
        map.is_full.iter().flatten().filter(|f| **f).count()
    }

    #[test]
    fn the_wall_shows_the_room_from_above() {
        let drawing = &start::scene().versions[0];
        let sight = Bounds::of(pt(0.0, -2400.0), pt(3840.0, 0.0));
        let map = Minimap::new(drawing, None, false, sight);
        assert_eq!(map.step, 500.0);
        assert_eq!(map.people.len(), 2);
        assert!(map.people.iter().all(|p| (p.y - 1500.0).abs() < 1.0));
        // Behind the wall there's nothing.
        assert!(map.is_full[0].iter().all(|f| !f));
        assert!(map.is_full[1].iter().any(|f| *f));
        // All of what's in sight is on it.
        assert!(map.square(pt(1.0, 1.0)).is_some() && map.square(pt(3839.0, 4000.0)).is_some());
        assert_eq!(map.sight.min, pt(0.0, 0.0));
    }

    #[test]
    fn it_is_the_same_room_from_above() {
        let mut drawing = start::scene().versions.remove(0);
        let sight = Bounds::of(pt(0.0, -2400.0), pt(3840.0, 0.0));
        let wall = Minimap::new(&drawing, None, false, sight);
        drawing.aim(View::Above);
        let sight = Bounds::of(pt(0.0, 0.0), pt(3840.0, 2400.0));
        let floor = Minimap::new(&drawing, None, true, sight);
        assert_eq!((wall.step, full(&wall)), (floor.step, full(&floor)));
        assert_eq!(wall.people, floor.people);
    }

    #[test]
    fn what_is_huge_or_far_away_takes_no_longer() {
        let mut drawing = Drawing::default();
        let style = crate::board::Board::default().style;
        let far = pt(1e8, 1e8);
        drawing.add(
            style,
            Shape::Rect {
                a: far * -1.0,
                b: far,
                turn: 0.0,
            },
        );
        let sight = Bounds::of(pt(0.0, 0.0), pt(0.0, 0.0));
        let map = Minimap::new(&drawing, None, true, sight);
        assert!(map.step.is_finite() && map.people.is_empty());
    }
}
