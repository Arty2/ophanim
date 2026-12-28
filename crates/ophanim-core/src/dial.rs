//! The dial the puck opens into: where everything on it is, what a pointer is at, and what
//! that opens; and the colors it offers and the line widths it steps through.
//!
//! Twelve icons go around it. Those with more to choose fan out beside themselves, and a few
//! of those open words, farther out still. The middle has the last tool and the other color,
//! with the line and every color around them.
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
pub const FAN: f64 = 162.0;
/// Where the words are.
pub const WORDS: f64 = 206.0;
/// An icon's side, and the radius of the ring around one that's on.
pub const ICON: f64 = 35.0;
pub const RINGED: f64 = ICON * 0.68;
/// Where the line and the colors around the middle are.
pub const BAND: f64 = 66.0;
/// The last tool and the other color in the middle: their radius, and how far each is from the
/// center.
pub const DISC: f64 = RINGED + ICON / 32.0;
pub const DISC_AT: f64 = 19.0;
/// How far the middle is turned, so that the last tool is toward the last icon and the
/// other one toward the sixth.
pub const TILT: f64 = -30.0;
/// How far around the middle the line goes to each side, and the colors.
pub const HALF_LINE: f64 = 81.0;
pub const HALF_COLORS: f64 = 82.0;

/// How far the dial goes without a fan, with one, and with words.
pub const EDGES: [f64; 3] = [134.0, 187.0, 222.0];

// How far each part goes for the pointer.
const DISCS_TO: f64 = 52.0;
const BAND_TO: f64 = 79.0;
const RING_TO: f64 = 150.0;
const FAN_FROM: f64 = 129.0;
/// On the way to a fan from the icon it's of, beside it.
const FAN_NEAR: f64 = 190.0;
const FAN_TO: f64 = 200.0;
const WORDS_FROM: f64 = 188.0;
const WORDS_TO: f64 = 238.0;
/// How much of the way to the next icon in a fan still counts as this one.
const HALFWAY: f64 = 0.62;
/// The part of the colors that's white.
const WHITE: f64 = 0.1;
/// The hue the colors end at, short of the red they begin with.
const LAST_HUE: f64 = 330.0;
/// Turning this far along the line is one step of its width.
const STEP_TURN: f64 = 12.0;

/// Line widths, millimetres: a fine line on a desk to a thick one on a big wall.
const WIDTHS: [f64; 17] = [
    0.5, 1.0, 2.0, 3.0, 5.0, 7.0, 10.0, 15.0, 20.0, 30.0, 50.0, 70.0, 100.0, 150.0, 200.0, 300.0,
    500.0,
];

/// Something on the dial.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    /// One of the twelve, clockwise from the one straight up.
    Icon(usize),
    /// One of those fanned out, clockwise.
    Choice(usize),
    /// One of the words, clockwise.
    Word(usize),
    /// The line, with its dashes and width.
    Line,
    /// One of all the colors, by its direction in the turned middle: see [`color_at`].
    Color(f64),
    /// The tool used before this one.
    Tool,
    /// The other color.
    Other,
}

/// What fans out of each of the twelve icons: for each choice, how wide the words are that it
/// opens, clockwise and with the space around them. Most open none.
pub type Fans = [Vec<Vec<f64>>; ICONS];

/// What's open on the dial, and what's pointed at.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Dial {
    /// The icon that's fanned out.
    pub fan: Option<usize>,
    /// Which of its choices has its words open.
    pub words: Option<usize>,
    pub hot: Option<Spot>,
}

impl Dial {
    /// Points at `v` from the center, on a dial this much larger than its own units, which
    /// opens what's there and closes the rest.
    pub fn point(&mut self, fans: &Fans, v: Pt, scale: f64) {
        self.hot = self.at(fans, v * (1.0 / scale));
        if self.hot.is_none() {
            (self.fan, self.words) = (None, None);
        }
    }

    fn at(&mut self, fans: &Fans, v: Pt) -> Option<Spot> {
        let far = v.dist(Pt::default());
        let turn = turn_of(v);
        if far < BAND_TO {
            (self.fan, self.words) = (None, None);
            return Some(middle(v));
        }
        let choices = self.fan.map_or(&[][..], |i| &fans[i]);
        if let (Some(fan), Some(of)) = (self.fan, self.words)
            && (WORDS_FROM..WORDS_TO).contains(&far)
        {
            let on = words(fan, choices.len(), of, &choices[of]);
            let hit = |w: &(f64, f64)| apart(w.0, turn).abs() <= w.1 / 2.0;
            if let Some(i) = on.iter().position(hit) {
                return Some(Spot::Word(i));
            }
        }
        if let Some(fan) = self.fan.filter(|_| far > FAN_FROM && !choices.is_empty()) {
            let count = choices.len();
            let off = |i: &usize| apart(choice_turn(fan, count, *i), turn).abs();
            let nearest = (0..count).min_by(|a, b| off(a).total_cmp(&off(b)));
            let reach = step(count) * HALFWAY;
            if let Some(i) = nearest.filter(|i| off(i) < reach && far < FAN_TO) {
                self.words = (!choices[i].is_empty()).then_some(i);
                return Some(Spot::Choice(i));
            }
            return self.hot.filter(|_| far < FAN_NEAR);
        }
        if far > RING_TO {
            return None;
        }
        let i = (turn / 360.0 * ICONS as f64).round() as usize % ICONS;
        self.words = None;
        self.fan = (!fans[i].is_empty()).then_some(i);
        Some(Spot::Icon(i))
    }

