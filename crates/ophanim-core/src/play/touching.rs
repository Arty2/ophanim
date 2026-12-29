//! What the mouse does to things that play: a click uses them as someone would, and what's
//! loose or can be pushed goes along with a drag.

use super::*;
use crate::body::Horn;
use crate::mesh::View;

/// How far a press may move and still be a click, millimetres.
const CLICKS: f64 = 30.0;
/// How quickly what's dragged comes along, a second, how fast at most, metres a second, and
/// the part of the difference in speed that's made up for in one step.
const COMES: f64 = 14.0;
const FASTEST: f64 = 9.0;
const PULLS: f64 = 0.35;
/// How long a plant that was touched moves for, seconds, and how much, of the most.
const STIRS: f64 = 1.6;
/// How much of that if the mouse only goes over it.
const BRUSHED: f64 = 0.6;

/// Something the mouse has hold of.
#[derive(Debug, Clone, Copy)]
pub(super) struct Grab {
    id: ObjectId,
    /// What moves with it, if anything does.
    body: Option<RigidBodyHandle>,
    /// Where on it, as its body sees it.
    on: Vector,
    from: Pt,
    to: Pt,
    is_dragged: bool,
}

impl Play {
    /// Takes hold of something at a place, millimetres.
    pub fn grab(&mut self, id: ObjectId, at: Pt) {
        self.drop_it();
        let mover = self.movers.iter().find(|m| m.id == id);
        let body = mover.map(|m| m.body).filter(|b| !self.is_held(*b));
        let there = body.and_then(|b| self.world.bodies.get(b));
        let on = there.map_or(Vector::ZERO, |b| {
            b.position().inverse_transform_point(to_metres(at))
        });
        self.grab = Some(Grab {
            id,
            body,
            on,
            from: at,
            to: at,
            is_dragged: false,
        });
    }

    /// What the mouse has hold of.
    pub fn holds(&self) -> Option<ObjectId> {
        self.grab.map(|g| g.id)
    }

    /// The mouse goes to `at` with what it has hold of.
    pub fn drag(&mut self, at: Pt) {
        let Some(mut grab) = self.grab else { return };
        grab.to = at;
        if !grab.is_dragged && at.dist(grab.from) > CLICKS {
            grab.is_dragged = true;
            self.set_off(grab.id);
            self.loosen(&grab);
        }
        self.grab = Some(grab);
    }

    /// The mouse went from `from` to `to` on a `view` it isn't played on: what's dragged also
    /// comes nearer or goes farther, as it does while drawing.
    pub fn drag_deep(&mut self, view: View, from: Pt, to: Pt) {
        let own = self.view();
        let Some(grab) = self.grab.filter(|g| g.is_dragged && g.body.is_some()) else {
            return;
        };
        if own == view || !own.is_level() {
            return;
        }
        let Some(Shape::Model(model)) = self.before.get(grab.id).map(|o| &o.shape) else {
            return;
        };
        let level = view.see(model.at()).1;
        let near = |p: Pt| own.see(view.unsee(p, level)).1;
        let by = near(to) - near(from);
        if by != 0.0 {
            let there = model.stands()[2] + by;
            let moved = model.clone().put_near(there);
            self.before.set_shape(grab.id, Shape::Model(moved));
        }
    }

    /// Lets go. What was only clicked is used.
    pub fn drop_it(&mut self) {
        let Some(grab) = self.grab.take() else { return };
        if !grab.is_dragged {
            self.click(grab.id);
        } else if self.is_furniture(grab.id)
            && let Some(body) = grab.body.and_then(|b| self.world.bodies.get_mut(b))
        {
            body.set_body_type(RigidBodyType::Fixed, true);
        }
    }

    /// Whether the mouse holds it.
    pub(super) fn is_dragged(&self, body: RigidBodyHandle) -> bool {
        self.grab
            .is_some_and(|g| g.is_dragged && g.body == Some(body))
    }

    /// What someone could push over the floor, and nobody does now.
    fn is_furniture(&self, id: ObjectId) -> bool {
        let Some(mover) = self.movers.iter().find(|m| m.id == id) else {
            return false;
        };
        let mut people = self.figures.iter().flatten();
        let is_taken = people.any(|f| f.has(mover.body));
        let model = self.before.get(id).and_then(|o| o.shape.model());
        mover.motion == Motion::Fixed && !is_taken && model.is_some_and(|m| m.is_pushed().is_some())
    }

