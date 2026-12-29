//! The dial the puck opens into: where everything on it is, what a pointer is at, and what
//! that opens; and the colors it offers and the line widths it steps through.
//!
//! Twelve icons go around it. Those with more to choose fan out beside themselves. The
//! middle has the two colors, the last tool and a color picker, with the line and
//! more colors around them. What sizes the dial is on the ring, between two icons.
//!
//! What's picked depends mostly on the direction from the center, so there's nothing small to
//! hit, as hands shake. Lengths are in the dial's own units, angles in degrees clockwise from
//! straight up.

use serde::{Deserialize, Serialize};

use crate::drawing::Rgb;
use crate::geom::{Pt, pt};

/// Icons around the dial, the first straight up.
pub const ICONS: usize = 12;

/// The ring has a place more than that, for the handle that sizes the dial: at the lower left,
/// as the map's.
const PLACES: usize = ICONS + 1;
const SIZE_PLACE: usize = 8;

/// Where they are, from the center.
pub const RING: f64 = 105.0;
/// Where the icons that fan out are.
pub const FAN: f64 = 153.0;
/// An icon's side.
pub const ICON: f64 = 35.0;
/// Where the line and the colors around the middle are.
pub const BAND: f64 = 64.5;
/// What's behind the middle.
pub const GROUND: f64 = BAND + 11.0;
/// The two colors in the middle: their radius, that of a button with a circle around it, and
/// how far each is from the center.
pub const DISC: f64 = SMALL_WITHIN;
pub const DISC_AT: f64 = 14.5;
/// The last tool and the color picker, beside the colors: how far each is from
/// the center, their icons' side, and what they keep within, with a circle around them.
pub const ASIDE: f64 = 39.0;
pub const SMALL: f64 = 30.0;
pub const SMALL_WITHIN: f64 = 19.0;
/// How far the middle is turned, so that the color in use is toward the last icon and the
/// other one toward the sixth.
pub const TILT: f64 = -30.0;
/// How far around the middle the line goes to each side, and the colors.
pub const HALF_LINE: f64 = 81.0;
pub const HALF_COLORS: f64 = 82.0;
/// The colors: white, and hues evenly apart. Few enough to hit one again.
pub const COLORS: usize = 13;
/// How much of a turn each takes.
pub const COLOR_TURN: f64 = 2.0 * HALF_COLORS / COLORS as f64;

/// How far the dial goes without a fan, and with one.
pub const EDGES: [f64; 2] = [134.0, 179.0];

// How far each part goes for the pointer.
const ASIDE_NEAR: f64 = 20.0;
const DISCS_TO: f64 = 51.5;
const BAND_TO: f64 = 82.0;
const RING_TO: f64 = 150.0;
const FAN_FROM: f64 = (RING + FAN) / 2.0;
/// On the way to a fan from the icon it's of, beside it.
const FAN_NEAR: f64 = 186.0;
const FAN_TO: f64 = 191.0;
/// Between two icons of a fan.
const STEP: f64 = 21.0;
/// How much of the way to the next icon in a fan still counts as this one.
const HALFWAY: f64 = 0.62;
/// Turning this far along the line is one step of its width.
const STEP_TURN: f64 = 12.0;
/// Moves shorter than this don't tell where a pointer is heading, as hands shake.
pub(crate) const HEADING: f64 = 9.0;
/// How far beside a choice a pointer may head and still be on its way there, degrees: hands
/// go round rather than straight. Less than between the way to the last choice and to the
/// next icon.
const BESIDE: f64 = 10.0;
/// A pointer that has gone no farther for so long has arrived, seconds.
pub(crate) const RESTS: f64 = 0.3;

/// Line widths, millimetres: a fine line on a desk to a thick one on a big wall.
const WIDTHS: [f64; 17] = [
    0.5, 1.0, 2.0, 3.0, 5.0, 7.0, 10.0, 15.0, 20.0, 30.0, 50.0, 70.0, 100.0, 150.0, 200.0, 300.0,
    500.0,
];

/// Something on the dial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// One of the twelve, clockwise from the one straight up.
    Icon(usize),
    /// One of those fanned out, clockwise.
    Choice(usize),
    /// The line, with its dashes and width.
    Line,
    /// One of the colors around the middle: see [`color`].
    Color(usize),
    /// The color in use.
    Now,
    /// The other color.
    Other,
    /// The tool before this one.
    Last,
    /// Takes a color from the drawing.
    Picker,
    /// What the dial is made larger and smaller by.
    Size,
}

