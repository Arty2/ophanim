//! What a gamepad says, and what that means: for a figure while the drawing plays, and
//! otherwise for the pointer.

use std::time::{Duration, Instant};

use crate::geom::Pt;
use crate::play::Controls;
use crate::remote::Act;

/// The buttons, as XInput's bits. The triggers come as buttons too, on bits it leaves free.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Buttons(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Button {
    Up = 0x0001,
    Down = 0x0002,
    Left = 0x0004,
    Right = 0x0008,
    Menu = 0x0010,
    LeftShoulder = 0x0100,
    RightShoulder = 0x0200,
    LeftTrigger = 0x0400,
    RightTrigger = 0x0800,
    A = 0x1000,
    B = 0x2000,
    X = 0x4000,
    Y = 0x8000,
}

impl Buttons {
    pub fn has(self, button: Button) -> bool {
        self.0 & button as u16 != 0
    }

    /// With this one held too, if it `is_held`.
    #[must_use]
    pub fn with(self, button: Button, is_held: bool) -> Self {
        Self(self.0 | if is_held { button as u16 } else { 0 })
    }

    fn cross(self, less: Button, more: Button) -> f64 {
        f64::from(i8::from(self.has(more)) - i8::from(self.has(less)))
    }
}

/// A gamepad as it's held now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pad {
    pub buttons: Buttons,
    /// The sticks, right and down, each way from -1 to 1. At rest they're only about 0.
    pub left: Pt,
    pub right: Pt,
}

/// A stick at rest may be this far off: what XInput advises for the left one.
const RESTS: f64 = 0.24;
/// How far down the stick is to crouch.
const CROUCHES: f64 = 0.6;
/// How far aside the right stick turns what's held.
const TURNS: f64 = 0.5;
/// With the trigger held, the pointer moves at this part of its speed.
const FINE: f64 = 0.2;

fn past_rest(v: f64) -> f64 {
    ((v.abs() - RESTS) / (1.0 - RESTS))
        .clamp(0.0, 1.0)
        .copysign(v)
}

impl Pad {
    /// What a figure that's played is told.
    pub fn controls(&self) -> Controls {
        let b = self.buttons;
        let either = |stick: f64, cross: f64| {
            if cross == 0.0 {
                past_rest(stick)
            } else {
                cross
            }
        };
        let along = either(self.left.y, b.cross(Button::Up, Button::Down));
        Controls {
            across: either(self.left.x, b.cross(Button::Left, Button::Right)),
            along,
            run: b.has(Button::X),
            jump: b.has(Button::A),
            crouch: b.has(Button::LeftTrigger) || along > CROUCHES,
            act: b.has(Button::B),
        }
    }

    /// Whether the shoulders are held, which change who a player is.
    pub fn changes(&self) -> [bool; 2] {
        [Button::LeftShoulder, Button::RightShoulder].map(|b| self.buttons.has(b))
    }

    /// How fast the pointer goes and which way, of its full speed.
    pub fn steer(&self) -> Pt {
        let far = self.left.len();
        let past = past_rest(far);
        if past <= 0.0 {
            return Pt::default();
        }
        let is_fine = self.buttons.has(Button::LeftTrigger);
        // Into a corner a stick can reach past 1.
        self.left * (past / far * if is_fine { FINE } else { 1.0 })
    }

    /// Which way the right stick turns what's held: 1 is clockwise.
    pub fn turn(&self) -> i8 {
        i8::from(self.right.x > TURNS) - i8::from(self.right.x < -TURNS)
    }

    /// Whether the other says something else: a stick that trembles at rest doesn't.
    pub fn differs(&self, other: &Self) -> bool {
        self.buttons != other.buttons
            || self.steer() != other.steer()
            || self.turn() != other.turn()
            || self.controls() != other.controls()
    }

    /// Several as one: what's held on any, and the sticks that are out furthest.
    pub fn merged(pads: impl IntoIterator<Item = Self>) -> Self {
        let further = |a: Pt, b: Pt| if b.len() > a.len() { b } else { a };
        pads.into_iter().fold(Self::default(), |a, b| Self {
            buttons: Buttons(a.buttons.0 | b.buttons.0),
            left: further(a.left, b.left),
            right: further(a.right, b.right),
        })
    }
}

/// Y pressed twice within this is one thing.
const TWICE: Duration = Duration::from_millis(400);
/// While the stick stays aside, what's held turns another step this often.
const AGAIN: Duration = Duration::from_millis(200);

/// Turns presses into what they mean while drawing. A, B and X are the pointer's.
#[derive(Debug)]
pub struct Gestures {
    was: Buttons,
    /// When Y was last pressed.
    dial: Option<Instant>,
    /// Which way it turns, and since when for the next step.
    turning: Option<(i8, Instant)>,
}

impl Default for Gestures {
    fn default() -> Self {
        Self {
            was: Buttons(u16::MAX),
            dial: None,
            turning: None,
        }
    }
}

impl Gestures {
    /// Whether it wasn't held the last time: [`Self::next`] is that time.
    pub fn is_new(&self, now: Buttons, button: Button) -> bool {
        now.has(button) && !self.was.has(button)
    }

