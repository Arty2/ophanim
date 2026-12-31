//! A drawing: the objects on the canvas, back to front.

use std::collections::{HashMap, HashSet, hash_map::Entry};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::dash::Dash;
use crate::form::Form;
use crate::front::{self, Gesture};
use crate::geom::{Bounds, Pt, nearest_on, polyline_distance, pt};
use crate::heads::{self, Heads};
use crate::mesh::View;
use crate::model::{Glass, Model};
use crate::monitors;
use crate::notes::{self, Side};
use crate::outline::is_in;
use crate::paint::{self, Paint};
use crate::picture::{PictureId, Pictures};
use crate::symbol::Symbol;

/// A color, red, green and blue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub const WHITE: Self = Self([255; 3]);

    /// As light as it was dark, and of the same hue: white is black, and red a darker red.
    #[must_use]
    pub fn inverted(self) -> Self {
        let Self(all) = self;
        // Half the sum of the most and the least is the lightness.
        let most = all.into_iter().max().unwrap_or_default();
        let least = all.into_iter().min().unwrap_or_default();
        let by = 255 - i16::from(most) - i16::from(least);
        Self(all.map(|v| (i16::from(v) + by).clamp(0, 255) as u8))
    }
}

/// How an object's outline is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub color: Rgb,
    /// Line width, millimetres.
    pub width: f64,
    #[serde(default, skip_serializing_if = "Dash::is_solid")]
    pub dash: Dash,
    /// The ends of a line that have an arrowhead. New lines have none.
    #[serde(default, skip_serializing_if = "Heads::is_none")]
    pub heads: Heads,
}

impl Style {
    pub(crate) fn is_valid(&self) -> bool {
        self.width > 0.0 && self.width <= REACH
    }
}

/// What an object does while the drawing plays.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    /// Stays, and others rest on it.
    #[default]
    Fixed,
    /// Falls, rolls and is pushed.
    Loose,
    /// Turns freely about this point: a door, a seesaw, a pendulum.
    Hinge(Pt),
    /// Turns by itself about this point.
    Motor(Pt),
    /// Goes back and forth along its length.
    Slider,
    /// Is pushed the way its top points.
    Propeller,
    /// A line that pulls and pushes what its ends are on.
    Spring,
    /// A line that only holds what its ends are on from going farther.
    Rope,
}

/// What someone who's played can do with an object, or how it's among the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    /// It's in the background: everyone passes in front of it.
    Behind,
    /// So is this, and it sways and can be climbed. Seen from above, its line has a length.
    Tree,
    /// Its top is there to stand on, for who jumps onto it.
    Stand,
    /// To sit on, looking from its back to its front.
    Sit,
    /// To sit on, looking either way.
    Perch,
    /// To sit on, seen from the front.
    SitFront,
    /// To lie on, with the head at the first end.
    Lie,
    /// To drive, seen in its window, and to cycle on: toward the second end.
    Drive,
    Ride,
    /// It's someone seen from above, who looks towards the second end.
    Walk,
    /// A door to open, that hangs at the first end.
    Open,
    /// An animal to stroke.
    Stroke,
    /// Something on castors, to push about.
    Push,
    /// Something on a lift, to send up and down.
    Lift,
    /// A canvas to paint on, between its lower left corner and its upper right one.
    Paint,
    /// A fan to turn on and off.
    Blow,
    /// A plant whose leaves are there to pet.
    Pet,
}

/// What an object is for, and the line on it where that's done: a seat, a table's top.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Role {
    pub what: Use,
    pub from: Pt,
    pub to: Pt,
}

/// What's true of an object besides its shape and style.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Traits {
    /// It can't be picked, moved or erased: something to draw over.
    #[serde(skip_serializing_if = "is_false")]
    pub locked: bool,
    /// It's shown faintly.
    #[serde(skip_serializing_if = "is_false")]
    pub faded: bool,
    /// A moving picture that stands still, or a fan that's turned off.
    #[serde(skip_serializing_if = "is_false")]
    pub paused: bool,
    #[serde(skip_serializing_if = "is_fixed")]
    pub motion: Motion,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// Which of the frames that joined Seraphim shows in this screen: only a number, as what
    /// lets it in stays on the PC where it joined ([`crate::link::Frames`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joined: Option<u64>,
    /// Those with the same number are picked and moved together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<u64>,
}

impl Traits {
    fn is_usual(&self) -> bool {
        *self == Self::default()
    }

    /// The same for an object of this shape: what a thing in the room is for depends on how
    /// it's turned.
    pub(crate) fn of(mut self, shape: &Shape) -> Self {
        if shape.model().is_some() {
            self.role = shape.role();
        }
        self
    }

    /// The same once the object's points moved by `f`.
    pub fn map(mut self, f: impl Fn(Pt) -> Pt) -> Self {
        if let Motion::Hinge(at) | Motion::Motor(at) = &mut self.motion {
            *at = f(*at);
        }
        if let Some(role) = &mut self.role {
            (role.from, role.to) = (f(role.from), f(role.to));
        }
        self
    }

    fn is_valid(&self) -> bool {
        let is_motion_valid = match self.motion {
            Motion::Hinge(at) | Motion::Motor(at) => at.is_within(REACH),
            _ => true,
        };
        let is_near = |r: Role| r.from.is_within(REACH) && r.to.is_within(REACH);
        is_motion_valid && self.role.is_none_or(is_near) && self.group.is_none_or(|g| g <= HIGHEST)
    }
}

fn is_fixed(motion: &Motion) -> bool {
    *motion == Motion::Fixed
}

/// How much of a faded object is seen, of 1.
pub const FADED: f64 = 0.3;

/// The highest number an object in a file may have.
const HIGHEST: u64 = u64::MAX / 2;
/// The longest text an object may have, characters.
pub const LONGEST_TEXT: usize = 500;

/// Straight pieces an ellipse is drawn with: under half a pixel off on the largest
/// projection.
const ELLIPSE_SIDES: usize = 128;

/// How far from the origin anything may be, millimetres: a hundred kilometres. What's further
/// comes from a broken file, and drawing it could take forever.
pub const REACH: f64 = 1e8;

/// What an object is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// A freehand line through its points. One point is a dot.
    Stroke { points: Vec<Pt> },
    /// A straight line.
    Line { a: Pt, b: Pt },
    /// A rectangle between two opposite corners, upright but for its `turn` about its middle:
    /// degrees, clockwise.
    Rect {
        a: Pt,
        b: Pt,
        #[serde(default, skip_serializing_if = "is_upright")]
        turn: f64,
    },
    /// A circle or ellipse, filling the rectangle between two opposite corners, turned as one.
    Ellipse {
        a: Pt,
        b: Pt,
        #[serde(default, skip_serializing_if = "is_upright")]
        turn: f64,
    },
    /// Straight sides between corners, closed.
    Polygon { points: Vec<Pt> },
    /// A person, standing or sitting, filling the rectangle between two opposite corners,
    /// turned as one.
    Symbol {
        symbol: Symbol,
        a: Pt,
        b: Pt,
        #[serde(default, skip_serializing_if = "is_upright")]
        turn: f64,
        /// Left and right swapped, before it's turned.
        #[serde(default, skip_serializing_if = "is_false")]
        mirrored: bool,
    },
    /// A picture filling the rectangle between two opposite corners, turned as one.
    Picture {
        picture: PictureId,
        a: Pt,
        b: Pt,
        #[serde(default, skip_serializing_if = "is_upright")]
        turn: f64,
        /// Left and right swapped, before it's turned.
        #[serde(default, skip_serializing_if = "is_false")]
        mirrored: bool,
        /// Dark is shown light and light dark: black lines can't be projected.
        #[serde(default)]
        inverted: bool,
    },
    /// Several lines that are one thing: a chair, a door with its swing.
    Figure { lines: Vec<Vec<Pt>> },
    /// A line of text, filling the rectangle between two opposite corners, turned as one.
    Text {
        text: String,
        a: Pt,
        b: Pt,
        #[serde(default, skip_serializing_if = "is_upright")]
        turn: f64,
    },
    /// A display, with a test pattern on it, turned as one.
    Screen {
        a: Pt,
        b: Pt,
        #[serde(default, skip_serializing_if = "is_upright")]
        turn: f64,
    },
    /// The distance between two points, with its size always beside it.
    Measure { a: Pt, b: Pt },
    /// Something that stands in the room, seen from the front or from above.
    Model(Model),
    /// A note with its middle here, always upright, and what it's on: see [`crate::notes`].
    Note {
        text: String,
        at: Pt,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<ObjectId>,
        #[serde(skip)]
        side: Side,
    },
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_false(value: &bool) -> bool {
    !value
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_upright(turn: &f64) -> bool {
    *turn == 0.0
}

/// Names an object within its drawing. Never used again once its object is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ObjectId(pub u64);

/// One thing on the canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: ObjectId,
    pub style: Style,
    pub shape: Shape,
    #[serde(default, skip_serializing_if = "Traits::is_usual")]
    pub traits: Traits,
    /// What was sprayed on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint: Option<Paint>,
    /// What a monitor is called ([`crate::monitors`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nickname: Option<String>,
}

