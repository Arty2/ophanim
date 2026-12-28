//! The Wii Remote's messages: what it's told, what it answers, and what its buttons mean.
//!
//! From <https://wiibrew.org/wiki/Wii_Remote>. Nothing here touches a device, so recorded
//! messages can be played back in tests.

use std::time::{Duration, Instant};

use crate::geom::{Pt, pt};

/// The size of every message, with its number: Windows wants them padded.
pub const MESSAGE: usize = 22;
/// The remote's camera, steps across and down.
pub const CAMERA: [f64; 2] = [1024.0, 768.0];

/// The numbers of the messages.
const LIGHTS: u8 = 0x11;
const MODE: u8 = 0x12;
const CAMERA_CLOCK: u8 = 0x13;
const ASK_STATUS: u8 = 0x15;
const WRITE: u8 = 0x16;
const CAMERA_ON: u8 = 0x1a;
const STATUS: u8 = 0x20;
/// Buttons, acceleration, ten bytes of dots and six from what's plugged into the remote: the
/// only one with all of them.
const EVERYTHING: u8 = 0x37;
/// In a status, that something is plugged into the remote.
const PLUGGED: u8 = 0x02;
/// Where the registers of the camera, and of what's plugged in, are.
const CAMERA_AT: u8 = 0xb0;
const PLUGGED_AT: u8 = 0xa4;
/// The Nunchuk's stick at rest, and about how far it goes from there.
const STICK_REST: f64 = 128.0;
const STICK_REACH: f64 = 90.0;
/// As much of that is the stick at rest, or a thumb on it.
const STICK_STILL: f64 = 0.15;
/// "Send it all the time, not only when something changes", and "switch on".
const ON: u8 = 0x04;
/// The first of the four lights.
const FIRST_LIGHT: u8 = 0x10;
/// A full battery's number.
const FULL: f64 = 200.0;
/// Acceleration at rest, and what gravity adds.
const REST: f64 = 128.0;
const GRAVITY: f64 = 26.0;

/// The buttons, as bits: the first byte the remote sends, then the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Buttons(u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Button {
    Left = 0x0100,
    Right = 0x0200,
    Down = 0x0400,
    Up = 0x0800,
    Plus = 0x1000,
    Two = 0x0001,
    One = 0x0002,
    B = 0x0004,
    A = 0x0008,
    Minus = 0x0010,
    Home = 0x0080,
}

const BUTTONS: [Button; 11] = [
    Button::Left,
    Button::Right,
    Button::Down,
    Button::Up,
    Button::Plus,
    Button::Two,
    Button::One,
    Button::B,
    Button::A,
    Button::Minus,
    Button::Home,
];

impl Buttons {
    pub fn has(self, button: Button) -> bool {
        self.0 & button as u16 != 0
    }

    /// The names of those held.
    pub fn names(self) -> String {
        let held = BUTTONS.iter().filter(|b| self.has(**b));
        held.map(|b| format!("{b:?}")).collect::<Vec<_>>().join(" ")
    }
}

/// What a message says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Report {
    Status {
        /// Of 1.
        battery: f64,
        /// Something is plugged in, which must be told to start: see [`wake_plugged`].
        is_plugged: bool,
    },
    Input(Input),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Input {
    pub buttons: Buttons,
    /// Across, along and up, in g.
    pub motion: [f64; 3],
    /// Up to four infrared dots, in the camera's steps.
    pub dots: [Option<[f64; 2]>; 4],
    pub nunchuk: Option<Nunchuk>,
}

/// The Nunchuk plugged into the remote.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Nunchuk {
    /// Right and down, at most 1 from the middle.
    pub stick: Pt,
    pub c: bool,
    pub z: bool,
}

impl Nunchuk {
    /// `None` when nothing is plugged in, or it isn't awake yet.
    fn read(bytes: &[u8]) -> Option<Self> {
        let [x, y, .., last] = *bytes else {
            return None;
        };
        if bytes.iter().all(|b| *b == bytes[0]) {
            return None;
        }
        let part = |v: u8| (f64::from(v) - STICK_REST) / STICK_REACH;
        // Its up is more.
        let stick = pt(part(x), -part(y));
        let far = stick.len();
        let past = ((far - STICK_STILL) / (1.0 - STICK_STILL)).clamp(0.0, 1.0);
        Some(Self {
            stick: if past > 0.0 {
                stick * (past / far)
            } else {
                Pt::default()
            },
            // A button that's held is a zero.
            z: last & 0x01 == 0,
            c: last & 0x02 == 0,
        })
    }
}

