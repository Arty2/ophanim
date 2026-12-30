//! What can be done with an object, in a ring around where it was asked for.
//!
//! There's a place each 40°, whose choices fan out, and one to three actions in the middle. This
//! is what's pointed at, and where a fan and a name have room in the window.
//!
//! Distances are in the dial's units, and directions as there: degrees clockwise from straight
//! up.

use crate::dial::{self, HEADING, RESTS, apart, heads_for, turn_of};
use crate::geom::{Bounds, Pt};

/// How many places there are, and how far apart.
pub const PLACES: usize = 9;
const APART: f64 = 360.0 / PLACES as f64;
/// How far the icons are from the middle: the ring's and those that fan out.
pub const RING: f64 = 74.0;
pub const FAN: f64 = 126.0;
/// Between two icons in a fan, and between two colors, degrees.
const CHOICES: f64 = 24.0;
const COLORS: f64 = 13.0;
/// Where the middle of the colors is: white is at the left then, as on the dial, and they go
/// round below.
const COLORS_AT: f64 = 150.0;
/// The ring begins so far inside its icons, and ends so far outside them; so does a fan.
const INSIDE: f64 = 28.0;
const OUTSIDE: f64 = 30.0;
const PAST_FAN: f64 = 34.0;
/// How near one points at the only action in the middle, and how far two are from it, which
/// is also how near one points at them.
const NEAR: f64 = 30.0;
const PAIR: f64 = 22.0;
/// Two are up on the left and down on the right.
const PAIRED: [f64; 2] = [315.0, 135.0];
/// Three are up on the left, up on the right and below, this far: then as far from each other
/// as two are.
const THREE: [f64; 3] = [300.0, 60.0, 180.0];
const TRIO: f64 = 25.0;
/// The room an icon needs around its middle to be seen whole.
const ROOM: f64 = 24.0;
/// How far apart the directions are that are tried for a fan or a name, degrees.
const TRIED: f64 = 3.0;

/// Something to point at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// An action in the middle.
    Middle(usize),
    /// On the ring, clockwise from the top.
    Place(usize),
    /// In the open fan.
    Choice(usize),
}

/// What there is to point at.
#[derive(Debug, Clone, Copy)]
pub struct Layout {
    /// How many choices fan out of each place: the colors, while they're spread.
    pub fans: [usize; PLACES],
    /// Whether there's something at each place.
    pub has: [bool; PLACES],
    /// How many actions are in the middle, three at most.
    pub middle: usize,
    /// The window, from the ring's middle.
    pub window: Bounds,
}

/// Directions one after the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turns {
    pub first: f64,
    step: f64,
    pub count: usize,
}

impl Turns {
    pub fn at(self, i: usize) -> f64 {
        self.first + self.step * i as f64
    }

    pub fn last(self) -> f64 {
        self.at(self.count.saturating_sub(1))
    }

    pub fn middle(self) -> f64 {
        f64::midpoint(self.first, self.last())
    }
}

/// What's open and pointed at.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Ring {
    pub hot: Option<Spot>,
    /// The place whose choices are open.
    pub fan: Option<usize>,
    /// Whether the colors are spread in place of its choices.
    pub is_spread: bool,
    /// Where the pointer's way began that's looked at, and when it has rested on another icon.
    from: Option<Pt>,
    pub rests: Option<f64>,
}

/// Where the ring's middle is in a window so large, if it's asked for at `at`: moved only as
/// far as the ring needs to be in there.
pub fn center(at: Pt, window: Pt) -> Pt {
    let within = |at: f64, long: f64| {
        let least = (RING + ROOM).min(long / 2.0);
        at.max(least).min(long - least)
    };
    Pt {
        x: within(at.x, window.x),
        y: within(at.y, window.y),
    }
}

/// Which way a place is.
pub fn place_turn(i: usize) -> f64 {
    i as f64 * APART
}

/// Where an action in the middle is, of so many: which way, and how far.
pub fn middle_at(i: usize, of: usize) -> (f64, f64) {
    if of > 2 {
        (THREE[i.min(2)], TRIO)
    } else if of > 1 {
        (PAIRED[i.min(1)], PAIR)
    } else {
        (0.0, 0.0)
    }
}