/// Half the length of the strokes across a measurement's ends, millimetres, and at most this
/// part of its length.
const TICK: f64 = 40.0;
const TICK_PART: f64 = 0.1;

impl Shape {
    /// A standing person yawning, so many seconds after they began to. `None` for others, and
    /// once it's over.
    pub fn yawning(&self, seconds: f64) -> Option<Self> {
        if let Shape::Model(model) = self {
            let lines = model.gesturing(Gesture::yawning, front::YAWN, seconds)?;
            return Some(Shape::Figure { lines });
        }
        self.moving(|symbol, into| symbol.yawning(seconds, into))
    }

    /// The same one waving.
    pub(crate) fn waving(&self, seconds: f64) -> Option<Self> {
        if let Shape::Model(model) = self {
            let lines = model.gesturing(Gesture::waving, front::WAVE, seconds)?;
            return Some(Shape::Figure { lines });
        }
        self.moving(|symbol, into| symbol.waving(seconds, into))
    }

    /// Someone flat with these lines, where they fill their frame, in place of their own.
    fn moving(&self, lines: impl Fn(Symbol, Bounds) -> Option<Vec<Vec<Pt>>>) -> Option<Self> {
        let (symbol, mirrored) = self.person()?;
        let (frame, turn) = (self.frame(), self.turn());
        let mut lines = lines(symbol, frame)?;
        for p in lines.iter_mut().flatten() {
            if mirrored {
                p.x = frame.min.x + frame.max.x - p.x;
            }
            *p = p.turned(turn, frame.center());
        }
        Some(Shape::Figure { lines })
    }

    /// The person it is, standing or sitting, and whether they look the other way.
    pub fn person(&self) -> Option<(Symbol, bool)> {
        match self {
            Shape::Symbol {
                symbol, mirrored, ..
            } => Some((*symbol, *mirrored)),
            Shape::Model(model) => model.person(),
            _ => None,
        }
    }

    /// Whether its left and right are swapped, where that's kept apart from its points.
    fn is_mirrored(&self) -> bool {
        match self {
            Shape::Symbol { mirrored, .. } | Shape::Picture { mirrored, .. } => *mirrored,
            _ => false,
        }
    }

    /// What it is in the room; `None` for what's flat.
    pub fn model(&self) -> Option<&Model> {
        match self {
            Shape::Model(model) => Some(model),
            _ => None,
        }
    }

    /// From where it's seen; `None` for what's flat.
    pub fn view(&self) -> Option<View> {
        self.model().map(Model::view)
    }

    /// What it's for as it is now, if it's in the room: what's flat has only what its traits
    /// say.
    pub fn role(&self) -> Option<Role> {
        self.model().and_then(Model::role)
    }

    /// The same as only its lines, which can go anywhere.
    pub fn flat(&self) -> Self {
        Shape::Figure {
            lines: self.lines(),
        }
    }

    /// Whether it must keep its proportions when it's stretched.
    pub fn is_slanted(&self) -> bool {
        match self {
            Shape::Model(model) => model.is_slanted(),
            _ => self.turn() != 0.0,
        }
    }

    /// The chair of someone who sits, without them; `None` for anything else.
    pub fn emptied(&self) -> Option<Self> {
        match self {
            Shape::Model(model) => model.emptied().map(Self::Model),
            Shape::Symbol {
                symbol: symbol @ Symbol::Sitting,
                turn,
                mirrored,
                ..
            } if *turn == 0.0 => {
                let mut lines = symbol.chair(self.frame());
                let middle = self.frame().center().x;
                for p in lines.iter_mut().flatten().filter(|_| *mirrored) {
                    p.x = 2.0 * middle - p.x;
                }
                Some(Self::Figure { lines })
            }
            _ => None,
        }
    }