impl Input {
    /// How far the hand is rolled, degrees; `None` while the remote is moved about or points
    /// straight up or down, when gravity doesn't tell.
    pub fn roll(&self) -> Option<f64> {
        let [x, _, z] = self.motion;
        let across = x.hypot(z);
        (0.6..1.4)
            .contains(&across)
            .then(|| x.atan2(z).to_degrees())
    }
}

/// Reads a message; `None` for ones that aren't used.
pub fn read(message: &[u8]) -> Option<Report> {
    let buttons =
        Buttons(u16::from(*message.get(1)? & 0x1f) << 8 | u16::from(*message.get(2)? & 0x9f));
    match message[0] {
        STATUS => Some(Report::Status {
            battery: (f64::from(*message.get(6)?) / FULL).min(1.0),
            is_plugged: message[3] & PLUGGED != 0,
        }),
        EVERYTHING => {
            let motion = message.get(3..6)?;
            let dots = message.get(6..16)?;
            let plugged = message.get(16..22)?;
            Some(Report::Input(Input {
                buttons,
                motion: std::array::from_fn(|i| (f64::from(motion[i]) - REST) / GRAVITY),
                dots: std::array::from_fn(|i| dot(&dots[i / 2 * 5..], i % 2 == 1)),
                nunchuk: Nunchuk::read(plugged),
            }))
        }
        _ => None,
    }
}

/// The first or second of the two dots that share five bytes.
fn dot(pair: &[u8], is_second: bool) -> Option<[f64; 2]> {
    let high = u16::from(pair[2]);
    let (x, y, high) = if is_second {
        (pair[3], pair[4], high)
    } else {
        (pair[0], pair[1], high >> 4)
    };
    let x = u16::from(x) | (high & 0x03) << 8;
    let y = u16::from(y) | (high & 0x0c) << 6;
    // What isn't there is all ones.
    (y < CAMERA[1] as u16).then_some([f64::from(x), f64::from(y)])
}

fn message(number: u8, bytes: &[u8]) -> [u8; MESSAGE] {
    let mut m = [0; MESSAGE];
    m[0] = number;
    m[1..=bytes.len()].copy_from_slice(bytes);
    m
}

/// Writes into the registers of a part of it.
fn write(part: u8, at: u16, bytes: &[u8]) -> [u8; MESSAGE] {
    let [high, low] = at.to_be_bytes();
    let mut m = message(WRITE, &[ON, part, high, low, bytes.len() as u8]);
    m[6..6 + bytes.len()].copy_from_slice(bytes);
    m
}

/// Asks for the battery's state.
pub fn ask_status() -> [u8; MESSAGE] {
    message(ASK_STATUS, &[0])
}

/// Asks for buttons, motion, dots and the Nunchuk. A remote stops sending them after each
/// status it sends by itself, until it's asked again.
pub fn ask_input() -> [u8; MESSAGE] {
    message(MODE, &[ON, EVERYTHING])
}

/// Has the Nunchuk speak plainly: it's told so once each time it's plugged in, a moment
/// apart.
pub fn wake_plugged() -> [[u8; MESSAGE]; 2] {
    [
        write(PLUGGED_AT, 0xf0, &[0x55]),
        write(PLUGGED_AT, 0xfb, &[0x00]),
    ]
}