    /// What changed since the last time. What's held at first was for something else.
    pub fn next(&mut self, now: Buttons, at: Instant) -> Vec<Act> {
        let mut acts = Vec::new();
        for (button, act) in [
            (Button::LeftShoulder, Act::Undo),
            (Button::RightShoulder, Act::Redo),
            (Button::Left, Act::Aside { left: true }),
            (Button::Right, Act::Aside { left: false }),
            (Button::Up, Act::Thicker),
            (Button::Down, Act::Thinner),
            (Button::Menu, Act::Play),
        ] {
            if self.is_new(now, button) {
                acts.push(act);
            }
        }
        if self.is_new(now, Button::Y) {
            let again = self.dial.take().is_some_and(|t| at - t < TWICE);
            if !again {
                self.dial = Some(at);
            }
            acts.push(if again { Act::Words } else { Act::Dial });
        }
        let is_laser = now.has(Button::RightTrigger);
        if is_laser != self.was.has(Button::RightTrigger) {
            acts.push(Act::Laser(is_laser));
        }
        self.was = now;
        acts
    }

    /// Steps to turn what's held, clockwise: one at once, and more while the stick stays.
    pub fn turn(&mut self, way: i8, at: Instant) -> i8 {
        let is_due = match self.turning {
            Some((was, since)) => was != way || at - since >= AGAIN,
            None => true,
        };
        if way == 0 {
            self.turning = None;
        } else if is_due {
            self.turning = Some((way, at));
            return way;
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    fn held(buttons: &[Button]) -> Buttons {
        buttons
            .iter()
            .fold(Buttons::default(), |all, b| all.with(*b, true))
    }

    fn left(x: f64, y: f64) -> Pad {
        Pad {
            left: pt(x, y),
            ..Pad::default()
        }
    }

    #[test]
    fn a_stick_at_rest_does_nothing() {
        let rests = left(0.1, -0.15);
        assert_eq!(rests.steer(), Pt::default());
        assert!(!rests.differs(&Pad::default()));
        assert!(left(0.5, 0.0).differs(&rests));
    }

    #[test]
    fn a_stick_goes_its_way_from_slow_to_full_speed() {
        assert!(left(0.3, 0.0).steer().x < 0.1);
        let full = left(0.6, -0.8).steer();
        assert!((full.x - 0.6).abs() < 1e-9 && (full.y + 0.8).abs() < 1e-9);
        // A corner isn't faster.
        assert!((left(1.0, 1.0).steer().len() - 1.0).abs() < 1e-9);
        let mut fine = left(1.0, 0.0);
        fine.buttons = held(&[Button::LeftTrigger]);
        assert!((fine.steer().x - FINE).abs() < 1e-9);
    }

    #[test]
    fn a_figure_walks_and_crouches() {
        let walks = left(-1.0, 0.1).controls();
        assert_eq!(
            (walks.across, walks.along, walks.crouch),
            (-1.0, 0.0, false)
        );
        assert!(left(0.0, 0.9).controls().crouch);
        let crossed = Pad {
            buttons: held(&[Button::Right, Button::A]),
            ..left(-1.0, 0.0)
        };
        assert_eq!(crossed.controls().across, 1.0);
        assert!(crossed.controls().jump);
    }

    #[test]
    fn what_is_held_at_first_was_for_something_else() {
        let (mut g, t) = (Gestures::default(), Instant::now());
        let menu = held(&[Button::Menu]);
        assert!(!g.is_new(menu, Button::Menu));
        assert_eq!(g.next(menu, t), [Act::Laser(false)]);
        assert_eq!(g.next(Buttons::default(), t), []);
        assert_eq!(g.next(menu, t), [Act::Play]);
        assert_eq!(g.next(menu, t), []);
    }

    #[test]
    fn y_opens_the_dial_and_twice_the_words() {
        let (mut g, t) = (Gestures::default(), Instant::now());
        let y = held(&[Button::Y]);
        g.next(Buttons::default(), t);
        assert_eq!(g.next(y, t), [Act::Dial]);
        g.next(Buttons::default(), t);
        assert_eq!(g.next(y, t + TWICE / 2), [Act::Words]);
        g.next(Buttons::default(), t);
        assert_eq!(g.next(y, t + TWICE), [Act::Dial]);
    }

    #[test]
    fn what_is_held_turns_in_steps() {
        let (mut g, t) = (Gestures::default(), Instant::now());
        assert_eq!(g.turn(1, t), 1);
        assert_eq!(g.turn(1, t + AGAIN / 2), 0);
        assert_eq!(g.turn(1, t + AGAIN), 1);
        assert_eq!(g.turn(-1, t + AGAIN), -1);
        assert_eq!(g.turn(0, t + AGAIN), 0);
        assert_eq!(g.turn(-1, t + AGAIN), -1);
    }

    #[test]
    fn several_are_one_pointer() {
        let a = Pad {
            buttons: held(&[Button::A]),
            ..left(0.2, 0.0)
        };
        let both = Pad::merged([a, left(0.0, -0.9)]);
        assert!(both.buttons.has(Button::A));
        assert_eq!(both.left, pt(0.0, -0.9));
    }
}