    /// Whether pointing here since `was` has fanned out something else. A finger can't point
    /// first, so its first tap does no more than that.
    pub fn has_opened_since(&self, was: Option<usize>) -> bool {
        self.fan.is_some() && self.fan != was
    }

    /// What's open beside the twelve icons: the fan, and the words. The rest of the way
    /// around, the dial goes no farther than the icons.
    pub fn wedges(&self, fans: &Fans) -> Vec<Wedge> {
        let Some(fan) = self.fan else {
            return Vec::new();
        };
        let count = fans[fan].len();
        let half = step(count) / 2.0;
        let mut open = vec![Wedge {
            turns: [
                choice_turn(fan, count, 0) - half,
                choice_turn(fan, count, count.saturating_sub(1)) + half,
            ],
            far: [EDGES[0], EDGES[1]],
        }];
        let words = self.words.map(|of| words(fan, count, of, &fans[fan][of]));
        if let Some([(first, a), .., (last, b)]) = words.as_deref() {
            open.push(Wedge {
                turns: [first - a / 2.0, last + b / 2.0],
                far: [EDGES[1], EDGES[2]],
            });
        }
        open
    }

    /// How far out it goes now.
    pub fn edge(&self) -> f64 {
        let open = usize::from(self.fan.is_some()) + usize::from(self.words.is_some());
        EDGES[open]
    }
}

/// A part of a ring: from one direction to another, clockwise, and from so far to so far.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wedge {
    pub turns: [f64; 2],
    pub far: [f64; 2],
}

