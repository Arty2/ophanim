//! What pushes at each place, to be shown as small arrows: the air of fans and of the wind,
//! which goes round things and is in eddies behind them, and water, which lifts.
//!
//! Only the look of it: what things are pushed by in Play is in `play.rs`. Millimetres, y down.

use crate::geom::{Bounds, Pt, pt};

/// The strongest wind and the water's lift, of what's shown most clearly.
const WIND: f64 = 0.6;
const LIFT: f64 = 0.8;
/// Air weaker than this goes round nothing, and arrows weaker than this aren't shown.
pub const LEAST: f64 = 0.04;
/// Things narrower than this let the air through, and larger ones are walls, millimetres.
const NARROW: f64 = 80.0;
const LARGE: f64 = 3000.0;
/// The most things that air goes round: each is worked out for every arrow.
const MOST: usize = 32;
/// How far behind a thing its eddies are felt, of its own size, and how much air it holds up.
const WAKE: f64 = 7.0;
const SLOWS: f64 = 0.65;
/// How strong the eddies are, how long each is, and how quickly they drift off, a second.
const EDDIES: f64 = 0.6;
const EDDY: f64 = 0.75;
const DRIFTS: f64 = 3.2;
/// How near the floor air turns to go along it, millimetres.
const FLOOR: f64 = 350.0;

/// Something that air goes round.
#[derive(Debug, Clone, Copy)]
struct Block {
    at: Pt,
    /// Half its width and height.
    half: Pt,
    /// The air it's in: which way, and how strong.
    way: Pt,
    much: f64,
}

/// What pushes now, everywhere.
pub struct Field<'a> {
    fans: &'a dyn Fn(Pt) -> Pt,
    wind: f64,
    /// How high the water is, and the floor, unless it's seen from above.
    water: Option<f64>,
    floor: Option<f64>,
    blocks: Vec<Block>,
    time: f64,
}

impl std::fmt::Debug for Field<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Field")
            .field("wind", &self.wind)
            .field("water", &self.water)
            .field("blocks", &self.blocks)
            .finish_non_exhaustive()
    }
}

