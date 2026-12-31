//! Things that stand in the room, seen on the wall from the front and on the floor from above.
//!
//! Millimetres. In the room x goes right, y from the wall towards the viewer and z up. A
//! drawing goes right and down: on the wall that's x and -z, on the floor x and y.

use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};

use crate::body::Body;
use crate::build::{self, Build};
use crate::drawing::{REACH, Role, Shape, Use};
use crate::eye::Eye;
use crate::form::{Form, Placed, WAYS};
use crate::front::Gesture;
use crate::furniture::{self, Cutout, Ridden};
use crate::geom::{Bounds, Pt, nearest_on, pt};
use crate::grown::Grown;
use crate::letters::{self, Words};
use crate::mesh::{Mesh, Spot, View};
use crate::picture::PictureId;
use crate::sight::Sight;
use crate::solid::Layer;
use crate::still::{Still, still};
use crate::symbol::Symbol;

/// What a model is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Person,
    Sitting,
    Child,
    Cat,
    Dog,
    Tree,
    Chair,
    /// Of steel rod and two shells.
    StackingChair,
    Stool,
    Table,
    /// Of two seats.
    Sofa,
    /// Cushions on steel tubes, on castors, as the sofa.
    InoxChair,
    /// A low one of glass, on castors.
    CoffeeTable,
    Bed,
    Shelf,
    Door,
    /// One that can be pushed about.
    Wall,
    /// One to pin things on, between two posts on castors.
    MovableBoard,
    Car,
    Bicycle,
    Strelitzia,
    Monstera,
    Riser,
    /// Three on castors, with rails.
    Steps,
    /// On its trolley, with a lift.
    Monitor,
    /// A video wall's, which hangs on the wall.
    WallMonitor,
    Easel,
    /// A tripod stand with a tilted plate.
    Stand,
    Lounge,
    Ball,
    Balloon,
    Fan,
    Rocket,
    /// Read from a 3D file.
    Form,
    /// Letters.
    Text,
    /// A plain box, made of a rectangle that was drawn.
    Block,
    /// A cylinder, made of a circle that was drawn on the floor.
    Cylinder,
    /// A cylinder on its side, made of a circle on the wall.
    Roll,
}

impl Kind {
    /// All of them but [`Self::Form`] and [`Self::Text`], which can be anything, and what's
    /// made of flat shapes.
    pub const ALL: [Self; 33] = [
        Self::Person,
        Self::Sitting,
        Self::Child,
        Self::Cat,
        Self::Dog,
        Self::Tree,
        Self::Chair,
        Self::StackingChair,
        Self::Stool,
        Self::Table,
        Self::Sofa,
        Self::InoxChair,
        Self::CoffeeTable,
        Self::Bed,
        Self::Shelf,
        Self::Door,
        Self::Wall,
        Self::MovableBoard,
        Self::Car,
        Self::Bicycle,
        Self::Strelitzia,
        Self::Monstera,
        Self::Riser,
        Self::Steps,
        Self::Monitor,
        Self::WallMonitor,
        Self::Easel,
        Self::Stand,
        Self::Lounge,
        Self::Ball,
        Self::Balloon,
        Self::Fan,
        Self::Rocket,
    ];

    /// Whether it's someone, who's seen through what's in front of them.
    pub fn is_someone(self) -> bool {
        matches!(self, Self::Person | Self::Sitting | Self::Child)
    }

    /// Whether one says how high it is rather than how wide: what lives and what grows.
    pub fn is_known_by_height(self) -> bool {
        self.is_someone()
            || matches!(
                self,
                Self::Cat | Self::Dog | Self::Tree | Self::Strelitzia | Self::Monstera
            )
    }

    /// Whether it's always as wide as it's high for one of its kind: whoever lives, what's
    /// round, and what's made as one, as a fan or a car. What's built to measure, as a table
    /// or a wall, isn't.
    pub fn keeps_proportions(self) -> bool {
        !matches!(
            self,
            Self::Table
                | Self::CoffeeTable
                | Self::Bed
                | Self::Shelf
                | Self::Door
                | Self::Wall
                | Self::MovableBoard
                | Self::Riser
                | Self::Form
                | Self::Block
                | Self::Cylinder
                | Self::Roll
        )
    }

    /// Whether it's made by chance, so that no two are the same.
    pub fn varies(self) -> bool {
        matches!(self, Self::Tree | Self::Strelitzia | Self::Monstera)
    }

    /// Whether there are others of its kind to have in its place.
    pub fn has_others(self) -> bool {
        self.varies() || self.is_monitor() || matches!(self, Self::Person | Self::Child)
    }

    /// Whether it has a screen, which can show something and stand either way up.
    pub fn is_monitor(self) -> bool {
        matches!(self, Self::Monitor | Self::WallMonitor)
    }

    /// Whether it's round, and rolls.
    pub fn is_round(self) -> bool {
        self == Self::Ball
    }

    /// How large it is when it isn't said, millimetres: wide, deep and high.
    pub fn size(self) -> [f64; 3] {
        natural(self, 0).size.map(|v| v * CM)
    }
}

const CM: f64 = 10.0;
/// The least any side may be, millimetres.
const LEAST: f64 = 1e-3;
/// Turned this nearly square to who looks, of 1, only the one side changes when it's
/// stretched.
const SQUARE_ON: f64 = 1e-3;
/// Something is seen from its side rather than from the front or behind when it's turned so
/// that at least this much of its length shows, of 1.
const FROM_SIDE: f64 = 0.5;
/// How near the eye anything comes, of how far that is from what's as large as it is.
const NEAREST: f64 = 0.5;

/// Something in the room. Its lines depend on the [`View`] it's seen from, which isn't part
/// of what it is.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    kind: Kind,
    /// The middle of its foot.
    at: [f64; 3],
    /// Wide, deep and high, before it's turned.
    size: [f64; 3],
    /// About its upright axis, degrees, clockwise seen from above.
    #[serde(default, skip_serializing_if = "is_zero")]
    yaw: f64,
    /// Left and right swapped, before it's turned.
    #[serde(default, skip_serializing_if = "is_false")]
    mirrored: bool,
    /// On the wall, as something that tumbled over: degrees, clockwise.
    #[serde(default, skip_serializing_if = "is_zero")]
    tilt: f64,
    /// How far up its lift is, from 0 to 1.
    #[serde(default, skip_serializing_if = "is_zero")]
    lift: f64,
    /// Whether a monitor's screen stands upright, rather than on its long side.
    #[serde(default, skip_serializing_if = "is_false")]
    portrait: bool,
    /// How many of a movable wall's ends have no board.
    #[serde(default, skip_serializing_if = "is_none_open")]
    open_ends: u8,
    /// How much higher than it is it counts as, seen from above, once it was brought forward or
    /// sent back there, millimetres.
    #[serde(default, skip_serializing_if = "is_zero")]
    raised: f64,
    /// Which one it is, where no two are the same.
    #[serde(default, skip_serializing_if = "is_first")]
    number: u64,
    /// What it is, if it was read from a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    form: Option<Placed>,
    /// What it says, if it's a text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<Words>,
    #[serde(skip)]
    view: View,
    /// The eye it's seen from, if it's in perspective.
    #[serde(skip)]
    eye: Option<Sighted>,
    /// How far what goes round on it has turned, degrees: a fan's blades, or a car's wheels.
    #[serde(skip)]
    turned: f64,
    /// Of a bicycle that's ridden: how far its wheels, pedals and steering have turned.
    #[serde(skip)]
    ridden: Option<Box<Ridden>>,
    /// Worked out when it's first asked for, and shared by its copies.
    #[serde(skip)]
    look: OnceLock<Arc<Look>>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_zero(value: &f64) -> bool {
    *value == 0.0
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
fn is_none_open(ends: &u8) -> bool {
    *ends == 0
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_first(number: &u64) -> bool {
    *number == 0
}

/// Compares what's in the room, not where it's looked at from.
impl PartialEq for Model {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.at == other.at
            && self.size == other.size
            && self.yaw == other.yaw
            && self.mirrored == other.mirrored
            && self.tilt == other.tilt
            && self.lift == other.lift
            && self.portrait == other.portrait
            && self.open_ends == other.open_ends
            && self.raised == other.raised
            // Else what's kept of how it looks is taken for how it is now.
            && self.turned == other.turned
            && self.number == other.number
            && self.form == other.form
            && self.text == other.text
    }
}

/// An eye as it is for one thing, millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sighted {
    /// Right and up of its foot, as it stands upright, and how far before what's as large as
    /// it is.
    at: [f64; 3],
    /// How near that is, from its foot; `None` for its own front.
    plane: Option<f64>,
}

/// Where something flat that shows something is seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glass {
    /// Its top left corner in the drawing.
    pub corner: Pt,
    /// How far a millimetre to the right on it goes in the drawing, and one down.
    pub across: Pt,
    pub down: Pt,
    /// How wide and high it is itself.
    pub size: Pt,
    /// The [`quarter`] it's turned by.
    pub quarter: u8,
}

impl Glass {
    /// The same one with its picture as near to upright as quarter turns get it: a screen
    /// that's turned on its side is a portrait one.
    #[must_use]
    pub fn upright(self) -> Self {
        let Self {
            corner,
            across,
            down,
            size,
            quarter,
        } = self;
        let (wide, high) = (across * size.x, down * size.y);
        let on_side = pt(size.y, size.x);
        let (corner, across, down, size) = match quarter {
            1 => (corner + high, down * -1.0, across, on_side),
            2 => (corner + wide + high, across * -1.0, down * -1.0, size),
            3 => (corner + wide, down, across * -1.0, on_side),
            _ => (corner, across, down, size),
        };
        Self {
            corner,
            across,
            down,
            size,
            quarter: 0,
        }
    }
}

/// How many quarter turns clockwise are nearest to `turn`, degrees. Halfway it's still upright
/// or upside down, not on a side.
pub fn quarter(turn: f64) -> u8 {
    let (sin, cos) = turn.to_radians().sin_cos();
    match (sin.abs() > cos.abs() + 1e-6, sin > 0.0, cos > 0.0) {
        (true, true, _) => 1,
        (true, false, _) => 3,
        (false, _, true) => 0,
        (false, _, false) => 2,
    }
}

/// How a model is seen, from its foot, before it's tilted.
#[derive(Debug)]
struct Look {
    lines: Vec<Vec<Pt>>,
    /// What it hides, in pieces without hollows that go round as a [hull] does.
    ///
    /// [hull]: crate::outline::hull
    pieces: Vec<Vec<Pt>>,
    bounds: Bounds,
}

/// A thing before anyone placed it, in centimetres.
struct Natural {
    /// Where the middle of its foot is, as it's made.
    foot: Spot,
    size: [f64; 3],
}

fn natural(kind: Kind, number: u64) -> Natural {
    if matches!(kind, Kind::Form | Kind::Text) {
        // Nothing's known of it yet.
        return Natural {
            foot: [0.0; 3],
            size: [100.0; 3],
        };
    }
    if let Some(Cutout { front, above, .. }) = furniture::cutout(kind, number) {
        let size = |lines: &[Vec<Pt>]| {
            let around = Bounds::around(lines.iter().flatten().copied());
            around.map_or(pt(1.0, 1.0), |b| pt(b.width(), b.height()))
        };
        let (front, above) = (size(&front.lines), size(&above.lines));
        return Natural {
            foot: [0.0; 3],
            size: [front.x, above.y, front.y],
        };
    }
    let mut mesh = Mesh::new(0.0);
    furniture::build(&mut mesh, kind, 0.0, number);
    Natural::between(mesh.extent())
}