/// The nearest direction to `turn` that will do, or that one if none does.
fn nearest(turn: f64, will_do: impl Fn(f64) -> bool) -> f64 {
    let most = (180.0 / TRIED) as u32;
    let tried = (0..=most).flat_map(|n| {
        let by = f64::from(n) * TRIED;
        [turn + by, turn - by]
    });
    tried.into_iter().find(|t| will_do(*t)).unwrap_or(turn)
}

fn holds(window: &Bounds, turn: f64, far: f64) -> bool {
    let p = dial::place(turn, far);
    window.contains(&Bounds::of(p, p))
}

impl Layout {
    fn has_fan(&self, i: usize) -> bool {
        self.fans[i] > 0
    }

    /// Where the open choices are: straight out from their place, or turned around the ring as
    /// little as they need to be in the window.
    pub fn turns(&self, ring: &Ring) -> Option<Turns> {
        let i = ring.fan.filter(|i| self.has_fan(*i))?;
        let count = self.fans[i];
        let (step, out) = if ring.is_spread {
            (COLORS, COLORS_AT)
        } else {
            (CHOICES, place_turn(i))
        };
        let half = step * count.saturating_sub(1) as f64 / 2.0;
        let turns = |out: f64| Turns {
            first: out - half,
            step,
            count,
        };
        let has_room = |out: f64| {
            let turns = turns(out);
            (0..count).all(|i| holds(&self.window, turns.at(i), FAN + ROOM))
        };
        Some(turns(nearest(out, has_room)))
    }

    /// Where a name has room that's so long and so far from the middle: `turn`, or as near to
    /// it as it can be.
    pub fn name_turn(&self, turn: f64, far: f64, long: f64) -> f64 {
        /// Parts of its half.
        const TRIED: [f64; 5] = [-1.0, -0.5, 0.0, 0.5, 1.0];
        let half = (long / 2.0 / far).to_degrees();
        nearest(turn, |t| {
            TRIED.iter().all(|k| holds(&self.window, t + k * half, far))
        })
    }
}

impl Ring {
    /// Whether a press there closes it: it's outside of everything.
    pub fn is_outside(&self, p: Pt) -> bool {
        let edge = if self.fan.is_some() {
            FAN + PAST_FAN
        } else {
            RING + OUTSIDE
        };
        p.dist(Pt::default()) > edge
    }

    /// Points at what's at `p` from the middle, opening what fans out there.
    pub fn point(&mut self, layout: &Layout, p: Pt) {
        (self.from, self.rests) = (Some(p), None);
        self.hot = self.spot(layout, p);
    }

    fn spot(&mut self, layout: &Layout, p: Pt) -> Option<Spot> {
        let far = p.dist(Pt::default());
        if far < RING - INSIDE {
            (self.fan, self.is_spread) = (None, false);
            let near = if layout.middle > 1 { PAIR } else { NEAR };
            let is_near = |i: &usize| {
                let (turn, far) = middle_at(*i, layout.middle);
                dial::place(turn, far).dist(p) < near
            };
            return (0..layout.middle).find(is_near).map(Spot::Middle);
        }
        let turn = turn_of(p);
        if let Some(turns) = layout.turns(self)
            && far > f64::midpoint(RING, FAN)
        {
            let off = |i: &usize| apart(turns.at(*i), turn).abs();
            let nearest = (0..turns.count).min_by(|a, b| off(a).total_cmp(&off(b)))?;
            /// How far beside an icon it's still pointed at, of what's between two.
            const BESIDE: f64 = 0.62;
            let is_on = off(&nearest) < turns.step * BESIDE && far < FAN + PAST_FAN;
            return is_on.then_some(Spot::Choice(nearest));
        }
        if far > RING + OUTSIDE {
            return None;
        }
        let i = place_at(turn);
        self.is_spread = false;
        self.fan = layout.has_fan(i).then_some(i);
        layout.has[i].then_some(Spot::Place(i))
    }