/// From 0 to 1, gently, as `v` goes from `a` to `b`.
fn eased(a: f64, b: f64, v: f64) -> f64 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl<'a> Field<'a> {
    /// `fans` gives their air at a place, of 1, and `wind` is 1 at its usual. `water` is how
    /// high it stands above the floor; there's neither seen from above.
    pub fn new(fans: &'a dyn Fn(Pt) -> Pt, wind: f64, water: f64, is_plan: bool) -> Self {
        Self {
            fans,
            wind: (wind * WIND).min(1.0),
            water: (water > 0.0 && !is_plan).then_some(-water),
            floor: (!is_plan).then_some(0.0),
            blocks: Vec::new(),
            time: 0.0,
        }
    }

    /// Has the air go round these, and be in eddies as they are after `time` seconds.
    #[must_use]
    pub fn round(mut self, things: impl IntoIterator<Item = Bounds>, time: f64) -> Self {
        self.time = time;
        let blocks = things.into_iter().filter_map(|b| {
            let (least, most) = (b.width().min(b.height()), b.width().max(b.height()));
            let air = self.free(b.center());
            let much = air.len();
            let is_met = least >= NARROW && most <= LARGE && much >= LEAST;
            is_met.then(|| Block {
                at: b.center(),
                half: pt(b.width() / 2.0, b.height() / 2.0),
                way: air * (1.0 / much),
                much,
            })
        });
        self.blocks = blocks.take(MOST).collect();
        self
    }

    /// The air as if nothing were in its way.
    fn free(&self, p: Pt) -> Pt {
        (self.fans)(p) + pt(self.wind, 0.0)
    }

    /// What pushes at `p`, and how strongly, of 1; nothing inside of things.
    pub fn at(&self, p: Pt) -> Option<Pt> {
        let mut air = self.free(p);
        for b in &self.blocks {
            // As if it were a circle of 1.
            let off = p - b.at;
            let off = pt(off.x / b.half.x, off.y / b.half.y);
            let far = off.len();
            if far < 1.0 {
                return None;
            }
            let along = off.x * b.way.x + off.y * b.way.y;
            let aside = off.y * b.way.x - off.x * b.way.y;
            let turned = |along: f64, aside: f64| {
                let Pt { x, y } = b.way;
                pt(along * x - aside * y, along * y + aside * x)
            };
            // Round it, as an ideal flow goes round a cylinder.
            let part = -b.much / far.powi(4);
            air = air
                + turned(
                    part * (along * along - aside * aside),
                    part * 2.0 * along * aside,
                );
            if along <= 0.0 {
                continue;
            }
            // Behind it, weaker, and in eddies that drift off.
            let wide = 1.0 + 0.22 * along;
            let wake = (-(aside / wide).powi(2) - along / WAKE).exp() * eased(0.0, 1.0, along);
            let turn = along / EDDY - self.time * DRIFTS;
            let much = b.much * EDDIES * wake;
            air = air * (1.0 - SLOWS * wake)
                + turned(turn.sin() * aside / wide * much, turn.cos() * much);
        }
        if let Some(floor) = self.floor {
            if p.y > floor {
                return None;
            }
            if air.y > 0.0 {
                // It can't go into the floor.
                air.y *= eased(0.0, FLOOR, floor - p.y);
            }
        }
        if self.water.is_some_and(|top| p.y > top) {
            air.y -= LIFT;
        }
        (air.len() >= LEAST).then_some(air)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: &dyn Fn(Pt) -> Pt = &|_| Pt { x: 0.0, y: 0.0 };

    #[test]
    fn nothing_pushes_where_there_is_nothing() {
        let field = Field::new(NONE, 0.0, 0.0, false);
        assert_eq!(field.at(pt(0.0, -1000.0)), None);
    }

    #[test]
    fn wind_goes_round_a_thing_and_is_weaker_and_turbulent_behind_it() {
        let ball = Bounds::of(pt(-200.0, -1700.0), pt(200.0, -1300.0));
        let at = |p: Pt, time: f64| {
            let field = Field::new(NONE, 1.0, 0.0, false).round([ball], time);
            field.at(p)
        };
        assert_eq!(at(pt(0.0, -1500.0), 0.0), None);
        // Up above it, faster at its side, and as ever far before it.
        assert!(at(pt(-250.0, -1650.0), 0.0).unwrap().y < -0.1);
        assert!(at(pt(0.0, -1720.0), 0.0).unwrap().x > 1.5 * WIND);
        let before = at(pt(-3000.0, -1500.0), 0.0).unwrap();
        assert!((before.x - WIND).abs() < 0.02 && before.y.abs() < 0.02);
        // Behind it, it goes up and down.
        let behind = |time| at(pt(500.0, -1500.0), time).unwrap();
        let times = (0..40).map(|i| behind(f64::from(i) * 0.05));
        let (low, high) = times.fold((0.0_f64, 0.0_f64), |(low, high), v| {
            assert!(v.x < 0.8 * WIND);
            (low.min(v.y), high.max(v.y))
        });
        assert!(low < -0.05 && high > 0.05, "{low} {high}");
    }

    #[test]
    fn water_lifts_only_what_is_under_it() {
        let field = Field::new(NONE, 0.0, 800.0, false);
        assert_eq!(field.at(pt(0.0, -900.0)), None);
        assert_eq!(field.at(pt(0.0, -700.0)), Some(pt(0.0, -LIFT)));
        assert_eq!(field.at(pt(0.0, 100.0)), None);
        let above = Field::new(NONE, 0.0, 800.0, true);
        assert_eq!(above.at(pt(0.0, -700.0)), None);
    }
}