/// What fans out of an icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fan {
    pub count: usize,
    /// The one straight out from the icon; without one, they're evenly to both its sides.
    pub usual: Option<usize>,
}

impl Fan {
    /// Where a choice is, when they fan out of this icon.
    pub fn turn(&self, icon: usize, i: usize) -> f64 {
        let middle = self
            .usual
            .map_or((self.count as f64 - 1.0) / 2.0, |i| i as f64);
        icon_turn(icon) + (i as f64 - middle) * STEP
    }
}

/// What fans out of each of the twelve icons.
pub type Fans = [Fan; ICONS];

/// What's open on the dial, and what's pointed at.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Dial {
    /// The icon that's fanned out.
    pub fan: Option<usize>,
    pub hot: Option<Spot>,
    /// Where the pointer is, in the dial's units.
    now: Pt,
    /// Where it was when its way was last looked at.
    from: Option<Pt>,
    /// When it'll have rested on what it only passes over, seconds.
    rests: Option<f64>,
}

impl Dial {
    /// Points at `v` from the center, on a dial this much larger than its own units, which
    /// opens what's there and closes the rest.
    pub fn point(&mut self, fans: &Fans, v: Pt, scale: f64) {
        self.now = v * (1.0 / scale);
        (self.from, self.rests) = (Some(self.now), None);
        self.hot = self.at(fans, self.now);
        if self.hot.is_none() {
            self.fan = None;
        }
    }

    /// As [`Self::point`], for a pointer that moved there at `time`, in seconds. The way to
    /// something that's open leads over other icons: as long as the pointer heads for it,
    /// it stays open. It gives way once the pointer turns elsewhere or, with
    /// [`Self::rest`], stands still.
    pub fn follow(&mut self, fans: &Fans, v: Pt, scale: f64, time: f64) {
        let mut there = *self;
        there.point(fans, v, scale);
        let Some(from) = self.from.filter(|_| self.fan.is_some()) else {
            *self = there;
            return;
        };
        let is_far = from.dist(there.now) >= HEADING;
        if there.fan == self.fan {
            // Shorter moves add up to one that tells where it's heading.
            there.from = Some(if is_far { there.now } else { from });
            *self = there;
        } else if is_far && !self.is_toward(fans, from, there.now) {
            *self = there;
        } else {
            self.now = there.now;
            if is_far {
                self.from = Some(there.now);
            }
            if is_far || self.rests.is_none() {
                self.rests = Some(time + RESTS);
            }
        }
    }

    /// Opens what the pointer rests on, if it's time to; otherwise gives for how much longer
    /// it has to, seconds.
    pub fn rest(&mut self, fans: &Fans, time: f64) -> Option<f64> {
        let left = self.rests? - time;
        if left > 0.0 {
            return Some(left);
        }
        self.point(fans, self.now, 1.0);
        None
    }

    /// Whether going from `from` to `to` heads for one of the fan's choices.
    fn is_toward(&self, fans: &Fans, from: Pt, to: Pt) -> bool {
        let Some(icon) = self.fan else {
            return false;
        };
        let fan = fans[icon];
        let mut choices = (0..fan.count).map(|i| place(fan.turn(icon, i), FAN));
        choices.any(|at| heads_for([from, to], at, ICON / 2.0))
    }

    fn at(&mut self, fans: &Fans, v: Pt) -> Option<Spot> {
        let far = v.dist(Pt::default());
        let turn = turn_of(v);
        if far < BAND_TO {
            self.fan = None;
            return Some(middle(v));
        }
        let open = self.fan.filter(|_| far > FAN_FROM);
        if let Some(icon) = open.filter(|i| fans[*i].count > 0) {
            let fan = &fans[icon];
            let off = |i: &usize| apart(fan.turn(icon, *i), turn).abs();
            let nearest = (0..fan.count).min_by(|a, b| off(a).total_cmp(&off(b)));
            let reach = STEP * HALFWAY;
            if let Some(i) = nearest.filter(|i| off(i) < reach && far < FAN_TO) {
                return Some(Spot::Choice(i));
            }
            return self.hot.filter(|_| far < FAN_NEAR);
        }
        if far > RING_TO {
            return None;
        }
        let at = (turn / 360.0 * PLACES as f64).round() as usize % PLACES;
        if at == SIZE_PLACE {
            self.fan = None;
            return Some(Spot::Size);
        }
        let i = at - usize::from(at > SIZE_PLACE);
        self.fan = (fans[i].count > 0).then_some(i);
        Some(Spot::Icon(i))
    }

