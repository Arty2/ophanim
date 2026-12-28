//! The dial the puck opens into: where everything on it is, what a pointer is at, and what
//! that opens; and the colors it offers and the line widths it steps through.
//!
//! Twelve icons go around it. Those with more to choose fan out beside themselves, and a few
//! of those open words, farther out still. The middle has the two colors, with the line and
//! every other color around them.
//!
//! What's picked depends mostly on the direction from the center, so there's nothing small to
//! hit, as hands shake. Lengths are in the dial's own units, angles in degrees clockwise from
//! straight up.

use serde::{Deserialize, Serialize};

use crate::drawing::Rgb;
use crate::geom::{Pt, pt};

/// Icons around the dial, the first straight up.
pub const ICONS: usize = 12;

/// Where they are, from the center.
pub const RING: f64 = 105.0;
/// Where the icons that fan out are.
pub const FAN: f64 = 153.0;
/// Where the words are.
pub const WORDS: f64 = 197.0;
/// An icon's side.
pub const ICON: f64 = 35.0;
/// Where the line and the colors around the middle are.
pub const BAND: f64 = 69.0;
/// What's behind the middle.
pub const GROUND: f64 = BAND + 11.0;
/// The two colors in the middle: their radius, and how far each is from the center.
pub const DISC: f64 = ICON * 0.68 + ICON / 32.0;
pub const DISC_AT: f64 = 19.0;
/// The last tool and the handle that sizes the dial, beside the colors: how far each is from
/// the center, their icons' side, and what they keep within, with a circle around them.
pub const ASIDE: f64 = 43.5;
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

/// How far the dial goes without a fan, with one, and with words.
pub const EDGES: [f64; 3] = [134.0, 179.0, 213.0];

// How far each part goes for the pointer.
const ASIDE_NEAR: f64 = 20.0;
const DISCS_TO: f64 = 56.0;
const BAND_TO: f64 = 82.0;
const RING_TO: f64 = 150.0;
const FAN_FROM: f64 = (RING + FAN) / 2.0;
/// On the way to a fan from the icon it's of, beside it.
const FAN_NEAR: f64 = 186.0;
const FAN_TO: f64 = 191.0;
const WORDS_FROM: f64 = 179.0;
const WORDS_TO: f64 = 229.0;
/// How much of the way to the next icon in a fan still counts as this one.
const HALFWAY: f64 = 0.62;
/// Turning this far along the line is one step of its width.
const STEP_TURN: f64 = 12.0;
/// Moves shorter than this don't tell where a pointer is heading, as hands shake.
const HEADING: f64 = 6.0;
/// A pointer that has gone no farther for so long has arrived, seconds.
const RESTS: f64 = 0.25;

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
    /// One of the words, clockwise.
    Word(usize),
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
    /// What the dial is made larger and smaller by.
    Size,
}

/// What fans out of an icon.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fan {
    /// For each choice, how wide the words are that it opens, clockwise and with the space
    /// around them. Most open none.
    pub choices: Vec<Vec<f64>>,
    /// The one straight out from the icon; without one, they're evenly to both its sides.
    pub usual: Option<usize>,
}

impl Fan {
    /// Where a choice is, when they fan out of this icon.
    pub fn turn(&self, icon: usize, i: usize) -> f64 {
        let middle = self
            .usual
            .map_or((self.choices.len() as f64 - 1.0) / 2.0, |i| i as f64);
        icon_turn(icon) + (i as f64 - middle) * self.step()
    }

    /// Between two choices.
    fn step(&self) -> f64 {
        // Many stand a little closer.
        if self.choices.len() > 9 { 18.5 } else { 21.0 }
    }
}

/// What fans out of each of the twelve icons.
pub type Fans = [Fan; ICONS];