/// What a newly connected remote is told, in order and a moment apart: the first light on, the
/// camera on at its most sensitive, and send everything.
pub fn greeting() -> Vec<[u8; MESSAGE]> {
    vec![
        message(LIGHTS, &[FIRST_LIGHT]),
        message(CAMERA_CLOCK, &[ON]),
        message(CAMERA_ON, &[ON]),
        write(CAMERA_AT, 0x30, &[0x08]),
        // The most sensitive of the Wii's own settings, for a bar that's far away.
        write(
            CAMERA_AT,
            0x00,
            &[0x07, 0x00, 0x00, 0x71, 0x01, 0x00, 0x72, 0x00, 0x20],
        ),
        write(CAMERA_AT, 0x1a, &[0x1f, 0x03]),
        // Five bytes for two dots, which leaves room for the Nunchuk.
        write(CAMERA_AT, 0x33, &[0x01]),
        write(CAMERA_AT, 0x30, &[0x08]),
        ask_input(),
        ask_status(),
    ]
}

/// What the buttons ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// A, down or up.
    Draw(bool),
    /// B, down or up.
    Erase(bool),
    /// B turned out to be held for an arrow: what it erased comes back.
    TakeBack,
    Undo,
    Redo,
    /// An arrow to the side: turns what's held, or else swaps the tools.
    Aside {
        left: bool,
    },
    PreviousVersion,
    NextVersion,
    Larger,
    Smaller,
    Thicker,
    Thinner,
    /// 2, down or up.
    Laser(bool),
    /// Home, and Home again soon after.
    Dial,
    Words,
    /// 1: play the selected figure.
    Play,
    /// Menu on a gamepad: a menu, or the end of playing.
    Menu,
    /// View on a gamepad: plays, with this player.
    Start(usize),
}

impl Act {
    /// Whether it comes from B or an arrow, which do something else while text is written.
    pub fn is_of_b_or_arrows(self) -> bool {
        match self {
            Self::Erase(_)
            | Self::TakeBack
            | Self::Aside { .. }
            | Self::PreviousVersion
            | Self::NextVersion
            | Self::Larger
            | Self::Smaller
            | Self::Thicker
            | Self::Thinner => true,
            Self::Draw(_)
            | Self::Undo
            | Self::Redo
            | Self::Laser(_)
            | Self::Dial
            | Self::Words
            | Self::Play
            | Self::Menu
            | Self::Start(_) => false,
        }
    }
}

/// Home pressed twice within this is one thing.
const TWICE: Duration = Duration::from_millis(400);

/// Turns presses into what they mean.
#[derive(Debug, Default)]
pub struct Gestures {
    was: Buttons,
    /// When Home was last pressed.
    home: Option<Instant>,
    /// B is held for the arrows: letting go of it does nothing.
    is_shift: bool,
}

impl Gestures {
    /// What changed since the last time, in order.
    pub fn next(&mut self, now: Buttons, at: Instant) -> Vec<Act> {
        let was = std::mem::replace(&mut self.was, now);
        let mut acts = Vec::new();
        for button in BUTTONS {
            let down = now.has(button);
            if was.has(button) == down {
                continue;
            }
            match button {
                Button::A => acts.push(Act::Draw(down)),
                Button::B if down => acts.push(Act::Erase(true)),
                Button::B if std::mem::take(&mut self.is_shift) => {}
                Button::B => acts.push(Act::Erase(false)),
                Button::Two => acts.push(Act::Laser(down)),
                _ if !down => {}
                Button::Minus => acts.push(Act::Undo),
                Button::Plus => acts.push(Act::Redo),
                Button::One => acts.push(Act::Play),
                Button::Home => {
                    let again = self.home.take().is_some_and(|t| at - t < TWICE);
                    if !again {
                        self.home = Some(at);
                    }
                    acts.push(if again { Act::Words } else { Act::Dial });
                }
                Button::Left | Button::Right | Button::Up | Button::Down => {
                    // With A held too it's a drag, which the arrows leave alone.
                    let shift = now.has(Button::B) && !now.has(Button::A);
                    if shift && was.has(Button::B) && !self.is_shift {
                        self.is_shift = true;
                        acts.push(Act::TakeBack);
                    }
                    acts.push(match (button, shift) {
                        (Button::Left, true) => Act::PreviousVersion,
                        (Button::Right, true) => Act::NextVersion,
                        (Button::Up, true) => Act::Larger,
                        (Button::Down, true) => Act::Smaller,
                        (Button::Up, false) => Act::Thicker,
                        (Button::Down, false) => Act::Thinner,
                        (side, _) => Act::Aside {
                            left: side == Button::Left,
                        },
                    });
                }
            }
        }
        acts
    }
}