    /// Whether pointing here since `was` has fanned out something else. A finger can't point
    /// first, so its first tap does no more than that.
    pub fn has_opened_since(&self, was: Option<usize>) -> bool {
        self.fan.is_some() && self.fan != was
    }

    /// How far out it goes now.
    pub fn edge(&self) -> f64 {
        EDGES[usize::from(self.fan.is_some())]
    }
}

/// Whether a move from one place to another heads for something at `at` that's so large to
/// each side.
pub(crate) fn heads_for([from, to]: [Pt; 2], at: Pt, half: f64) -> bool {
    let room = half.atan2(from.dist(at)).to_degrees() + BESIDE;
    apart(turn_of(at - from), turn_of(to - from)).abs() < room
}

/// What's in the middle, which is turned.
fn middle(v: Pt) -> Spot {
    let v = v.turned(-TILT, Pt::default());
    for (spot, x) in [(Spot::Last, ASIDE), (Spot::Picker, -ASIDE)] {
        if v.dist(pt(x, 0.0)) < ASIDE_NEAR {
            return spot;
        }
    }
    if v.dist(Pt::default()) < DISCS_TO {
        // The one in use is over the other.
        return if v.dist(pt(0.0, -DISC_AT)) < DISC + 2.0 {
            Spot::Now
        } else {
            Spot::Other
        };
    }
    let turn = turn_of(v);
    if (90.0..=270.0).contains(&turn) {
        let part = (180.0 + HALF_COLORS - turn) / COLOR_TURN;
        Spot::Color((part.max(0.0) as usize).min(COLORS - 1))
    } else {
        Spot::Line
    }
}

/// Which way `v` is from the center.
pub fn turn_of(v: Pt) -> f64 {
    v.x.atan2(-v.y).to_degrees().rem_euclid(360.0)
}

/// The place so far from the center, that way.
pub fn place(turn: f64, far: f64) -> Pt {
    let (sin, cos) = turn.to_radians().sin_cos();
    pt(sin * far, -cos * far)
}

/// How far to turn from one direction to another, the short way.
pub(crate) fn apart(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

/// Where an icon is.
pub fn icon_turn(i: usize) -> f64 {
    place_turn(i + usize::from(i >= SIZE_PLACE))
}

/// Where the handle that sizes the dial is.
pub fn size_turn() -> f64 {
    place_turn(SIZE_PLACE)
}

fn place_turn(place: usize) -> f64 {
    place as f64 * 360.0 / PLACES as f64
}

/// One of the colors: white first, at the left, then every hue.
pub fn color(i: usize) -> Rgb {
    match i {
        0 => Rgb::WHITE,
        i => hue((i - 1) as f64 * 360.0 / (COLORS - 1) as f64),
    }
}

/// Where the middle of a color is, in the turned middle. The first is at the left.
pub fn color_turn(i: usize) -> f64 {
    180.0 + HALF_COLORS - (i as f64 + 0.5) * COLOR_TURN
}

/// How much larger the dial is when what sized it is dragged from so far from its center to
/// so far, in percent, for one that was `was`.
pub fn sized(was: f64, from: f64, to: f64) -> f64 {
    (was * to / from.max(1.0)).round()
}

/// How many steps wider the line gets when it's dragged from one direction to another, and
/// from where the next ones count.
pub fn widened(from: f64, to: f64) -> (i32, f64) {
    let steps = (apart(from, to) / STEP_TURN).trunc();
    (steps as i32, from + steps * STEP_TURN)
}

/// The colors that were in use before the one that is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Palette {
    /// The last one first.
    before: [Rgb; 2],
}

impl Default for Palette {
    /// Red and yellow, bright on black (Carbon Red 50 and Yellow 30).
    fn default() -> Self {
        Self {
            before: [Rgb([0xfa, 0x4d, 0x56]), Rgb([0xf1, 0xc2, 0x1b])],
        }
    }
}