    /// Has what stood still move from now on.
    fn loosen(&mut self, grab: &Grab) {
        let is_furniture = self.is_furniture(grab.id);
        let Some(handle) = grab.body else { return };
        if self.is_animal(handle) {
            // It's picked up, and lands on its feet.
            self.let_touch(handle, true);
        }
        let is_animal = self.is_animal(handle);
        if let Some(body) = self.world.bodies.get_mut(handle) {
            if is_animal {
                body.set_body_type(RigidBodyType::Dynamic, true);
            } else if is_furniture {
                body.set_body_type(RigidBodyType::KinematicPositionBased, true);
            }
        }
    }

    /// Has what's held come along, for one step.
    pub(super) fn drag_on(&mut self, gravity: f64) {
        let Some(grab) = self.grab.filter(|g| g.is_dragged) else {
            return;
        };
        let is_furniture = self.is_furniture(grab.id);
        let Some(body) = grab.body.and_then(|b| self.world.bodies.get_mut(b)) else {
            return;
        };
        let there = body.position().transform_point(grab.on);
        let off = to_metres(grab.to) - there;
        let most = real(FASTEST);
        if is_furniture {
            // Over the floor only.
            let by = (off.x * real(COMES / STEPS)).clamp(-most / 60.0, most / 60.0);
            let by = if self.is_plan {
                (off * real(COMES / STEPS)).clamp_length_max(most / 60.0)
            } else {
                Vector::new(by, 0.0)
            };
            let to = body.translation() + by;
            body.set_next_kinematic_translation(to);
        } else if body.is_dynamic() {
            let wanted = (off * real(COMES)).clamp_length_max(most);
            let more = (wanted - body.velocity_at_point(there)) * real(PULLS);
            let holds = Vector::new(0.0, real(gravity / STEPS));
            body.apply_impulse_at_point((more + holds) * body.mass(), there, true);
        }
    }

    /// Whether a click or a drag does something with it.
    pub fn is_useful(&self, id: ObjectId) -> bool {
        if self.is_someone(id) {
            return true;
        }
        let mover = self.movers.iter().find(|m| m.id == id);
        if let Some(mover) = mover.filter(|m| m.motion != Motion::Fixed) {
            let body = self.world.bodies.get(mover.body);
            return !self.is_held(mover.body) && body.is_some_and(|b| b.is_dynamic());
        }
        let role = self.before.get(id).filter(|o| !o.traits.locked);
        let role = role.and_then(|o| o.traits.role).map(|r| r.what);
        let is_used = matches!(
            role,
            Some(Use::Open | Use::Lift | Use::Blow | Use::Drive | Use::Ride | Use::Stroke)
        );
        is_used || self.is_furniture(id)
    }

    /// Uses something as someone beside it would.
    fn click(&mut self, id: ObjectId) {
        self.set_off(id);
        if let Some(i) = self
            .figures
            .iter()
            .position(|f| f.as_ref().is_some_and(|f| f.seen_as == id))
        {
            if let Some(figure) = &mut self.figures[i] {
                figure.looks.wave();
            }
            return;
        }
        let role = self.before.get(id).and_then(|o| o.traits.role);
        let is_still = self
            .movers
            .iter()
            .find(|m| m.id == id)
            .is_none_or(|m| m.motion == Motion::Fixed);
        match role.map(|r| r.what).filter(|_| is_still) {
            Some(Use::Open) => self.open(id),
            Some(Use::Lift) => self.send(id),
            Some(Use::Blow) => self.turn_on(id),
            Some(Use::Drive) => self.calls = (self.calls.0 + 1, Call::Horn(Horn::Car)),
            Some(Use::Ride) => self.calls = (self.calls.0 + 1, Call::Horn(Horn::Bicycle)),
            Some(Use::Stroke) => {
                if let Some(animal) = self.animals.iter_mut().find(|a| a.id == id) {
                    animal.is_stroked();
                    let call = animal.say();
                    self.calls = (self.calls.0 + 1, call);
                }
            }
            _ => self.stir(id),
        }
    }

    /// Has the leaves of something move for a while.
    pub fn stir(&mut self, id: ObjectId) {
        self.stirred.retain(|(other, _)| *other != id);
        self.stirred.push((id, STIRS));
    }