/// What's open on the dial, and what's pointed at.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Dial {
    /// The icon that's fanned out.
    pub fan: Option<usize>,
    /// Which of its choices has its words open.
    pub words: Option<usize>,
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
            (self.fan, self.words) = (None, None);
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
        let is_open = there.fan == self.fan && (self.words.is_none() || there.words == self.words);
        if is_open {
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

    /// Whether going from `from` to `to` heads for something that's open: in a triangle from
    /// there to both ends of a choice, or of a word when it's past the icons already.
    fn is_toward(&self, fans: &Fans, from: Pt, to: Pt) -> bool {
        let Some(fan) = self.fan else {
            return false;
        };
        let is_past = to.dist(Pt::default()) > FAN_FROM;
        let (ends, far) = match self.words.filter(|_| is_past) {
            Some(of) => (words(fan, &fans[fan], of), WORDS),
            None => {
                let choice = |i| (fans[fan].turn(fan, i), fans[fan].step());
                ((0..fans[fan].choices.len()).map(choice).collect(), FAN)
            }
        };
        ends.iter().any(|(turn, wide)| {
            let half = wide / 2.0;
            let corners = [from, place(turn - half, far), place(turn + half, far)];
            is_within(corners, to)
        })
    }

    fn at(&mut self, fans: &Fans, v: Pt) -> Option<Spot> {
        let far = v.dist(Pt::default());
        let turn = turn_of(v);
        if far < BAND_TO {
            (self.fan, self.words) = (None, None);
            return Some(middle(v));
        }
        if let (Some(fan), Some(of)) = (self.fan, self.words)
            && (WORDS_FROM..WORDS_TO).contains(&far)
        {
            let on = words(fan, &fans[fan], of);
            let hit = |w: &(f64, f64)| apart(w.0, turn).abs() <= w.1 / 2.0;
            if let Some(i) = on.iter().position(hit) {
                return Some(Spot::Word(i));
            }
        }
        let open = self.fan.filter(|_| far > FAN_FROM);
        if let Some(icon) = open.filter(|i| !fans[*i].choices.is_empty()) {
            let fan = &fans[icon];
            let off = |i: &usize| apart(fan.turn(icon, *i), turn).abs();
            let nearest = (0..fan.choices.len()).min_by(|a, b| off(a).total_cmp(&off(b)));
            let reach = fan.step() * HALFWAY;
            if let Some(i) = nearest.filter(|i| off(i) < reach && far < FAN_TO) {
                self.words = (!fan.choices[i].is_empty()).then_some(i);
                return Some(Spot::Choice(i));
            }
            return self.hot.filter(|_| far < FAN_NEAR);
        }
        if far > RING_TO {
            return None;
        }
        let i = (turn / 360.0 * ICONS as f64).round() as usize % ICONS;
        self.words = None;
        self.fan = (!fans[i].choices.is_empty()).then_some(i);
        Some(Spot::Icon(i))
    }

    /// Whether pointing here since `was` has fanned out something else. A finger can't point
    /// first, so its first tap does no more than that.
    pub fn has_opened_since(&self, was: Option<usize>) -> bool {
        self.fan.is_some() && self.fan != was
    }

    /// How far out it goes now.
    pub fn edge(&self) -> f64 {
        let open = usize::from(self.fan.is_some()) + usize::from(self.words.is_some());
        EDGES[open]
    }
}

/// Whether `p` is in the triangle with these corners, or on its edge.
fn is_within([a, b, c]: [Pt; 3], p: Pt) -> bool {
    let side = |a: Pt, b: Pt| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let sides = [side(a, b), side(b, c), side(c, a)];
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}

