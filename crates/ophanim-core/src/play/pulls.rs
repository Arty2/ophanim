//! Gravity and friction on what falls and slides, and what moves everything else that has a
//! motion, to be shown.

use super::*;
use crate::mesh::View;

/// Slower than this it's at rest, metres a second.
const RESTS: f32 = 0.04;
/// How strongly the floor holds what's pushed over it, seen from above, of what's shown most.
const HELD: f64 = 0.5;

/// Which force it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pulls {
    Gravity,
    Friction,
    /// What makes a thing swing, turn, slide, levitate or spring.
    Motion,
}

/// A force on a thing that moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pull {
    pub id: ObjectId,
    pub what: Pulls,
    /// Where it takes hold, millimetres.
    pub at: Pt,
    /// Which way, of 1.
    pub way: Pt,
    /// How strong: gravity of the usual, friction of what presses the thing down.
    pub much: f64,
}

impl Play {
    /// The forces as they're seen from there, in perspective too.
    pub fn pulls_from(&self, view: View, eye: Option<Eye>) -> Vec<Pull> {
        /// Far enough to tell a way by, millimetres.
        const FAR: f64 = 100.0;
        let mut pulls = self.pulls();
        pulls.extend(self.motions());
        let eye = eye.and_then(|eye| eye.recedes(view));
        if view == self.view() && eye.is_none() {
            return pulls;
        }
        for pull in &mut pulls {
            let near = self.near_now(pull.id).unwrap_or_default();
            let see = |p| {
                let (p, near) = self.seen_at(view, p, near);
                eye.map_or(p, |eye| eye.sees(p, near))
            };
            let (at, to) = (see(pull.at), see(pull.at + pull.way * FAR));
            // One that goes to or from who looks is shorter, and at last isn't seen.
            (pull.at, pull.way) = (at, (to - at) * (1.0 / FAR));
        }
        pulls.retain(|pull| pull.way.len() > 0.1);
        pulls
    }

    /// What makes things move that don't only fall, where it takes hold of them.
    fn motions(&self) -> Vec<Pull> {
        /// Weaker than this it's none, of the usual gravity.
        const LEAST: f64 = 0.03;
        let gravity = f64::from(-self.world.gravity.y) / GRAVITY;
        let time = self.steps as f64 / STEPS;
        let mut pulls = Vec::new();
        for mover in &self.movers {
            let Some(body) = self.world.bodies.get(mover.body) else {
                continue;
            };
            let middle = to_mm(body.center_of_mass());
            // From what it turns about, which moves with what that's on.
            let out = |home: Pt| {
                let at = body
                    .position()
                    .transform_point(to_metres(home - mover.home));
                let out = middle - to_mm(at);
                (out.len() > UNMOVED).then(|| (out * (1.0 / out.len()), out.len()))
            };
            let force = match mover.motion {
                // The part of its weight that brings it back.
                Motion::Hinge(home) => out(home).map(|(out, _)| {
                    let across = pt(-out.y, out.x);
                    (middle, across * (across.y * gravity))
                }),
                Motion::Motor(home) => {
                    let half = f64::from(mover.size.max_element()) * 500.0;
                    // As far out as it goes, also if it turns about its middle.
                    let (out, far) = out(home).unwrap_or_else(|| {
                        let out = body.position().rotation * Vector::X;
                        (to_mm(out) * 1e-3, 0.0)
                    });
                    let to_right = -f64::from(MOTOR.signum() as f32);
                    let way = pt(-out.y, out.x) * to_right;
                    Some((middle + out * (half - far / 2.0).max(0.0), way))
                }
                // Back to the middle of its way, and the stronger the farther it's from there.
                Motion::Slider => {
                    let part = -(time / SLIDES * std::f64::consts::TAU).sin();
                    let is_wide = mover.size.x >= mover.size.y;
                    let way = if is_wide {
                        pt(part, 0.0)
                    } else {
                        pt(0.0, -part)
                    };
                    Some((middle, way))
                }
                Motion::Propeller if mover.rises => {
                    let up = to_mm(body.position().rotation * Vector::Y) * 1e-3;
                    Some((middle, up))
                }
                Motion::Propeller => Some((middle, pt(0.0, -gravity))),
                _ => None,
            };
            pulls.extend(force.map(|(at, by)| (mover.id, at, by)));
        }
        for link in &self.links {
            let Some(o) = self.before.get(link.id) else {
                continue;
            };
            let [a, b] = self.ends_now(link);
            let long = link.ends[0].dist(link.ends[1]);
            let off = (a.dist(b) - long) / 1000.0;
            let much = if o.traits.motion == Motion::Spring {
                // As strong as what a crate of half a metre weighs is all of it.
                off * STIFFNESS / (25.0 * GRAVITY)
            } else if off > -0.01 {
                1.0
            } else {
                0.0
            };
            let along = (b - a) * (1.0 / a.dist(b).max(UNMOVED));
            for (i, (at, along)) in [(a, along), (b, along * -1.0)].into_iter().enumerate() {
                let is_loose = link.on[i].and_then(|(body, _)| self.world.bodies.get(body));
                if is_loose.is_some_and(|b| b.is_dynamic()) {
                    pulls.push((link.id, at, along * much));
                }
            }
        }
        let shown = pulls.into_iter().filter_map(|(id, at, by)| {
            let much = by.len();
            (much > LEAST).then(|| Pull {
                id,
                what: Pulls::Motion,
                at,
                way: by * (1.0 / much),
                much: much.min(1.0),
            })
        });
        shown.collect()
    }

