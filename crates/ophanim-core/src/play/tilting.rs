//! What stands on something that swings, as a seesaw: it presses down there by its weight and
//! goes up and down with it.

use rapier2d::prelude::Ray;

use super::*;

/// How far feet may be from a board to be on it, metres.
const ON_IT: f32 = 0.14;
/// How near to a board's top something was drawn that stands on it, millimetres.
const NEAR_IT: f64 = 30.0;

/// The upper side of something's bounds that swings and is broad enough to stand on.
fn board(o: &Object) -> Option<Bounds> {
    let b = o.shape.bounds();
    let swings = matches!(o.traits.motion, Motion::Hinge(_)) && !o.traits.locked;
    (swings && b.width() > 2.0 * b.height()).then_some(b)
}

/// What only stands there, but on something that swings, as plants and furniture: it's loose
/// while it plays.
pub(super) fn on_boards(drawing: &Drawing) -> Vec<ObjectId> {
    let boards: Vec<Bounds> = drawing.objects().iter().filter_map(|o| board(o)).collect();
    let stands = |o: &&Arc<Object>| {
        let is_someone = o.shape.person().is_some()
            || o.shape
                .model()
                .is_some_and(|m| matches!(m.kind(), Kind::Child | Kind::Sitting));
        let is_animal = o.traits.role.is_some_and(|r| r.what == Use::Stroke);
        let still = o.traits.motion == Motion::Fixed && !o.traits.locked;
        still && !is_someone && !is_animal && o.shape.model().is_some()
    };
    let is_on = |o: &&Arc<Object>| {
        let b = o.shape.bounds();
        let middle = b.center().x;
        boards.iter().any(|on| {
            (b.max.y - on.min.y).abs() < NEAR_IT && middle > on.min.x && middle < on.max.x
        })
    };
    let all = drawing.objects().iter();
    all.filter(stands).filter(is_on).map(|o| o.id).collect()
}

impl Play {
    /// The board under a place, and how high its upper side is there.
    pub(super) fn board_at(&self, feet: Vector) -> Option<(RigidBodyHandle, f32)> {
        let from = feet + Vector::new(0.0, ON_IT);
        let ray = Ray::new(from, -Vector::Y);
        let boards = self.movers.iter().filter(|m| {
            let is_broad = m.size.x > 2.0 * m.size.y;
            matches!(m.motion, Motion::Hinge(_)) && is_broad
        });
        boards
            .filter_map(|m| {
                let body = self.world.bodies.get(m.body)?;
                let far = body.colliders().iter().find_map(|c| {
                    let c = self.world.colliders.get(*c)?;
                    c.shape().cast_ray(c.position(), &ray, 2.0 * ON_IT, true)
                })?;
                Some((m.body, from.y - far))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Presses on a board at a place with the weight of so many kilograms, for one step.
    pub(super) fn press(&mut self, board: RigidBodyHandle, at: Vector, mass: f32, gravity: f64) {
        if let Some(body) = self.world.bodies.get_mut(board) {
            let down = Vector::new(0.0, -mass * real(gravity / STEPS));
            body.apply_impulse_at_point(down, at, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::STYLE;
    use super::*;
    use crate::catalog::THINGS;

    /// How far the right end of the seesaw is above the left one after a while, with `what` so
    /// far right of its middle, millimetres.
    fn tilts(what: &str, x: f64) -> f64 {
        let mut drawing = Drawing::default();
        let of = |word: &str| THINGS.iter().find(|t| t.words.contains(&word)).unwrap();
        let mut seesaw = None;
        for (shape, traits) in of("seesaw").placed(Pt::default(), None) {
            seesaw = Some((drawing.add_with(STYLE, shape, traits), traits));
        }
        let (
            seesaw,
            Traits {
                motion: Motion::Hinge(at),
                ..
            },
        ) = seesaw.unwrap()
        else {
            panic!("no board");
        };
        let top = drawing.get(seesaw).unwrap().shape.bounds().min.y;
        for (shape, traits) in of(what).placed(pt(at.x + x, top), None) {
            drawing.add_with(STYLE, shape, traits);
        }
        let mut play = Play::new(&drawing, false, None);
        for _ in 0..90 {
            play.step([Controls::default(); PLAYERS], &Forces::default());
        }
        let shape = play.posed().get(seesaw).unwrap().shape.clone();
        let Shape::Rect { turn, .. } = shape else {
            panic!("no board");
        };
        let turn = (turn + 90.0).rem_euclid(180.0) - 90.0;
        -turn.to_radians().sin() * 3000.0
    }

    #[test]
    fn what_is_on_a_seesaw_tips_it() {
        for what in ["cat", "dog", "monstera", "stool", "person", "ball"] {
            let right = tilts(what, 1000.0);
            assert!(right < -100.0, "{what}: {right}");
            let left = tilts(what, -1000.0);
            assert!(left > 100.0, "{what}: {left}");
        }
    }
}