    /// What it hides, in pieces without hollows that go round as a [`crate::outline::hull`]
    /// does: things in the room and people do, lines drawn by hand don't.
    pub fn pieces(&self) -> Vec<Vec<Pt>> {
        match self {
            Shape::Model(model) => model.pieces(),
            Shape::Symbol { .. } => self
                .lines()
                .iter()
                .filter(|l| l.first() == l.last())
                .flat_map(|l| crate::outline::triangles(l))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// What's drawn, as lines through points. A closed one ends where it starts.
    pub fn lines(&self) -> Vec<Vec<Pt>> {
        let mut lines = self.upright_lines();
        let turn = self.turn();
        if turn != 0.0 {
            let middle = self.frame().center();
            for p in lines.iter_mut().flatten() {
                *p = p.turned(turn, middle);
            }
        }
        lines
    }

    fn upright_lines(&self) -> Vec<Vec<Pt>> {
        match self {
            Shape::Stroke { points } => vec![points.clone()],
            Shape::Line { a, b } => vec![vec![*a, *b]],
            Shape::Rect { a, b, .. }
            | Shape::Picture { a, b, .. }
            | Shape::Text { a, b, .. }
            | Shape::Screen { a, b, .. } => {
                let [p, q, r, s] = Bounds::of(*a, *b).corners();
                vec![vec![p, q, r, s, p]]
            }
            Shape::Note { .. } => {
                let [p, q, r, s] = self.frame().corners();
                vec![vec![p, q, r, s, p]]
            }
            Shape::Figure { lines } => lines.clone(),
            Shape::Model(model) => model.upright_lines(),
            Shape::Measure { a, b } => {
                let length = a.dist(*b).max(1e-9);
                let out = pt(a.y - b.y, b.x - a.x) * (TICK.min(length * TICK_PART) / length);
                let across = |p: Pt| vec![p - out, p + out];
                vec![vec![*a, *b], across(*a), across(*b)]
            }
            Shape::Ellipse { a, b, .. } => {
                let b = Bounds::of(*a, *b);
                let (c, r) = (b.center(), pt(b.width() / 2.0, b.height() / 2.0));
                let at = |i: usize| {
                    let turn = i as f64 / ELLIPSE_SIDES as f64 * std::f64::consts::TAU;
                    pt(c.x + r.x * turn.cos(), c.y + r.y * turn.sin())
                };
                let mut line: Vec<Pt> = (0..ELLIPSE_SIDES).map(at).collect();
                line.push(line[0]);
                vec![line]
            }
            Shape::Polygon { points } => {
                vec![points.iter().chain(points.first()).copied().collect()]
            }
            Shape::Symbol {
                symbol,
                a,
                b,
                mirrored,
                ..
            } => {
                let frame = Bounds::of(*a, *b);
                let mut lines = symbol.lines(frame);
                if *mirrored {
                    for p in lines.iter_mut().flatten() {
                        p.x = frame.min.x + frame.max.x - p.x;
                    }
                }
                lines
            }
        }
    }

    /// What a screen shows, drawn thinner than its frame: a circle that shows whether it's
    /// stretched, and a cross at its middle. Nothing for other shapes.
    pub fn pattern(&self) -> Vec<Vec<Pt>> {
        let Shape::Screen { a, b, turn } = self else {
            return Vec::new();
        };
        let frame = Bounds::of(*a, *b);
        let c = frame.center();
        let r = frame.width().min(frame.height()) * 0.4;
        let circle = Shape::Ellipse {
            a: c - pt(r, r),
            b: c + pt(r, r),
            turn: 0.0,
        };
        let mut lines = circle.upright_lines();
        let (x, y) = (pt(frame.width() / 2.0, 0.0), pt(0.0, frame.height() / 2.0));
        lines.extend([vec![c - x, c + x], vec![c - y, c + y]]);
        for p in lines.iter_mut().flatten() {
            *p = p.turned(*turn, c);
        }
        lines
    }

    /// Where what it shows is seen, for a screen, and for a monitor that's turned this way.
    pub fn glass(&self) -> Option<Glass> {
        match self {
            Self::Model(model) => model.glass(),
            Self::Screen { a, b, turn } => {
                let frame = Bounds::of(*a, *b);
                let side = |p: Pt| p.turned(*turn, Pt::default());
                Some(Glass {
                    corner: frame.min.turned(*turn, frame.center()),
                    across: side(pt(1.0, 0.0)),
                    down: side(pt(0.0, 1.0)),
                    size: pt(frame.width(), frame.height()),
                    quarter: crate::model::quarter(*turn),
                })
            }
            _ => None,
        }
    }

    /// Distance from `p` to the nearest line.
    pub fn distance(&self, p: Pt) -> f64 {
        self.lines()
            .iter()
            .map(|l| polyline_distance(p, l))
            .fold(f64::INFINITY, f64::min)
    }

    /// How far it's turned, degrees clockwise. Shapes made of points are never turned: their
    /// points are where they are.
    pub fn turn(&self) -> f64 {
        match self {
            Shape::Rect { turn, .. }
            | Shape::Ellipse { turn, .. }
            | Shape::Symbol { turn, .. }
            | Shape::Picture { turn, .. }
            | Shape::Text { turn, .. }
            | Shape::Screen { turn, .. } => *turn,
            Shape::Model(model) => model.tilt(),
            Shape::Stroke { .. }
            | Shape::Line { .. }
            | Shape::Measure { .. }
            | Shape::Figure { .. }
            | Shape::Note { .. }
            | Shape::Polygon { .. } => 0.0,
        }
    }

    /// The upright rectangle around it, without its line's width.
    pub fn bounds(&self) -> Bounds {
        if self.turn() == 0.0 {
            return self.frame();
        }
        Bounds::around(self.lines().into_iter().flatten()).unwrap_or_else(|| self.frame())
    }

    /// The rectangle around its lines as they're drawn: in perspective, some go further than
    /// where it stands.
    pub fn drawn(&self) -> Bounds {
        let bounds = self.bounds();
        if self.model().is_none() {
            return bounds;
        }
        let lines = Bounds::around(self.lines().into_iter().flatten());
        lines.map_or(bounds, |lines| bounds.union(lines))
    }

    /// The rectangle around it as it was before it was turned: its own width and height.
    pub fn frame(&self) -> Bounds {
        match self {
            Shape::Stroke { points } | Shape::Polygon { points } => {
                Bounds::around(points.iter().copied())
                    .unwrap_or_else(|| Bounds::of(Pt::default(), Pt::default()))
            }
            Shape::Figure { lines } => Bounds::around(lines.iter().flatten().copied())
                .unwrap_or_else(|| Bounds::of(Pt::default(), Pt::default())),
            Shape::Model(model) => model.frame(),
            Shape::Note { at, side, .. } => {
                let half = pt(side.0, side.0) * 0.5;
                Bounds::of(*at - half, *at + half)
            }
            Shape::Line { a, b }
            | Shape::Measure { a, b }
            | Shape::Rect { a, b, .. }
            | Shape::Ellipse { a, b, .. }
            | Shape::Symbol { a, b, .. }
            | Shape::Text { a, b, .. }
            | Shape::Screen { a, b, .. }
            | Shape::Picture { a, b, .. } => Bounds::of(*a, *b),
        }
    }

    /// The same shape turned `by` degrees clockwise about `about`.
    pub fn turned(&self, by: f64, about: Pt) -> Self {
        if let Shape::Model(model) = self {
            return Shape::Model(model.turned(by, about));
        }
        let middle = self.frame().center();
        let mut shape = match self {
            Shape::Stroke { .. }
            | Shape::Line { .. }
            | Shape::Measure { .. }
            | Shape::Figure { .. }
            | Shape::Note { .. }
            | Shape::Polygon { .. } => {
                return self.map(|p| p.turned(by, about));
            }
            // It moves around, and then turns where it is.
            _ => self.map(|p| p + middle.turned(by, about) - middle),
        };
        match &mut shape {
            Shape::Rect { a, b, turn } | Shape::Ellipse { a, b, turn } => {
                *turn = (*turn + by).rem_euclid(180.0);
                // Upright again, with its sides swapped.
                if *turn == 90.0 {
                    *turn = 0.0;
                    let (c, half) = (a.lerp(*b, 0.5), (*b - *a) * 0.5);
                    (*a, *b) = (c - pt(half.y, half.x), c + pt(half.y, half.x));
                }
            }
            Shape::Symbol { turn, .. }
            | Shape::Picture { turn, .. }
            | Shape::Text { turn, .. }
            | Shape::Screen { turn, .. } => {
                *turn = (*turn + by).rem_euclid(360.0);
            }
            _ => {}
        }
        shape
    }

    /// The same shape in a mirror: left and right swapped about `about`, or top and bottom if
    /// it's `vertical`.
    pub fn flipped(&self, vertical: bool, about: Pt) -> Self {
        if let Shape::Model(model) = self {
            return Shape::Model(model.flipped(vertical, about));
        }
        let flip = |p: Pt| {
            if vertical {
                pt(p.x, 2.0 * about.y - p.y)
            } else {
                pt(2.0 * about.x - p.x, p.y)
            }
        };
        let mut shape = self.map(flip);
        match &mut shape {
            Shape::Stroke { .. }
            | Shape::Line { .. }
            | Shape::Measure { .. }
            | Shape::Figure { .. }
            | Shape::Model(_)
            | Shape::Note { .. }
            | Shape::Polygon { .. } => {}
            // The same upside down.
            Shape::Rect { turn, .. } | Shape::Ellipse { turn, .. } => {
                *turn = (-*turn).rem_euclid(180.0);
            }
            Shape::Symbol { turn, mirrored, .. } | Shape::Picture { turn, mirrored, .. } => {
                // Swapping top and bottom is swapping left and right, and half a turn.
                let half = if vertical { 180.0 } else { 0.0 };
                *turn = (half - *turn).rem_euclid(360.0);
                *mirrored = !*mirrored;
            }
            // They go to the other side, but nobody could read them in a mirror.
            Shape::Text { turn, .. } | Shape::Screen { turn, .. } => {
                *turn = (-*turn).rem_euclid(360.0);
            }
        }
        shape
    }

    /// The same shape with every point moved by `f`. One that's turned must keep its
    /// proportions.
    pub fn map(&self, f: impl Fn(Pt) -> Pt) -> Self {
        match self {
            Shape::Stroke { points } => Shape::Stroke {
                points: points.iter().map(|p| f(*p)).collect(),
            },
            Shape::Line { a, b } => Shape::Line { a: f(*a), b: f(*b) },
            Shape::Measure { a, b } => Shape::Measure { a: f(*a), b: f(*b) },
            Shape::Model(model) => Shape::Model(model.map(f)),
            Shape::Note { text, at, on, side } => Shape::Note {
                text: text.clone(),
                at: f(*at),
                on: *on,
                side: *side,
            },
            Shape::Figure { lines } => Shape::Figure {
                lines: lines
                    .iter()
                    .map(|l| l.iter().map(|p| f(*p)).collect())
                    .collect(),
            },
            Shape::Text { text, a, b, turn } => Shape::Text {
                text: text.clone(),
                a: f(*a),
                b: f(*b),
                turn: *turn,
            },
            Shape::Screen { a, b, turn } => Shape::Screen {
                a: f(*a),
                b: f(*b),
                turn: *turn,
            },
            Shape::Rect { a, b, turn } => Shape::Rect {
                a: f(*a),
                b: f(*b),
                turn: *turn,
            },
            Shape::Ellipse { a, b, turn } => Shape::Ellipse {
                a: f(*a),
                b: f(*b),
                turn: *turn,
            },
            Shape::Polygon { points } => Shape::Polygon {
                points: points.iter().map(|p| f(*p)).collect(),
            },
            Shape::Symbol {
                symbol,
                a,
                b,
                turn,
                mirrored,
            } => Shape::Symbol {
                symbol: *symbol,
                a: f(*a),
                b: f(*b),
                turn: *turn,
                mirrored: *mirrored,
            },
            Shape::Picture {
                picture,
                a,
                b,
                turn,
                mirrored,
                inverted,
            } => Shape::Picture {
                picture: *picture,
                a: f(*a),
                b: f(*b),
                turn: *turn,
                mirrored: *mirrored,
                inverted: *inverted,
            },
        }
    }

    fn is_valid(&self) -> bool {
        let good = |p: &Pt| p.is_within(REACH);
        match self {
            Shape::Model(model) => model.is_valid(),
            Shape::Polygon { points } => points.len() > 2 && points.iter().all(good),
            Shape::Stroke { points } => !points.is_empty() && points.iter().all(good),
            Shape::Figure { lines } => {
                !lines.is_empty()
                    && lines.iter().all(|l| !l.is_empty())
                    && lines.iter().flatten().all(good)
            }
            Shape::Text { text, a, b, turn } => {
                good(a)
                    && good(b)
                    && turn.is_finite()
                    && !text.is_empty()
                    && text.chars().count() <= LONGEST_TEXT
            }
            Shape::Note { text, at, .. } => good(at) && text.chars().count() <= notes::LONGEST,
            Shape::Line { a, b } | Shape::Measure { a, b } => good(a) && good(b),
            Shape::Rect { a, b, turn }
            | Shape::Ellipse { a, b, turn }
            | Shape::Symbol { a, b, turn, .. }
            | Shape::Screen { a, b, turn }
            | Shape::Picture { a, b, turn, .. } => good(a) && good(b) && turn.is_finite(),
        }
    }
}

impl Shape {
    /// A text that says something else, `ratio` times as wide as high. It starts where it
    /// did, also if it's turned. `None` for what's no text.
    pub(crate) fn with_text(&self, text: String, ratio: f64) -> Option<Self> {
        let Self::Text { a, b, turn, .. } = self else {
            return None;
        };
        let frame = Bounds::of(*a, *b);
        let size = pt(frame.height() * ratio, frame.height());
        let left = pt(frame.min.x, frame.center().y).turned(*turn, frame.center());
        let middle = left + pt(size.x / 2.0, 0.0).turned(*turn, Pt::default());
        Some(Self::Text {
            text,
            a: middle - size * 0.5,
            b: middle + size * 0.5,
            turn: *turn,
        })
    }
}

impl Shape {
    /// What's flat on the wall, seen from elsewhere than the front: in a mirror from behind, a
    /// line from the sides, and aslant in the isometric view. `None` for what's in the room, or
    /// nothing else from there.
    pub fn on_wall(&self, view: View) -> Option<Self> {
        if self.model().is_some() || view.is_drawn_on() {
            return None;
        }
        // Words face whoever looks, from anywhere: only where they are changes.
        if let Self::Text { .. } = self {
            let middle = self.frame().center();
            let by = view.see([middle.x, 0.0, -middle.y]).0 - middle;
            return Some(self.map(|p| p + by));
        }
        let b = self.bounds();
        Some(match view {
            View::Back => self.flipped(false, Pt::default()),
            View::Left | View::Right => {
                let (top, bottom) = (pt(0.0, b.min.y), pt(0.0, b.max.y));
                // It goes the way it was drawn, for its arrowheads.
                let is_up = heads::ends(self).is_some_and(|[from, to]| from.y > to.y);
                let (a, b) = if is_up { (bottom, top) } else { (top, bottom) };
                Self::Line { a, b }
            }
            _ => {
                let mut lines = self.lines();
                if lines.iter().all(|l| l.len() < 2) || matches!(self, Self::Picture { .. }) {
                    let [p, q, r, s] = b.corners();
                    lines = vec![vec![p, q, r, s, p]];
                }
                for p in lines.iter_mut().flatten() {
                    *p = view.see([p.x, 0.0, -p.y]).0;
                }
                match (self, lines.pop()) {
                    // Still a line, which can have arrowheads.
                    (Self::Line { .. } | Self::Stroke { .. }, Some(points)) => {
                        Self::Stroke { points }
                    }
                    (_, last) => {
                        lines.extend(last);
                        Self::Figure { lines }
                    }
                }
            }
        })
    }
}

impl Object {
    /// Whether a file may have it: one that has another isn't opened.
    fn is_valid(&self) -> bool {
        let is_paint = self.paint.as_ref().is_none_or(Paint::is_valid);
        // A little room, should Seraphim allow longer ones some day.
        let is_named = |n: &String| n.chars().count() <= 4 * monitors::LONGEST;
        let is_name = self.nickname.as_ref().is_none_or(is_named);
        self.shape.is_valid()
            && self.traits.is_valid()
            && self.style.is_valid()
            && is_paint
            && is_name
    }

    /// Whether the rectangles around both, with their lines, overlap.
    fn overlaps(&self, o: &Self) -> bool {
        let slack = f64::midpoint(self.style.width, o.style.width);
        self.shape.bounds().meets(&o.shape.bounds(), slack)
    }

    /// Whether it's something seen all over rather than lines.
    fn is_filled(&self) -> bool {
        matches!(
            self.shape,
            Shape::Picture { .. } | Shape::Text { .. } | Shape::Screen { .. } | Shape::Note { .. }
        )
    }

    /// The color it's drawn in. Pictures and notes have others of their own.
    pub fn own_color(&self) -> Option<Rgb> {
        match self.shape {
            Shape::Picture { .. } | Shape::Note { .. } => None,
            _ => Some(self.style.color),
        }
    }

    /// Whether `p` is on the outline, or anywhere on a picture, text, note or screen, give or take
    /// `slack`.
    pub fn hit(&self, p: Pt, slack: f64) -> bool {
        if self.is_filled() {
            let frame = self.shape.frame();
            let p = p.turned(-self.shape.turn(), frame.center());
            return frame.meets(&Bounds::of(p, p), slack);
        }
        self.shape.distance(p) <= slack + self.style.width / 2.0
    }

    /// Whether it's something solid that hides what's behind it at `p`.
    pub fn covers(&self, p: Pt) -> bool {
        let is_near =
            |m: &Model| m.is_slanted() || m.is_eyed() || m.frame().meets(&Bounds::of(p, p), 0.0);
        self.shape
            .model()
            .filter(|m| is_near(m))
            .is_some_and(|m| m.pieces().iter().any(|piece| is_in(piece, p)))
    }

    /// Whether what's behind it can't be seen at `p`.
    fn hides(&self, p: Pt) -> bool {
        !self.traits.faded && self.is_solid_at(p)
    }

    /// Whether `p` is on a part of it that has no hole there.
    fn is_solid_at(&self, p: Pt) -> bool {
        self.covers(p) || (self.is_filled() && self.hit(p, 0.0))
    }

    /// How far `p` is from the nearest line of it that's `seen`, if that's within `slack`.
    fn line_near(&self, p: Pt, slack: f64, seen: impl Fn(Pt) -> bool) -> Option<f64> {
        if self.is_filled() {
            // On it, or else beside it: after every line.
            return self.hit(p, slack).then(|| {
                let is_on = self.hit(p, 0.0);
                if is_on { slack } else { slack + 1.0 }
            });
        }
        let half = self.style.width / 2.0;
        let lines = self.shape.lines();
        let nearest = lines.iter().filter_map(|l| nearest_on(p, l));
        nearest
            .filter(|q| q.dist(p) <= slack + half && seen(*q))
            .map(|q| (q.dist(p) - half).max(0.0))
            .min_by(f64::total_cmp)
    }

    /// Its paint once every point of it went where `f` says.
    pub fn painted(&self, f: impl Fn(Pt) -> Pt) -> Option<Paint> {
        self.paint.as_ref().map(|p| p.map(f))
    }
}

/// To a millionth of a millimetre.
fn rounded(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// Where a point on `was` is once that's become `new`, which has the same kind of shape.
pub(crate) fn carried(was: &Shape, new: &Shape, p: Pt) -> Pt {
    if let (Shape::Model(was), Shape::Model(new)) = (was, new)
        && was.lift() != new.lift()
    {
        return was.lifts(new, p);
    }
    if let (
        Shape::Line { a, b } | Shape::Measure { a, b },
        Shape::Line { a: c, b: d } | Shape::Measure { a: c, b: d },
    ) = (was, new)
    {
        // Along and across the line.
        let (u, v) = (*b - *a, *d - *c);
        let long = (u.x * u.x + u.y * u.y).max(1e-9);
        let q = p - *a;
        let (along, aside) = (q.x * u.x + q.y * u.y, u.x * q.y - u.y * q.x);
        return *c + (v * along + pt(-v.y, v.x) * aside) * (1.0 / long);
    }
    let (from, to) = (was.frame(), new.frame());
    let p = p.turned(-was.turn(), from.center()) - from.center();
    let k = |new: f64, was: f64| if was > 0.0 { new / was } else { 1.0 };
    let p = pt(
        p.x * k(to.width(), from.width()),
        p.y * k(to.height(), from.height()),
    );
    (to.center() + p).turned(new.turn(), to.center())
}

/// Where a note at `p` on something is once that's gone from `was` to `new`.
fn gone_along(was: &Shape, new: &Shape, p: Pt) -> Pt {
    match (was, new) {
        // What's made of points is turned and mirrored with them.
        (Shape::Figure { .. }, Shape::Figure { .. })
        | (Shape::Stroke { .. }, Shape::Stroke { .. })
        | (Shape::Polygon { .. }, Shape::Polygon { .. }) => {
            let (from, to) = (was.lines().concat(), new.lines().concat());
            fitted(&from, &to, p).unwrap_or_else(|| carried(was, new, p))
        }
        _ => {
            let c = was.frame().center();
            let is_mirrored = was.is_mirrored() != new.is_mirrored();
            let back = p.turned(-was.turn(), c);
            let p = if is_mirrored {
                pt(2.0 * c.x - back.x, back.y).turned(was.turn(), c)
            } else {
                p
            };
            carried(was, new, p)
        }
    }
}

/// Where `p` goes if what takes the points of `from` to those of `to`, as nearly as can be,
/// moves, turns, stretches and mirrors all. `None` if they aren't the same points, or on a line.
fn fitted(from: &[Pt], to: &[Pt], p: Pt) -> Option<Pt> {
    if from.len() != to.len() || from.is_empty() {
        return None;
    }
    let middle = |all: &[Pt]| {
        let sum = all.iter().fold(Pt::default(), |sum, p| sum + *p);
        sum * (1.0 / all.len() as f64)
    };
    let (a, b) = (middle(from), middle(to));
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    let (mut along, mut down) = (Pt::default(), Pt::default());
    for (p, q) in from.iter().zip(to) {
        let (p, q) = (*p - a, *q - b);
        xx += p.x * p.x;
        xy += p.x * p.y;
        yy += p.y * p.y;
        along = along + q * p.x;
        down = down + q * p.y;
    }
    let det = xx * yy - xy * xy;
    if det <= 1e-9 * (xx + yy) * (xx + yy) {
        return None;
    }
    let d = p - a;
    let (u, v) = ((d.x * yy - d.y * xy) / det, (d.y * xx - d.x * xy) / det);
    Some(b + along * u + down * v)
}

/// Whether `p` is inside a closed line of any form: a ray from there crosses it an odd number of
/// times.
fn is_around(line: &[Pt], p: Pt) -> bool {
    let sides = line.iter().zip(line.iter().cycle().skip(1));
    let crossed = sides.filter(|(a, b)| {
        (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
    });
    crossed.count() % 2 == 1
}

/// The least that something must be nearer to be before something else, millimetres.
const NEARER: f64 = 1.0;
/// What two must overlap by for one to be before the other.
const OVERLAPS: f64 = 2.0;

/// Where to put objects among the others, front to back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Front,
    /// Past the next one in front that they overlap, so there's something to see.
    Forward,
    Backward,
    Back,
}

/// The objects, back to front.
///
/// Objects are shared, so keeping a copy of a drawing for undo is cheap.
#[derive(Debug, Clone, Default)]
pub struct Drawing {
    objects: Vec<Arc<Object>>,
    next_id: u64,
    /// From where what's in the room is seen.
    view: View,
}

/// Compares the objects. Those shared by both aren't looked into, so comparing a drawing
/// with a recent copy of itself is quick enough for every frame.
impl PartialEq for Drawing {
    fn eq(&self, other: &Self) -> bool {
        self.objects.len() == other.objects.len()
            && self
                .objects
                .iter()
                .zip(&other.objects)
                .all(|(a, b)| Arc::ptr_eq(a, b) || a == b)
    }
}

impl Drawing {
    /// How far notes reach at a view's scale: they're as large as real ones at each.
    pub fn size_notes(&mut self, side: f64) {
        for o in &mut self.objects {
            if let Shape::Note { side: was, .. } = &o.shape
                && was.0 != side
                && let Shape::Note { side: was, .. } = &mut Arc::make_mut(o).shape
            {
                *was = Side(side);
            }
        }
    }

    /// Whether it's a note on one of these, which goes where they go.
    pub fn is_on(&self, note: &Object, ids: &[ObjectId]) -> bool {
        matches!(note.shape, Shape::Note { on: Some(on), .. } if ids.contains(&on))
    }

    /// Has a note be on something, or on nothing.
    pub fn put_on(&mut self, note: ObjectId, what: Option<ObjectId>) {
        let o = self.objects.iter_mut().find(|o| o.id == note);
        if let Some(o) = o
            && let Shape::Note { on, .. } = &o.shape
            && *on != what
            && let Shape::Note { on, .. } = &mut Arc::make_mut(o).shape
        {
            *on = what;
        }
    }

    /// Has the notes that were on something `before`, and still are, go where that went. Those
    /// that were moved themselves only if it `wins`.
    pub fn take_notes_along(&mut self, before: &Self, wins: bool) {
        let mut moved = Vec::new();
        for o in &self.objects {
            let Shape::Note {
                on: Some(on),
                at: now,
                ..
            } = o.shape
            else {
                continue;
            };
            if let Some(Shape::Note { on: was, at, .. }) = before.get(o.id).map(|o| &o.shape)
                && *was == Some(on)
                && (wins || now == *at)
                && let (Some(from), Some(to)) = (before.get(on), self.get(on))
                // Where it's seen from is no change to a model.
                && (from.shape != to.shape || from.shape.view() != to.shape.view())
            {
                moved.push((o.id, gone_along(&from.shape, &to.shape, *at)));
            }
        }
        for (id, to) in moved {
            self.move_note(id, to);
        }
    }

    /// Has the notes that were on `host` `before` be where `f` takes them: a rectangle that's
    /// turned by half doesn't tell.
    pub fn lead_notes(&mut self, before: &Self, host: ObjectId, f: impl Fn(Pt) -> Pt) {
        if !before.has_notes() {
            return;
        }
        for o in before.objects.iter().filter(|o| before.is_on(o, &[host])) {
            if let Shape::Note { at, .. } = o.shape {
                self.move_note(o.id, f(at));
            }
        }
    }

    fn move_note(&mut self, id: ObjectId, to: Pt) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.id == id)
            && let Shape::Note { at, .. } = &mut Arc::make_mut(o).shape
        {
            // There and back again it's where it was.
            *at = pt(rounded(to.x), rounded(to.y));
        }
    }

    fn has_notes(&self) -> bool {
        // They're the last.
        let last = self.objects.last();
        last.is_some_and(|o| matches!(o.shape, Shape::Note { .. }))
    }

    /// Notes are in front of all else, in the order they have.
    fn notes_last(&mut self) {
        let is_note = |o: &Arc<Object>| matches!(o.shape, Shape::Note { .. });
        if !self.objects.is_sorted_by_key(is_note) {
            self.objects.sort_by_key(is_note);
        }
    }

    /// A drawing of objects from a file. `None` if two share an id, or a number in one
    /// makes no sense (no points, a negative width, a place a thousand kilometres away).
    pub fn from_objects(objects: Vec<Object>) -> Option<Self> {
        let mut seen = std::collections::HashSet::with_capacity(objects.len());
        if !objects.iter().all(|o| o.is_valid() && seen.insert(o.id)) {
            return None;
        }
        let last = objects.iter().map(|o| o.id.0).max();
        if last.is_some_and(|n| n > HIGHEST) {
            return None;
        }
        let mut drawing = Self {
            // With room for any more, and none is a guest's while it's played.
            next_id: last.map_or(0, |n| n.saturating_add(1)),
            objects: objects.into_iter().map(Arc::new).collect(),
            view: View::default(),
        };
        drawing.notes_last();
        drawing.tidy_notes();
        Some(drawing)
    }

    pub fn objects(&self) -> &[Arc<Object>] {
        &self.objects
    }

    /// Whether all that's another than in `before` could be read from a file again.
    pub(crate) fn can_follow(&self, before: &Self) -> bool {
        let was: HashSet<_> = before.objects.iter().map(Arc::as_ptr).collect();
        let mut new = self
            .objects
            .iter()
            .filter(|o| !was.contains(&Arc::as_ptr(o)));
        new.all(|o| o.is_valid())
    }

    pub fn get(&self, id: ObjectId) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id).map(|o| &**o)
    }

    /// Puts a new object in front of the others.
    pub fn add(&mut self, style: Style, shape: Shape) -> ObjectId {
        self.add_with(style, shape, Traits::default())
    }

    /// Someone who's only there while it's played.
    pub(crate) fn add_guest(&mut self, id: ObjectId, style: Style, shape: Shape) {
        self.objects.push(Arc::new(Object {
            id,
            style,
            traits: Traits::default().of(&shape),
            shape,
            paint: None,
            nickname: None,
        }));
        self.notes_last();
    }

    /// Puts one right in front of another.
    pub(crate) fn put_after(&mut self, id: ObjectId, behind: ObjectId) {
        let at = |id: ObjectId, all: &[Arc<Object>]| all.iter().position(|o| o.id == id);
        if id == behind || at(behind, &self.objects).is_none() {
            return;
        }
        if let Some(o) = at(id, &self.objects).map(|i| self.objects.remove(i)) {
            let after = at(behind, &self.objects).map_or(self.objects.len(), |i| i + 1);
            self.objects.insert(after, o);
            self.notes_last();
        }
    }

    /// As [`Self::add`], with traits of its own.
    pub fn add_with(&mut self, style: Style, shape: Shape, traits: Traits) -> ObjectId {
        let id = self.new_id();
        let traits = traits.of(&shape);
        self.objects.push(Arc::new(Object {
            id,
            style,
            shape,
            traits,
            paint: None,
            nickname: None,
        }));
        self.notes_last();
        id
    }

    /// Numbers no group has.
    fn free_groups(&self) -> impl Iterator<Item = u64> + use<> {
        let taken: HashSet<_> = self.objects.iter().filter_map(|o| o.traits.group).collect();
        (0..).filter(move |group| !taken.contains(group))
    }

    /// Makes one group of these, or of none of them.
    pub fn set_group(&mut self, ids: &[ObjectId], is_group: bool) {
        let group = self.free_groups().next().filter(|_| is_group);
        self.change_groups(ids, |_| group);
    }

    /// Gives copies groups of their own, apart from those they were copied from.
    pub fn regroup(&mut self, copies: &[ObjectId]) {
        let mut free = self.free_groups();
        let mut known = HashMap::new();
        self.change_groups(copies, |was| {
            let was = was?;
            match known.entry(was) {
                Entry::Occupied(own) => Some(*own.get()),
                Entry::Vacant(own) => Some(*own.insert(free.next()?)),
            }
        });
    }

    fn change_groups(&mut self, ids: &[ObjectId], mut new: impl FnMut(Option<u64>) -> Option<u64>) {
        for o in self.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
            let group = new(o.traits.group);
            if group != o.traits.group {
                Arc::make_mut(o).traits.group = group;
            }
        }
    }

    /// What's mostly inside a line that goes around it, and not locked.
    pub fn caught(&self, around: &[Pt]) -> Vec<ObjectId> {
        let Some(area) = Bounds::around(around.iter().copied()) else {
            return Vec::new();
        };
        let free = self
            .objects
            .iter()
            .filter(|o| !o.traits.locked && self.reaches(o));
        let near = free.filter(|o| area.meets(&o.shape.bounds(), 0.0));
        let is_caught = |o: &&Arc<Object>| {
            let points: Vec<_> = o.shape.lines().into_iter().flatten().collect();
            let inside = points.iter().filter(|p| is_around(around, **p)).count();
            if points.is_empty() {
                is_around(around, o.shape.bounds().center())
            } else {
                2 * inside > points.len()
            }
        };
        near.filter(is_caught).map(|o| o.id).collect()
    }

    /// These and the ones grouped with them.
    pub fn with_groups(&self, mut ids: Vec<ObjectId>) -> Vec<ObjectId> {
        let group = |id: &ObjectId| self.get(*id)?.traits.group;
        let groups: Vec<_> = ids.iter().filter_map(group).collect();
        if !groups.is_empty() {
            let theirs = self.objects.iter().filter(|o| {
                let is_grouped = o.traits.group.is_some_and(|g| groups.contains(&g));
                is_grouped && !ids.contains(&o.id) && self.reaches(o)
            });
            let theirs: Vec<_> = theirs.map(|o| o.id).collect();
            ids.extend(theirs);
        }
        ids
    }

    /// Takes these away, with the notes on them.
    pub fn remove(&mut self, ids: &[ObjectId]) {
        self.objects.retain(|o| {
            let is_on = matches!(o.shape, Shape::Note { on: Some(on), .. } if ids.contains(&on));
            !is_on && !ids.contains(&o.id)
        });
    }

    /// Takes these out, and leaves the notes that are on them.
    pub fn remove_only(&mut self, ids: &[ObjectId]) {
        self.objects.retain(|o| !ids.contains(&o.id));
        self.tidy_notes();
    }

    /// Has the notes on what isn't there be on nothing.
    fn tidy_notes(&mut self) {
        let all = self.objects.iter();
        let hosts: HashSet<_> = all
            .filter(|o| !matches!(o.shape, Shape::Note { .. }))
            .map(|o| o.id)
            .collect();
        let lost = self.objects.iter().filter(
            |o| matches!(o.shape, Shape::Note { on: Some(on), .. } if !hosts.contains(&on)),
        );
        let lost: Vec<_> = lost.map(|o| o.id).collect();
        for id in lost {
            self.put_on(id, None);
        }
    }

    /// Gives an object a new size; what it turns about goes to the same place on it.
    pub fn reshape(&mut self, id: ObjectId, shape: Shape) {
        let Some(o) = self.get(id) else {
            return;
        };
        let f = |p| carried(&o.shape, &shape, p);
        let (traits, paint) = (o.traits.map(f), o.painted(f));
        self.repose(|other| (other.id == id).then(|| (shape.clone(), traits, paint.clone())));
    }

    /// Changes an object's shape, if it's there; what it turns about stays.
    pub fn set_shape(&mut self, id: ObjectId, shape: Shape) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.id == id) {
            let o = Arc::make_mut(o);
            o.traits = o.traits.of(&shape);
            o.shape = shape;
        }
    }

    /// Changes an object's style, if it's there.
    pub fn set_style(&mut self, id: ObjectId, style: Style) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.id == id) {
            Arc::make_mut(o).style = style;
        }
    }

    /// Changes an object's traits, if it's there.
    pub fn set_traits(&mut self, id: ObjectId, traits: Traits) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.id == id) {
            let o = Arc::make_mut(o);
            o.traits = traits.of(&o.shape);
        }
    }

    /// Changes what a monitor is called, if it's there.
    pub fn set_nickname(&mut self, id: ObjectId, name: Option<String>) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.id == id)
            && o.nickname != name
        {
            Arc::make_mut(o).nickname = name;
        }
    }

    /// Changes the paint on an object, if it's there.
    pub fn set_paint(&mut self, id: ObjectId, paint: Option<Paint>) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.id == id)
            && o.paint != paint
        {
            Arc::make_mut(o).paint = paint;
        }
    }

    /// The frontmost object that paint sprayed at `p` goes on. Locked ones are looked through.
    pub fn paintable(&self, p: Pt) -> Option<ObjectId> {
        self.frontmost(|o| !o.traits.locked && paint::can_paint(&o.shape, p))
    }

    /// Sprays a puff on an object, `radius` wide each way. `is_new` starts a spray of its own.
    pub(crate) fn puff(&mut self, id: ObjectId, at: Pt, radius: f64, color: Rgb, is_new: bool) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.id == id) {
            let paint = Arc::make_mut(o).paint.get_or_insert_default();
            paint.puff(at, radius, color, is_new);
        }
    }

    /// Looks at everything in the room from there, if it isn't already: `false` if it was.
    /// What's nearer comes in front of what's farther.
    pub fn aim(&mut self, view: View) -> bool {
        self.view = view;
        let is_other = |o: &Arc<Object>| o.shape.view().is_some_and(|v| v != view);
        if !self.objects.iter().any(is_other) {
            return false;
        }
        self.repose(|o| {
            let model = o.shape.model().filter(|m| m.view() != view)?;
            let shape = Shape::Model(model.clone().aimed(view));
            let f = |p| {
                let p = carried(&o.shape, &shape, p);
                // There and back again it's where it was, to the last bit.
                pt(rounded(p.x), rounded(p.y))
            };
            let (traits, paint) = (o.traits.map(f), o.painted(f));
            Some((shape, traits, paint))
        });
        self.sort_by_nearness();
        true
    }

    /// From where it's seen.
    pub fn view(&self) -> View {
        self.view
    }

    /// Whether something can be taken hold of from here: from the sides what's drawn by hand is
    /// only looked at.
    pub fn is_within_reach(&self, id: ObjectId) -> bool {
        self.get(id).is_some_and(|o| self.reaches(o))
    }

    pub(crate) fn reaches(&self, o: &Object) -> bool {
        self.view.is_drawn_on() || o.shape.model().is_some()
    }

    /// The same with what's flat as it is in `other`: it was only looked at from here.
    #[must_use]
    pub fn with_flat_of(mut self, other: &Self) -> Self {
        self.replace_each(|o| {
            let was = other.objects.iter().find(|w| w.id == o.id)?;
            was.shape.model().is_none().then(|| Arc::clone(was))
        });
        self
    }

    /// As it's seen from here, with what's flat on the wall, where it is.
    #[must_use]
    pub fn on_wall(&self) -> Self {
        let mut seen = self.clone();
        if !self.view.is_drawn_on() {
            seen.repose(|o| {
                let shape = o.shape.on_wall(self.view)?;
                Some((
                    shape,
                    Traits {
                        role: None,
                        ..o.traits
                    },
                    None,
                ))
            });
        }
        seen
    }

    /// Puts what's nearer in front of what's farther, among the places things in the room
    /// have: what's flat stays where it is.
    pub fn sort_by_nearness(&mut self) {
        self.sort_by_near(|o| o.shape.model().map(Model::nearness));
    }

    /// Puts those that `f` has a nearness for in the order of that, among the places they have.
    pub(crate) fn sort_by_near(&mut self, f: impl Fn(&Object) -> Option<f64>) {
        let is_model = |o: &Arc<Object>| f(o).is_some();
        let near = |o: &Arc<Object>| f(o).unwrap_or_default();
        let mut models: Vec<_> = self
            .objects
            .iter()
            .filter(|o| is_model(o))
            .cloned()
            .collect();
        // Those as near as each other are in the same order whoever looks.
        models.sort_by(|a, b| near(a).total_cmp(&near(b)).then(a.id.0.cmp(&b.id.0)));
        let slots = self.objects.iter_mut().filter(|o| is_model(o));
        for (slot, model) in slots.zip(models) {
            *slot = model;
        }
    }

    /// Has things in the room be as near as they're drawn, so that they stay in that order when
    /// they're looked at from elsewhere: on the wall by where they stand, on the floor by what
    /// they count as. Only for the `changed` ones, and those they push on. `backward` ones go
    /// back rather than have the others come forward.
    pub fn stand_apart(&mut self, changed: &[ObjectId], backward: &[ObjectId]) {
        let mut models = self.objects.iter().filter_map(|o| o.shape.model());
        if models.any(|m| m.view() == View::Above) {
            if !backward.is_empty() {
                self.stack(backward);
            }
        } else {
            self.step_apart(changed, backward);
        }
        self.sort_by_nearness();
    }

    fn step_apart(&mut self, changed: &[ObjectId], backward: &[ObjectId]) {
        let models: Vec<_> = self
            .objects
            .iter()
            .filter_map(|o| {
                let m = o.shape.model().filter(|m| m.view().is_level())?;
                Some((o.id, m.nearness(), m.reaches(), o.shape.bounds()))
            })
            .collect();
        // Those that only touch, as they do when they're snapped together, hide nothing.
        let hides = |a: &Bounds, b: &Bounds| a.meets(b, -OVERLAPS);
        let mut places: Vec<f64> = models.iter().map(|m| m.1).collect();
        for i in (0..models.len()).rev() {
            let (id, _, reach, around) = &models[i];
            if !backward.contains(id) {
                continue;
            }
            for k in i + 1..models.len() {
                let (_, _, other, bounds) = &models[k];
                if hides(bounds, around) && places[k] < places[i] + NEARER {
                    places[i] = places[k] - other - reach;
                }
            }
        }
        let mut is_changed: Vec<_> = models.iter().map(|m| changed.contains(&m.0)).collect();
        for i in 1..models.len() {
            for k in 0..i {
                if (is_changed[i] || is_changed[k])
                    && places[i] < places[k] + NEARER
                    && hides(&models[i].3, &models[k].3)
                {
                    places[i] = places[k] + models[k].2 + models[i].2;
                    is_changed[i] = true;
                }
            }
        }
        for ((id, was, ..), y) in models.into_iter().zip(places) {
            if was != y {
                self.change_model(id, |m| m.put_near(y));
            }
        }
    }

    /// On the floor, has these count as so high as their place in the order says.
    fn stack(&mut self, ids: &[ObjectId]) {
        let models = |d: &Self| -> Vec<(ObjectId, f64)> {
            let model = |o: &Arc<Object>| Some((o.id, o.shape.model()?.nearness()));
            d.objects.iter().filter_map(model).collect()
        };
        let order: Vec<_> = models(self).iter().map(|m| m.0).collect();
        for (i, id) in order.iter().enumerate().filter(|(_, id)| ids.contains(id)) {
            let now = models(self);
            let under = i.checked_sub(1).map(|i| now[i].1);
            let mut over = now[i + 1..].iter().filter(|m| !ids.contains(&m.0));
            let to = match (under, over.next().map(|m| m.1)) {
                (Some(under), Some(over)) => f64::midpoint(under, over),
                (Some(under), None) => now[i].1.max(under + NEARER),
                (None, Some(over)) => now[i].1.min(over - NEARER),
                (None, None) => continue,
            };
            self.change_model(*id, |m| m.raised_to(to));
        }
        // Between two of the same height there's no room: those above make some.
        let mut under = f64::NEG_INFINITY;
        for (id, near) in models(self) {
            let near = if near <= under { under + NEARER } else { near };
            self.change_model(id, |m| {
                if m.nearness() < near {
                    m.raised_to(near)
                } else {
                    m
                }
            });
            under = near;
        }
    }

    fn change_model(&mut self, id: ObjectId, change: impl FnOnce(Model) -> Model) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.id == id)
            && let Shape::Model(model) = &o.shape
        {
            let changed = change(model.clone());
            if changed != *model {
                Arc::make_mut(o).shape = Shape::Model(changed);
            }
        }
    }

    /// Has a new thing stand with its back to the wall. Seen from the left or right, where
    /// that's to be seen, it's in the middle of the others.
    pub(crate) fn stand_among(&mut self, id: ObjectId) {
        let model = self.get(id).and_then(|o| o.shape.model());
        let Some(m) = model.filter(|m| m.view().is_level()) else {
            return;
        };
        let near = match m.view() {
            View::Front => m.reaches(),
            View::Back => -m.reaches(),
            _ => {
                let others = self.objects.iter().filter(|o| o.id != id);
                let near = others.filter_map(|o| Some(o.shape.model()?.nearness()));
                let [least, most] = near.fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| {
                    [a.min(v), b.max(v)]
                });
                if least > most {
                    0.0
                } else {
                    f64::midpoint(least, most)
                }
            }
        };
        self.change_model(id, |m| m.put_near(near));
        self.sort_by_nearness();
    }

    /// Moves these objects to the front or back, keeping their order among themselves.
    pub fn reorder(&mut self, ids: &[ObjectId], order: Order) {
        // Backward is forward, seen from behind.
        let behind = matches!(order, Order::Backward | Order::Back);
        if behind {
            self.objects.reverse();
        }
        let is_moving = |o: &Arc<Object>| ids.contains(&o.id);
        let past = match order {
            Order::Front | Order::Back => Some(self.objects.len()),
            Order::Forward | Order::Backward => (0..self.objects.len())
                .find(|i| {
                    let other = &self.objects[*i];
                    !is_moving(other)
                        && self.objects[..*i]
                            .iter()
                            .any(|o| is_moving(o) && o.overlaps(other))
                })
                .map(|i| i + 1),
        };
        if let Some(past) = past {
            let (moving, staying): (Vec<_>, Vec<_>) =
                self.objects.drain(..past).partition(|o| is_moving(o));
            self.objects.splice(..0, staying.into_iter().chain(moving));
        }
        if behind {
            self.objects.reverse();
        }
        self.notes_last();
    }

    /// Replaces each object by the shapes `f` gives for it, in the same place in the
    /// order; `None` leaves it as it is.
    pub fn replace_with(&mut self, mut f: impl FnMut(&Object) -> Option<Vec<Shape>>) {
        let old = std::mem::take(&mut self.objects);
        // What each became that's no longer there, for the notes on it.
        let mut became = HashMap::new();
        for o in old {
            match f(&o) {
                None => self.objects.push(o),
                Some(shapes) => {
                    // Only the largest piece is still what it was: one can't sit on a chair's
                    // leg, and leaves don't sway on their own.
                    let size = |s: &Shape| s.frame().width() + s.frame().height();
                    let largest = shapes.iter().map(size).fold(0.0, f64::max);
                    became.insert(o.id, None);
                    for shape in shapes {
                        let is_largest = size(&shape) >= largest;
                        let role = o.traits.role.filter(|_| is_largest);
                        let traits = Traits { role, ..o.traits };
                        let heads = o.style.heads.left_on(&o.shape, &shape);
                        let style = Style { heads, ..o.style };
                        let id = self.add_with(style, shape, traits);
                        if is_largest {
                            became.insert(o.id, Some(id));
                        }
                    }
                }
            }
        }
        if !became.is_empty() && self.has_notes() {
            let gone = became.iter().filter(|(_, to)| to.is_none());
            let gone: Vec<_> = gone.map(|(id, _)| *id).collect();
            self.remove(&gone);
            for (was, new) in became {
                let on = self.objects.iter().filter(|o| self.is_on(o, &[was]));
                let on: Vec<_> = on.map(|o| o.id).collect();
                on.into_iter().for_each(|note| self.put_on(note, new));
            }
        }
    }

    /// Gives each object the shape, traits and paint `f` has for it; `None` leaves it as it is.
    /// The notes on what moves go along, wherever `f` would have them.
    pub fn repose(&mut self, mut f: impl FnMut(&Object) -> Option<(Shape, Traits, Option<Paint>)>) {
        let before = self.has_notes().then(|| self.clone());
        for o in &mut self.objects {
            if let Some((shape, traits, paint)) = f(o) {
                let o = Arc::make_mut(o);
                (o.traits, o.shape, o.paint) = (traits.of(&shape), shape, paint);
            }
        }
        if let Some(before) = before {
            self.take_notes_along(&before, true);
        }
    }

    /// Puts others in the place of objects, for which `f` gives them.
    pub(crate) fn replace_each(&mut self, mut f: impl FnMut(&Arc<Object>) -> Option<Arc<Object>>) {
        for o in &mut self.objects {
            if let Some(new) = f(o) {
                *o = new;
            }
        }
    }

    /// The object that's seen at `p`: the one with the nearest line there, give or take
    /// `slack`, or else the one whose solid part is there. What's behind that part can't be
    /// picked through it. Locked ones are looked through.
    pub fn hit(&self, p: Pt, slack: f64) -> Option<ObjectId> {
        self.picked(p, slack, |o| !o.traits.locked && self.reaches(o))
    }

    /// As [`Self::hit`], but whatever can be seen there, from any side and locked too.
    pub fn seen_at(&self, p: Pt, slack: f64) -> Option<ObjectId> {
        self.picked(p, slack, |_| true)
    }

    /// This one and all in its color, but for those that are locked. Pictures and notes have
    /// colors of their own, so they're by themselves.
    pub fn in_color_of(&self, id: ObjectId) -> Vec<ObjectId> {
        let this = self.get(id).and_then(Object::own_color);
        let others = self.objects.iter().filter(|o| {
            let is_same = this.is_some() && o.own_color() == this;
            is_same && !o.traits.locked && o.id != id && self.reaches(o)
        });
        std::iter::once(id).chain(others.map(|o| o.id)).collect()
    }

    /// As [`Self::hit`], but only locked ones.
    pub fn hit_locked(&self, p: Pt, slack: f64) -> Option<ObjectId> {
        self.picked(p, slack, |o| o.traits.locked && self.reaches(o))
    }

    fn frontmost(&self, is_it: impl Fn(&Object) -> bool) -> Option<ObjectId> {
        self.objects.iter().rev().find(|o| is_it(o)).map(|o| o.id)
    }

    /// Which of those it `wants` is picked at `p`: see [`Self::hit`].
    fn picked(&self, p: Pt, slack: f64, wants: impl Fn(&Object) -> bool) -> Option<ObjectId> {
        let objects = &self.objects;
        let front = objects.iter().rposition(|o| wants(o) && o.hides(p));
        let mut nearest: Option<(f64, ObjectId)> = None;
        for (i, o) in objects.iter().enumerate().skip(front.unwrap_or(0)) {
            if !wants(o) {
                continue;
            }
            let after = &objects[i + 1..];
            let seen = |q| !after.iter().any(|a| wants(a) && a.hides(q));
            let Some(far) = o.line_near(p, slack, seen) else {
                continue;
            };
            // Of two that are as near, the one in front.
            if nearest.is_none_or(|(best, _)| far <= best) {
                nearest = Some((far, o.id));
            }
        }
        // What's faded hides nothing, and is picked where nothing else is.
        let faded = || {
            let mut all = objects.iter().rev();
            all.find(|o| wants(o) && o.is_solid_at(p)).map(|o| o.id)
        };
        nearest
            .map(|(_, id)| id)
            .or_else(|| front.map(|i| objects[i].id))
            .or_else(faded)
    }

    /// The pictures it shows. One shown twice is there twice.
    pub fn pictures(&self) -> impl Iterator<Item = PictureId> {
        self.objects.iter().filter_map(|o| match &o.shape {
            Shape::Picture { picture, .. } => Some(*picture),
            Shape::Model(model) => model.form(),
            _ => None,
        })
    }

    /// Gives what was read from 3D files what their bytes say. Gives the objects it can't.
    pub(crate) fn link(
        &mut self,
        pictures: &Pictures,
        known: &mut std::collections::HashMap<PictureId, Option<Arc<Form>>>,
    ) -> Vec<ObjectId> {
        let mut lost = Vec::new();
        self.replace_each(|o| {
            let Shape::Model(model) = &o.shape else {
                return None;
            };
            let id = model.form()?;
            let form = known.entry(id).or_insert_with(|| {
                let bytes = pictures.get(id)?;
                Form::from_bytes(bytes).map(Arc::new)
            });
            let Some(form) = form else {
                lost.push(o.id);
                return None;
            };
            let mut model = model.clone();
            model.link(Arc::clone(form));
            let mut new = Object::clone(o);
            new.shape = Shape::Model(model);
            Some(Arc::new(new))
        });
        lost
    }

    /// The rectangle around these objects; `None` if none of them is there.
    pub fn bounds_of(&self, ids: &[ObjectId]) -> Option<Bounds> {
        self.objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .map(|o| o.shape.bounds())
            .reduce(Bounds::union)
    }

    fn new_id(&mut self) -> ObjectId {
        let id = ObjectId(self.next_id);
        self.next_id += 1;
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mirror_swaps_every_point_of_every_shape() {
        let (a, b, turn) = (pt(100.0, -900.0), pt(500.0, 0.0), 30.0);
        let picture = PictureId::of(b"");
        let (mirrored, inverted) = (false, false);
        let symbol = Symbol::Person;
        for shape in [
            Shape::Stroke { points: vec![a, b] },
            Shape::Rect { a, b, turn },
            Shape::Ellipse { a, b, turn },
            Shape::Symbol {
                symbol,
                a,
                b,
                turn,
                mirrored,
            },
            Shape::Picture {
                picture,
                a,
                b,
                turn,
                mirrored,
                inverted,
            },
        ] {
            let about = pt(40.0, 70.0);
            for vertical in [false, true] {
                let flipped = shape.flipped(vertical, about);
                // Each point lands on the mirrored outline.
                for p in shape.lines().into_iter().flatten() {
                    let there = if vertical {
                        pt(p.x, 140.0 - p.y)
                    } else {
                        pt(80.0 - p.x, p.y)
                    };
                    assert!(flipped.distance(there) < 1e-6, "{shape:?} {vertical}");
                }
                let back = flipped.flipped(vertical, about);
                assert!((back.turn() - shape.turn()).abs() < 1e-9);
                assert_eq!(back.bounds(), shape.bounds());
            }
        }
    }

    #[test]
    fn objects_move_among_those_they_overlap() {
        // 0, 1 and 3 overlap; 2 stands apart.
        let mut d = Drawing::default();
        let style = Style {
            color: Rgb::WHITE,
            width: 1.0,
            dash: Dash::Solid,
            heads: crate::heads::Heads::None,
        };
        for x in [0.0, 50.0, 1000.0, 20.0] {
            let (a, b) = (pt(x, 0.0), pt(x + 100.0, 100.0));
            d.add(style, Shape::Rect { a, b, turn: 0.0 });
        }
        let ordered = |ids: &[u64], order: Order| {
            let mut d = d.clone();
            let ids: Vec<_> = ids.iter().copied().map(ObjectId).collect();
            d.reorder(&ids, order);
            d.objects().iter().map(|o| o.id.0).collect::<Vec<_>>()
        };
        assert_eq!(ordered(&[0], Order::Front), [1, 2, 3, 0]);
        assert_eq!(ordered(&[3, 1], Order::Back), [1, 3, 0, 2]);
        assert_eq!(ordered(&[0], Order::Forward), [1, 0, 2, 3]);
        assert_eq!(ordered(&[1], Order::Forward), [0, 2, 3, 1]);
        assert_eq!(ordered(&[3], Order::Backward), [0, 3, 1, 2]);
        assert_eq!(ordered(&[0, 1], Order::Forward), [2, 3, 0, 1]);
        for (ids, order) in [
            (2, Order::Forward),
            (3, Order::Forward),
            (0, Order::Backward),
        ] {
            assert_eq!(ordered(&[ids], order), [0, 1, 2, 3], "nothing to pass");
        }
    }

    #[test]
    fn only_the_largest_piece_keeps_what_it_is_for() {
        let role = Role {
            what: Use::Tree,
            from: Pt::default(),
            to: Pt::default(),
        };
        let traits = Traits {
            role: Some(role),
            ..Traits::default()
        };
        let line = |long: f64| Shape::Line {
            a: Pt::default(),
            b: pt(long, 0.0),
        };
        let mut d = Drawing::default();
        let style = Style {
            color: Rgb::WHITE,
            width: 5.0,
            dash: crate::dash::Dash::Solid,
            heads: crate::heads::Heads::None,
        };
        d.add_with(style, line(100.0), traits);
        d.replace_with(|_| Some(vec![line(20.0), line(70.0)]));
        let roles: Vec<_> = d.objects().iter().map(|o| o.traits.role).collect();
        assert_eq!(roles, [None, Some(role)]);
    }
}
