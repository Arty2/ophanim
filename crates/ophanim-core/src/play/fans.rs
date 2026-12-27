//! Fans that are turned on: they turn from side to side, and blow at what's before them.

use super::*;

/// How long a fan takes to be at its full speed, and to stop, seconds.
const STARTS: f64 = 1.6;
/// How fast its blades go, degrees a second: faster, they'd seem to stand still.
const TURNS: f64 = 620.0;
/// How far it turns to each side, degrees, and how long there and back takes, seconds.
const SWINGS: f64 = 62.0;
const SWING: f64 = 9.0;
/// How far it blows, and how far above and below its middle, metres.
const REACH: f64 = 3.6;
const HIGH: f64 = 1.5;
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
    is_on: bool,
    /// Of its full speed.
    speed: f64,
    blades: f64,
    /// Where it is between its two sides, as a part of there and back.
    swing: f64,
}

impl Fan {
    /// How far it has turned aside, degrees.
    fn aside(&self) -> f64 {
        SWINGS * (self.swing * std::f64::consts::TAU).sin()
    }

    /// How strongly it blows at `p`, of 1: to the left if it's less than 0.
    fn at(&self, p: Pt) -> f64 {
        let across = -(self.yaw + self.aside()).to_radians().sin();
        let off = (p - self.at) * 0.001;
        if off.x * across <= 0.0 {
            return 0.0;
        }
        let near = (1.0 - off.x.abs() / REACH).max(0.0) * (1.0 - off.y.abs() / HIGH).max(0.0);
        self.speed * across * near
    }

    pub(super) fn seen(&self, shape: &Shape) -> Option<Shape> {
        let model: Model = shape.model()?.clone();
        Some(Shape::Model(
            model.spun(self.aside()).with_blades(self.blades),
        ))
    }
}

/// How strongly fans blow at a place, of 1: to the left if it's less than 0.
pub(super) fn blown_at(fans: &[Fan], p: Pt) -> f64 {
    fans.iter().map(|f| f.at(p)).sum()
}

/// How something is pushed that's blown at so strongly, metres a second each second.
pub(super) fn push(mover: &Mover, blown: f64) -> Vector {
    let much = match mover.motion {
        Motion::Propeller => FLOATING,
        Motion::Loose if mover.size.max_element() <= SMALLEST => SMALL,
        _ => 0.0,
    };
    Vector::new(real(much * blown), 0.0)
}

impl Play {
    /// Turns a fan on, or off again.
    pub(super) fn turn_on(&mut self, id: ObjectId) {
        if let Some(fan) = self.fans.iter_mut().find(|f| f.id == id) {
            fan.is_on = !fan.is_on;
            return;
        }
        if let Some(model) = self.before.get(id).and_then(|o| o.shape.model()) {
            let at = model.foot() - pt(0.0, model.size()[2] * MIDDLE);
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
        fans.map(|f| f.at(pt(x, f.at.y.max(b.min.y).min(b.max.y))))
            .sum()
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

    #[test]
    fn a_fan_blows_a_ball_and_the_plants_to_both_sides() {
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
        // A ball is heavy: it only rolls a little.
        assert!((60.0..350.0).contains(&far), "{far}");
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