    /// The pointer moved to `p`. While it heads for the open choices those stay, though the way
    /// leads over other icons; they give way when it turns elsewhere or rests there.
    pub fn follow(&mut self, layout: &Layout, p: Pt, time: f64) {
        let (Some(fan), Some(from), Some(turns)) = (self.fan, self.from, layout.turns(self)) else {
            self.point(layout, p);
            return;
        };
        let far = p.dist(Pt::default());
        let is_far = from.dist(p) >= HEADING;
        let is_home =
            far > f64::midpoint(RING, FAN) || far >= RING - INSIDE && place_at(turn_of(p)) == fan;
        if is_home {
            let was = if is_far { p } else { from };
            self.point(layout, p);
            self.from = Some(was);
            return;
        }
        let is_toward = || {
            let mut choices = (0..turns.count).map(|i| dial::place(turns.at(i), FAN));
            choices.any(|at| heads_for([from, p], at, dial::ICON / 2.0))
        };
        let has_rested = self.rests.is_some_and(|until| time >= until);
        if has_rested || is_far && !is_toward() {
            self.point(layout, p);
            return;
        }
        if is_far {
            self.from = Some(p);
        }
        if is_far || self.rests.is_none() {
            self.rests = Some(time + RESTS);
        }
    }
}

fn place_at(turn: f64) -> usize {
    (turn.rem_euclid(360.0) / APART).round() as usize % PLACES
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    /// The first fans out into five, the fourth into two, and the third is only a dot.
    fn layout() -> Layout {
        Layout {
            fans: [5, 0, 0, 2, 0, 0, 0, 0, 6],
            has: [true, true, false, true, true, true, true, true, true],
            middle: 2,
            window: Bounds::of(pt(-900.0, -500.0), pt(900.0, 500.0)),
        }
    }

    fn at(turn: f64, far: f64) -> Pt {
        dial::place(turn, far)
    }

    #[test]
    fn places_are_pointed_at_by_direction() {
        let layout = layout();
        for i in 0..PLACES {
            for off in [-19.0, 0.0, 19.0] {
                for far in [RING - INSIDE + 0.1, RING, RING + OUTSIDE - 0.1] {
                    let mut ring = Ring::default();
                    ring.point(&layout, at(place_turn(i) + off, far));
                    assert_eq!(ring.hot, (i != 2).then_some(Spot::Place(i)));
                    assert_eq!(ring.fan.is_some(), layout.fans[i] > 0);
                }
            }
        }
        let mut ring = Ring::default();
        ring.point(&layout, at(180.0, RING + OUTSIDE + 1.0));
        assert_eq!(ring.hot, None);
    }

    #[test]
    fn one_action_is_in_the_middle_and_two_are_beside_it() {
        let mut layout = layout();
        let mut ring = Ring::default();
        for i in 0..2 {
            let (turn, far) = middle_at(i, 2);
            ring.point(&layout, at(turn, far));
            assert_eq!(ring.hot, Some(Spot::Middle(i)));
        }
        layout.middle = 3;
        for i in 0..3 {
            let (turn, far) = middle_at(i, 3);
            ring.point(&layout, at(turn, far));
            assert_eq!(ring.hot, Some(Spot::Middle(i)));
        }
        layout.middle = 1;
        ring.point(&layout, Pt::default());
        assert_eq!(ring.hot, Some(Spot::Middle(0)));
        layout.middle = 0;
        ring.point(&layout, Pt::default());
        assert_eq!(ring.hot, None);
    }

    #[test]
    fn choices_are_where_they_say_and_colors_begin_at_the_left() {
        let mut layout = layout();
        let mut ring = Ring::default();
        ring.point(&layout, at(0.0, RING));
        let turns = layout.turns(&ring).unwrap();
        assert_eq!((turns.middle(), turns.count), (0.0, 5));
        for i in 0..5 {
            ring.point(&layout, at(turns.at(i), FAN));
            assert_eq!(ring.hot, Some(Spot::Choice(i)));
        }
        ring.point(&layout, at(place_turn(3), RING));
        ring.is_spread = true;
        layout.fans[3] = 13;
        let turns = layout.turns(&ring).unwrap();
        assert_eq!(turns.count, 13);
        // The last is at the left: it's below the middle, and the first at the right.
        assert!(at(turns.last(), FAN).x < 0.0 && at(turns.first, FAN).x > 0.0);
        ring.point(&layout, at(turns.at(7), FAN));
        assert_eq!((ring.hot, ring.is_spread), (Some(Spot::Choice(7)), true));
        // Back at its place there are the choices again.
        ring.point(&layout, at(place_turn(3), RING));
        assert_eq!((ring.fan, ring.is_spread), (Some(3), false));
    }

    #[test]
    fn at_an_edge_everything_is_in_the_window() {
        let size = pt(1600.0, 900.0);
        for corner in [
            pt(0.0, 0.0),
            pt(1600.0, 0.0),
            pt(1590.0, 890.0),
            pt(0.0, 450.0),
        ] {
            let middle = center(corner, size);
            let mut layout = layout();
            layout.window = Bounds::of(pt(-middle.x, -middle.y), size - middle);
            for i in [0, 3, 8] {
                assert!(holds(&layout.window, place_turn(i), RING + ROOM - 1e-9));
                let mut ring = Ring::default();
                ring.point(&layout, at(place_turn(i), RING));
                let turns = layout.turns(&ring).unwrap();
                for k in 0..turns.count {
                    assert!(
                        holds(&layout.window, turns.at(k), FAN),
                        "{corner:?} {i} {k}"
                    );
                }
                let turn = layout.name_turn(turns.middle(), FAN + 40.0, 120.0);
                assert!(holds(&layout.window, turn, FAN + 40.0), "{corner:?}");
            }
        }
        // With room for it, it's exactly there.
        assert_eq!(center(pt(700.0, 400.0), size), pt(700.0, 400.0));
        // A window that's too small has it in its middle.
        assert_eq!(center(pt(0.0, 0.0), pt(100.0, 80.0)), pt(50.0, 40.0));
    }

    #[test]
    fn a_fan_stays_while_the_pointer_heads_for_it() {
        let layout = layout();
        let mut ring = Ring::default();
        ring.follow(&layout, at(0.0, RING), 0.0);
        let turns = layout.turns(&ring).unwrap();
        // Slanting over the next place, to the last choice.
        let (from, to) = (at(0.0, RING), at(turns.last(), FAN));
        for i in 1..=10 {
            let part = f64::from(i) / 10.0;
            ring.follow(&layout, from.lerp(to, part), part * 0.1);
            assert_eq!(ring.fan, Some(0), "{part}");
        }
        assert_eq!(ring.hot, Some(Spot::Choice(4)));
        // Around the ring instead.
        let mut other = Ring::default();
        other.follow(&layout, at(0.0, RING), 1.0);
        other.follow(&layout, at(20.0, RING - 10.0), 1.1);
        other.follow(&layout, at(90.0, RING - 10.0), 1.2);
        other.follow(&layout, at(place_turn(3), RING), 1.3);
        assert_eq!((other.fan, other.hot), (Some(3), Some(Spot::Place(3))));
    }

    #[test]
    fn resting_on_another_place_opens_it() {
        let layout = layout();
        let mut ring = Ring::default();
        ring.follow(&layout, at(0.0, RING - 20.0), 0.0);
        let there = at(24.0, RING - 4.0);
        ring.follow(&layout, there, 0.1);
        assert_eq!(ring.fan, Some(0));
        ring.follow(&layout, there, 0.2);
        assert_eq!(ring.fan, Some(0));
        ring.follow(&layout, there, 0.5);
        assert_eq!((ring.fan, ring.hot), (None, Some(Spot::Place(1))));
    }

    #[test]
    fn what_is_outside_of_it_closes_it() {
        let layout = layout();
        let mut ring = Ring::default();
        assert!(ring.is_outside(at(0.0, RING + OUTSIDE + 1.0)));
        ring.point(&layout, at(0.0, RING));
        assert!(!ring.is_outside(at(90.0, FAN)));
        assert!(ring.is_outside(at(0.0, FAN + PAST_FAN + 1.0)));
    }
}