    /// Gravity and friction, on the loose things that fall or slide now.
    pub fn pulls(&self) -> Vec<Pull> {
        let mut pulls = Vec::new();
        let gravity = f64::from(-self.world.gravity.y) / GRAVITY;
        for mover in self.movers.iter().filter(|m| m.motion == Motion::Loose) {
            let Some(body) = self.world.bodies.get(mover.body) else {
                continue;
            };
            let speed = body.linvel();
            if !body.is_dynamic() || body.is_sleeping() || speed.length() < RESTS {
                continue;
            }
            let middle = to_mm(body.center_of_mass());
            let much = gravity * f64::from(body.gravity_scale());
            if much > 0.0 {
                pulls.push(Pull {
                    id: mover.id,
                    what: Pulls::Gravity,
                    at: middle,
                    way: pt(0.0, 1.0),
                    much: much.min(1.0),
                });
            }
            if self.is_plan {
                let back = to_mm(-speed);
                pulls.push(Pull {
                    id: mover.id,
                    what: Pulls::Friction,
                    at: middle,
                    way: back * (1.0 / back.len()),
                    much: HELD,
                });
                continue;
            }
            pulls.extend(self.rubs(mover.id, body.colliders(), speed));
        }
        pulls
    }

    /// Where something that goes so fast is held back the most by what it touches.
    fn rubs(&self, id: ObjectId, colliders: &[ColliderHandle], speed: Vector) -> Option<Pull> {
        let phase = &self.world.narrow_phase;
        let pairs = colliders.iter().flat_map(|c| phase.contact_pairs_with(*c));
        let touches = pairs.flat_map(|pair| {
            let first = self.world.colliders.get(pair.collider1);
            let place = first.map(|c| *c.position());
            pair.manifolds()
                .iter()
                .filter_map(move |m| Some((place?, m)))
        });
        let rubs = touches.filter_map(|(place, m)| {
            let (mut pressed, mut held) = (0.0, 0.0);
            for p in &m.points {
                pressed += p.data.impulse;
                held += p.data.tangent_impulse[0].abs();
            }
            if pressed <= 0.0 {
                return None;
            }
            let place = m.subshape_pos1().map_or(place, |sub| place * sub);
            let sum = m
                .points
                .iter()
                .fold(Vector::ZERO, |sum, p| sum + p.local_p1);
            let middle = place * (sum / m.points.len() as f32);
            let along = Vector::new(-m.data.normal.y, m.data.normal.x);
            let goes = along.dot(speed);
            // What only falls onto it doesn't slide.
            (goes.abs() >= RESTS).then(|| Pull {
                id,
                what: Pulls::Friction,
                at: to_mm(middle),
                way: to_mm(along * -goes.signum()) * 0.001,
                much: f64::from(held / pressed).min(1.0),
            })
        });
        rubs.max_by(|a, b| a.much.total_cmp(&b.much))
            .filter(|r| r.much > 0.01)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scene;
    use super::*;

    const NONE: [Controls; PLAYERS] = [Controls {
        across: 0.0,
        along: 0.0,
        run: false,
        jump: false,
        crouch: false,
        act: false,
    }; PLAYERS];

    fn run(play: &mut Play, steps: u32, forces: &Forces) {
        for _ in 0..steps {
            play.step(NONE, forces);
        }
    }

    #[test]
    fn what_falls_is_pulled_what_slides_is_held_and_what_rests_is_neither() {
        let (mut play, ids) = scene(&[("box", 0.0)], None);
        let usual = Forces::default();
        run(&mut play, 120, &usual);
        assert_eq!(play.pulls(), []);
        let body = play.movers.iter().find(|m| m.id == ids[0]).unwrap().body;
        let to = |play: &mut Play, up: f32, across: f32| {
            let body = &mut play.world.bodies[body];
            let at = body.translation();
            body.set_translation(at + Vector::new(0.0, up), true);
            body.set_linvel(Vector::new(across, 0.0), true);
        };
        // In the air there's only gravity, down.
        to(&mut play, 1.0, 0.0);
        run(&mut play, 10, &usual);
        let pulls = play.pulls();
        assert_eq!(pulls.len(), 1, "{pulls:?}");
        assert_eq!(
            (pulls[0].what, pulls[0].way),
            (Pulls::Gravity, pt(0.0, 1.0))
        );
        // Over the floor, to the right: held back to the left, where it touches.
        run(&mut play, 240, &usual);
        to(&mut play, 0.0, 2.0);
        run(&mut play, 4, &usual);
        let pulls = play.pulls();
        let held = pulls.iter().find(|p| p.what == Pulls::Friction).unwrap();
        assert!(held.way.x < -0.99 && held.at.y.abs() < 20.0, "{held:?}");
        assert!(held.much > 0.1);
        // Without gravity nothing pulls.
        to(&mut play, 1.0, 1.0);
        let none = Forces {
            gravity: 0.0,
            ..usual
        };
        run(&mut play, 4, &none);
        assert_eq!(play.pulls(), []);
    }

    #[test]
    fn what_moves_a_thing_is_shown_from_every_side() {
        let of = |motion: Motion| {
            let (shape, traits) = super::super::tests::drawn_box(0.0);
            let shape = shape.map(|p| p + pt(0.0, -1000.0));
            let mut drawing = Drawing::default();
            drawing.add_with(
                super::super::tests::STYLE,
                shape,
                Traits { motion, ..traits },
            );
            Play::new(&drawing, false, None)
        };
        let one = |play: &Play, view| play.pulls_from(view, None).into_iter().next();
        let mut floats = of(Motion::Propeller);
        run(&mut floats, 5, &Forces::default());
        for view in [View::Front, View::Left, View::Back, View::Right] {
            let up = one(&floats, view).unwrap();
            assert_eq!(up.what, Pulls::Motion);
            assert!(up.way.dist(pt(0.0, -1.0)) < 1e-6, "{view:?} {up:?}");
        }
        // From above it goes to who looks.
        assert_eq!(one(&floats, View::Above), None);
        // Hung at its left, it swings down; from behind too.
        let mut swings = of(Motion::Hinge(pt(-400.0, -1300.0)));
        run(&mut swings, 3, &Forces::default());
        for view in [View::Front, View::Back] {
            assert!(one(&swings, view).unwrap().way.y > 0.5);
        }
        let mut slides = of(Motion::Slider);
        run(&mut slides, 60, &Forces::default());
        let [front, back] = [View::Front, View::Back].map(|v| one(&slides, v).unwrap().way.x);
        assert!(front < -0.9 && back > 0.9, "{front} {back}");
        let mut turns = of(Motion::Motor(pt(0.0, -1000.0)));
        run(&mut turns, 3, &Forces::default());
        assert!(one(&turns, View::Front).is_some());
    }
}