    /// The mouse goes over something: its leaves move a little.
    pub fn brush(&mut self, id: ObjectId) {
        let was = self.stirred(id);
        if was < BRUSHED {
            self.stirred.retain(|(other, _)| *other != id);
            self.stirred.push((id, STIRS * BRUSHED));
        }
    }

    /// How much the leaves of something move since the mouse touched them, from 0 to 1.
    pub fn stirred(&self, id: ObjectId) -> f64 {
        let left = self.stirred.iter().find(|(other, _)| *other == id);
        left.map_or(0.0, |(_, left)| left / STIRS)
    }

    pub(super) fn calm(&mut self) {
        for (_, left) in &mut self.stirred {
            *left -= 1.0 / STEPS;
        }
        self.stirred.retain(|(_, left)| *left > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scene;
    use super::*;

    fn run(play: &mut Play, seconds: f64) {
        for _ in 0..(seconds * STEPS) as u32 {
            play.step([Controls::default(); PLAYERS], &Forces::default());
        }
    }

    fn middle(play: &Play, id: ObjectId) -> Pt {
        play.posed().get(id).unwrap().shape.bounds().center()
    }

    #[test]
    fn a_click_uses_what_is_there() {
        let things = [("fan", 0.0), ("monitor", 3000.0), ("cat", 6000.0)];
        let (mut play, ids) = scene(&things, None);
        let was = play.posed().get(ids[1]).unwrap().shape.bounds();
        let is_on = |play: &Play| play.fans.iter().any(Fan::is_on);
        assert!(is_on(&play));
        for id in &ids {
            play.grab(*id, middle(&play, *id));
            play.drop_it();
        }
        assert!(!is_on(&play));
        assert_eq!(play.call().0, 1);
        run(&mut play, 5.0);
        let now = play.posed().get(ids[1]).unwrap().shape.bounds();
        assert!((now.min.y - was.min.y).abs() > 100.0, "{was:?} {now:?}");
    }

    #[test]
    fn a_ball_is_picked_up_and_thrown_and_a_sofa_only_slides() {
        let (mut play, ids) = scene(&[("ball", 0.0), ("sofa", 3000.0)], None);
        let at = middle(&play, ids[0]);
        play.grab(ids[0], at);
        play.drag(at - pt(0.0, 1000.0));
        run(&mut play, 1.0);
        let up = middle(&play, ids[0]);
        assert!((up.y - at.y + 1000.0).abs() < 60.0, "{at:?} {up:?}");
        play.drop_it();
        run(&mut play, 2.0);
        assert!((middle(&play, ids[0]).y - at.y).abs() < 60.0);

        let at = middle(&play, ids[1]);
        play.grab(ids[1], at);
        play.drag(at + pt(800.0, -900.0));
        run(&mut play, 1.5);
        play.drop_it();
        let to = middle(&play, ids[1]);
        assert!((to.x - at.x - 800.0).abs() < 30.0, "{at:?} {to:?}");
        assert!((to.y - at.y).abs() < 1.0);
    }

    #[test]
    fn a_cat_that_is_picked_up_lands_and_walks_on() {
        let (mut play, ids) = scene(&[("cat", 0.0)], None);
        let at = middle(&play, ids[0]);
        play.grab(ids[0], at);
        play.drag(at - pt(0.0, 900.0));
        run(&mut play, 1.0);
        assert!(middle(&play, ids[0]).y < at.y - 500.0);
        // Held still for long, it's still held.
        run(&mut play, 2.0);
        assert!(play.is_dragged(play.animals[0].body));
        play.drop_it();
        run(&mut play, 4.0);
        let now = middle(&play, ids[0]);
        assert!((now.y - at.y).abs() < 60.0, "{at:?} {now:?}");
        let body = play.animals[0].body;
        assert!(!play.world.bodies.get(body).unwrap().is_dynamic());
    }

    #[test]
    fn only_what_a_click_or_a_drag_does_something_with_is_useful() {
        let things = [
            ("door", 0.0),
            ("fan", 3000.0),
            ("cat", 6000.0),
            ("person", 9000.0),
            ("tree", 12000.0),
        ];
        let (play, ids) = scene(&things, None);
        let useful = [0, 1, 2, 3, 4].map(|i: usize| play.is_useful(ids[i]));
        assert_eq!(useful, [true, true, true, true, false]);
    }
}
