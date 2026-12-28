//! Fans that are turned on: they turn from side to side, and blow at what's before them.

use super::*;

/// How long a fan takes to be at its full speed, and to stop, seconds.
const STARTS: f64 = 1.6;
/// How fast its blades go, degrees a second: faster, they'd seem to stand still.
const TURNS: f64 = 620.0;
/// How far it turns to each side, degrees, and how long there and back takes, seconds.
const SWINGS: f64 = 62.0;
const SWING: f64 = 9.0;
/// How far it blows, metres.
const REACH: f64 = 3.6;
/// Its air is a cone: how wide from its middle at the blades, metres, how much wider with each
/// metre, and how much at most where it's seen from its front.
const BLADES: f64 = 0.17;
const WIDENS: f64 = 0.3;
const WIDEST: f64 = 1.2;
/// How quickly it's weaker away from the cone's middle.
const FADES: f64 = 1.6;
/// It can't be told which way it blows, seen from closer to its front than this.
const FRONT: f64 = 0.05;
/// Where the middle of its blades is, of its height.
const MIDDLE: f64 = 0.836;
/// How it pushes what floats, and what's small, metres a second each second, and how large
/// that is at most, metres.
const FLOATING: f64 = 4.0;
const SMALL: f64 = 0.2;
const SMALLEST: f32 = 0.45;

#[derive(Debug)]
pub(super) struct Fan {
    pub(super) id: ObjectId,
    /// The middle of its blades, millimetres, and where that was before it was pushed.
    at: Pt,
    home: Pt,
    /// How it was turned, degrees.
    yaw: f64,
    /// Seen from above, it blows over the floor.
    is_plan: bool,
    is_on: bool,
    /// Of its full speed.
    speed: f64,
    blades: f64,
    /// Where it is between its two sides, as a part of there and back.
    swing: f64,
}

impl Fan {
    #[cfg(test)]
    pub(super) fn is_on(&self) -> bool {
        self.is_on
    }

    /// How far it has turned aside, degrees.
    fn aside(&self) -> f64 {
        SWINGS * (self.swing * std::f64::consts::TAU).sin()
    }

    /// Its air at `p`, of 1.
    fn at(&self, p: Pt) -> Pt {
        let (sin, cos) = (self.yaw + self.aside()).to_radians().sin_cos();
        // From the front, what goes toward the eye isn't seen: the cone is wider and shorter.
        let (way, side) = if self.is_plan {
            (pt(-sin, cos), 1.0)
        } else {
            (pt(-sin.signum(), 0.0), sin.abs())
        };
        let off = (p - self.at) * 0.001;
        let along = off.x * way.x + off.y * way.y;
        let aside = off.y * way.x - off.x * way.y;
        if along <= 0.0 || side < FRONT {
            return Pt::default();
        }
        let wide = BLADES + along * (WIDENS / side).min(WIDEST);
        let part = aside / wide;
        let near = (1.0 - along / (REACH * side)).max(0.0);
        let much = self.speed * side * near * (-FADES * part * part).exp();
        // It spreads, as the cone does.
        let lean = part * (wide - BLADES) / along;
        let much = much / 1.0_f64.hypot(lean);
        pt(way.x - way.y * lean, way.y + way.x * lean) * much
    }

    pub(super) fn seen(&self, shape: &Shape) -> Option<Shape> {
        let model: Model = shape.model()?.clone();
        Some(Shape::Model(
            model.spun(self.aside()).with_blades(self.blades),
        ))
    }
}

/// The air of all fans at a place, of 1.
pub(super) fn blown_at(fans: &[Fan], p: Pt) -> Pt {
    fans.iter().fold(Pt::default(), |sum, f| sum + f.at(p))
}

/// How something is pushed that's blown at so strongly, metres a second each second.
pub(super) fn push(mover: &Mover, blown: Pt) -> Vector {
    let much = match mover.motion {
        Motion::Propeller => FLOATING,
        Motion::Loose if mover.size.max_element() <= SMALLEST => SMALL,
        _ => 0.0,
    };
    Vector::new(real(much * blown.x), real(-much * blown.y))
}