impl Natural {
    fn between([min, max]: [Spot; 2]) -> Self {
        let middle = |i: usize| f64::midpoint(min[i], max[i]);
        Self {
            foot: [middle(0), middle(1), min[2]],
            size: std::array::from_fn(|i| (max[i] - min[i]).max(LEAST)),
        }
    }
}

impl Model {
    /// One standing at `foot`, in its usual size, as it's seen from there. On the floor
    /// `foot` is its middle.
    pub fn new(kind: Kind, view: View, foot: Pt, number: u64) -> Self {
        let at = view.unsee_from(foot, [0.0; 3]);
        Self {
            kind,
            at,
            size: natural(kind, number).size.map(|v| v * CM),
            yaw: 0.0,
            mirrored: false,
            tilt: 0.0,
            lift: 0.0,
            portrait: false,
            open_ends: 0,
            raised: 0.0,
            number,
            form: None,
            text: None,
            view,
            eye: None,
            turned: 0.0,
            ridden: None,
            look: OnceLock::new(),
        }
    }

    /// One read from a file, as [`Self::new`].
    pub fn of_form(id: PictureId, form: Arc<Form>, view: View, foot: Pt) -> Self {
        let mut model = Self::new(Kind::Form, view, foot, 0);
        model.form = Some(Placed {
            id,
            way: 0,
            form: Some(form),
        });
        model.size = model.natural().size.map(|v| v * CM);
        model
    }

    /// A text, as [`Self::new`], with its bottom left at `at` and its letters as large as in a
    /// flat one this high; `None` if there's nothing to see of it.
    pub(crate) fn of_text(text: &str, view: View, at: Pt, high: f64) -> Option<Self> {
        let mut model = Self::new(Kind::Text, view, at, 0);
        let words = Words::new(text.to_owned());
        words.form()?;
        model.text = Some(words);
        let k = letters::scale(high);
        model.size = model.natural().size.map(|v| (v * k).clamp(LEAST, REACH));
        model.at[0] += model.size[0] / 2.0;
        Some(model)
    }

    /// What it says, if it's a text.
    pub fn text(&self) -> Option<&str> {
        self.text.as_ref().map(|t| &*t.text)
    }

    /// What a flat shape is with depth, as deep as its shorter side: a box of a rectangle, and a
    /// cylinder of a circle, or a ball. `None` for other shapes, and where nothing flat is seen
    /// from.
    pub(crate) fn of_flat(shape: &Shape, view: View, is_ball: bool) -> Option<Self> {
        let (kind, turn) = match shape {
            Shape::Rect { turn, .. } if !is_ball => (Kind::Block, *turn),
            Shape::Ellipse { turn, .. } if is_ball => (Kind::Ball, *turn),
            Shape::Ellipse { turn, .. } if view == View::Above => (Kind::Cylinder, *turn),
            Shape::Ellipse { turn, .. } => (Kind::Roll, *turn),
            _ => return None,
        };
        let b = shape.frame();
        let (wide, high) = (b.width(), b.height());
        let short = wide.min(high);
        let (foot, size) = match view {
            View::Front => (pt(b.center().x, b.max.y), [wide, short, high]),
            View::Above => (b.center(), [wide, high, short]),
            _ => return None,
        };
        let model = Self::new(kind, view, foot, 0).sized(size);
        Some(model.turned(turn, b.center()))
    }

    /// The same one saying something else, in letters as large; `None` if there's nothing to
    /// see of it or it isn't a text. It starts where it did.
    pub(crate) fn reworded(&self, text: &str) -> Option<Self> {
        self.text.as_ref()?;
        let words = Words::new(text.to_owned());
        words.form()?;
        let mut new = self.clone();
        new.text = Some(words);
        new.look = OnceLock::new();
        let (was, is) = (self.natural().size, new.natural().size);
        new.size = std::array::from_fn(|i| {
            // Hardly any height or depth says little of how it's stretched.
            let k = self.size[if i == 1 { 2 } else { i }] / was[if i == 1 { 2 } else { i }];
            (is[i] * k).clamp(LEAST, REACH)
        });
        let by = (new.size[0] - self.size[0]) / 2.0;
        let by = if self.mirrored { -by } else { by };
        let (sin, cos) = self.yaw.to_radians().sin_cos();
        new.at[0] += by * cos;
        new.at[1] += by * sin;
        Some(new)
    }

    /// The solid it is and which way up that stands, if it was read from a file or is a text.
    fn solid(&self) -> Option<(&Form, u8)> {
        if let Some(placed) = &self.form {
            return Some((placed.form.as_deref()?, placed.way));
        }
        Some((self.text.as_ref()?.form()?, 0))
    }

    /// The name of its bytes, if it was read from a file.
    pub(crate) fn form(&self) -> Option<PictureId> {
        self.form.as_ref().map(|f| f.id)
    }

    /// Gives it what its bytes say.
    pub(crate) fn link(&mut self, form: Arc<Form>) {
        if let Some(placed) = &mut self.form {
            placed.form = Some(form);
            self.look = OnceLock::new();
        }
    }

    /// Whoever there's no drawing of any more is the usual person, as high, and not as thin or
    /// wide as that one was.
    pub(crate) fn without_gone(&mut self) {
        if self.kind == Kind::Person && build::GONE.contains(&self.number) {
            self.number = 0;
            let is = self.natural();
            let k = self.size[2] / is.size[2];
            self.size = is.size.map(|v| v * k);
            self.look = OnceLock::new();
        }
    }

    /// The same one stood up the next way, if it was read from a file: one says which way is
    /// up, another doesn't. It keeps its scale.
    pub fn stood_up(&self) -> Option<Self> {
        let mut new = self.clone();
        let placed = new.form.as_mut()?;
        placed.way = (placed.way % WAYS + 1) % WAYS;
        let (was, is) = (self.natural(), new.natural());
        // By its longest side: a sheet that lies has hardly any height to go by.
        let longest = (0..3).max_by(|a, b| was.size[*a].total_cmp(&was.size[*b]))?;
        let most = is.size.iter().copied().fold(f64::MIN_POSITIVE, f64::max);
        let k = (self.size[longest] / was.size[longest]).min(REACH / most);
        new.size = is.size.map(|v| (v * k).max(LEAST));
        new.look = OnceLock::new();
        Some(new)
    }

