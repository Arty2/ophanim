//! A drawing: the objects on the canvas, back to front.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::dash::Dash;
use crate::geom::{Bounds, Pt, polyline_distance, pt};
use crate::hand::Hand;
use crate::mesh::View;
use crate::model::Model;
use crate::outline::is_in;
use crate::paint::{self, Paint};
use crate::picture::PictureId;
use crate::symbol::Symbol;

/// A color, red, green and blue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub const WHITE: Self = Self([255; 3]);
}

/// How an object's outline is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub color: Rgb,
    /// Line width, millimetres.
    pub width: f64,
    #[serde(default, skip_serializing_if = "Dash::is_solid")]
    pub dash: Dash,
    #[serde(default, skip_serializing_if = "Hand::is_clean")]
    pub hand: Hand,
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

impl Motion {
    /// The next one round, turning about `at` where it turns. Only a line can be a spring or
    /// a rope.
    pub fn next(self, at: Pt, is_line: bool) -> Self {
        match self {
            Self::Fixed => Self::Loose,
            Self::Loose => Self::Hinge(at),
            Self::Hinge(_) => Self::Motor(at),
            Self::Motor(_) => Self::Slider,
            Self::Slider => Self::Propeller,
            Self::Propeller if is_line => Self::Spring,
            Self::Spring => Self::Rope,
            Self::Propeller | Self::Rope => Self::Fixed,
        }
    }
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
    /// A moving picture that stands still.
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
}

impl Traits {
    fn is_usual(&self) -> bool {
        *self == Self::default()
    }

    /// The same for an object of this shape: what a thing in the room is for depends on how
    /// it's turned.
    fn of(mut self, shape: &Shape) -> Self {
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
        is_motion_valid && self.role.is_none_or(is_near)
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
}

/// Half the length of the strokes across a measurement's ends, millimetres, and at most this
/// part of its length.
const TICK: f64 = 40.0;
const TICK_PART: f64 = 0.1;

impl Shape {
    /// A standing person yawning, so many seconds after they began to. `None` for others, and
    /// once it's over.
    pub fn yawning(&self, seconds: f64) -> Option<Self> {
        if self.view() == Some(View::Above) {
            return None;
        }
        let (symbol, mirrored) = self.person()?;
        let (frame, turn) = (self.frame(), self.turn());
        let mut lines = symbol.yawning(seconds, frame)?;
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
            Shape::Line { a, b } | Shape::Measure { a, b } => good(a) && good(b),
            Shape::Rect { a, b, turn }
            | Shape::Ellipse { a, b, turn }
            | Shape::Symbol { a, b, turn, .. }
            | Shape::Screen { a, b, turn }
            | Shape::Picture { a, b, turn, .. } => good(a) && good(b) && turn.is_finite(),
        }
    }
}

impl Object {
    /// Whether the rectangles around both, with their lines, overlap.
    fn overlaps(&self, o: &Self) -> bool {
        let slack = f64::midpoint(self.style.width, o.style.width);
        self.shape.bounds().meets(&o.shape.bounds(), slack)
    }

    /// Whether it's something seen all over rather than lines.
    fn is_filled(&self) -> bool {
        matches!(
            self.shape,
            Shape::Picture { .. } | Shape::Text { .. } | Shape::Screen { .. }
        )
    }

    /// Whether `p` is on the outline, or anywhere on a picture, text or screen, give or take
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
        let is_near = |m: &Model| m.is_slanted() || m.frame().meets(&Bounds::of(p, p), 0.0);
        self.shape
            .model()
            .filter(|m| is_near(m))
            .is_some_and(|m| m.pieces().iter().any(|piece| is_in(piece, p)))
    }

    /// Its paint once every point of it went where `f` says.
    pub fn painted(&self, f: impl Fn(Pt) -> Pt) -> Option<Paint> {
        self.paint.as_ref().map(|p| p.map(f))
    }
}

