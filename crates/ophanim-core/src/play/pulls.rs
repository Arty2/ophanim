//! Gravity and friction on what falls and slides, to be shown.

use super::*;

/// Slower than this it's at rest, metres a second.
const RESTS: f32 = 0.04;
/// How strongly the floor holds what's pushed over it, seen from above, of what's shown most.
const HELD: f64 = 0.5;

/// Which force it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pulls {
    Gravity,
    Friction,
}

/// A force on a thing that moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pull {
    pub what: Pulls,
    /// Where it takes hold, millimetres.
    pub at: Pt,
    /// Which way, of 1.
    pub way: Pt,
    /// How strong: gravity of the usual, friction of what presses the thing down.
    pub much: f64,
}

impl Play {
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
                    what: Pulls::Gravity,
                    at: middle,
                    way: pt(0.0, 1.0),
                    much: much.min(1.0),
                });
            }
            if self.is_plan {
                let back = to_mm(-speed);
                pulls.push(Pull {
                    what: Pulls::Friction,
                    at: middle,
                    way: back * (1.0 / back.len()),
                    much: HELD,
                });
                continue;
            }
            pulls.extend(self.rubs(body.colliders(), speed));
        }
        pulls
    }

    /// Where something that goes so fast is held back the most by what it touches.
    fn rubs(&self, colliders: &[ColliderHandle], speed: Vector) -> Option<Pull> {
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
}