impl Play {
    /// Turns a fan on, or off again.
    pub(super) fn turn_on(&mut self, id: ObjectId) {
        if let Some(fan) = self.fans.iter_mut().find(|f| f.id == id) {
            fan.is_on = !fan.is_on;
            return;
        }
        let shape = self.before.get(id).map(|o| &o.shape);
        if let Some((shape, model)) = shape.and_then(|s| Some((s, s.model()?))) {
            let at = if self.is_plan {
                shape.bounds().center()
            } else {
                model.foot() - pt(0.0, model.size()[2] * MIDDLE)
            };
            // It turns to the nearest plant first.
            let plants = self.before.objects().iter();
            let plants = plants.filter(|o| crate::grown::Leaves::of(o).is_some());
            let off = plants.map(|o| o.shape.bounds().center().x - at.x);
            let off = off.min_by(|a, b| a.abs().total_cmp(&b.abs()));
            let is_right = off.is_some_and(|off| off > 0.0 && off < REACH * 1000.0);
            self.fans.push(Fan {
                id,
                at,
                home: at,
                yaw: model.yaw(),
                is_plan: self.is_plan,
                is_on: true,
                speed: 0.0,
                blades: 0.0,
                swing: if is_right { 0.5 } else { 0.0 },
            });
        }
    }

    /// Lets the fans go on, for one step.
    pub(super) fn blow_on(&mut self) {
        let dt = 1.0 / STEPS;
        let places: Vec<Pt> = self
            .fans
            .iter()
            .map(|f| self.gone_to(f.id, f.home))
            .collect();
        for (fan, at) in self.fans.iter_mut().zip(places) {
            fan.at = at;
            let by = if fan.is_on { dt } else { -dt };
            fan.speed = (fan.speed + by / STARTS).clamp(0.0, 1.0);
            fan.blades = (fan.blades + TURNS * fan.speed * dt).rem_euclid(360.0);
            fan.swing = (fan.swing + fan.speed * dt / SWING).rem_euclid(1.0);
        }
    }

    /// How strongly the fans blow at something that large, of 1: to the left if less than 0.
    pub fn wind_at(&self, b: Bounds) -> f64 {
        let x = b.center().x;
        let fans = self.fans.iter();
        fans.map(|f| f.at(pt(x, f.at.y.max(b.min.y).min(b.max.y))).x)
            .sum()
    }

    /// The air of the fans at a place, of 1.
    pub fn air(&self, p: Pt) -> Pt {
        blown_at(&self.fans, p)
    }

    /// Whether any fan blows.
    pub fn has_fans(&self) -> bool {
        self.fans.iter().any(|f| f.speed > 0.0)
    }