/// What's in the middle, which is turned.
fn middle(v: Pt) -> Spot {
    let v = v.turned(-TILT, Pt::default());
    for (spot, x) in [(Spot::Last, ASIDE), (Spot::Size, -ASIDE)] {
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
fn apart(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

/// Where an icon is.
pub fn icon_turn(i: usize) -> f64 {
    i as f64 * 360.0 / ICONS as f64
}

/// Where the middle of each word is, and how much of a turn it takes, when they open from
/// the choice `of`.
pub fn words(icon: usize, fan: &Fan, of: usize) -> Vec<(f64, f64)> {
    let turns = fan.choices[of].iter().map(|w| (w / WORDS).to_degrees());
    let all: f64 = turns.clone().sum();
    let mut from = fan.turn(icon, of) - all / 2.0;
    turns
        .map(|wide| {
            from += wide;
            (from - wide / 2.0, wide)
        })
        .collect()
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

    /// Four fan out of the first, the second straight out, and seven of the seventh, of
    /// which the second has words.
    fn fans() -> Fans {
        let mut fans = Fans::default();
        fans[0].choices = vec![Vec::new(); 4];
        fans[0].usual = Some(1);
        fans[6].choices = vec![Vec::new(); 7];
        fans[6].choices[1] = vec![60.0, 50.0, 55.0];
        fans
    }

    fn pointed(dial: &mut Dial, turn: f64, far: f64) -> Option<Spot> {
        dial.point(&fans(), place(turn, far), 1.0);
        dial.hot
    }

    #[test]
    fn icons_are_picked_by_direction() {
        for i in 0..ICONS {
            for off in [-14.0, 0.0, 14.0] {
                for far in [BAND_TO, RING, RING + ICON / 2.0] {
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
            let choices = vec![Vec::new(); count];
            let fan = Fan { choices, usual };
            (0..count).map(|i| fan.turn(3, i)).collect::<Vec<_>>()
        };
        assert_eq!(turns(3, None), [69.0, 90.0, 111.0]);
        assert_eq!(turns(1, None), [90.0]);
        assert_eq!(turns(4, Some(1)), [69.0, 90.0, 111.0, 132.0]);
    }

    #[test]
    fn words_open_from_their_choice_and_close_beside_it() {
        let mut dial = Dial::default();
        pointed(&mut dial, 180.0, RING);
        let of = fans()[6].turn(6, 1);
        assert_eq!(pointed(&mut dial, of, FAN), Some(Spot::Choice(1)));
        assert_eq!((dial.words, dial.edge()), (Some(1), EDGES[2]));
        for (i, (turn, wide)) in words(6, &fans()[6], 1).into_iter().enumerate() {
            for off in [-0.45, 0.0, 0.45] {
                let hot = pointed(&mut dial, turn + off * wide, WORDS);
                assert_eq!(hot, Some(Spot::Word(i)));
            }
        }
        let next = fans()[6].turn(6, 2);
        assert_eq!(pointed(&mut dial, next, FAN), Some(Spot::Choice(2)));
        assert_eq!(dial.words, None);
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
            for i in 0..fans()[icon].choices.len() {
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
        let on = place(208.0, 122.0);
        dial.point(&fans(), from, 1.0);
        let time = moved(&mut dial, from, on, 0.0);
        assert_eq!((dial.fan, dial.hot), (Some(6), Some(Spot::Icon(6))));
        let mut pressed = dial;
        pressed.point(&fans(), on, 1.0);
        assert_eq!(pressed.hot, Some(Spot::Icon(7)));
        // A shaking hand rests too.
        dial.follow(&fans(), on + pt(1.0, 1.0), 1.0, time + 0.2);
        assert!(
            dial.rest(&fans(), time + 0.2)
                .is_some_and(|left| left < 0.06)
        );
        assert_eq!(dial.rest(&fans(), time + 0.26), None);
        assert_eq!((dial.fan, dial.hot), (None, Some(Spot::Icon(7))));
    }

    #[test]
    fn words_stay_open_on_the_way_to_them() {
        let of = place(fans()[6].turn(6, 1), FAN);
        for (i, (turn, _)) in words(6, &fans()[6], 1).into_iter().enumerate() {
            let mut dial = Dial::default();
            pointed(&mut dial, 180.0, RING);
            dial.point(&fans(), of, 1.0);
            moved(&mut dial, of, place(turn, WORDS), 0.0);
            assert_eq!(dial.hot, Some(Spot::Word(i)));
        }
        // Along the fan they close.
        let mut dial = Dial::default();
        pointed(&mut dial, 180.0, RING);
        dial.point(&fans(), of, 1.0);
        moved(&mut dial, of, place(fans()[6].turn(6, 2), FAN), 0.0);
        assert_eq!((dial.words, dial.hot), (None, Some(Spot::Choice(2))));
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
        assert_eq!((dial.fan, dial.words), (None, None));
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
        assert_eq!(pointed(&mut dial, 240.0, ASIDE), Some(Spot::Size));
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
    fn dragging_its_handle_outward_makes_it_larger() {
        assert_eq!(sized(100.0, 40.0, 50.0), 125.0);
        assert_eq!(sized(80.0, 40.0, 20.0), 40.0);
    }

    #[test]
    fn it_is_the_same_twice_as_large() {
        let (mut one, mut two) = (Dial::default(), Dial::default());
        for turn in (0..360).step_by(7) {
            // Out and back in, so that fans and words open too.
            for far in [30.0, BAND, RING, FAN, WORDS, FAN, RING] {
                let p = place(turn.into(), far);
                one.point(&fans(), p, 1.0);
                two.point(&fans(), p * 2.0, 2.0);
                let open = |d: Dial| (d.fan, d.words, d.hot);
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