/// What's in the middle, which is turned.
fn middle(v: Pt) -> Spot {
    let v = v.turned(-TILT, Pt::default());
    if v.dist(Pt::default()) < DISCS_TO {
        // The tool is over the color.
        return if v.dist(pt(0.0, -DISC_AT)) < DISC + 2.0 {
            Spot::Tool
        } else {
            Spot::Other
        };
    }
    let turn = turn_of(v);
    if (90.0..=270.0).contains(&turn) {
        Spot::Color(turn)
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

/// Between two icons of a fan with so many.
fn step(count: usize) -> f64 {
    // Many stand a little closer.
    if count > 9 { 18.5 } else { 20.5 }
}

/// Where a choice is, one of `count` that fan out of an icon: evenly to both its sides.
pub fn choice_turn(icon: usize, count: usize, i: usize) -> f64 {
    icon_turn(icon) + (i as f64 - (count as f64 - 1.0) / 2.0) * step(count)
}

/// Where the middle of each word is, and how much of a turn it takes, when they open from
/// the choice `of`.
pub fn words(icon: usize, count: usize, of: usize, widths: &[f64]) -> Vec<(f64, f64)> {
    let turns = widths.iter().map(|w| (w / WORDS).to_degrees());
    let all: f64 = turns.clone().sum();
    let mut from = choice_turn(icon, count, of) - all / 2.0;
    turns
        .map(|wide| {
            from += wide;
            (from - wide / 2.0, wide)
        })
        .collect()
}

/// The color in the turned middle that way: white first at the left, then every hue.
pub fn color_at(turn: f64) -> Rgb {
    let part = ((270.0 - turn) / 180.0).clamp(0.0, 1.0);
    if part < WHITE {
        Rgb::WHITE
    } else {
        hue((part - WHITE) / (1.0 - WHITE) * LAST_HUE)
    }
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

    /// Three fan out of the first, and seven of the seventh, of which the second has words.
    fn fans() -> Fans {
        let mut fans = Fans::default();
        fans[0] = vec![Vec::new(); 3];
        fans[6] = vec![Vec::new(); 7];
        fans[6][1] = vec![60.0, 50.0, 55.0];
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
        for (icon, count) in [(0, 3), (6, 7)] {
            for i in 0..count {
                let mut dial = Dial::default();
                pointed(&mut dial, icon_turn(icon), RING);
                assert_eq!((dial.fan, dial.edge()), (Some(icon), EDGES[1]));
                // Out from the icon, and then along the fan.
                pointed(&mut dial, icon_turn(icon), (RING + FAN) / 2.0);
                let (from, to) = (icon_turn(icon), choice_turn(icon, count, i));
                for part in 0..=20 {
                    pointed(&mut dial, from + (to - from) * f64::from(part) / 20.0, FAN);
                    assert_eq!(dial.fan, Some(icon), "{icon} {i} {part}");
                }
                assert_eq!(dial.hot, Some(Spot::Choice(i)));
            }
        }
    }

    #[test]
    fn choices_go_clockwise_about_their_icon() {
        let turns: Vec<_> = (0..3).map(|i| choice_turn(3, 3, i)).collect();
        assert_eq!(turns, [69.5, 90.0, 110.5]);
        assert_eq!(choice_turn(5, 1, 0), icon_turn(5));
    }

    #[test]
    fn words_open_from_their_choice_and_close_beside_it() {
        let mut dial = Dial::default();
        pointed(&mut dial, 180.0, RING);
        let of = choice_turn(6, 7, 1);
        assert_eq!(pointed(&mut dial, of, FAN), Some(Spot::Choice(1)));
        assert_eq!((dial.words, dial.edge()), (Some(1), EDGES[2]));
        for (i, (turn, wide)) in words(6, 7, 1, &fans()[6][1]).into_iter().enumerate() {
            for off in [-0.45, 0.0, 0.45] {
                let hot = pointed(&mut dial, turn + off * wide, WORDS);
                assert_eq!(hot, Some(Spot::Word(i)));
            }
        }
        let next = choice_turn(6, 7, 2);
        assert_eq!(pointed(&mut dial, next, FAN), Some(Spot::Choice(2)));
        assert_eq!(dial.words, None);
    }

    #[test]
    fn what_is_open_is_all_in_its_wedge() {
        let mut dial = Dial::default();
        assert!(dial.wedges(&fans()).is_empty());
        pointed(&mut dial, 90.0, RING);
        assert!(dial.wedges(&fans()).is_empty());
        pointed(&mut dial, 180.0, RING);
        pointed(&mut dial, choice_turn(6, 7, 1), FAN);
        let open = dial.wedges(&fans());
        let [fan, words_] = open[..] else {
            panic!("{open:?}")
        };
        // Each icon with its ring.
        let ring = (RINGED / FAN).to_degrees();
        assert!(fan.far[0] < FAN - RINGED && fan.far[1] >= FAN + RINGED);
        assert!(fan.turns[0] < choice_turn(6, 7, 0) - ring);
        assert!(fan.turns[1] > choice_turn(6, 7, 6) + ring);
        for (turn, wide) in words(6, 7, 1, &fans()[6][1]) {
            assert!(turn - wide / 2.0 > words_.turns[0] - 1e-9);
            assert!(turn + wide / 2.0 < words_.turns[1] + 1e-9);
        }
        assert_eq!(words_.far, [EDGES[1], EDGES[2]]);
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
        assert_eq!(dial, Dial::default());
        assert_eq!(pointed(&mut dial, 90.0, RING_TO + 1.0), None);
        // An icon with nothing to fan out closes what another had open.
        pointed(&mut dial, 0.0, RING);
        pointed(&mut dial, 90.0, RING);
        assert_eq!(dial.fan, None);
    }

    #[test]
    fn the_middle_is_turned_toward_the_last_icon() {
        let mut dial = Dial::default();
        assert_eq!(pointed(&mut dial, icon_turn(11), 25.0), Some(Spot::Tool));
        assert_eq!(pointed(&mut dial, icon_turn(5), 25.0), Some(Spot::Other));
        for off in [-80.0, 0.0, 80.0] {
            let hot = pointed(&mut dial, icon_turn(11) + off, BAND);
            assert_eq!(hot, Some(Spot::Line));
        }
        for (turn, color) in [(265.0, Rgb::WHITE), (251.9, hue(0.4)), (91.0, hue(328.0))] {
            let hot = pointed(&mut dial, turn + TILT, BAND);
            let Some(Spot::Color(at)) = hot else {
                panic!("{hot:?}")
            };
            assert!((at - turn).abs() < 1e-6);
            let off = |i: usize| color_at(at).0[i].abs_diff(color.0[i]);
            assert!((0..3).all(|i| off(i) < 4), "{turn}");
        }
    }

    #[test]
    fn it_is_the_same_twice_as_large() {
        let (mut one, mut two) = (Dial::default(), Dial::default());
        for turn in (0..360).step_by(7) {
            // Out and back in, so that fans and words open too.
            for far in [30.0, 66.0, 105.0, 162.0, 206.0, 162.0, 105.0] {
                let p = place(turn.into(), far);
                one.point(&fans(), p, 1.0);
                two.point(&fans(), p * 2.0, 2.0);
                assert_eq!(one, two, "{turn} {far}");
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