/// A recording: a line for each message, with when it came in milliseconds.
pub mod recording {
    use std::fmt::Write as _;

    /// The line for a message.
    pub fn line(millis: u128, message: &[u8]) -> String {
        let mut line = format!("{millis}");
        for b in message {
            // Writing to a String can't fail.
            let _ = write!(line, " {b:02x}");
        }
        line.push('\n');
        line
    }

    /// The messages in a recording. Lines that aren't any are left out.
    pub fn read(text: &str) -> Vec<(u128, Vec<u8>)> {
        text.lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let millis = parts.next()?.parse().ok()?;
                let bytes = parts.map(|b| u8::from_str_radix(b, 16));
                Some((millis, bytes.collect::<Result<_, _>>().ok()?))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A and Home held, level, with two dots and a Nunchuk pushed right with Z held, as the
    /// remote sends it.
    const SAMPLE: [u8; MESSAGE] = [
        0x37, 0x00, 0x88, 0x80, 0x80, 0x9a, 0x2c, 0x80, 0x56, 0xd4, 0x82, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xda, 0x80, 0x80, 0x80, 0xb3, 0x02,
    ];

    #[test]
    fn a_message_is_read_and_a_short_one_is_no_trouble() {
        let Some(Report::Input(input)) = read(&SAMPLE) else {
            panic!()
        };
        assert_eq!(input.buttons.names(), "A Home");
        assert_eq!(input.dots[0], Some([300.0, 384.0]));
        assert_eq!(input.dots[1], Some([724.0, 386.0]));
        assert_eq!(input.dots[2], None);
        let nunchuk = input.nunchuk.unwrap();
        assert!(nunchuk.z && !nunchuk.c);
        assert!(nunchuk.stick.dist(pt(1.0, 0.0)) < 1e-9);
        let mut without = SAMPLE;
        without[16..].fill(0);
        assert!(matches!(read(&without), Some(Report::Input(i)) if i.nunchuk.is_none()));
        assert!(input.roll().unwrap().abs() < 1.0);
        for n in 0..SAMPLE.len() {
            assert_eq!(read(&SAMPLE[..n]), None);
        }
        assert_eq!(
            read(&[0x20, 0, 0, 0x02, 0, 0, 100]),
            Some(Report::Status {
                battery: 0.5,
                is_plugged: true
            })
        );
    }

    #[test]
    fn a_recording_plays_back() {
        let text = recording::line(12, &SAMPLE) + "junk\n" + &recording::line(22, &[0x20]);
        let back = recording::read(&text);
        assert_eq!(back, [(12, SAMPLE.to_vec()), (22, vec![0x20])]);
    }

    fn held(buttons: &[Button]) -> Buttons {
        Buttons(buttons.iter().map(|b| *b as u16).sum())
    }

    #[test]
    fn b_with_an_arrow_changes_the_version_and_erases_nothing() {
        let mut g = Gestures::default();
        let t = Instant::now();
        assert_eq!(g.next(held(&[Button::B]), t), [Act::Erase(true)]);
        let both = held(&[Button::B, Button::Right]);
        assert_eq!(g.next(both, t), [Act::TakeBack, Act::NextVersion]);
        assert_eq!(g.next(held(&[Button::B]), t), []);
        assert_eq!(g.next(both, t), [Act::NextVersion]);
        assert_eq!(g.next(held(&[]), t), []);
        assert_eq!(
            g.next(held(&[Button::Right]), t),
            [Act::Aside { left: false }]
        );
    }

    #[test]
    fn home_twice_is_the_words() {
        let mut g = Gestures::default();
        let t = Instant::now();
        let home = held(&[Button::Home]);
        assert_eq!(g.next(home, t), [Act::Dial]);
        g.next(held(&[]), t);
        assert_eq!(g.next(home, t + TWICE / 2), [Act::Words]);
        g.next(held(&[]), t);
        assert_eq!(g.next(home, t + TWICE), [Act::Dial], "a third starts over");
        g.next(held(&[]), t);
        assert_eq!(g.next(home, t + TWICE * 4), [Act::Dial]);
    }
}