impl Palette {
    /// The color to swap with the one in use: never the same.
    pub fn other(&self, now: Rgb) -> Rgb {
        let other = self.before.into_iter().find(|c| *c != now);
        other.unwrap_or(Rgb::WHITE)
    }

    /// Notes that `new` takes the place of the color in use, which is the other one then.
    pub fn take(&mut self, now: Rgb, new: Rgb) {
        if now != new {
            self.before = [now, self.other(now)];
        }
    }
}

/// The color with this hue, in degrees: vivid, and light enough to show when projected.
pub fn hue(degrees: f64) -> Rgb {
    let channel = |offset: f64| {
        let k = (offset + degrees / 30.0).rem_euclid(12.0);
        let v = 0.65 - 0.35 * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (v * 255.0).round() as u8
    };
    Rgb([channel(0.0), channel(8.0), channel(4.0)])
}

/// The next line width up or down from `now`.
pub fn step_width(now: f64, thicker: bool) -> f64 {
    let next = if thicker {
        WIDTHS.iter().find(|w| **w > now)
    } else {
        WIDTHS.iter().rev().find(|w| **w < now)
    };
    next.copied().unwrap_or(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four fan out of the first, the second straight out, and seven of the seventh.
    fn fans() -> Fans {
        let mut fans = Fans::default();
        fans[0] = Fan {
            count: 4,
            usual: Some(1),
        };
        fans[6].count = 7;
        fans
    }

    fn pointed(dial: &mut Dial, turn: f64, far: f64) -> Option<Spot> {
        dial.point(&fans(), place(turn, far), 1.0);
        dial.hot
    }

    #[test]
    fn icons_are_picked_by_direction() {
        for i in 0..ICONS {
            for off in [-13.0, 0.0, 13.0] {
                // Not on the edge itself, where rounding tells.
                for far in [BAND_TO + 0.01, RING, RING + ICON / 2.0] {
                    let hot = pointed(&mut Dial::default(), icon_turn(i) + off, far);
                    assert_eq!(hot, Some(Spot::Icon(i)), "{i} {off} {far}");
                }
            }
        }
    }

    #[test]
    fn every_choice_is_reached_from_its_icon() {
        for (icon, count) in [(0, 4), (6, 7)] {
            for i in 0..count {
                let mut dial = Dial::default();
                pointed(&mut dial, icon_turn(icon), RING);
                assert_eq!((dial.fan, dial.edge()), (Some(icon), EDGES[1]));
                // Out from the icon, and then along the fan.
                pointed(&mut dial, icon_turn(icon), (RING + FAN) / 2.0);
                let (from, to) = (icon_turn(icon), fans()[icon].turn(icon, i));
                for part in 0..=20 {
                    pointed(&mut dial, from + (to - from) * f64::from(part) / 20.0, FAN);
                    assert_eq!(dial.fan, Some(icon), "{icon} {i} {part}");
                }
                assert_eq!(dial.hot, Some(Spot::Choice(i)));
            }
        }
    }

    #[test]
    fn choices_go_clockwise_about_their_icon_or_from_the_usual_one() {
        let turns = |count: usize, usual| {
            let fan = Fan { count, usual };
            (0..count).map(|i| fan.turn(3, i)).collect::<Vec<_>>()
        };
        let at = icon_turn(3);
        assert_eq!(turns(3, None), [at - 21.0, at, at + 21.0]);
        assert_eq!(turns(1, None), [at]);
        assert_eq!(turns(4, Some(1)), [at - 21.0, at, at + 21.0, at + 42.0]);
    }

    /// Moves there in steps as a hand would, a hundredth of a second each, from `time` on.
    fn moved(dial: &mut Dial, from: Pt, to: Pt, time: f64) -> f64 {
        let steps = (from.dist(to) / 4.0).ceil();
        for i in 1..=steps as u32 {
            let at = time + f64::from(i) * 0.01;
            let p = from.lerp(to, f64::from(i) / steps);
            dial.follow(&fans(), p, 1.0, at);
            dial.rest(&fans(), at);
        }
        time + steps * 0.01
    }

    #[test]
    fn a_fan_stays_open_on_the_way_to_any_of_its_choices() {
        for icon in [0, 6] {
            for i in 0..fans()[icon].count {
                let mut dial = Dial::default();
                let from = place(icon_turn(icon), RING);
                dial.point(&fans(), from, 1.0);
                let to = place(fans()[icon].turn(icon, i), FAN);
                moved(&mut dial, from, to, 0.0);
                assert_eq!((dial.fan, dial.hot), (Some(icon), Some(Spot::Choice(i))));
            }
        }
    }

    #[test]
    fn another_icon_opens_at_once_when_it_is_headed_for() {
        let mut dial = Dial::default();
        let [from, to] = [0, 11].map(|i| place(icon_turn(i), RING));
        dial.point(&fans(), from, 1.0);
        moved(&mut dial, from, to, 0.0);
        assert_eq!((dial.fan, dial.hot), (None, Some(Spot::Icon(11))));
    }

    #[test]
    fn what_is_passed_over_opens_when_the_pointer_rests_or_presses() {
        let mut dial = Dial::default();
        let from = place(icon_turn(6), RING);
        // Toward the last choice, but only as far as the next icon.
        let on = place(196.0, 121.0);
        dial.point(&fans(), from, 1.0);
        let time = moved(&mut dial, from, on, 0.0);
        assert_eq!((dial.fan, dial.hot), (Some(6), Some(Spot::Icon(6))));
        let mut pressed = dial;
        pressed.point(&fans(), on, 1.0);
        assert_eq!(pressed.hot, Some(Spot::Icon(7)));
        // A shaking hand rests too.
        dial.follow(&fans(), on + pt(1.0, 1.0), 1.0, time + 0.25);
        assert!(
            dial.rest(&fans(), time + 0.25)
                .is_some_and(|left| left < 0.06)
        );
        assert_eq!(dial.rest(&fans(), time + 0.31), None);
        assert_eq!((dial.fan, dial.hot), (None, Some(Spot::Icon(7))));
    }

    #[test]
    fn only_the_first_tap_opens_a_fan() {
        let mut dial = Dial::default();
        pointed(&mut dial, 0.0, RING);
        assert!(dial.has_opened_since(None) && dial.has_opened_since(Some(6)));
        assert!(!dial.has_opened_since(Some(0)));
        // One with no fan has nothing to open.
        pointed(&mut dial, 90.0, RING);
        assert!(!dial.has_opened_since(Some(0)));
    }

    #[test]
    fn far_outside_everything_closes() {
        let mut dial = Dial::default();
        pointed(&mut dial, 0.0, RING);
        assert_eq!(pointed(&mut dial, 0.0, 260.0), None);
        assert_eq!(dial.fan, None);
        assert_eq!(pointed(&mut dial, 90.0, RING_TO + 1.0), None);
        // An icon with nothing to fan out closes what another had open.
        pointed(&mut dial, 0.0, RING);
        pointed(&mut dial, 90.0, RING);
        assert_eq!(dial.fan, None);
    }

    #[test]
    fn the_middle_is_turned_toward_the_last_icon() {
        let mut dial = Dial::default();
        assert_eq!(pointed(&mut dial, icon_turn(11), 25.0), Some(Spot::Now));
        assert_eq!(pointed(&mut dial, icon_turn(5), 25.0), Some(Spot::Other));
        for off in [-80.0, 0.0, 80.0] {
            let hot = pointed(&mut dial, icon_turn(11) + off, BAND);
            assert_eq!(hot, Some(Spot::Line));
        }
        // Beside the colors, and clear of them.
        assert_eq!(pointed(&mut dial, 60.0, ASIDE), Some(Spot::Last));
        assert_eq!(pointed(&mut dial, 240.0, ASIDE), Some(Spot::Picker));
        let from_disc = place(TILT, DISC_AT).dist(place(90.0 + TILT, ASIDE));
        assert!(from_disc > DISC + SMALL_WITHIN + 2.0, "{from_disc}");
        // And of the colors around them, which are 10 wide.
        const { assert!(ASIDE + SMALL_WITHIN < BAND - 5.0) };
    }

    #[test]
    fn every_color_is_hit_all_along_its_part() {
        for i in 0..COLORS {
            for off in [-0.49, 0.0, 0.49] {
                let turn = color_turn(i) + off * COLOR_TURN;
                let hot = pointed(&mut Dial::default(), turn + TILT, BAND);
                assert_eq!(hot, Some(Spot::Color(i)));
            }
        }
        // Past the ends too.
        for (turn, i) in [(269.0, 0), (91.0, COLORS - 1)] {
            let hot = pointed(&mut Dial::default(), turn + TILT, BAND);
            assert_eq!(hot, Some(Spot::Color(i)));
        }
        assert_eq!((color(0), color(1)), (Rgb::WHITE, hue(0.0)));
        assert_eq!(color(COLORS - 1), hue(330.0));
    }

    #[test]
    fn its_handle_is_on_the_ring_with_a_place_of_its_own() {
        let mut dial = Dial::default();
        pointed(&mut dial, icon_turn(0), RING);
        assert_eq!(pointed(&mut dial, size_turn(), RING), Some(Spot::Size));
        assert_eq!(dial.fan, None);
        let turns: Vec<_> = (0..ICONS).map(icon_turn).chain([size_turn()]).collect();
        for (i, a) in turns.iter().enumerate() {
            for b in &turns[..i] {
                assert!(apart(*a, *b).abs() > 27.0, "{a} {b}");
            }
        }
        // At the lower left.
        assert!((210.0..240.0).contains(&size_turn()));
    }

    #[test]
    fn dragging_its_handle_outward_makes_it_larger() {
        assert_eq!(sized(100.0, 40.0, 50.0), 125.0);
        assert_eq!(sized(80.0, 40.0, 20.0), 40.0);
    }

    #[test]
    fn it_is_the_same_twice_as_large() {
        let (mut one, mut two) = (Dial::default(), Dial::default());
        for turn in (0..360).step_by(7) {
            // Out and back in, so that fans open too.
            for far in [30.0, BAND, RING, FAN, RING] {
                let p = place(turn.into(), far);
                one.point(&fans(), p, 1.0);
                two.point(&fans(), p * 2.0, 2.0);
                let open = |d: Dial| (d.fan, d.hot);
                assert_eq!(open(one), open(two), "{turn} {far}");
            }
        }
    }

    #[test]
    fn the_other_color_is_the_one_before() {
        let mut p = Palette::default();
        let (red, blue) = (p.other(Rgb::WHITE), hue(240.0));
        p.take(Rgb::WHITE, blue);
        assert_eq!(p.other(blue), Rgb::WHITE);
        // Swapped, and swapped back.
        p.take(blue, Rgb::WHITE);
        assert_eq!(p.other(Rgb::WHITE), blue);
        p.take(Rgb::WHITE, blue);
        assert_eq!(p.other(blue), Rgb::WHITE);
        // The same again is no change, and never both.
        p.take(blue, blue);
        assert_eq!(p.other(blue), Rgb::WHITE);
        assert_ne!(p.other(Rgb::WHITE), Rgb::WHITE);
        assert_ne!(red, Rgb::WHITE);
    }

    #[test]
    fn colors_kept_by_earlier_versions_still_open() {
        let kept: Palette = serde_json::from_str("[[250,77,86],[241,194,27]]").unwrap();
        assert_eq!(kept, Palette::default());
    }

    #[test]
    fn dragging_along_the_line_widens_it_in_steps() {
        assert_eq!(widened(350.0, 355.0), (0, 350.0));
        assert_eq!(widened(350.0, 15.0), (2, 374.0));
        assert_eq!(widened(374.0, 1.0), (-1, 362.0));
    }

    #[test]
    fn hues_start_red_and_go_round() {
        assert_eq!(hue(0.0), Rgb([255, 77, 77]));
        assert_eq!(hue(120.0), Rgb([77, 255, 77]));
        assert_eq!(hue(240.0), Rgb([77, 77, 255]));
        assert_eq!(hue(360.0), hue(0.0));
    }

    #[test]
    fn widths_step_and_stop_at_the_ends() {
        assert_eq!(step_width(10.0, true), 15.0);
        assert_eq!(step_width(10.0, false), 7.0);
        assert_eq!(step_width(12.0, false), 10.0);
        assert_eq!(step_width(500.0, true), 500.0);
        assert_eq!(step_width(0.5, false), 0.5);
    }
}