    fn natural(&self) -> Natural {
        let Some((form, way)) = self.solid() else {
            if !self.portrait {
                return natural(self.kind, self.number);
            }
            let mut mesh = Mesh::new(0.0);
            furniture::upright(&mut mesh, self.kind, 0.0, self.number);
            return Natural::between(mesh.extent());
        };
        let mut ends = [[f64::MAX; 3], [f64::MIN; 3]];
        for spot in form.spots(way) {
            for i in 0..3 {
                ends[0][i] = ends[0][i].min(spot[i]);
                ends[1][i] = ends[1][i].max(spot[i]);
            }
        }
        Natural::between(ends)
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn view(&self) -> View {
        self.view
    }

    /// How far it's turned about its upright axis, degrees, clockwise from above.
    pub fn yaw(&self) -> f64 {
        self.yaw
    }

    pub fn is_mirrored(&self) -> bool {
        self.mirrored
    }

    /// How far it's tumbled over on the wall, degrees. From above nothing is.
    ///
    /// It's in the page only from the front and, the other way, from the back.
    pub fn tilt(&self) -> f64 {
        match self.view {
            View::Front => self.tilt,
            View::Back => (-self.tilt).rem_euclid(360.0),
            _ => 0.0,
        }
    }

    /// How far it's turned for who looks, degrees.
    fn seen_yaw(&self) -> f64 {
        self.yaw - self.view.round()
    }

    /// Whether it has a lift, and how far up that is, of 1.
    pub fn lift(&self) -> Option<f64> {
        matches!(self.kind, Kind::Monitor | Kind::Stand).then_some(self.lift)
    }

    /// How large its screen is, inches across, if there are others to have in its place.
    pub fn inches(&self) -> Option<u32> {
        (self.kind == Kind::Monitor).then(|| furniture::screen(self.number).0)
    }

    /// Whether its screen stands upright, if it's a monitor.
    pub fn portrait(&self) -> Option<bool> {
        self.kind.is_monitor().then_some(self.portrait)
    }

    /// The [`quarter`] its front is turned by, from wherever it's seen. What faces sideways is
    /// only tumbled forwards or back.
    pub fn quarter(&self) -> u8 {
        let (sin, cos) = self.tilt.to_radians().sin_cos();
        let across = sin * self.yaw.to_radians().cos();
        // Facing the floor or the ceiling it isn't turned at all.
        if across.hypot(cos) < 1e-6 {
            return 0;
        }
        quarter(across.atan2(cos).to_degrees())
    }

    /// The same one with its screen upright or not, as large as it was. A trolley stays as it
    /// is, and what hangs on the wall turns about its middle.
    #[must_use]
    pub fn with_portrait(&self, portrait: bool) -> Self {
        let mut new = self.clone();
        if self.portrait().is_none_or(|was| was == portrait) {
            return new;
        }
        new.portrait = portrait;
        let (was, is) = (self.natural(), new.natural());
        new.size = std::array::from_fn(|i| is.size[i] * (self.size[i] / was.size[i]));
        if self.kind == Kind::WallMonitor {
            new.at[2] += (self.size[2] - new.size[2]) / 2.0;
        }
        new.look = OnceLock::new();
        new
    }

    /// How many of its ends are open, if it's a movable wall: from none to both.
    pub fn open_ends(&self) -> Option<u8> {
        (self.kind == Kind::Wall).then_some(self.open_ends)
    }

    /// The same one with so many of its ends open, if it's a movable wall.
    #[must_use]
    pub fn with_open_ends(mut self, open: u8) -> Self {
        let open = open.min(furniture::WALL_ENDS);
        if self.open_ends().is_some_and(|was| was != open) {
            self.open_ends = open;
            self.look = OnceLock::new();
        }
        self
    }

    /// Wide, deep and high, before it's turned.
    pub fn size(&self) -> [f64; 3] {
        self.size
    }

    /// A fan with its blades turned that far, degrees.
    pub(crate) fn with_blades(mut self, blades: f64) -> Self {
        self.turned = blades;
        self.look = OnceLock::new();
        self
    }

    /// A bicycle with its wheels, pedals and steering turned that far.
    pub(crate) fn with_ridden(mut self, ridden: Ridden) -> Self {
        self.ridden = Some(Box::new(ridden));
        self.look = OnceLock::new();
        self
    }

    /// Which way its right looks as it's seen, degrees: 0 to the right, 90 to who looks.
    pub(crate) fn heading(&self) -> f64 {
        let own = if self.mirrored { 180.0 } else { 0.0 };
        self.seen_yaw() + own
    }

    /// The same one or, `is_mirrored`, the one in a mirror, on the same foot with its right
    /// looking that way.
    pub(crate) fn headed(mut self, is_mirrored: bool, heading: f64) -> Self {
        let own = if is_mirrored { 180.0 } else { 0.0 };
        self.mirrored = is_mirrored;
        self.yaw = (heading - own + self.view.round()).rem_euclid(360.0);
        self.look = OnceLock::new();
        self
    }

    pub(crate) fn ridden(&self) -> Ridden {
        self.ridden.as_deref().copied().unwrap_or_default()
    }

    /// A car whose wheels have rolled that far ahead over the floor, millimetres: larger ones
    /// turn less. Nothing for what has no wheels that turn.
    pub(crate) fn rolled(mut self, far: f64) -> Option<Self> {
        if self.kind != Kind::Car {
            return None;
        }
        let radius = furniture::CAR_AXLE * self.size[2];
        self.turned = (far / radius).to_degrees().rem_euclid(360.0);
        self.look = OnceLock::new();
        Some(self)
    }

    /// Another of its kind in its place, turned as it is. A tree is just as high; whoever it
    /// is and what's in a pot are as large as they are, and the pot stays as it stands. A
    /// monitor on its trolley has the other screen or that turned, one after the other, and one
    /// on the wall is turned.
    pub fn another(&self) -> Self {
        if let Some(portrait) = self.portrait() {
            let is_first = furniture::screen(self.number) == furniture::screen(0);
            if self.kind != Kind::Monitor || is_first == portrait {
                return self.with_portrait(!portrait);
            }
        }
        let number = match self.kind {
            Kind::Person | Kind::Child => build::next(self.kind == Kind::Child, self.number),
            Kind::Monitor => furniture::next_screen(self.number),
            _ => self.number.wrapping_add(1),
        };
        let mut new = self.clone();
        new.number = number;
        let (was, is) = (self.natural(), new.natural());
        let scale: [f64; 3] = std::array::from_fn(|i| self.size[i] / was.size[i]);
        let k = if self.kind == Kind::Tree {
            // Stretched as this one was, not to its width: a thin tree stays thin.
            self.size[2] / (is.size[2] * scale[2])
        } else {
            1.0
        };
        new.size = std::array::from_fn(|i| is.size[i] * scale[i] * k);
        if self.pot().is_some() {
            // The middle of the leaves is elsewhere now, but that of the pot isn't.
            let by = |i: usize| (is.foot[i] - was.foot[i]) * scale[i];
            let x = if self.mirrored { -by(0) } else { by(0) };
            let (sin, cos) = self.yaw.to_radians().sin_cos();
            new.at[0] += x * cos - by(1) * sin;
            new.at[1] += x * sin + by(1) * cos;
        }
        new.look = OnceLock::new();
        if self.pot().is_some() && self.tilt != 0.0 {
            // It's tilted about its middle, which is elsewhere too.
            let by = self.potted() - new.potted();
            new.at[0] += by.x;
            new.at[2] -= by.y;
        }
        new
    }

    /// The middle of its pot's foot as it's drawn from the front.
    fn potted(&self) -> Pt {
        let front = self.clone().eyed(None).aimed(View::Front);
        let foot = front.place(&front.natural())([0.0; 3]);
        (front.foot() + front.view.see(foot).0).turned(front.tilt, front.middle())
    }

    /// Which one of its kind it is.
    pub(crate) fn number(&self) -> u64 {
        self.number
    }

    /// How high the pot is that it grows in, millimetres, if it's a potted plant.
    pub fn pot(&self) -> Option<f64> {
        matches!(self.kind, Kind::Strelitzia | Kind::Monstera)
            .then(|| furniture::POT * self.size[2] / self.natural().size[2])
    }

    /// Whether it must keep its proportions when it's scaled: seen at a slant, a width is
    /// neither its own nor its depth.
    pub fn is_slanted(&self) -> bool {
        self.tilt() != 0.0 || self.view == View::Isometric || !self.is_square_on()
    }

    fn is_square_on(&self) -> bool {
        let (sin, cos) = self.yaw.to_radians().sin_cos();
        sin.abs() < SQUARE_ON || cos.abs() < SQUARE_ON
    }

    /// The person it is, and whether they look the other way.
    pub fn person(&self) -> Option<(Symbol, bool)> {
        let symbol = match self.kind {
            Kind::Person => Symbol::Person,
            Kind::Sitting => Symbol::Sitting,
            _ => return None,
        };
        Some((symbol, self.is_other_way()))
    }

    /// The chair of someone who sits on one, without them.
    pub fn emptied(&self) -> Option<Self> {
        /// How far to their back its middle is from theirs, millimetres: their feet are in
        /// front of it.
        const BACK: f64 = 166.5;
        if self.kind != Kind::Sitting || self.tilt != 0.0 {
            return None;
        }
        let whole = Kind::Sitting.size();
        let k: [f64; 3] = std::array::from_fn(|i| self.size[i] / whole[i]);
        let chair = Kind::Chair.size();
        let side = if self.mirrored { BACK } else { -BACK } * k[0];
        let (sin, cos) = self.yaw.to_radians().sin_cos();
        let [x, y, z] = self.at;
        Some(Self {
            kind: Kind::Chair,
            at: [x + side * cos, y + side * sin, z],
            size: std::array::from_fn(|i| chair[i] * k[i]),
            look: OnceLock::new(),
            ..self.clone()
        })
    }

    /// Whether its right is seen at the left.
    pub(crate) fn is_other_way(&self) -> bool {
        self.mirrored != (self.seen_yaw().to_radians().cos() < 0.0)
    }

    /// How near it is to who looks: its foot on the wall, its top on the floor.
    pub fn nearness(&self) -> f64 {
        match self.view {
            View::Above => self.at[2] + self.size[2] + self.raised,
            view => view.see(self.at).1,
        }
    }

    /// How near its nearest is to who looks: from above that's its top.
    pub fn nearest(&self) -> f64 {
        match self.view {
            View::Above => self.at[2] + self.size[2],
            view if view.is_level() => self.nearness() + self.reaches(),
            _ => self.nearness(),
        }
    }

    /// The same one, with its foot so near to who looks at it level.
    #[must_use]
    pub(crate) fn put_near(mut self, near: f64) -> Self {
        if self.view.is_level() {
            self.at = self.view.unsee(self.foot(), near);
        }
        self
    }

    /// The same one, that counts as so near seen from above.
    #[must_use]
    pub(crate) fn raised_to(mut self, nearness: f64) -> Self {
        self.raised = nearness - self.at[2] - self.size[2];
        self
    }

    /// Where `p` on its screen goes once its lift is as far up as `new`'s. All that's painted
    /// on it goes with the screen, as paint moves in one piece.
    pub(crate) fn lifts(&self, new: &Self, p: Pt) -> Pt {
        let high = self.size[2] / self.natural().size[2];
        let travel = match self.kind {
            Kind::Stand => furniture::STAND_LIFTS,
            _ => furniture::LIFTS,
        };
        match self.view {
            View::Above => p,
            // As long as it is, isometrically too.
            _ => p - pt(0.0, (new.lift - self.lift) * travel * high),
        }
    }

    /// Where its foot is in the room: right, towards the viewer of the wall, and up.
    pub fn at(&self) -> [f64; 3] {
        self.at
    }

    /// How far its foot is from the wall, to the viewer.
    pub fn from_wall(&self) -> f64 {
        self.at[1]
    }

    /// How far it reaches from its foot towards who looks at it level, and away.
    pub fn reaches(&self) -> f64 {
        let (sin, cos) = self.seen_yaw().to_radians().sin_cos();
        (self.size[0] * sin).abs().max((self.size[1] * cos).abs()) / 2.0
    }

    /// The same one so far from the wall.
    #[must_use]
    pub fn put_from_wall(mut self, y: f64) -> Self {
        self.at[1] = y;
        self
    }

    /// The same one, so near who looks at it from there, where it's seen now.
    pub(crate) fn brought(mut self, view: View, near: f64) -> Self {
        self.at = view.unsee(view.see(self.at).0, near);
        self
    }

    /// The same one seen from elsewhere.
    #[must_use]
    pub fn aimed(mut self, view: View) -> Self {
        if self.view != view {
            self.view = view;
            self.look = OnceLock::new();
        }
        self
    }

    /// The same one in the middle of the room. From above it's upright then, with nothing up:
    /// neither is seen from there.
    pub(crate) fn at_rest(&self) -> Self {
        let mut model = self.clone();
        (model.at, model.raised) = ([0.0; 3], 0.0);
        if model.view == View::Above {
            model.tilt = 0.0;
            model = model.lifted(0.0);
        }
        model
    }

    /// The same one with its lift so far up, from 0 to 1.
    #[must_use]
    pub fn lifted(mut self, lift: f64) -> Self {
        let lift = lift.clamp(0.0, 1.0);
        if self.lift().is_some_and(|was| was != lift) {
            self.lift = lift;
            self.look = OnceLock::new();
        }
        self
    }

    /// The same one, turned so many degrees about its own upright axis.
    #[must_use]
    pub fn spun(mut self, by: f64) -> Self {
        if by != 0.0 {
            self.yaw = (self.yaw + by).rem_euclid(360.0);
            self.look = OnceLock::new();
        }
        self
    }

    /// The same one so wide, deep and high.
    #[must_use]
    fn sized(mut self, size: [f64; 3]) -> Self {
        if self.size != size {
            self.size = size.map(|v| v.abs().max(LEAST));
            self.look = OnceLock::new();
        }
        self
    }

    /// Where its foot is seen.
    pub fn foot(&self) -> Pt {
        self.view.see(self.at).0
    }

    #[must_use]
    fn put(mut self, foot: Pt) -> Self {
        if self.foot() != foot {
            self.at = self.view.unsee_from(foot, self.at);
        }
        self
    }

    /// Every point moved by `f`, which moves, stretches along the drawing's directions, or
    /// both.
    #[must_use]
    pub fn map(&self, f: impl Fn(Pt) -> Pt) -> Self {
        /// How far apart the points are that show how it's stretched, millimetres.
        const APART: f64 = 1000.0;
        /// Less than this is only how numbers are rounded.
        const SAME: f64 = 1e-9;
        let foot = self.foot();
        let to = f(foot);
        let kx = f(foot + pt(APART, 0.0)).dist(to) / APART;
        let ky = f(foot + pt(0.0, APART)).dist(to) / APART;
        let near = |a: f64, b: f64| (a - b).abs() <= SAME * a.abs().max(1.0);
        let [w, d, h] = self.size;
        let moved = self.clone().put(to);
        if near(kx, 1.0) && near(ky, 1.0) {
            return moved;
        }
        if near(kx, ky) {
            return moved.sized([w * kx, d * kx, h * kx]);
        }
        let is_across = self.seen_yaw().to_radians().sin().abs() > 0.5;
        let is_square_on = self.is_square_on();
        moved.sized(match self.view {
            View::Isometric => {
                let k = (kx * ky).sqrt();
                [w * k, d * k, h * k]
            }
            View::Above if !is_square_on => {
                let k = (kx * ky).sqrt();
                [w * k, d * k, h]
            }
            View::Above if is_across => [w * ky, d * kx, h],
            View::Above => [w * kx, d * ky, h],
            _ if !is_square_on => [w * kx, d * kx, h * ky],
            _ if is_across => [w, d * kx, h * ky],
            _ => [w * kx, d, h * ky],
        })
    }

    /// Turned clockwise about a point of the drawing: from the front and the back it tumbles,
    /// on the floor it turns about its upright axis. So it does where it's neither, in its place.
    #[must_use]
    pub fn turned(&self, by: f64, about: Pt) -> Self {
        if by == 0.0 {
            // Where its middle is would be worked out for nothing.
            return self.clone();
        }
        match self.view {
            View::Front | View::Back => {
                let middle = self.frame().center();
                let foot = self.foot() + middle.turned(by, about) - middle;
                let mut model = self.clone().put(foot);
                let by = if self.view == View::Back { -by } else { by };
                model.tilt = (model.tilt + by).rem_euclid(360.0);
                model
            }
            View::Left | View::Right | View::Isometric => self.clone().spun(by),
            View::Above => {
                let foot = self.foot().turned(by, about);
                self.clone().put(foot).spun(by)
            }
        }
    }

    /// In a mirror: left and right swapped, or up and down in the drawing if `vertical`.
    #[must_use]
    pub fn flipped(&self, vertical: bool, about: Pt) -> Self {
        let middle = self.frame().center();
        let foot = self.foot();
        let mut model = self.clone();
        model.look = OnceLock::new();
        model.mirrored = !self.mirrored;
        model.yaw = (2.0 * self.view.round() - self.yaw).rem_euclid(360.0);
        match (vertical, self.view) {
            (false, view) => {
                if matches!(view, View::Front | View::Back) {
                    model.tilt = (-self.tilt).rem_euclid(360.0);
                }
                model.put(pt(2.0 * about.x - foot.x, foot.y))
            }
            // Up and down are swapped as left and right are, and half a turn.
            (true, View::Above) => {
                model.yaw = (180.0 - self.yaw).rem_euclid(360.0);
                model.put(pt(foot.x, 2.0 * about.y - foot.y))
            }
            // It can't lie that way.
            (true, View::Left | View::Right | View::Isometric) => self.clone(),
            (true, View::Front | View::Back) => {
                model.tilt = (180.0 - self.tilt).rem_euclid(360.0);
                // It turns about its middle, which is where that's mirrored to.
                let was = model.frame().center();
                let to = pt(middle.x, 2.0 * about.y - middle.y);
                let foot = model.foot() + to - was;
                model.put(foot)
            }
        }
    }

    pub(crate) fn is_valid(&self) -> bool {
        self.at.iter().all(|v| v.abs() <= REACH)
            && self.size.iter().all(|v| (LEAST..=REACH).contains(v))
            && self.yaw.is_finite()
            && self.tilt.is_finite()
            && (0.0..=1.0).contains(&self.lift)
            && self.open_ends <= furniture::WALL_ENDS
            && self.raised.abs() <= REACH
            && (self.kind == Kind::Form) == self.form.is_some()
            && match &self.text {
                None => self.kind != Kind::Text,
                Some(words) => {
                    self.kind == Kind::Text
                        && words.text.chars().count() <= letters::LONGEST
                        && words.form().is_some()
                }
            }
    }

    /// The rectangle around it before it's tilted.
    pub fn frame(&self) -> Bounds {
        let foot = self.foot();
        let b = self.look().bounds;
        Bounds {
            min: foot + b.min,
            max: foot + b.max,
        }
    }

    /// The lines of a standing person so many seconds into a gesture that lasts so long, where
    /// they are and as they're turned. `None` once it's over, for all else, and from above.
    pub(crate) fn gesturing(
        &self,
        gesture: fn(f64) -> Gesture,
        lasts: f64,
        seconds: f64,
    ) -> Option<Vec<Vec<Pt>>> {
        /// How long they take to go over from their own lines and back, seconds: the body with
        /// bones has slightly other hips. Gestures begin no sooner.
        const GOES_OVER: f64 = 0.2;
        /// How far from their own lines those are at most, millimetres.
        const MOST: f64 = 20.0;
        let is_on = (0.0..lasts).contains(&seconds);
        if !is_on || self.kind != Kind::Person || self.view == View::Above {
            return None;
        }
        let side = if self.mirrored { -1.0 } else { 1.0 };
        let sight = Sight::of(self.view, self.seen_yaw() * side);
        let build = Build::drawn(false, self.number);
        let of = |gesture| {
            let mut lines = Body::standing(build, gesture, sight);
            for p in lines.iter_mut().flatten() {
                *p = pt(p.x * side, -p.y);
            }
            lines
        };
        let around = |lines: &[Vec<Pt>]| Bounds::around(lines.iter().flatten().copied());
        let (was, own) = (
            around(&of(Gesture::default()))?,
            around(&self.look().lines)?,
        );
        let k = pt(own.width() / was.width(), own.height() / was.height());
        let mut lines = of(gesture(seconds));
        let still = 1.0 - (seconds.min(lasts - seconds) / GOES_OVER).min(1.0);
        for p in lines.iter_mut().flatten() {
            let from = *p - was.min;
            *p = own.min + pt(from.x * k.x, from.y * k.y);
            if still > 0.0 {
                let sides = self.look().lines.iter().flat_map(|line| line.windows(2));
                let near = sides.filter_map(|s| nearest_on(*p, s));
                let near = near.min_by(|a, b| a.dist(*p).total_cmp(&b.dist(*p)));
                if let Some(near) = near.filter(|near| near.dist(*p) < MOST) {
                    *p = p.lerp(near, still);
                }
            }
        }
        Some(self.moved(&lines))
    }

    fn moved(&self, lines: &[Vec<Pt>]) -> Vec<Vec<Pt>> {
        let foot = self.foot();
        let tilt = self.tilt();
        let middle = self.frame().center();
        let to = |p: &Pt| {
            let p = foot + *p;
            if tilt == 0.0 {
                p
            } else {
                p.turned(tilt, middle)
            }
        };
        lines.iter().map(|l| l.iter().map(to).collect()).collect()
    }

    /// What's drawn of it before it's tilted.
    pub(crate) fn upright_lines(&self) -> Vec<Vec<Pt>> {
        let foot = self.foot();
        let to = |p: &Pt| foot + *p;
        let lines = &self.look().lines;
        lines.iter().map(|l| l.iter().map(to).collect()).collect()
    }

    /// What it hides, in pieces without hollows that go round as a [`crate::outline::hull`]
    /// does.
    pub fn pieces(&self) -> Vec<Vec<Pt>> {
        self.moved(&self.look().pieces)
    }

    /// The four corners of where it stands, looked down on, in order around it, or else of its
    /// frame.
    pub fn corners(&self) -> [Pt; 4] {
        if self.view.is_level() {
            let b = self.frame();
            return b.corners().map(|p| p.turned(self.tilt(), b.center()));
        }
        let [w, d, _] = self.size.map(|v| v / 2.0);
        [pt(-w, -d), pt(w, -d), pt(w, d), pt(-w, d)].map(|p| {
            let p = p.turned(self.yaw, Pt::default());
            self.foot() + self.view.see([p.x, p.y, 0.0]).0
        })
    }

    /// The lines that its own sides hide, from its foot; none of what's drawn by hand. See
    /// [`Self::placed`].
    pub(crate) fn hidden(&self) -> Vec<Vec<Pt>> {
        // From above, a door is a sign on a plan.
        if self.kind == Kind::Door && self.view == View::Above {
            return Vec::new();
        }
        let mesh = self.mesh();
        self.to_size(mesh.map_or(Vec::new(), |mesh| mesh.hidden(self.view)))
    }

    /// The edges of its sides that are seen, and their corners, from its foot. `None` for
    /// what's drawn by hand.
    pub(crate) fn net(&self) -> Option<(Vec<Vec<Pt>>, Vec<Pt>)> {
        let is_sign = self.kind == Kind::Door && self.view == View::Above;
        let (lines, corners) = self.mesh().filter(|_| !is_sign)?.net(self.view);
        let corners = self.to_size(vec![corners]).concat();
        Some((self.to_size(lines), corners))
    }

    /// Lines of its mesh in millimetres, and as large as it looks.
    fn to_size(&self, mut lines: Vec<Vec<Pt>>) -> Vec<Vec<Pt>> {
        let shrunk = self.shrunk();
        for p in lines.iter_mut().flatten() {
            *p = *p * CM;
            if let Some((eye, k)) = shrunk {
                *p = eye + (*p - eye) * k;
            }
        }
        lines
    }

    /// Lines from its foot, where it stands and tumbled over as it is.
    pub(crate) fn placed(&self, lines: &[Vec<Pt>]) -> Vec<Vec<Pt>> {
        self.moved(lines)
    }

    fn look(&self) -> &Look {
        self.look.get_or_init(|| Arc::new(self.seen()))
    }

    /// From the way it's made, in centimetres from its foot, to where that is from its foot
    /// in the room.
    fn place(&self, natural: &Natural) -> impl Fn(Spot) -> Spot + use<> {
        let k: [f64; 3] = std::array::from_fn(|i| self.size[i] / natural.size[i]);
        let foot = natural.foot;
        let side = if self.mirrored { -1.0 } else { 1.0 };
        let (sin, cos) = self.yaw.to_radians().sin_cos();
        move |spot: Spot| {
            let [x, y, z]: Spot = std::array::from_fn(|i| (spot[i] - foot[i]) * k[i]);
            let x = x * side;
            [x * cos - y * sin, x * sin + y * cos, z]
        }
    }

    /// It as solids, placed and turned as it is from its foot, in centimetres, as what's near
    /// and what's the same is told in those; `None` if it's a cutout.
    pub(crate) fn mesh(&self) -> Option<Mesh> {
        if furniture::is_cutout(self.kind) {
            return None;
        }
        let natural = self.natural();
        let turn = if self.mirrored { -self.yaw } else { self.yaw };
        let mut mesh = Mesh::new(turn);
        let state = match self.kind {
            Kind::Fan | Kind::Car => self.turned,
            Kind::Wall => f64::from(self.open_ends),
            _ => self.lift,
        };
        match self.solid() {
            Some((form, way)) => mesh.read(form, way),
            // A form that isn't read yet makes nothing.
            None if self.portrait => furniture::upright(&mut mesh, self.kind, state, self.number),
            None if self.kind == Kind::Bicycle => furniture::bicycle(&mut mesh, self.ridden()),
            None => furniture::build(&mut mesh, self.kind, state, self.number),
        }
        let place = self.place(&natural);
        mesh.map(|spot| place(spot).map(|v| v / CM), self.mirrored);
        if self.tilt != 0.0 && !matches!(self.view, View::Front | View::Back | View::Above) {
            // Seen from there it's tumbled towards who looks, or away: about its middle, as it
            // is from the front.
            let front = self.clone().eyed(None).aimed(View::Front);
            let middle = (front.middle() - front.foot()) * (1.0 / CM);
            let to = |[x, y, z]: Spot| {
                let p = pt(x, -z).turned(self.tilt, middle);
                [p.x, y, -p.y]
            };
            mesh.map(to, false);
        }
        if let Some(eye) = self.eye.filter(|_| !self.is_billboard()) {
            let view = self.view;
            let [x, up, far] = eye.at.map(|v| v / CM);
            let eye_at = pt(x, -up);
            let plane = eye.plane.map_or_else(|| mesh.stands_at(view), |v| v / CM);
            // Straight lines and flat sides stay so.
            let to = |spot: Spot| {
                let (p, near) = view.see(spot);
                // What leans over its feet never reaches the eye.
                let k = far / (far + plane - near).max(far * NEAREST);
                view.unsee(eye_at + (p - eye_at) * k, plane - (plane - near) * k)
            };
            mesh.map(to, false);
        }
        Some(mesh)
    }

    /// Whether it's drawn as a picture of itself, all as large as at its foot: what's a cutout,
    /// and a monitor, which what it shows must fit.
    fn is_billboard(&self) -> bool {
        furniture::is_cutout(self.kind) || self.kind.is_monitor()
    }

    /// Of a billboard in perspective: where the eye is from its foot, and how large it looks.
    fn shrunk(&self) -> Option<(Pt, f64)> {
        let eye = self.eye.filter(|_| self.is_billboard())?;
        let [x, up, far] = eye.at;
        // By itself, its foot is its front.
        let k = far / (far + eye.plane?).max(far * NEAREST);
        Some((pt(x, -up), k))
    }

    /// The same one in perspective, or without. What's drawn flat stays as it is, and so does
    /// a monitor, but for how large they are where they stand.
    #[must_use]
    pub fn eyed(mut self, eye: Option<Eye>) -> Self {
        let eye = eye.filter(|_| self.view != View::Isometric);
        let eye = eye.filter(|eye| eye.plane.is_some() || !self.is_billboard());
        let eye = eye.map(|eye| {
            let at = eye.at.turned(-self.tilt(), self.middle()) - self.foot();
            let foot = self.view.see(self.at).1;
            // Rounded, so that what's put back where it was is as it was.
            Sighted {
                at: [at.x, -at.y, eye.far].map(f64::round),
                plane: eye.plane.map(|near| (near - foot).round()),
            }
        });
        if self.eye != eye {
            self.eye = eye;
            self.look = OnceLock::new();
        }
        self
    }

    /// Where a place on an easel's canvas, as it's drawn without, is seen in perspective; and
    /// how near the canvas is there. `None` for what's no easel, or seen without.
    pub(crate) fn onto_canvas(&self) -> Option<impl Fn(Pt) -> (Pt, f64) + use<>> {
        if self.kind != Kind::Easel {
            return None;
        }
        let eye = self.eye;
        let natural = self.natural();
        let place = self.place(&natural);
        let (view, foot, high) = (self.view, self.foot(), self.size[2] / natural.size[2]);
        let (sin, cos) = self.yaw.to_radians().sin_cos();
        // Its front, as far as the eye needs it.
        let front = eye.and_then(|_| {
            let bare = self.clone().eyed(None);
            Some(bare.mesh()?.stands_at(view) * CM)
        });
        let base = place(natural.foot);
        let along = self.size[1] / natural.size[1];
        let made = natural.foot;
        Some(move |p: Pt| {
            let r = p - foot;
            let z = -r.y;
            let y = (furniture::canvas_face(made[2] + z / high) - made[1]) * along;
            let x = if cos.abs() > SQUARE_ON {
                (r.x + y * sin) / cos
            } else {
                r.x
            };
            let spot = [base[0] + r.x, base[1] + x * sin + y * cos, base[2] + z];
            let near = view.see(spot).1;
            let Some((eye, front)) = eye.zip(front) else {
                return (p, near);
            };
            let [across, up, far] = eye.at;
            let at = pt(across, -up);
            let plane = eye.plane.unwrap_or(front);
            let k = far / (far + plane - near).max(far * NEAREST);
            (foot + at + (r - at) * k, near)
        })
    }

    /// Whether it's drawn in perspective: its lines may then go beyond its frame.
    pub fn is_eyed(&self) -> bool {
        self.eye.is_some()
    }

    /// Whether both are seen the same way, with what turns on them in Play turned as far: that
    /// doesn't make them different ones.
    pub fn is_eyed_as(&self, other: &Self) -> bool {
        self.eye == other.eye
            && self.view == other.view
            && self.turned == other.turned
            && self.ridden == other.ridden
    }

    /// The same one with how `was` looks, if that's how it looks too: then it isn't worked out
    /// again.
    pub(crate) fn looks_as(self, was: &Self) -> Self {
        let mut same = was.clone();
        (same.at, same.raised) = (self.at, self.raised);
        if same == self && same.is_eyed_as(&self) {
            same
        } else {
            self
        }
    }

    /// It as it is before it's put anywhere or tumbled over.
    pub fn bare(&self) -> Self {
        let mut bare = self.clone();
        // Tumbled towards who looks, or away, it's another shape.
        if self.tilt() != 0.0 || self.view == View::Above {
            bare.tilt = 0.0;
        }
        (bare.at, bare.raised) = ([0.0; 3], 0.0);
        if (self.at, self.tilt, self.raised) != (bare.at, bare.tilt, 0.0) {
            bare.look = OnceLock::new();
            if let Some(look) = self.look.get() {
                // It's from its foot in any case.
                let _ = bare.look.set(Arc::clone(look));
            }
        }
        bare
    }

    /// Where its foot is: right, down and near, millimetres.
    pub fn stands(&self) -> [f64; 3] {
        let (p, near) = self.view.see(self.at);
        [
            p.x,
            p.y,
            near + if self.view == View::Above {
                self.raised
            } else {
                0.0
            },
        ]
    }

    /// The point it's tumbled over about.
    pub(crate) fn middle(&self) -> Pt {
        self.frame().center()
    }

    /// The lines along a plant's leaves as they're seen, from the stem to the tip.
    pub fn leaves(&self) -> Vec<Vec<Pt>> {
        let Some(mesh) = self.pot().and_then(|_| self.mesh()) else {
            return Vec::new();
        };
        let see = |spot: &Spot| self.view.see(*spot).0 * CM;
        let ribs = mesh.ribs().iter();
        let ribs: Vec<Vec<Pt>> = ribs.map(|rib| rib.iter().map(see).collect()).collect();
        self.moved(&ribs)
    }

    /// Whether it's furniture one can push about, and whether it rolls on castors.
    pub fn is_pushed(&self) -> Option<bool> {
        match self.kind {
            Kind::Wall
            | Kind::MovableBoard
            | Kind::Steps
            | Kind::Monitor
            | Kind::Easel
            | Kind::InoxChair
            | Kind::Sofa
            | Kind::CoffeeTable => Some(true),
            Kind::Chair
            | Kind::StackingChair
            | Kind::Stool
            | Kind::Table
            | Kind::Bed
            | Kind::Shelf
            | Kind::Lounge
            | Kind::Riser
            | Kind::Stand
            | Kind::Fan
            | Kind::Form
            | Kind::Text
            | Kind::Block
            | Kind::Cylinder
            | Kind::Sitting => Some(false),
            _ => None,
        }
    }

    fn seen(&self) -> Look {
        let still = self.seen_still();
        let is_still = still.is_some();
        let (mut lines, mut pieces) = if self.kind == Kind::Door && self.view == View::Above {
            let natural = self.natural();
            let place = self.place(&natural);
            let mut lines = furniture::door_above();
            for p in lines.iter_mut().flatten() {
                let foot = natural.foot;
                let [x, y, _] = place([foot[0] + p.x, foot[1] + p.y, 0.0]);
                *p = pt(x, y);
            }
            // As deep as it's wide open, however thin the door is.
            let k = self.size[0] / natural.size[0] / (self.size[1] / natural.size[1]);
            let (sin, cos) = self.yaw.to_radians().sin_cos();
            for p in lines.iter_mut().flatten() {
                let aside = (p.y * cos - p.x * sin) * (k - 1.0);
                *p = *p + pt(-sin * aside, cos * aside);
            }
            (lines, Vec::new())
        } else if let Some(cutout) = furniture::cutout(self.kind, self.number).filter(|_| !is_still)
        {
            self.seen_cutout(cutout)
        } else if let Some(still) = still {
            let pieces = still.layers.into_iter().flat_map(|l| l.pieces);
            (still.lines, pieces.collect())
        } else {
            let mesh = self.mesh().unwrap_or_default();
            let (mut lines, mut pieces) = mesh.seen(self.view);
            for p in lines.iter_mut().chain(&mut pieces).flatten() {
                *p = *p * CM;
            }
            (lines, pieces)
        };
        if let Some((eye, k)) = self.shrunk().filter(|_| !is_still) {
            for p in lines.iter_mut().chain(&mut pieces).flatten() {
                *p = eye + (*p - eye) * k;
            }
        }
        lines.retain(|l| l.len() > 1);
        // In perspective it has the same place in the drawing as without.
        let bounds = match self.eye {
            Some(_) => Some(self.clone().eyed(None).look().bounds),
            None => Bounds::around(lines.iter().flatten().copied()),
        };
        Look {
            bounds: bounds.unwrap_or_else(|| Bounds::of(Pt::default(), Pt::default())),
            lines,
            pieces,
        }
    }

    /// People from any side, and what's drawn by hand from the front from a side where it isn't: its
    /// lines from its foot, and its parts. `None` where it's its drawing, and for what's made of
    /// solids.
    fn seen_still(&self) -> Option<Still> {
        let turn = self.seen_yaw();
        if !furniture::is_cutout(self.kind) || self.view == View::Above {
            return None;
        }
        let (sin, cos) = turn.to_radians().sin_cos();
        // A tree is another from behind, and the rest are the other way round.
        let is_other = self.kind == Kind::Tree;
        // People are the same body from every side.
        let is_body = matches!(self.kind, Kind::Person | Kind::Sitting | Kind::Child);
        let is_drawn = !is_body && sin.abs() < SQUARE_ON && (!is_other || cos > 0.0);
        if self.view.is_level() && is_drawn {
            return None;
        }
        // Mirrored, it's what a mirror shows of one that's turned the other way.
        let side = if self.mirrored { -1.0 } else { 1.0 };
        let mut still = still(self.kind, self.number, Sight::of(self.view, turn * side))?;
        let natural = self.natural();
        let of = |size: [f64; 3]| (size[0] * cos).hypot(size[1] * sin);
        let wide = of(self.size) / of(natural.size);
        let high = self.size[2] / natural.size[2];
        let place = |p: &mut Pt| *p = pt(p.x * wide * side, p.y * high);
        still.lines.iter_mut().flatten().for_each(place);
        for layer in &mut still.layers {
            layer.near *= wide;
            layer.deep *= wide;
            layer.pieces.iter_mut().flatten().for_each(place);
        }
        if self.mirrored {
            let pieces = still.layers.iter_mut().flat_map(|l| &mut l.pieces);
            let lines = still.lines.iter_mut().chain(pieces);
            lines.for_each(|line| line.reverse());
        }
        if let Some((eye, k)) = self.shrunk() {
            let points = still
                .layers
                .iter_mut()
                .flat_map(|l| &mut l.pieces)
                .flatten();
            for p in still.lines.iter_mut().flatten().chain(points) {
                *p = eye + (*p - eye) * k;
            }
        }
        Some(still)
    }

    /// Where a corner of a person or the child is seen from its foot, and which way
    /// it faces there. `None` for all else, and from above.
    pub(crate) fn figure(&self) -> Option<impl Fn(crate::flesh::Corner) -> (Spot, Spot)> {
        if !matches!(self.kind, Kind::Person | Kind::Sitting | Kind::Child)
            || self.view == View::Above
        {
            return None;
        }
        let side = if self.mirrored { -1.0 } else { 1.0 };
        let sight = Sight::of(self.view, self.seen_yaw() * side);
        let natural = self.natural();
        // Wide, up and deep, as it's made.
        let k = [0, 2, 1].map(|i| self.size[i] / natural.size[i]);
        let shrunk = self.shrunk();
        Some(move |(at, faces): crate::flesh::Corner| {
            let [x, up, before] = std::array::from_fn(|i| at[i] * k[i] * sight.scale());
            let (p, near) = sight.see(x, up, before);
            let mut p = pt(p.x * side, -p.y);
            if let Some((eye, k)) = shrunk {
                p = eye + (p - eye) * k;
            }
            let [x, up, before] = std::array::from_fn(|i| faces[i] / k[i]);
            let (to, toward) = sight.see(x, up, before);
            ([p.x, p.y, near], [to.x * side, -to.y, toward])
        })
    }

    /// The parts of what's seen from a side it isn't drawn from by hand, the farthest first, from
    /// its foot.
    pub(crate) fn layers(&self) -> Option<Vec<Layer>> {
        let still = self.seen_still()?;
        (self.kind != Kind::Tree).then_some(still.layers)
    }

    fn seen_cutout(&self, cutout: Cutout) -> (Vec<Vec<Pt>>, Vec<Vec<Pt>>) {
        let natural = self.natural();
        let k: [f64; 3] = std::array::from_fn(|i| self.size[i] / natural.size[i]);
        let mut grown = match self.view {
            View::Above => cutout.above,
            _ => cutout.front,
        };
        let (sin, cos) = self.seen_yaw().to_radians().sin_cos();
        let (to, is_swapped): (Box<dyn Fn(Pt) -> Pt>, bool) = match self.view {
            View::Front | View::Left | View::Back | View::Right | View::Isometric => {
                let is_swapped = self.is_other_way();
                let wide = if is_swapped { -k[0] } else { k[0] };
                (Box::new(move |p| pt(p.x * wide, p.y * k[2])), is_swapped)
            }
            View::Above => {
                let side = if self.mirrored { -1.0 } else { 1.0 };
                let to = move |p: Pt| {
                    let p = pt(p.x * k[0] * side, p.y * k[1]);
                    pt(p.x * cos - p.y * sin, p.x * sin + p.y * cos)
                };
                (Box::new(to), self.mirrored)
            }
        };
        for p in grown.lines.iter_mut().chain(&mut grown.pieces).flatten() {
            *p = to(*p);
        }
        if is_swapped {
            grown.pieces.iter_mut().for_each(|p| p.reverse());
        }
        (grown.lines, grown.pieces)
    }

    /// The lines that tell on a small map what it is, from its foot, as it's seen from above.
    pub(crate) fn marks(&self) -> Vec<Vec<Pt>> {
        let natural = self.natural();
        if let Some(cutout) = furniture::cutout(self.kind, self.number) {
            let above = Grown {
                lines: cutout.marks,
                pieces: Vec::new(),
            };
            let model = Self {
                view: View::Above,
                ..self.clone()
            };
            let cutout = Cutout {
                front: above.clone(),
                above,
                marks: Vec::new(),
            };
            return model.seen_cutout(cutout).0;
        }
        let place = self.place(&natural);
        let line = |line: Vec<(f64, f64)>| {
            let on = line
                .into_iter()
                .map(|(x, y)| place([x, y, natural.foot[2]]));
            on.map(|[x, y, _]| pt(x, y)).collect()
        };
        let marks = furniture::marks(self.kind);
        marks.into_iter().map(line).collect()
    }

    /// Where what it shows is seen, if it's a monitor that's turned this way.
    pub fn glass(&self) -> Option<Glass> {
        /// Seen narrower than this, of 1, there's nothing to read.
        const NARROWEST: f64 = 0.05;
        // It faces the viewer of the wall before it's turned.
        let (sin, cos) = self.yaw.to_radians().sin_cos();
        let is_flat = matches!(self.view, View::Front | View::Back | View::Above);
        // From elsewhere it's tumbled as its body is.
        let tumbled = |[x, y, z]: Spot, about: Pt| {
            if is_flat || self.tilt == 0.0 {
                return [x, y, z];
            }
            let p = pt(x, -z).turned(self.tilt, about);
            [p.x, y, -p.y]
        };
        let faces = tumbled([-sin, cos, 0.0], Pt::default());
        let is_seen = self.view != View::Above && self.view.see(faces).1 > NARROWEST;
        if !self.kind.is_monitor() || !is_seen {
            return None;
        }
        let natural = self.natural();
        let place = self.place(&natural);
        let (foot, middle) = (self.foot(), self.frame().center());
        let (eye, k) = self.shrunk().unwrap_or((Pt::default(), 1.0));
        let glass = furniture::glass(self.kind, self.portrait, self.lift, self.number);
        let about = {
            let front = self.clone().eyed(None).aimed(View::Front);
            front.middle() - front.foot()
        };
        let mut corners = glass.map(|spot| {
            let p = eye + (self.view.see(tumbled(place(spot), about)).0 - eye) * k;
            (foot + p).turned(self.tilt(), middle)
        });
        if self.mirrored {
            // What it shows isn't seen in a mirror.
            corners = [corners[1], corners[0], corners[3], corners[2]];
        }
        let [corner, right, _, low] = corners;
        let wide = self.size[0] / natural.size[0] * (glass[1][0] - glass[0][0]);
        let [top, .., bottom] = glass.map(|spot| self.view.see(place(spot)).0);
        let size = pt(wide, top.dist(bottom));
        Some(Glass {
            corner,
            across: (right - corner) * (1.0 / size.x),
            down: (low - corner) * (1.0 / size.y),
            size,
            quarter: self.quarter(),
        })
    }

    /// What it's for as it's turned now, and the line in the drawing where that's done.
    pub fn role(&self) -> Option<Role> {
        let natural = self.natural();
        let place = self.place(&natural);
        let foot = self.foot();
        let see = |spot: Spot| {
            let p = foot + self.view.see(place(spot)).0;
            match self.tilt() {
                0.0 => p,
                tilt => p.turned(tilt, self.frame().center()),
            }
        };
        let role = |what: Use, from: Spot, to: Spot| {
            Some(Role {
                what,
                from: see(from),
                to: see(to),
            })
        };
        let whole = |what: Use| role(what, natural.foot, natural.foot);
        if self.view == View::Above {
            return match self.kind {
                // Its line only says that it's seen from above.
                Kind::Tree => role(Use::Tree, [0.0; 3], [10.0, 0.0, 0.0]),
                Kind::Person => role(Use::Walk, [0.0; 3], [0.0, 20.0, 0.0]),
                _ => None,
            };
        }
        let (sin, cos) = self.yaw.to_radians().sin_cos();
        let is_from_side = cos.abs() >= FROM_SIDE;
        let along = |what: Use, from: Spot, to: Spot| {
            if is_from_side {
                role(what, from, to)
            } else {
                whole(Use::Behind)
            }
        };
        match self.kind {
            Kind::Tree => whole(Use::Tree),
            Kind::Wall | Kind::MovableBoard => whole(Use::Push),
            Kind::Fan => whole(Use::Blow),
            // Only from before it is there anything to see on it.
            Kind::Easel if cos >= FROM_SIDE => {
                let [low, high] = furniture::CANVAS;
                let side = if self.mirrored { -1.0 } else { 1.0 };
                let [a, b] = [-side, side].map(|k| k * furniture::HALF_CANVAS);
                role(Use::Paint, [a, 0.0, low], [b, 0.0, high])
            }
            Kind::Easel => whole(Use::Behind),
            Kind::Monitor | Kind::Stand => whole(Use::Lift),
            Kind::Strelitzia | Kind::Monstera => whole(Use::Pet),
            Kind::Sitting | Kind::Child | Kind::Shelf | Kind::WallMonitor => whole(Use::Behind),
            Kind::Cat | Kind::Dog => whole(Use::Stroke),
            Kind::Door => {
                let [hinge, lock] = [furniture::DOOR_FRAME, 90.0 - furniture::DOOR_FRAME];
                along(Use::Open, [hinge, 0.0, 0.0], [lock, 0.0, 0.0])
            }
            Kind::Table
            | Kind::CoffeeTable
            | Kind::Riser
            | Kind::Form
            | Kind::Text
            | Kind::Block
            | Kind::Cylinder => {
                let [w, d, h] = self.size;
                let half = ((w * cos).abs() + (d * sin).abs()) / 2.0;
                let top = foot - pt(0.0, h);
                let tilted = |p: Pt| p.turned(self.tilt, self.frame().center());
                Some(Role {
                    what: Use::Stand,
                    from: tilted(top - pt(half, 0.0)),
                    to: tilted(top + pt(half, 0.0)),
                })
            }
            Kind::Steps => {
                let ([from, to], high) = furniture::STEPS[2];
                let half = (to - from) / 2.0;
                let middle = f64::midpoint(from, to);
                let d = 24.0;
                if is_from_side {
                    role(
                        Use::Stand,
                        [middle - half, 0.0, high],
                        [middle + half, 0.0, high],
                    )
                } else {
                    role(Use::Stand, [middle, -d, high], [middle, d, high])
                }
            }
            // On the mattress, which is as high as the boards.
            Kind::Bed => along(Use::Lie, [30.0, 0.0, 30.0], [198.0, 0.0, 30.0]),
            Kind::Car => along(Use::Drive, [182.0, 0.0, 90.0], [142.0, 0.0, 90.0]),
            Kind::Bicycle => along(Use::Ride, [58.0, 0.0, 96.0], [106.0, 0.0, 103.0]),
            Kind::Stool => {
                // From left to right, however it's turned.
                let half = self.size[0] * 0.375;
                let top = foot - pt(0.0, self.size[2]);
                let tilted = |p: Pt| p.turned(self.tilt, self.frame().center());
                Some(Role {
                    what: Use::Perch,
                    from: tilted(top - pt(half, 0.0)),
                    to: tilted(top + pt(half, 0.0)),
                })
            }
            // From its back to its front, and as wide as one can sit.
            Kind::Chair => self.seat(&see, [5.0, 0.0, 44.3], [52.0, 0.0, 47.0], 20.0),
            Kind::StackingChair => self.seat(&see, [11.0, 0.0, 44.0], [51.0, 0.0, 44.5], 20.0),
            Kind::Lounge => self.seat(&see, [0.0, -13.0, 38.5], [0.0, 31.0, 40.5], 20.0),
            Kind::InoxChair | Kind::Sofa => {
                let z = furniture::INOX_SEAT;
                // The middle of each of the sofa's seats is a quarter from an end.
                let half = if self.kind == Kind::Sofa { 95.0 } else { 20.0 };
                self.seat(&see, [0.0, -29.0, z], [0.0, 38.0, z], half)
            }
            Kind::Person | Kind::Ball | Kind::Roll | Kind::Balloon | Kind::Rocket => None,
        }
    }

    /// The line one walks up on, from the floor to the top of the last step, if it's stairs that
    /// are seen from the side.
    pub fn stairs(&self) -> Option<Vec<Pt>> {
        /// Lines go to one side only, so a step's front leans that much, centimetres.
        const LEANS: f64 = 0.2;
        let is_from_side = self.seen_yaw().to_radians().cos().abs() >= FROM_SIDE;
        if self.kind != Kind::Steps || !self.view.is_level() || !is_from_side {
            return None;
        }
        let place = self.place(&self.natural());
        let middle = self.frame().center();
        let see = |x: f64, z: f64| {
            (self.foot() + self.view.see(place([x, 0.0, z])).0).turned(self.tilt(), middle)
        };
        let mut line = Vec::new();
        let mut was = 0.0;
        for (i, ([from, _], high)) in furniture::STEPS.iter().enumerate() {
            line.extend([see(from - LEANS, was), see(*from, *high)]);
            was = *high;
            if i + 1 == furniture::STEPS.len() {
                line.push(see(furniture::STEPS[i].0[1], was));
            }
        }
        Some(line)
    }

    /// Something narrow and high up on it that only a cat goes on, from one end to the other: the
    /// top of a sofa's back.
    pub fn ledge(&self) -> Option<[Pt; 2]> {
        if self.kind != Kind::Sofa || self.view == View::Above {
            return None;
        }
        let place = self.place(&self.natural());
        let middle = self.frame().center();
        let (x, y, z) = furniture::SOFA_BACK;
        let see =
            |x: f64| (self.foot() + self.view.see(place([x, y, z])).0).turned(self.tilt(), middle);
        Some(x.map(see))
    }

    /// How it can be sat on: from the side, or else from the front or behind along its width.
    fn seat(&self, see: &impl Fn(Spot) -> Pt, back: Spot, front: Spot, half: f64) -> Option<Role> {
        let (a, b) = (see(back), see(front));
        // Which way it looks, seen from above.
        let is_along_x = (front[0] - back[0]).abs() > (front[1] - back[1]).abs();
        let (sin, cos) = self.seen_yaw().to_radians().sin_cos();
        let side = if self.mirrored { -1.0 } else { 1.0 };
        let (aside, near) = if is_along_x {
            (cos * side, sin * side)
        } else {
            (-sin, cos)
        };
        if aside.abs() >= FROM_SIDE {
            return Some(Role {
                what: Use::Sit,
                from: a,
                to: b,
            });
        }
        let middle: Spot = std::array::from_fn(|i| f64::midpoint(back[i], front[i]));
        let end = |by: f64| {
            let [x, y, z] = middle;
            see(if is_along_x {
                [x, y + by, z]
            } else {
                [x + by, y, z]
            })
        };
        let (p, q) = (end(-half), end(half));
        let (from, to) = if p.x <= q.x { (p, q) } else { (q, p) };
        let what = if near > 0.0 {
            Use::SitFront
        } else {
            Use::Perch
        };
        Some(Role { what, from, to })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(kind: Kind, view: View) -> Model {
        Model::new(kind, view, pt(1000.0, 0.0), 0)
    }

    fn near(a: Bounds, b: Bounds, slack: f64) -> bool {
        a.min.dist(b.min) < slack && a.max.dist(b.max) < slack
    }

    #[test]
    fn people_are_as_wide_from_above_as_from_the_front() {
        for kind in [Kind::Person, Kind::Sitting, Kind::Child] {
            let [front, above] = [View::Front, View::Above]
                .map(|view| Model::new(kind, view, Pt::default(), 0).frame());
            let (left, right) = (front.min.x - above.min.x, front.max.x - above.max.x);
            assert!(left.abs() < 15.0, "{kind:?} {left}");
            assert!(right.abs() < 15.0, "{kind:?} {right}");
        }
    }

    #[test]
    fn what_stands_on_castors_rolls_and_is_as_large_as_it_was_modelled() {
        for (kind, size) in [
            (Kind::Wall, [1600.0, 824.0, 3000.0]),
            (Kind::MovableBoard, [1215.0, 800.0, 2060.0]),
            (Kind::InoxChair, [725.0, 855.0, 836.0]),
            (Kind::Sofa, [1955.0, 855.0, 836.0]),
            (Kind::CoffeeTable, [827.0, 827.0, 480.0]),
        ] {
            let m = model(kind, View::Front);
            assert_eq!(m.is_pushed(), Some(true), "{kind:?}");
            for (is, should) in m.size().iter().zip(size) {
                assert!((is - should).abs() < 2.0, "{kind:?} is {:?}", m.size());
            }
        }
    }

    #[test]
    fn the_steel_chair_and_the_sofa_are_of_one_set() {
        let [chair, sofa] = [Kind::InoxChair, Kind::Sofa].map(|k| model(k, View::Front).size());
        assert_eq!(chair[1..], sofa[1..]);
    }

    #[test]
    fn a_walls_ends_open_and_it_stays_as_large() {
        let closed = model(Kind::Wall, View::Front).spun(90.0);
        let lines = |open| {
            let wall = closed.clone().with_open_ends(open);
            assert_eq!(wall.open_ends(), Some(open));
            assert_eq!((wall.size(), wall.frame()), (closed.size(), closed.frame()));
            // Its right end is seen, and from behind its left one.
            [wall.clone(), wall.spun(180.0)].map(|w| w.upright_lines().len())
        };
        let [none, one, two] = [0, 1, 2].map(lines);
        assert!(none[0] < one[0].min(two[0]), "{none:?} {one:?} {two:?}");
        assert!(
            none[1] == one[1] && one[1] < two[1],
            "{none:?} {one:?} {two:?}"
        );
        assert_eq!(closed.clone().with_open_ends(9).open_ends(), Some(2));
        let chair = model(Kind::Chair, View::Front).with_open_ends(1);
        assert_eq!(chair.open_ends(), None);
    }

    #[test]
    fn everything_has_lines_from_everywhere() {
        for kind in Kind::ALL {
            for view in View::ALL {
                for yaw in [0.0, 30.0, 90.0, 180.0, 275.0] {
                    let m = model(kind, view).spun(yaw);
                    let lines = m.upright_lines();
                    assert!(!lines.is_empty(), "{kind:?} {view:?} {yaw}");
                    assert!(lines.iter().flatten().all(|p| p.is_finite()));
                    if view.is_level() {
                        // Files are as fine as a hundredth of that.
                        assert!(m.frame().max.y.abs() < 1e-2, "{kind:?} on the floor");
                    }
                }
            }
        }
    }

    #[test]
    fn it_stands_on_the_same_spot_from_every_side() {
        let shelf = model(Kind::Shelf, View::Front).put_from_wall(700.0);
        for view in View::ALL {
            let seen = shelf.clone().aimed(view);
            assert_eq!(seen.foot(), view.see([1000.0, 700.0, 0.0]).0, "{view:?}");
            // Moved on the page, it's on the floor, or as far as it was.
            let moved = seen.map(|p| p + pt(130.0, 0.0));
            let foot = moved.foot() - seen.foot();
            assert!(foot.dist(pt(130.0, 0.0)) < 1e-6, "{view:?}");
            assert_eq!(moved.at()[2], 0.0);
            if view.is_level() {
                assert!((moved.nearness() - seen.nearness()).abs() < 1e-9);
            }
            let back = moved.map(|p| p - pt(130.0, 0.0)).at();
            assert!((0..3).all(|i| (back[i] - shelf.at()[i]).abs() < 1e-6));
        }
        // From the left its depth is seen, and from behind as from the front.
        let wide = |view| shelf.clone().aimed(view).frame().width();
        assert!((wide(View::Left) - shelf.size()[1]).abs() < 1.0);
        assert!((wide(View::Back) - wide(View::Front)).abs() < 1.0);
    }

    #[test]
    fn a_point_is_found_back_from_where_it_is_seen() {
        for view in View::ALL {
            let spot = [120.0, -340.0, 560.0];
            let (p, near) = view.see(spot);
            for back in [view.unsee(p, near), view.unsee_from(p, spot)] {
                assert!((0..3).all(|i| (back[i] - spot[i]).abs() < 1e-9), "{view:?}");
            }
        }
        // Isometrically, lengths along all three are true.
        let long = |spot: Spot| View::Isometric.see(spot).0.len();
        for spot in [[1000.0, 0.0, 0.0], [0.0, 1000.0, 0.0], [0.0, 0.0, 1000.0]] {
            assert!((long(spot) - 1000.0).abs() < 1e-9);
        }
    }

    #[test]
    fn its_width_and_depth_swap_when_it_is_turned_a_quarter() {
        let table = model(Kind::Table, View::Front);
        let (w, d) = (
            table.frame().width(),
            table.clone().spun(90.0).frame().width(),
        );
        assert!(
            (w - 2000.0).abs() < 1.0 && (d - 800.0).abs() < 1.0,
            "{w} {d}"
        );
        let above = table.aimed(View::Above);
        assert!((above.frame().width() - 2000.0).abs() < 1.0);
        assert!((above.frame().height() - 800.0).abs() < 1.0);
    }

    #[test]
    fn stretching_moves_every_point_as_it_should() {
        for kind in [Kind::Chair, Kind::Person, Kind::Car, Kind::Tree] {
            for view in [View::Front, View::Above] {
                for yaw in [0.0, 90.0, 180.0] {
                    let m = model(kind, view).spun(yaw);
                    let f = |p: Pt| pt(p.x * 1.5 + 40.0, p.y * 0.8 - 7.0);
                    let to = Bounds::of(f(m.frame().min), f(m.frame().max));
                    let is = m.map(f).frame();
                    assert!(near(is, to, 2.0), "{kind:?} {view:?} {yaw} {is:?} {to:?}");
                    let back = m.map(f).map(|p| pt((p.x - 40.0) / 1.5, (p.y + 7.0) / 0.8));
                    assert!(near(back.frame(), m.frame(), 1e-3));
                }
            }
        }
    }

    #[test]
    fn a_mirror_twice_is_as_before() {
        for view in [View::Front, View::Above] {
            for vertical in [false, true] {
                let m = model(Kind::Chair, view).turned(30.0, pt(5.0, 6.0));
                let about = pt(40.0, 70.0);
                let back = m.flipped(vertical, about).flipped(vertical, about);
                assert!(near(back.frame(), m.frame(), 1e-6));
                assert!((back.yaw() - m.yaw()).abs() < 1e-9);
                assert!((back.tilt() - m.tilt()).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn a_mirror_swaps_every_point() {
        let m = model(Kind::Lounge, View::Above).spun(25.0);
        let mirror = m.flipped(true, pt(0.0, 50.0));
        let has = |p: Pt| {
            let lines = mirror.upright_lines();
            lines
                .iter()
                .any(|l| crate::geom::polyline_distance(p, l) < 3.0)
        };
        let lines = m.upright_lines();
        let all = lines.iter().flatten().count();
        let there = lines.iter().flatten().filter(|p| has(pt(p.x, 100.0 - p.y)));
        assert!(there.count() * 100 > all * 97);
    }

    #[test]
    fn a_chair_is_sat_on_from_the_side_and_from_the_front() {
        let chair = model(Kind::Chair, View::Front);
        let role = |yaw: f64| chair.clone().spun(yaw).role().unwrap();
        assert_eq!(role(0.0).what, Use::Sit);
        assert!(role(0.0).from.x < role(0.0).to.x);
        assert!(role(180.0).from.x > role(180.0).to.x);
        // Clockwise from above, right becomes towards the viewer.
        assert_eq!(role(90.0).what, Use::SitFront);
        assert_eq!(role(270.0).what, Use::Perch);
        assert_eq!(chair.aimed(View::Above).role(), None);
    }

    #[test]
    fn the_lift_takes_the_screen_up() {
        let low = model(Kind::Monitor, View::Front);
        let high = low.clone().lifted(1.0);
        let by = low.frame().min.y - high.frame().min.y;
        assert!((by - 980.0).abs() < 1.0, "{by}");
        let stand_low = model(Kind::Stand, View::Front);
        let stand_high = stand_low.clone().lifted(1.0);
        let stand_by = stand_low.frame().min.y - stand_high.frame().min.y;
        assert!((stand_by - 480.0).abs() < 1.0, "{stand_by}");
        assert_eq!(model(Kind::Chair, View::Front).lifted(1.0).lift(), None);
    }

    #[test]
    fn it_can_be_saved() {
        let m = model(Kind::Easel, View::Front).spun(30.0);
        let text = serde_json::to_string(&m).unwrap();
        assert!(!text.contains("look") && !text.contains("tilt"));
        assert_eq!(serde_json::from_str::<Model>(&text).unwrap(), m);
    }

    #[test]
    fn a_monitor_stands_either_way_up() {
        for kind in [Kind::Monitor, Kind::WallMonitor] {
            let wide = model(kind, View::Front);
            let tall = wide.with_portrait(true);
            let [a, b] = [&wide, &tall].map(|m| m.glass().unwrap().size);
            assert!((a.x - b.y).abs() < 1.0 && (a.y - b.x).abs() < 1.0);
            let back = tall.with_portrait(false);
            assert_eq!(back.portrait(), Some(false));
            let off = |i: usize| (back.size()[i] - wide.size()[i]).abs();
            assert!((0..3).all(|i| off(i) < 1e-6));
        }
        // The screen on the wall turns about its middle.
        let hung = model(Kind::WallMonitor, View::Front);
        let middle = |m: &Model| m.frame().center();
        assert!(middle(&hung).dist(middle(&hung.with_portrait(true))) < 1.0);
        // The one on the trolley stays clear of the floor.
        let tall = model(Kind::Monitor, View::Front).with_portrait(true);
        assert!((tall.frame().max.y - model(Kind::Monitor, View::Front).frame().max.y).abs() < 1.0);
        assert_eq!(model(Kind::Chair, View::Front).portrait(), None);
    }

    #[test]
    fn a_tumbled_monitors_glass_is_on_its_body_from_anywhere() {
        for view in [View::Front, View::Back, View::Isometric] {
            for tilt in [0.0, 30.0, 90.0, 180.0, 270.0] {
                let mut monitor = Model::new(Kind::WallMonitor, View::Front, pt(100.0, 0.0), 0);
                monitor.tilt = tilt;
                if view == View::Back {
                    monitor.yaw = 180.0;
                }
                let body = monitor.aimed(view);
                let glass = body.glass().unwrap();
                let bounds = crate::drawing::Shape::Model(body.clone()).bounds();
                let (wide, high) = (glass.across * glass.size.x, glass.down * glass.size.y);
                for p in [Pt::default(), wide, high, wide + high] {
                    let p = glass.corner + p;
                    let out = (bounds.min.x - p.x).max(p.x - bounds.max.x);
                    let out = out.max(bounds.min.y - p.y).max(p.y - bounds.max.y);
                    assert!(out < 1.0, "{view:?} {tilt}: {out}");
                }
                let middle = glass.corner + (wide + high) * 0.5;
                assert!(middle.dist(bounds.center()) < 60.0, "{view:?} {tilt}");
                assert!(glass.upright().down.y > 0.5, "{view:?} {tilt}");
            }
        }
    }

    #[test]
    fn one_that_faces_sideways_only_leans_when_its_tumbled() {
        let mut monitor = Model::new(Kind::WallMonitor, View::Front, pt(0.0, 0.0), 0);
        monitor.tilt = 50.0;
        assert_eq!(monitor.quarter(), 1);
        monitor.yaw = 180.0;
        assert_eq!(monitor.quarter(), 3);
        for yaw in [90.0, 270.0] {
            monitor.yaw = yaw;
            for tilt in [90.0, 270.0, 50.0] {
                monitor.tilt = tilt;
                assert_eq!(monitor.quarter(), 0, "{yaw} {tilt}");
            }
            let seen = [View::Left, View::Right].map(|v| monitor.clone().aimed(v).glass());
            let seen: Vec<_> = seen.into_iter().flatten().collect();
            assert_eq!(seen.len(), 1, "{yaw}");
            assert!(seen.iter().all(|g| g.down.y > 0.5 && g.quarter == 0));
        }
    }

    #[test]
    fn the_trolley_has_one_of_two_screens() {
        for portrait in [false, true] {
            // Files may have any number.
            for number in [0, 123_456] {
                let large = Model::new(Kind::Monitor, View::Front, pt(100.0, 0.0), number)
                    .with_portrait(portrait);
                // Upright it's the smaller one that's turned.
                let small = if portrait {
                    large.with_portrait(false).another().another()
                } else {
                    large.another()
                };
                assert_eq!(small.portrait(), Some(portrait));
                assert_eq!([large.inches(), small.inches()], [Some(85), Some(75)]);
                for m in [&large, &small] {
                    let size = m.glass().unwrap().size;
                    let across = size.x.hypot(size.y) / 25.4;
                    assert!((across - f64::from(m.inches().unwrap())).abs() < 1.0);
                    // The trolley is where it was.
                    assert!((m.size()[1] - 844.0).abs() < 1.0);
                    assert!(m.foot().dist(large.foot()) < 1e-6);
                }
                let mut now = large.clone().lifted(1.0);
                let mut seen = Vec::new();
                for _ in 0..4 {
                    now = now.another();
                    seen.push((now.inches().unwrap(), now.portrait().unwrap()));
                }
                let (last, first) = (seen.pop(), (85, portrait));
                assert_eq!(last, Some(first));
                assert!(!seen.contains(&first) && seen.len() == 3);
                assert_eq!(now.lift(), Some(1.0));
                assert!((0..3).all(|i| (now.size()[i] - large.size()[i]).abs() < 1e-6));
            }
        }
        // In the drawing its middle goes from 894 to 1874.
        let low = Model::new(Kind::Monitor, View::Front, Pt::default(), 0);
        for (lift, high) in [(0.0, 894.0), (1.0, 1874.0)] {
            let glass = low.clone().lifted(lift).glass().unwrap();
            let middle = glass.corner.y + glass.down.y * glass.size.y / 2.0;
            assert!((middle + high).abs() < 1.0, "{middle}");
        }
        assert_eq!(model(Kind::WallMonitor, View::Front).inches(), None);
    }

    #[test]
    fn a_monitor_shows_something_only_from_the_front() {
        let monitor = Model::new(Kind::Monitor, View::Front, pt(100.0, 0.0), 0);
        let glass = monitor.glass().unwrap();
        assert!((glass.size.x - 1865.0).abs() < 1.0, "{glass:?}");
        assert!(monitor.frame().contains(&Bounds::of(
            glass.corner,
            glass.corner + glass.across * glass.size.x + glass.down * glass.size.y,
        )));
        // Turned it's narrower to who looks, but as wide itself.
        let turned = monitor.clone().spun(60.0).glass().unwrap();
        assert!((turned.size.x - glass.size.x).abs() < 1e-6);
        assert!((turned.across.x - 0.5).abs() < 1e-6 && turned.across.y.abs() < 1e-9);
        let up = monitor.clone().lifted(1.0).glass().unwrap();
        assert!((glass.corner.y - up.corner.y - 980.0).abs() < 1e-6);
        assert!(
            monitor
                .flipped(false, pt(0.0, 0.0))
                .glass()
                .unwrap()
                .across
                .x
                > 0.0
        );
        assert_eq!(monitor.clone().spun(180.0).glass(), None);
        assert_eq!(monitor.aimed(View::Above).glass(), None);
        let sofa = Model::new(Kind::Sofa, View::Front, pt(0.0, 0.0), 0);
        assert_eq!(sofa.glass(), None);
    }

    #[test]
    fn a_pot_stays_where_it_stands_while_its_leaves_change() {
        for kind in [Kind::Strelitzia, Kind::Monstera] {
            let new = Model::new(kind, View::Above, pt(500.0, 300.0), 7).spun(35.0);
            for model in [new.clone(), new.flipped(false, Pt::default())] {
                // Its middle is that of what it's made about.
                let pot = |m: &Model| {
                    let to = m.place(&m.natural())([0.0, 0.0, 0.0]);
                    [m.at[0] + to[0], m.at[1] + to[1]]
                };
                let (mut now, was) = (model.clone(), pot(&model));
                for _ in 0..5 {
                    now = now.another();
                    let is = pot(&now);
                    assert!((is[0] - was[0]).hypot(is[1] - was[1]) < 1e-6, "{kind:?}");
                    assert!((now.pot().unwrap() - model.pot().unwrap()).abs() < 1e-6);
                }
                assert_ne!(now.size(), model.size());
            }
            let mut tilted = new.aimed(View::Front);
            tilted.tilt = 40.0;
            for view in [View::Front, View::Back, View::Left] {
                let now = tilted.clone().aimed(view).another().another();
                assert!(now.potted().dist(tilted.potted()) < 1e-6, "{kind:?}");
            }
        }
    }

    #[test]
    fn who_is_gone_is_the_usual_person_as_high_and_the_others_stay_who_they_are() {
        let usual = Model::new(Kind::Person, View::Front, Pt::default(), 0);
        for (number, is_gone) in [(0, false), (1, false), (2, true), (3, false), (5, true)] {
            let mut model = usual.clone();
            model.number = number;
            // Thinner than the usual one, and shorter.
            model.size = [usual.size[0] * 0.7, usual.size[1], usual.size[2] * 0.86];
            let was = model.clone();
            model.without_gone();
            assert!((model.size[2] - was.size[2]).abs() < 1e-9);
            assert_eq!(model.number == number, !is_gone || number == 0);
            let by: Vec<_> = (0..3).map(|i| model.size[i] / usual.size[i]).collect();
            let is_usual = by.iter().all(|k| (k - 0.86).abs() < 1e-9);
            assert_eq!(is_usual, is_gone, "{number}: {by:?}");
        }
        // The heavy man, and the woman with a bun.
        for (number, tall) in [(3, 0.98), (4, 0.87)] {
            assert_eq!(build::BUILDS[build::place(false, number)].tall, tall);
        }
    }

    #[test]
    fn a_person_becomes_everyone_else_and_themselves_again() {
        for (kind, many) in [(Kind::Person, 4), (Kind::Child, 4)] {
            // Files have any number for people who are the usual one.
            for number in [0, 123_456] {
                let usual = Model::new(kind, View::Front, Pt::default(), number);
                let lines = |m: &Model| Shape::Model(m.clone()).lines();
                assert_eq!(
                    lines(&usual),
                    lines(&Model::new(kind, View::Front, Pt::default(), 0))
                );
                let mut all = vec![lines(&usual)];
                let mut now = usual.another();
                while lines(&now) != all[0] && all.len() < 20 {
                    assert!(!all.contains(&lines(&now)));
                    all.push(lines(&now));
                    now = now.another();
                }
                assert_eq!(all.len(), many, "{kind:?}");
                assert!((now.size()[2] - usual.size()[2]).abs() < 1e-6);
            }
        }
    }
}