/// Where a point on `was` is once that's become `new`, which has the same kind of shape.
fn carried(was: &Shape, new: &Shape, p: Pt) -> Pt {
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
    /// A drawing of objects from a file. `None` if two share an id, or a number in one
    /// makes no sense (no points, a negative width, a place a thousand kilometres away).
    pub fn from_objects(objects: Vec<Object>) -> Option<Self> {
        let mut seen = std::collections::HashSet::with_capacity(objects.len());
        let good = |o: &Object| {
            let is_paint = o.paint.as_ref().is_none_or(Paint::is_valid);
            o.shape.is_valid() && o.traits.is_valid() && o.style.is_valid() && is_paint
        };
        if !objects.iter().all(|o| good(o) && seen.insert(o.id)) {
            return None;
        }
        let last = objects.iter().map(|o| o.id.0).max();
        if last.is_some_and(|n| n > HIGHEST) {
            return None;
        }
        Some(Self {
            // With room for any more, and none is a guest's while it's played.
            next_id: last.map_or(0, |n| n.saturating_add(1)),
            objects: objects.into_iter().map(Arc::new).collect(),
        })
    }

    pub fn objects(&self) -> &[Arc<Object>] {
        &self.objects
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
        }));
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
        }));
        id
    }

    pub fn remove(&mut self, ids: &[ObjectId]) {
        self.objects.retain(|o| !ids.contains(&o.id));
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
        let is_other = |o: &Arc<Object>| o.shape.view().is_some_and(|v| v != view);
        if !self.objects.iter().any(is_other) {
            return false;
        }
        self.repose(|o| {
            let model = o.shape.model().filter(|m| m.view() != view)?;
            let shape = Shape::Model(model.clone().aimed(view));
            let f = |p| carried(&o.shape, &shape, p);
            let (traits, paint) = (o.traits.map(f), o.painted(f));
            Some((shape, traits, paint))
        });
        self.sort_by_nearness();
        true
    }

    /// Puts what's nearer in front of what's farther, among the places things in the room
    /// have: what's flat stays where it is.
    pub fn sort_by_nearness(&mut self) {
        let is_model = |o: &Arc<Object>| o.shape.model().is_some();
        let near = |o: &Arc<Object>| o.shape.model().map_or(0.0, Model::nearness);
        let mut models: Vec<_> = self
            .objects
            .iter()
            .filter(|o| is_model(o))
            .cloned()
            .collect();
        models.sort_by(|a, b| near(a).total_cmp(&near(b)));
        let slots = self.objects.iter_mut().filter(|o| is_model(o));
        for (slot, model) in slots.zip(models) {
            *slot = model;
        }
    }

    /// On the wall, has things in the room stand as far in front of each other as they're
    /// drawn, so that they're in the same order when they're seen from above and back. Only
    /// those that hide one another are moved. `backward` ones go back rather than have the
    /// others come forward.
    pub fn stand_apart(&mut self, backward: &[ObjectId]) {
        /// The least that one must be nearer, millimetres.
        const NEARER: f64 = 1.0;
        let models: Vec<_> = self
            .objects
            .iter()
            .filter_map(|o| {
                let m = o.shape.model().filter(|m| m.view() == View::Front)?;
                Some((o.id, m.from_wall(), m.reaches(), o.shape.bounds()))
            })
            .collect();
        let mut places: Vec<f64> = models.iter().map(|m| m.1).collect();
        for i in (0..models.len()).rev() {
            let (id, _, reach, around) = &models[i];
            if !backward.contains(id) {
                continue;
            }
            for k in i + 1..models.len() {
                let (_, _, other, bounds) = &models[k];
                if bounds.meets(around, 0.0) && places[k] < places[i] + NEARER {
                    places[i] = places[k] - other - reach;
                }
            }
        }
        for i in 1..models.len() {
            for k in 0..i {
                let is_over = models[i].3.meets(&models[k].3, 0.0);
                if is_over && places[i] < places[k] + NEARER {
                    places[i] = places[k] + models[k].2 + models[i].2;
                }
            }
        }
        for ((id, was, ..), y) in models.into_iter().zip(places) {
            if was != y {
                self.put_from_wall(id, y);
            }
        }
    }

    /// Has a thing in the room stand so far from the wall.
    fn put_from_wall(&mut self, id: ObjectId, y: f64) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.id == id)
            && let Shape::Model(model) = &o.shape
        {
            let model = model.clone().put_from_wall(y);
            Arc::make_mut(o).shape = Shape::Model(model);
        }
    }

    /// Has a new thing in the room stand against the wall, if it's seen on one.
    pub(crate) fn stand_against_wall(&mut self, id: ObjectId) {
        let model = self.get(id).and_then(|o| o.shape.model());
        if let Some(m) = model.filter(|m| m.view() == View::Front) {
            let y = m.reaches();
            self.put_from_wall(id, y);
        }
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
    }

    /// Replaces each object by the shapes `f` gives for it, in the same place in the
    /// order; `None` leaves it as it is.
    pub fn replace_with(&mut self, mut f: impl FnMut(&Object) -> Option<Vec<Shape>>) {
        let old = std::mem::take(&mut self.objects);
        for o in old {
            match f(&o) {
                None => self.objects.push(o),
                Some(shapes) => {
                    // Only the largest piece is still what it was: one can't sit on a chair's
                    // leg, and leaves don't sway on their own.
                    let size = |s: &Shape| s.frame().width() + s.frame().height();
                    let largest = shapes.iter().map(size).fold(0.0, f64::max);
                    for shape in shapes {
                        let role = o.traits.role.filter(|_| size(&shape) >= largest);
                        let traits = Traits { role, ..o.traits };
                        self.add_with(o.style, shape, traits);
                    }
                }
            }
        }
    }

    /// Gives each object the shape, traits and paint `f` has for it; `None` leaves it as it is.
    pub fn repose(&mut self, mut f: impl FnMut(&Object) -> Option<(Shape, Traits, Option<Paint>)>) {
        for o in &mut self.objects {
            if let Some((shape, traits, paint)) = f(o) {
                let o = Arc::make_mut(o);
                (o.traits, o.shape, o.paint) = (traits.of(&shape), shape, paint);
            }
        }
    }

    /// The frontmost object with its outline at `p`, give or take `slack`, or that has solid
    /// parts there. Locked ones are looked through.
    pub fn hit(&self, p: Pt, slack: f64) -> Option<ObjectId> {
        self.frontmost(|o| !o.traits.locked && (o.hit(p, slack) || o.covers(p)))
    }

    /// As [`Self::hit`], but only locked ones.
    pub fn hit_locked(&self, p: Pt, slack: f64) -> Option<ObjectId> {
        self.frontmost(|o| o.traits.locked && (o.hit(p, slack) || o.covers(p)))
    }

    fn frontmost(&self, is_it: impl Fn(&Object) -> bool) -> Option<ObjectId> {
        self.objects.iter().rev().find(|o| is_it(o)).map(|o| o.id)
    }

    /// The pictures it shows. One shown twice is there twice.
    pub fn pictures(&self) -> impl Iterator<Item = PictureId> {
        self.objects.iter().filter_map(|o| match o.shape {
            Shape::Picture { picture, .. } => Some(picture),
            _ => None,
        })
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
            hand: Hand::Clean,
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
            hand: crate::hand::Hand::Clean,
        };
        d.add_with(style, line(100.0), traits);
        d.replace_with(|_| Some(vec![line(20.0), line(70.0)]));
        let roles: Vec<_> = d.objects().iter().map(|o| o.traits.role).collect();
        assert_eq!(roles, [None, Some(role)]);
    }
}