    /// Whether it's a fan that was turned on.
    pub fn is_fan(&self, id: ObjectId) -> bool {
        self.fans.iter().any(|f| f.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scene;
    use super::*;

    const NONE: Controls = Controls {
        across: 0.0,
        along: 0.0,
        run: false,
        jump: false,
        crouch: false,
        act: false,
    };
    const ACT: Controls = Controls { act: true, ..NONE };

    fn run(play: &mut Play, seconds: f64, first: Controls) {
        for _ in 0..(seconds * STEPS) as u32 {
            play.step([first, NONE], &Forces::default());
        }
    }

    fn bounds(play: &Play, id: ObjectId) -> Bounds {
        play.posed().get(id).unwrap().shape.bounds()
    }

    fn fan(is_plan: bool, yaw: f64) -> Fan {
        Fan {
            id: ObjectId(1),
            at: Pt::default(),
            home: Pt::default(),
            yaw,
            is_plan,
            is_on: true,
            speed: 1.0,
            blades: 0.0,
            swing: 0.0,
        }
    }

    #[test]
    fn its_air_is_a_cone() {
        let fan = fan(false, -90.0);
        let near = fan.at(pt(500.0, 0.0));
        assert!(near.x > 0.8 && near.y.abs() < 1e-9);
        assert!(fan.at(pt(2500.0, 0.0)).x < near.x);
        assert_eq!(fan.at(pt(-500.0, 0.0)), Pt::default());
        assert_eq!(fan.at(pt(4000.0, 0.0)), Pt::default());
        // Wider and spreading farther off.
        assert!(fan.at(pt(500.0, 800.0)).len() < 0.01);
        let low = fan.at(pt(2000.0, 800.0));
        assert!(low.x > 0.05 && low.y > 0.0);
        assert!(fan.at(pt(2000.0, -800.0)).y < 0.0);
    }

    #[test]
    fn from_above_it_blows_the_way_it_looks() {
        let air = fan(true, 0.0).at(pt(0.0, 1000.0));
        assert!(air.y > 0.6 && air.x.abs() < 1e-9);
        assert_eq!(fan(true, 0.0).at(pt(0.0, -1000.0)), Pt::default());
    }

    #[test]
    fn one_that_is_turned_off_stands_still_until_someone_turns_it_on() {
        let (play, ids) = scene(&[("fan", 0.0)], None);
        assert!(play.fans.iter().any(|f| f.is_on));
        let mut drawing = play.before.clone();
        let traits = Traits {
            paused: true,
            ..drawing.get(ids[0]).unwrap().traits
        };
        drawing.set_traits(ids[0], traits);
        let play = Play::new(&drawing, false, None);
        assert!(!play.fans.iter().any(|f| f.is_on));
    }

    #[test]
    fn a_fan_blows_the_plants_to_both_sides_and_passes_over_a_ball() {
        let things = [("person", -500.0), ("fan", 0.0), ("ball", 900.0)];
        let (mut play, ids) = scene(&things, None);
        // It runs from the start.
        let ball = bounds(&play, ids[2]).center();
        let still = play.posed().get(ids[1]).unwrap().shape.lines();
        let plant = |x: f64| Bounds::of(pt(x - 500.0, -2200.0), pt(x + 500.0, 0.0));
        let (mut left, mut right) = (0.0_f64, 0.0_f64);
        let mut far = 0.0_f64;
        for _ in 0..200 {
            run(&mut play, 0.05, NONE);
            left = left.min(play.wind_at(plant(-1500.0)));
            right = right.max(play.wind_at(plant(1500.0)));
            assert!(play.wind_at(plant(6000.0)).abs() < 1e-9);
            far = far.max(bounds(&play, ids[2]).center().x - ball.x);
        }
        assert!(left < -0.3 && right > 0.3, "{left} {right}");
        // On the floor so near, a ball is under the cone; in it, it's pushed aside.
        assert!(far < 60.0, "{far}");
        let ball = play.movers.iter().find(|m| m.id == ids[2]).unwrap();
        assert!(push(ball, pt(1.0, 0.0)).x > 0.1);
        assert_ne!(play.posed().get(ids[1]).unwrap().shape.lines(), still);
        assert_eq!(
            play.kept().get(ids[1]).unwrap().shape,
            play.before.get(ids[1]).unwrap().shape
        );
        // Pushed elsewhere, it blows from there.
        let fan = play.movers.iter().find(|m| m.id == ids[1]).unwrap();
        let body = &mut play.world.bodies[fan.body];
        let to = body.translation() + Vector::new(6.0, 0.0);
        body.set_translation(to, true);
        run(&mut play, 0.1, NONE);
        assert!(play.fans[0].at.x > 5900.0);
        let fan = play.movers.iter().find(|m| m.id == ids[1]).unwrap();
        let body = &mut play.world.bodies[fan.body];
        body.set_translation(to - Vector::new(6.0, 0.0), true);
        run(&mut play, 0.1, NONE);
        // Turned off, it comes to rest.
        run(&mut play, 0.1, ACT);
        run(&mut play, 2.0, NONE);
        assert!(play.wind_at(plant(1500.0)).abs() < 1e-9);
    }
}
