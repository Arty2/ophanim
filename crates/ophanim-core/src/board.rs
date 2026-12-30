//! The drawing board: what each tool does as a pointer presses, moves and lets go.
//!
//! It knows nothing of mice or remotes: both only send positions, already in millimetres.

use std::sync::Arc;

use crate::catalog::{Size, Thing};
use crate::dash::Dash;
use crate::drawing::{
    Drawing, LONGEST_TEXT, Motion, Object, ObjectId, Order, Rgb, Shape, Style, Traits, carried,
};
use crate::erase::{erase, erase_connected, erase_paint, is_on_paint};
use crate::file::{Background, Document, Fit, TILES};
use crate::form::Form;
use crate::gaps::{self, Gap, Toward};
use crate::geom::{Bounds, Pt, pt, simplify};
use crate::hand::Hand;
use crate::heads::{self, Heads};
use crate::history::History;
use crate::letters;
use crate::mesh::View;
use crate::model::{Kind, Model};
use crate::paint::{APART, Paint, SPREAD};
use crate::picture::{PictureId, Pictures};
use crate::recognize::{recognize, stair};
use crate::settings::GRID;
use crate::size::{self, Ratio};
use crate::snap::{Guide, Snapping, beside, snap, snap_any, targets};
use crate::solid::Shader;
use crate::symbol::Symbol;
use crate::units::Unit;
use crate::view::grid_step;
use crate::{monitors, notes};

/// How far from an outline a press still picks it, pixels.
const PICK_PX: f64 = 8.0;
/// How far off the floor something may be and still stand on it, millimetres.
const ON_FLOOR: f64 = 30.0;
/// How near a point must come to snap, pixels.
const SNAP_PX: f64 = 10.0;
/// The same for things in the room, which are large and wanted side by side.
const BESIDE_PX: f64 = 20.0;
/// One of a chosen size may be this dense.
const GRID_LEAST_PX: f64 = 8.0;
/// The eraser's radius, pixels: the same on screen at any zoom.
pub const ERASER_PX: f64 = 14.0;
/// How far a finished stroke may differ from the hand's, pixels.
const SIMPLIFY_PX: f64 = 0.4;
/// Movement under this is a click, pixels: hands shake.
const CLICK_PX: f64 = 3.0;
/// Paint spreads at least this far, pixels: hairlines' would be nothing.
const SPRAY_PX: f64 = 8.0;
/// The most puffs for one move of the pointer.
const MOST_PUFFS: f64 = 1000.0;
/// Smaller pen strokes aren't made into shapes, pixels.
const SHAPE_PX: f64 = 40.0;
/// Directions a constrained line can take, per full turn (every 15°).
const DIRECTIONS: f64 = 24.0;
/// How much larger one press makes the selection.
const SCALE_STEP: f64 = 1.05;
/// How small and large that can make it, millimetres.
const SCALED: std::ops::RangeInclusive<f64> = 1.0..=1e6;
/// The smallest a selection can be scaled to, of its size.
const MIN_SCALE: f64 = 0.01;

/// How far outside an object its pivot may be, millimetres: a hinge on the frame beside it.
const PIVOT_OUT: f64 = 100.0;
/// A new background's: lines must stay readable on it.
const BRIGHTNESS: f64 = 0.5;

/// How far a press may have moved and still turn into a drag when the other button joins
/// it, pixels. Past this it's a line being drawn, and a slip on the other button must not
/// lose it.
const JOIN_PX: f64 = 20.0;
/// Scaling by a press closer than this to what stays in place goes as if it was so far, pixels.
const NEAR_PX: f64 = 60.0;
/// How far something pivots for each pixel dragged along the wall, degrees.
const PIVOTS: f64 = 0.5;

/// A button on whatever points: a mouse's left, right and middle, or a remote's A and B.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// Uses the tool in hand.
    Draw,
    /// Rubs out, whatever the tool.
    Erase,
    /// Selects, whatever the tool: a mouse's right button. Pressed on what's selected
    /// already, it asks for that's menu.
    Select,
    /// Moves the object under the pointer, or the view where there's none. [`Self::Draw`]
    /// and [`Self::Erase`] together do the same.
    Drag,
}

/// Where a line or rectangle ends: the size typed, towards the pointer, else at it.
fn typed_end(tool: Tool, from: Pt, toward: Pt, typed: &str, unit: Unit) -> Pt {
    let end = if tool.is_line() {
        size::line_end(from, toward, typed, unit)
    } else {
        size::rect_end(from, toward, typed, unit)
    };
    end.unwrap_or(toward)
}

/// What the buttons held down are doing.
#[derive(Debug, Clone, Copy)]
struct Press {
    button: Button,
    at: Pt,
    /// [`Button::Select`] went down on what was selected already.
    again: bool,
    /// It went down on something locked, which it can't move.
    on_locked: bool,
}

/// What the pen makes of a stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PenMode {
    /// The line as it was drawn.
    Freehand,
    /// One that's nearly a regular shape becomes that.
    #[default]
    Shapes,
    /// Paint on the objects under it.
    Spray,
}

impl PenMode {
    /// The next one round.
    pub fn next(self) -> Self {
        match self {
            Self::Freehand => Self::Shapes,
            Self::Shapes => Self::Spray,
            Self::Spray => Self::Freehand,
        }
    }
}

/// The tool in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    /// Selects what's in a rectangle, which it draws even from on top of an object.
    SelectRect,
    /// Selects everything in the color of what's clicked.
    SelectColor,
    /// Selects what a line is drawn around, and moves what's selected.
    Lasso,
    Pen,
    Line,
    Rect,
    /// These are drawn between two corners, as a rectangle is.
    Circle,
    Hexagon,
    Triangle,
    /// Puts a person, standing or sitting, on the floor, at its real size.
    Symbol(Symbol),
    Eraser,
    /// Takes away all of what it touches, and every line connected to that.
    EraseAll,
    /// Asks for a text where it's pressed: see [`Board::take_ask`].
    Text,
    /// Puts down a note, which is then to be written: see [`Ask::Note`].
    Annotate,
    /// Letters that stand in the room.
    Text3d,
    /// A line that keeps its size beside it.
    Measure,
    /// Drags along something in this picture whose real length is known.
    Known(ObjectId),
    /// Places what's in [`Board::stamp`].
    Stamp,
}

impl Tool {
    /// Whether it's to pick objects with, which stay selected.
    pub fn selects(self) -> bool {
        matches!(
            self,
            Self::Select | Self::SelectRect | Self::SelectColor | Self::Lasso
        )
    }

    /// Those it's one of, if they share a place on the dial.
    pub fn family(self) -> Option<Family> {
        match self {
            _ if self.selects() => Some(Family::Select),
            Self::Rect | Self::Circle | Self::Triangle | Self::Hexagon => Some(Family::Shape),
            Self::Text | Self::Text3d | Self::Annotate => Some(Family::Text),
            _ => None,
        }
    }

    /// Whether it puts something in the drawing, rather than taking hold of what's there.
    pub fn is_drawing(self) -> bool {
        !self.selects() && !matches!(self, Self::Eraser | Self::EraseAll)
    }

    /// Whether it goes from one point to another, rather than between corners.
    fn is_line(self) -> bool {
        matches!(self, Self::Line | Self::Measure | Self::Known(_))
    }
}

/// Tools that share a place on the dial, where the one used last is: see [`Board::latest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Select,
    Shape,
    Text,
}

/// The tool used last of each [`Family`], in its order.
const LATEST: [Tool; 3] = [Tool::Select, Tool::Rect, Tool::Text];

/// How the next press and drag changes what's selected: see [`Board::handle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Larger away from the middle of its bottom edge, so that it stays on the floor.
    Scale,
    /// About its middle.
    Rotate,
    /// About the upright axis, for what stands in the room.
    Pivot,
}

/// What a lift does next: halfway is always between the other two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifting {
    Raise,
    Halfway,
    Lower,
}

/// A ready-made object, with its style if it has one of its own, and its paint.
pub type Stamped = (Shape, Traits, Option<Style>, Option<Paint>);

/// Ready-made objects to place.
#[derive(Debug, Clone, Default)]
pub struct Stamp {
    /// About the point they're placed by, their foot. Without a style they take the pen's.
    pub objects: Vec<Stamped>,
    /// The pictures they show.
    pub pictures: Pictures,
    /// For things of which no two are the same: which this is.
    another: Option<Another>,
    /// From where it's seen.
    view: View,
}

#[derive(Debug, Clone, Copy)]
struct Another {
    thing: &'static Thing,
    size: Size,
    number: u64,
}

/// Where something with these bounds is held to place it: the middle of its bottom edge, or
/// its middle from above.
fn foot(b: Bounds, view: View) -> Pt {
    match view {
        View::Above => b.center(),
        _ => pt(b.center().x, b.max.y),
    }
}

impl Stamp {
    /// A thing from the catalog, for the pen's color or one of its own. The number tells
    /// which one it is, of a thing that's always another.
    pub fn of_thing(
        thing: &'static Thing,
        size: Size,
        style: Option<Style>,
        number: u64,
        view: View,
    ) -> Self {
        let objects = thing
            .seen_from(view)
            .placed_as(Pt::default(), size, number, view);
        let another = Another {
            thing,
            size,
            number,
        };
        Self {
            objects: objects
                .into_iter()
                .map(|(s, t)| (s, t, style, None))
                .collect(),
            pictures: Pictures::default(),
            another: Some(another),
            view,
        }
    }

    /// The next one to place, once one was.
    fn change(&mut self) {
        let Some(Another {
            thing,
            size,
            number,
        }) = self.another.filter(|a| a.thing.varies())
        else {
            return;
        };
        *self = Self::of_thing(thing, size, self.style(), number.wrapping_add(1), self.view);
    }

    fn style(&self) -> Option<Style> {
        self.objects.first().and_then(|o| o.2)
    }

    /// The same seen from there.
    fn aim(&mut self, view: View) {
        if self.view == view {
            return;
        }
        if let Some(Another {
            thing,
            size,
            number,
        }) = self.another
        {
            *self = Self::of_thing(thing, size, self.style(), number, view);
            return;
        }
        self.view = view;
        for (shape, traits, _, paint) in &mut self.objects {
            if let Shape::Model(model) = &*shape {
                let aimed = Shape::Model(model.clone().aimed(view));
                let f = |p| carried(shape, &aimed, p);
                *traits = traits.map(f).of(&aimed);
                *paint = paint.as_ref().map(|p| p.map(f));
                *shape = aimed;
            }
        }
        let Some(foot) = self.bounds().map(|b| foot(b, view)) else {
            return;
        };
        let f = |p: Pt| p - foot;
        for (shape, traits, _, paint) in &mut self.objects {
            *shape = shape.map(f);
            *traits = traits.map(f);
            if let Some(paint) = paint {
                *paint = paint.map(f);
            }
        }
    }

    /// A picture.
    pub fn of_picture(shape: Shape, pictures: Pictures) -> Self {
        Self {
            objects: vec![(shape, Traits::default(), None, None)],
            pictures,
            another: None,
            view: View::Front,
        }
    }

    /// What was read from a 3D file.
    pub fn of_form(data: Arc<[u8]>, form: Arc<Form>) -> Self {
        let mut pictures = Pictures::default();
        let id = pictures.add(data);
        let model = Model::of_form(id, form, View::Front, Pt::default());
        Self::of_picture(Shape::Model(model), pictures)
    }

    /// The objects of a drawing's first version, standing at the middle of their bottom edge.
    pub fn of(mut document: Document) -> Self {
        let view = View::of(document.plan);
        if let Some(first) = document.versions.first_mut() {
            first.aim(view);
        }
        let first = document.versions.first();
        let objects = first.map(Drawing::objects).unwrap_or_default();
        let all = objects.iter().map(|o| &o.shape);
        let foot = around(all).map(|b| foot(b, View::Front));
        let foot = foot.unwrap_or_default();
        // Notes know their object by its place here.
        let place = |id: ObjectId| {
            let i = objects.iter().position(|o| o.id == id)?;
            Some(ObjectId(i as u64))
        };
        let placed = |shape: Shape| match shape {
            Shape::Note { text, at, on, side } => Shape::Note {
                text,
                at,
                on: on.and_then(place),
                side,
            },
            shape => shape,
        };
        Self {
            objects: objects
                .iter()
                .map(|o| {
                    let f = |p: Pt| p - foot;
                    let shape = placed(o.shape.map(f));
                    (shape, o.traits.map(f), Some(o.style), o.painted(f))
                })
                .collect(),
            pictures: document.pictures,
            another: None,
            view,
        }
    }

    fn at(&self, at: Pt) -> impl Iterator<Item = Stamped> {
        let f = move |p: Pt| p + at;
        let objects = self.objects.iter();
        objects.map(move |(shape, traits, style, paint)| {
            let paint = paint.as_ref().map(|p| p.map(f));
            (shape.map(f), traits.map(f), *style, paint)
        })
    }

    /// Whether all of it stands in the room, and can be put there from every side.
    pub fn is_in_room(&self) -> bool {
        self.objects
            .iter()
            .all(|(shape, ..)| shape.model().is_some())
    }

    pub fn width(&self) -> f64 {
        self.bounds().map_or(0.0, |b| b.width())
    }

    /// The same this wide, and this high or in proportion, about its foot.
    pub fn sized(mut self, width: f64, height: Option<f64>) -> Self {
        self.another = None;
        let Some(b) = self.bounds() else {
            return self;
        };
        let times = |new: f64, was: f64| (was > 0.0).then(|| new / was);
        let across = times(width, b.width());
        let up = height.map_or(across, |h| times(h, b.height()));
        // An upright or level line has only one side: its length.
        let Some(k) = across.or(up).or_else(|| times(width, b.height())) else {
            return self;
        };
        let (across, up) = (across.unwrap_or(k), up.unwrap_or(k));
        let f = |p: Pt| pt(p.x * across, p.y * up);
        for (shape, traits, _, paint) in &mut self.objects {
            // One that's turned has sides of its own: those nearest to across and up count.
            let turn = shape.turn();
            let (wide, high) = if (45.0..135.0).contains(&turn.rem_euclid(180.0)) {
                (up, across)
            } else {
                (across, up)
            };
            let c = shape.frame().center();
            let own = |p: Pt| f(c) + pt((p.x - c.x) * wide, (p.y - c.y) * high);
            if let Some(paint) = paint {
                // Along its own sides, and turned again.
                *paint = paint.map(|p| own(p.turned(-turn, c)).turned(turn, f(c)));
            }
            *shape = if turn == 0.0 {
                shape.map(f)
            } else {
                shape.map(own)
            };
            *traits = traits.map(f);
        }
        self
    }

    /// The same this high, in proportion.
    pub fn tall(self, height: f64) -> Self {
        let high = self.bounds().map_or(0.0, |b| b.height());
        let width = self.width() * height / high;
        if width.is_finite() {
            self.sized(width, Some(height))
        } else {
            self
        }
    }

    fn bounds(&self) -> Option<Bounds> {
        around(self.objects.iter().map(|(shape, ..)| shape))
    }
}

/// The rectangle around these, without the notes unless there's nothing else.
fn around<'a>(shapes: impl Iterator<Item = &'a Shape> + Clone) -> Option<Bounds> {
    let is_note = |s: &&Shape| matches!(s, Shape::Note { .. });
    let all = shapes.clone().filter(|s| !is_note(s)).map(Shape::bounds);
    let all = all.reduce(Bounds::union);
    all.or_else(|| shapes.map(Shape::bounds).reduce(Bounds::union))
}

/// Something the board needs typed before it goes on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask {
    /// Open the menu of what's selected.
    Menu,
    /// A text to put here: [`Board::add_text`], or [`Board::add_text_3d`].
    Text { at: Pt, is_3d: bool },
    /// What this note says: [`Board::write_note`].
    Note(ObjectId),
    /// The real length of what measures `drawn` millimetres in a picture:
    /// [`Board::scale_known`].
    Known { picture: ObjectId, drawn: f64 },
    /// Draw with this color, which was picked.
    Color(Rgb),
}

/// A pointer's position and what's held with it.
#[derive(Debug, Clone, Copy)]
pub struct Pointer {
    pub at: Pt,
    /// The view's scale, so reaches stay the same on screen.
    pub px_per_mm: f64,
    /// Keep shapes regular (Shift): 15° steps, equal sides, circles, proportions.
    pub constrain: bool,
    /// Add to the selection (Ctrl).
    pub add: bool,
}

impl Pointer {
    pub fn mm(&self, px: f64) -> f64 {
        px / self.px_per_mm
    }
}

/// What a press started.
#[derive(Debug)]
enum Drag {
    Place(Symbol, Bounds),
    /// Where the stamp goes.
    Stamp(Pt),
    /// Only waits to be let go.
    Spot,
    Stroke(Vec<Pt>),
    Shape {
        from: Pt,
        to: Pt,
        /// Where the pointer is, which `to` leaves when a size is typed.
        toward: Pt,
        typed: String,
    },
    /// Paints on what's under the pointer.
    Spray {
        /// Where the last puff went.
        last: Pt,
        /// What it went on.
        on: Option<ObjectId>,
    },
    Erase {
        /// All of what's touched, and what's connected.
        whole: bool,
        last: Pt,
        /// It began on paint, so nothing else goes.
        only_paint: bool,
    },
    Move {
        from: Pt,
        moved: bool,
        /// A tap with the Select tool, unless it goes somewhere: that plays a video.
        taps: bool,
        /// How far it was turned while held, degrees clockwise, before it snaps.
        turn: f64,
    },
    Scale {
        fixed: Pt,
        corner: Pt,
        /// From where the corner is seen to where it is.
        off: Pt,
    },
    /// The point that what's selected turns about in Play.
    Pivot,
    /// What's selected, wherever the press was.
    Handle {
        way: Way,
        from: Pt,
        /// What it's scaled or turned about.
        about: Pt,
        /// How far it's turned, degrees clockwise.
        turn: f64,
    },
    Marquee {
        from: Pt,
        to: Pt,
        keep: Vec<ObjectId>,
    },
    Lasso {
        around: Vec<Pt>,
        keep: Vec<ObjectId>,
    },
}

/// How far apart the points of a lasso are, pixels.
const LASSO_PX: f64 = 6.0;

/// The most versions of a drawing: A to Z.
pub const MAX_VERSIONS: usize = 26;

/// What's in the file, to tell what isn't.
#[derive(Debug, PartialEq, Default)]
struct Saved {
    versions: Vec<Drawing>,
    background: Option<Background>,
    shader: Shader,
    hand: Hand,
}

/// A drawing being worked on, in one or several versions to compare, with its tools,
/// selection and history.
#[derive(Debug)]
pub struct Board {
    /// The version shown.
    drawing: Drawing,
    /// The same as it's drawn, where perspective has that otherwise: what's pointed at is
    /// looked for there.
    seen: Option<Drawing>,
    history: History,
    /// Every version with its own history; the one shown is out, and its place is empty.
    versions: Vec<(Drawing, History)>,
    shown: usize,
    saved: Saved,
    /// Every picture placed since the drawing was opened, for undo to bring back.
    pictures: Pictures,
    selection: Vec<ObjectId>,
    /// The selection was made with [`Button::Select`], so it stays with any tool.
    is_picked: bool,
    /// What the last change nudged, if that may still be going on.
    nudged: Vec<ObjectId>,
    /// What the lift of was last sent halfway down, rather than up.
    lowers: Option<ObjectId>,
    /// What the next press does to it.
    way: Option<Way>,
    /// The next press takes a color from the drawing, whatever the tool.
    picking: bool,
    /// [`Button::Drag`] is for moving the view: it takes hold of nothing.
    pans: bool,
    tool: Tool,
    /// The tool before this one, and what the pen made of a stroke then.
    last_tool: Option<(Tool, PenMode)>,
    /// The one used last of each [`Family`].
    latest: [Tool; 3],
    pub style: Style,
    pub grid: bool,
    /// How far apart its dots are, millimetres; 0 has it follow the view.
    pub grid_mm: [f64; 2],
    /// Whether what's drawn and moved snaps to the grid, while that shows.
    pub snap_grid: bool,
    /// Whether it snaps to other objects, and the ceiling.
    pub snap_objects: bool,
    /// Whether sizes are written beside lines and rectangles.
    pub sizes: bool,
    /// Whether the sectors are drawn and numbered.
    pub sectors: bool,
    /// What the pen makes of a stroke.
    pub mode: PenMode,
    /// The unit sizes are written and typed in.
    pub unit: Unit,
    /// Whether areas are written in closed shapes.
    pub areas: bool,
    /// From where it's seen. From above nothing stands on the bottom edge.
    view: View,
    /// How the things in the room look. As with where it's seen from, another one is no change.
    pub shader: Shader,
    /// Who draws all lines.
    pub hand: Hand,
    /// The height of the ceiling to snap to, if there is one.
    pub ceiling: Option<f64>,
    pub background: Option<Background>,
    /// What [`Tool::Stamp`] places.
    pub stamp: Stamp,
    ask: Option<Ask>,
    /// How long a note's side is at the view's scale, millimetres.
    note_side: f64,
    drag: Option<(Drag, Drawing)>,
    held: Vec<Button>,
    press: Option<Press>,
    /// The last change was a restyle that may still be going on (a slider being dragged).
    restyling: bool,
    /// The note whose text was changed last, which may still be going on.
    writing: Option<ObjectId>,
    guides: Vec<Guide>,
}

impl Default for Board {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl Board {
    /// A board with a drawing's versions as they were saved, showing the first.
    pub fn new(mut versions: Vec<Drawing>) -> Self {
        if versions.is_empty() {
            versions.push(Drawing::default());
        }
        let drawing = std::mem::take(&mut versions[0]);
        let mut saved = versions.clone();
        saved[0] = drawing.clone();
        Self {
            seen: None,
            saved: Saved {
                versions: saved,
                ..Saved::default()
            },
            drawing,
            history: History::default(),
            versions: versions
                .into_iter()
                .map(|d| (d, History::default()))
                .collect(),
            shown: 0,
            pictures: Pictures::default(),
            selection: Vec::new(),
            is_picked: false,
            lowers: None,
            nudged: Vec::new(),
            way: None,
            picking: false,
            pans: false,
            tool: Tool::Pen,
            last_tool: None,
            latest: LATEST,
            style: Style {
                color: Rgb::WHITE,
                width: 5.0,
                dash: Dash::Solid,
                heads: crate::heads::Heads::None,
            },
            grid: true,
            grid_mm: GRID,
            snap_grid: true,
            snap_objects: true,
            sizes: true,
            sectors: false,
            mode: PenMode::default(),
            unit: Unit::default(),
            areas: false,
            view: View::Front,
            shader: Shader::Line,
            hand: Hand::Clean,
            ceiling: None,
            background: None,
            stamp: Stamp::default(),
            ask: None,
            note_side: notes::SIDE,
            drag: None,
            held: Vec::new(),
            press: None,
            restyling: false,
            writing: None,
            guides: Vec::new(),
        }
    }

    /// A board as it was left: these versions with the one at `shown` showing, and whether
    /// they have changes that aren't in a file.
    pub fn restored(document: Document, shown: usize, is_unsaved: bool) -> Self {
        let mut board = Self::default();
        board.replace(document);
        let shown = shown.min(board.versions.len() - 1);
        if shown != board.shown {
            board.show_version(shown);
        }
        if is_unsaved {
            // Nothing is the same as no versions at all.
            board.saved = Saved::default();
        }
        board
    }

    /// Puts another drawing on the board; the tool and settings stay.
    pub fn replace(&mut self, document: Document) {
        *self = Self {
            pictures: document.pictures,
            tool: self.tool,
            last_tool: self.last_tool,
            latest: self.latest,
            style: self.style,
            grid: self.grid,
            grid_mm: self.grid_mm,
            snap_grid: self.snap_grid,
            snap_objects: self.snap_objects,
            sizes: self.sizes,
            sectors: self.sectors,
            mode: self.mode,
            unit: self.unit,
            areas: self.areas,
            view: View::of(document.plan),
            shader: document.shader,
            hand: document.hand,
            background: document.background,
            stamp: std::mem::take(&mut self.stamp),
            ..Self::new(document.versions)
        };
        // One picture's length was asked for, and it's gone.
        if matches!(self.tool, Tool::Known(_)) {
            self.tool = Tool::Select;
        }
        self.aim_all();
        self.saved.background = self.background;
        (self.saved.shader, self.saved.hand) = (self.shader, self.hand);
    }

    pub fn drawing(&self) -> &Drawing {
        &self.drawing
    }

    pub fn selection(&self) -> &[ObjectId] {
        &self.selection
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.take_tool(tool, self.mode);
    }

    fn take_tool(&mut self, tool: Tool, mode: PenMode) {
        if !self.can_take(tool) {
            return;
        }
        self.is_picked = false;
        self.cancel();
        let is_other = tool != self.tool || tool == Tool::Pen && mode != self.mode;
        // Measuring in a picture is done once: there's no going back to it.
        if is_other && !matches!(self.tool, Tool::Known(_)) {
            self.last_tool = Some((self.tool, self.mode));
        }
        self.tool = tool;
        self.mode = mode;
        if let Some(family) = tool.family() {
            self.latest[family as usize] = tool;
        }
        if !tool.selects() {
            self.selection.clear();
        }
    }

    /// Goes back to the tool before this one; again, to this one. Each of the pen's modes
    /// counts as a tool. There's none at first.
    pub fn swap_tool(&mut self) {
        if let Some((tool, mode)) = self.last_tool {
            let is_pen = tool == Tool::Pen;
            self.take_tool(tool, if is_pen { mode } else { self.mode });
        }
    }

    /// The tool that swapping them takes, and what the pen makes of a stroke then.
    pub fn last_tool(&self) -> Option<(Tool, PenMode)> {
        self.last_tool
    }

    /// The tool of these that was used last.
    pub fn latest(&self, family: Family) -> Tool {
        self.latest[family as usize]
    }

    /// Takes the pen, which makes this of a stroke.
    pub fn take_pen(&mut self, mode: PenMode) {
        self.take_tool(Tool::Pen, mode);
    }

    /// The lines showing what's being lined up with.
    pub fn guides(&self) -> &[Guide] {
        &self.guides
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Whether it's seen from above, as on a floor.
    pub fn is_plan(&self) -> bool {
        self.view == View::Above
    }

    /// From where it's seen.
    pub fn view(&self) -> View {
        self.view
    }

    /// Sees the drawing from above, or from the front: what's in the room is seen from
    /// there, and what's flat stays as it is.
    pub fn set_plan(&mut self, is_plan: bool) {
        self.look_from(View::of(is_plan));
    }

    /// Sees the drawing from there. Where nothing can be drawn by hand, the tool that would is
    /// put down, and what's flat isn't selected.
    pub fn look_from(&mut self, view: View) {
        self.cancel();
        self.view = view;
        self.aim_all();
        if !self.can_take(self.tool) {
            self.set_tool(Tool::Select);
        }
        let drawing = &self.drawing;
        self.selection.retain(|id| drawing.is_within_reach(*id));
    }

    /// Whether a tool does anything from here: drawing by hand is on the wall or the floor.
    pub fn can_take(&self, tool: Tool) -> bool {
        let is_for_all = matches!(tool, Tool::Eraser | Tool::EraseAll | Tool::Symbol(_))
            || tool.selects()
            || tool == Tool::Stamp && self.stamp.is_in_room();
        is_for_all || self.view.is_drawn_on()
    }

    /// Has all versions seen from there, and what's in the file: only looking isn't a change.
    fn aim_all(&mut self) {
        let view = self.view;
        let others = self.versions.iter_mut().map(|(drawing, _)| drawing);
        for drawing in others.chain(&mut self.saved.versions) {
            drawing.aim(view);
        }
        self.aim();
    }

    /// Has the drawing shown, and what's to be placed, seen from where the board is.
    fn aim(&mut self) {
        let view = self.view;
        self.drawing.aim(view);
        self.stamp.aim(view);
    }

    /// Makes every text as wide for its height as `ratio` says: a drawing may be from when
    /// they were written in other letters. That's no change of the drawing.
    pub fn fit_texts(&mut self, ratio: impl Fn(&str) -> f64) {
        /// Nearer than this it fits already: doing it again changes nothing at all.
        const SAME: f64 = 1e-6;
        let versions = self.versions.iter_mut().map(|(drawing, _)| drawing);
        let versions = versions.chain(&mut self.saved.versions);
        for drawing in versions.chain([&mut self.drawing]) {
            drawing.repose(|o| {
                let Shape::Text { text, .. } = &o.shape else {
                    return None;
                };
                let (frame, ratio) = (o.shape.frame(), ratio(text));
                if (frame.width() - frame.height() * ratio).abs() <= SAME * frame.width() {
                    return None;
                }
                let shape = o.shape.with_text(text.clone(), ratio)?;
                Some((shape, o.traits, o.paint.clone()))
            });
        }
    }

    /// Whether anything changed since it was saved or opened. From where it's seen is no change.
    pub fn is_unsaved(&self) -> bool {
        self.versions.len() != self.saved.versions.len()
            || self.background != self.saved.background
            || (self.shader, self.hand) != (self.saved.shader, self.saved.hand)
            || (0..self.versions.len()).any(|i| *self.version(i) != self.saved.versions[i])
    }

    /// Notes that this is now in the file. The board may have changed again since.
    pub fn mark_saved(&mut self, document: Document) {
        if !self.view.is_drawn_on() {
            // The file is as from the front, where points are rounded: so are these then, or
            // what was just saved would count as changed.
            let view = self.view;
            let others = self.versions.iter_mut().map(|(drawing, _)| drawing);
            for drawing in others.chain([&mut self.drawing]) {
                drawing.aim(View::Front);
                drawing.aim(view);
            }
        }
        self.saved = Saved {
            versions: document.versions,
            background: document.background,
            shader: document.shader,
            hand: document.hand,
        };
        self.aim_all();
    }

    fn version(&self, i: usize) -> &Drawing {
        if i == self.shown {
            &self.drawing
        } else {
            &self.versions[i].0
        }
    }

    /// Every version with the pictures they show, for saving.
    pub fn document(&self) -> Document {
        let versions = (0..self.versions.len()).map(|i| {
            let mut drawing = self.version(i).clone();
            if !self.view.is_drawn_on() {
                // A file is as from the front, or from above.
                drawing.aim(View::Front);
            }
            drawing
        });
        let mut document = Document {
            versions: versions.collect(),
            pictures: Pictures::default(),
            plan: self.is_plan(),
            shader: self.shader,
            hand: self.hand,
            background: self.background,
        };
        document.pictures = self.pictures.only(document.shown());
        document
    }

    pub fn pictures(&self) -> &Pictures {
        &self.pictures
    }

    /// Puts a picture in the drawing, in front of the others, and selects it.
    pub fn add_picture(&mut self, data: Arc<[u8]>, at: Bounds, inverted: bool) -> PictureId {
        self.set_tool(Tool::Select);
        let before = self.drawing.clone();
        let picture = self.pictures.add(data);
        let shape = picture_in(picture, at, inverted);
        self.selection = vec![self.drawing.add(self.style, shape)];
        self.keep(before);
        picture
    }

    /// Puts what was read from a 3D file on the floor, standing there or seen from above as
    /// the drawing is, and selects it.
    pub fn add_form(&mut self, data: Arc<[u8]>, form: Arc<Form>, foot: Pt) {
        self.set_tool(Tool::Select);
        let before = self.drawing.clone();
        let id = self.pictures.add(data);
        let model = Model::of_form(id, form, self.view, foot);
        self.selection = vec![self.drawing.add(self.style, Shape::Model(model))];
        self.keep(before);
    }

    /// Whether something read from a 3D file is selected.
    pub fn can_stand_up(&self) -> bool {
        let mut selected = self.selection.iter().filter_map(|id| self.drawing.get(*id));
        selected
            .any(|o| !o.traits.locked && o.shape.model().is_some_and(|m| m.kind() == Kind::Form))
    }

    /// Stands what was read from 3D files up the next way.
    pub fn stand_selection_up(&mut self) {
        self.cancel();
        let before = self.drawing.clone();
        for id in &self.selection {
            if let Some(o) = before.get(*id).filter(|o| !o.traits.locked)
                && let Some(model) = o.shape.model().and_then(Model::stood_up)
            {
                self.drawing.reshape(*id, Shape::Model(model));
            }
        }
        self.keep(before);
    }

    /// Lays a plan behind everything, faint and locked, to be drawn over and seen from above.
    /// One whose scale isn't known is measured next: a length in it is asked for.
    pub fn add_plan(&mut self, data: Arc<[u8]>, at: Bounds, inverted: bool, is_known: bool) {
        self.set_tool(Tool::Select);
        let before = self.drawing.clone();
        let picture = self.pictures.add(data);
        let traits = Traits {
            locked: true,
            faded: true,
            ..Traits::default()
        };
        let shape = picture_in(picture, at, inverted);
        let id = self.drawing.add_with(self.style, shape, traits);
        self.drawing.reorder(&[id], Order::Back);
        self.selection.clear();
        self.keep(before);
        self.view = View::Above;
        self.aim_all();
        if !is_known {
            self.set_tool(Tool::Known(id));
        }
    }

    /// Says that a picture stands for the video in this file.
    pub fn add_video(&mut self, picture: PictureId, path: &str) {
        self.pictures.add_video(picture, path);
    }

    /// Swaps left and right of the selection as a whole, or top and bottom if it's `vertical`.
    pub fn flip_selection(&mut self, vertical: bool) {
        self.cancel();
        let Some(bounds) = self.selection_bounds() else {
            return;
        };
        let before = self.drawing.clone();
        for id in &self.free_selected() {
            if let Some(o) = before.get(*id) {
                let flipped = o.shape.flipped(vertical, bounds.center());
                self.drawing.set_shape(*id, flipped);
                let f = |p| mirrored(p, vertical, bounds.center());
                self.drawing.set_traits(*id, o.traits.map(f));
                self.drawing.set_paint(*id, o.painted(f));
                self.drawing.lead_notes(&before, *id, f);
            }
        }
        self.keep(before);
    }

    /// Whether a picture is selected.
    pub fn has_picture_selected(&self) -> bool {
        self.selection
            .iter()
            .any(|id| is_picture(&self.drawing, *id))
    }

    /// The selected pictures that aren't videos, each once.
    pub fn selected_pictures(&self) -> Vec<PictureId> {
        let mut all = Vec::new();
        for id in &self.selection {
            if let Some(Shape::Picture { picture, .. }) = self.drawing.get(*id).map(|o| &o.shape)
                && self.pictures.video(*picture).is_none()
                && !all.contains(picture)
            {
                all.push(*picture);
            }
        }
        all
    }

    /// Shows another picture in this one's place, as large as fits in it with these proportions,
    /// its width by its height.
    pub fn replace_picture(
        &mut self,
        id: ObjectId,
        data: Arc<[u8]>,
        proportion: f64,
        inverted: bool,
    ) -> Option<PictureId> {
        self.cancel();
        let o = self.drawing.get(id)?;
        let Shape::Picture { turn, .. } = o.shape else {
            return None;
        };
        let (frame, traits) = (o.shape.frame(), o.traits);
        if !proportion.is_finite() || proportion <= 0.0 {
            return None;
        }
        let before = self.drawing.clone();
        let wide = frame.width().min(frame.height() * proportion);
        let half = pt(wide, wide / proportion) * 0.5;
        let picture = self.pictures.add(data);
        let at = Bounds::of(frame.center() - half, frame.center() + half);
        let mut shape = picture_in(picture, at, inverted);
        if let Shape::Picture { turn: new, .. } = &mut shape {
            *new = turn;
        }
        self.drawing.reshape(id, shape);
        let paused = false;
        self.drawing.set_traits(id, Traits { paused, ..traits });
        self.keep(before);
        Some(picture)
    }

    /// Shows another picture of the same size in place of one, in these objects. If it's
    /// `dark`, its dark parts are shown light from now on.
    pub fn swap_picture(&mut self, ids: &[ObjectId], was: PictureId, data: Arc<[u8]>, dark: bool) {
        self.cancel();
        let before = self.drawing.clone();
        let new = self.pictures.add(data);
        for id in ids {
            let Some(mut shape) = before.get(*id).map(|o| o.shape.clone()) else {
                continue;
            };
            if let Shape::Picture {
                picture, inverted, ..
            } = &mut shape
                && *picture == was
            {
                *picture = new;
                *inverted |= dark;
                self.drawing.set_shape(*id, shape);
            }
        }
        self.keep(before);
    }

    /// Which version is shown, of how many.
    pub fn shown(&self) -> (usize, usize) {
        (self.shown, self.versions.len())
    }

    /// The version before the one shown, before the first the last, if there are several.
    pub fn previous(&self) -> Option<(usize, &Drawing)> {
        let n = self.versions.len();
        let i = (self.shown + n - 1) % n;
        (n > 1).then(|| (i, self.version(i)))
    }

    /// Adds a version, a copy of the one shown, after the others, and shows it.
    pub fn add_version(&mut self) {
        self.cancel();
        if self.versions.len() < MAX_VERSIONS {
            self.versions
                .push((self.drawing.clone(), History::default()));
            self.show_version(self.versions.len() - 1);
        }
    }

    /// Shows the next version, or the one before; from the last on to the first. One left
    /// empty is dropped, which is how a version is removed.
    pub fn cycle_version(&mut self, forward: bool) {
        self.cancel();
        let n = self.versions.len();
        if n < 2 {
            return;
        }
        let from = self.shown;
        let to = (from + if forward { 1 } else { n - 1 }) % n;
        self.show_version(to);
        if self.versions[from].0.objects().is_empty() {
            self.versions.remove(from);
            if from < self.shown {
                self.shown -= 1;
            }
        }
    }

    fn show_version(&mut self, i: usize) {
        self.end_restyle();
        self.selection.clear();
        let drawing = std::mem::take(&mut self.versions[i].0);
        let history = std::mem::take(&mut self.versions[i].1);
        self.versions[self.shown] = (
            std::mem::replace(&mut self.drawing, drawing),
            std::mem::replace(&mut self.history, history),
        );
        self.shown = i;
        self.aim();
    }

    /// Whether what's held can be turned about its upright axis.
    pub fn holds_model(&self) -> bool {
        let is_model = |id: &ObjectId| {
            let o = self.drawing.get(*id);
            o.is_some_and(|o| o.shape.model().is_some())
        };
        self.holds_object() && self.selection.iter().any(is_model)
    }

    /// How far up the lift of the one selected thing that has one is, of 1.
    pub fn selected_lift(&self) -> Option<f64> {
        let [id] = self.selection[..] else {
            return None;
        };
        let o = self.drawing.get(id).filter(|o| !o.traits.locked)?;
        o.shape.model()?.lift()
    }

    /// What [`Self::lift_selection`] does, if a lift is selected.
    pub fn next_lift(&self) -> Option<Lifting> {
        let lift = self.selected_lift()?;
        Some(if !(0.25..=0.75).contains(&lift) {
            Lifting::Halfway
        } else if self.lowers.is_some() && self.lowers.as_ref() == self.selection.first() {
            Lifting::Lower
        } else {
            Lifting::Raise
        })
    }

    /// Sends the selected thing's lift up or down by half its way, and back from its ends.
    pub fn lift_selection(&mut self) {
        self.cancel();
        let (Some(next), Some(lift), [id]) =
            (self.next_lift(), self.selected_lift(), &*self.selection)
        else {
            return;
        };
        let (id, before) = (*id, self.drawing.clone());
        if let Some(o) = before.get(id)
            && let Some(model) = o.shape.model()
        {
            let to = match next {
                Lifting::Raise => 1.0,
                Lifting::Halfway => 0.5,
                Lifting::Lower => 0.0,
            };
            self.lowers = (lift > to).then_some(id);
            let shape = Shape::Model(model.clone().lifted(to));
            self.drawing.reshape(id, shape);
        }
        self.keep(before);
    }

    /// Whether the one selected monitor's screen stands upright, if one is selected.
    pub fn selected_portrait(&self) -> Option<bool> {
        let [id] = self.selection[..] else {
            return None;
        };
        let o = self.drawing.get(id).filter(|o| !o.traits.locked)?;
        o.shape.model()?;
        monitors::portrait(&o.shape)
    }

    /// Whether something is selected that there are others of, as a tree or a person.
    pub fn can_reroll(&self) -> bool {
        let mut selected = self.selection.iter().filter_map(|id| self.drawing.get(*id));
        selected.any(|o| !o.traits.locked && o.shape.model().is_some_and(|m| m.kind().has_others()))
    }

    /// How large the one selected monitor's screen is, inches across, if there are others.
    pub fn selected_inches(&self) -> Option<u32> {
        let [id] = self.selection[..] else {
            return None;
        };
        self.drawing.get(id)?.shape.model()?.inches()
    }

    /// Takes another one of what there are others of: same place and turn.
    pub fn reroll_selection(&mut self) {
        self.cancel();
        let before = self.drawing.clone();
        for id in &self.selection {
            if let Some(o) = before.get(*id).filter(|o| !o.traits.locked)
                && let Some(model) = o.shape.model().filter(|m| m.kind().has_others())
            {
                self.drawing.reshape(*id, Shape::Model(model.another()));
            }
        }
        self.keep(before);
    }

    /// The movable walls that are selected and can change.
    fn selected_walls(&self) -> impl Iterator<Item = (ObjectId, &Model, u8)> {
        let selected = self.selection.iter().filter_map(|id| self.drawing.get(*id));
        selected.filter(|o| !o.traits.locked).filter_map(|o| {
            let model = o.shape.model()?;
            Some((o.id, model, model.open_ends()?))
        })
    }

    /// How many ends of the selected movable wall are open, or of the first of them.
    pub fn open_ends(&self) -> Option<u8> {
        self.selected_walls().next().map(|(_, _, open)| open)
    }

    /// Opens one more end of all selected movable walls, or closes both once both are open.
    pub fn open_next_end(&mut self) {
        self.cancel();
        let Some(open) = self.open_ends() else {
            return;
        };
        let next = if open >= 2 { 0 } else { open + 1 };
        let new: Vec<_> = self
            .selected_walls()
            .map(|(id, wall, _)| (id, wall.clone().with_open_ends(next)))
            .collect();
        let before = self.drawing.clone();
        for (id, wall) in new {
            self.drawing.reshape(id, Shape::Model(wall));
        }
        self.keep(before);
    }

    /// Whether the selected fans run when Play starts; `None` if anything else is selected.
    pub fn fans(&self) -> Option<bool> {
        let is_fan = |o: &Object| o.shape.model().is_some_and(|m| m.kind() == Kind::Fan);
        let are_fans = self.all_selected(is_fan);
        are_fans.then(|| !self.all_selected(|o| o.traits.paused))
    }

    /// Whether something flat that can be a solid is selected, see [`Self::make_solid`].
    pub fn can_be_solid(&self) -> bool {
        let is_seen = matches!(self.view, View::Front | View::Above);
        let mut selected = self.selection.iter().filter_map(|id| self.drawing.get(*id));
        let is_flat = |o: &Object| matches!(o.shape, Shape::Rect { .. } | Shape::Ellipse { .. });
        is_seen && selected.any(|o| !o.traits.locked && is_flat(o))
    }

    /// Whether there's a circle among what [`Self::make_solid`] changes, to make a ball of.
    pub fn can_be_ball(&self) -> bool {
        let is_circle = |id: &ObjectId| {
            let o = self.drawing.get(*id);
            o.is_some_and(|o| matches!(o.shape, Shape::Ellipse { .. }))
        };
        self.can_be_solid() && self.free_selected().iter().any(is_circle)
    }

    /// Makes boxes of the selected rectangles and cylinders of circles, or only balls of
    /// circles: as deep as their shorter side.
    pub fn make_solid(&mut self, is_ball: bool) {
        self.cancel();
        let before = self.drawing.clone();
        for id in &self.free_selected() {
            let Some(o) = before.get(*id) else { continue };
            let Some(model) = Model::of_flat(&o.shape, self.view, is_ball) else {
                continue;
            };
            let shape = Shape::Model(model);
            // It does what a ball does, unless it was told to do something else.
            if o.traits.motion == usual_motion(&o.shape) {
                let motion = usual_motion(&shape);
                self.drawing.set_traits(*id, Traits { motion, ..o.traits });
            }
            self.drawing.reshape(*id, shape);
        }
        self.keep(before);
    }

    /// Turns what's selected in the room so many degrees clockwise about its upright axis, each
    /// where it stands.
    pub fn pivot_selection(&mut self, by: f64) {
        self.pivot_each(|_| by);
    }

    /// Has what's selected in the room look to the front again.
    pub fn face_front(&mut self) {
        self.pivot_each(|m| -m.yaw());
    }

    /// Whether [`Self::face_front`] would do something.
    pub fn is_pivoted(&self) -> bool {
        let is_turned = |id: &ObjectId| {
            let o = self.drawing.get(*id);
            o.and_then(|o| o.shape.model())
                .is_some_and(|m| m.yaw() != 0.0)
        };
        self.free_selected().iter().any(is_turned)
    }

    fn pivot_each(&mut self, by: impl Fn(&Model) -> f64) {
        self.cancel();
        let before = self.drawing.clone();
        let free = self.free_selected();
        let selection = std::mem::take(&mut self.selection);
        for id in free {
            let turn = before.get(id).and_then(|o| o.shape.model()).map(&by);
            if let Some(turn) = turn {
                let now = self.drawing.clone();
                self.selection = vec![id];
                self.turn_about(&now, Way::Pivot, turn, Pt::default());
            }
        }
        self.selection = selection;
        self.keep(before);
    }

    /// Selects everything of the same kind as what's selected, also in groups.
    pub fn select_similar(&mut self) {
        self.cancel();
        let drawing = &self.drawing;
        let like: Vec<_> = self
            .selection
            .iter()
            .filter_map(|id| drawing.get(*id))
            .collect();
        let is_like =
            |o: &Object| !o.traits.locked && like.iter().any(|l| is_similar(&l.shape, &o.shape));
        let alike = drawing.objects().iter();
        let alike = alike.filter(|o| is_like(o) && drawing.reaches(o));
        let ids = drawing.with_groups(alike.map(|o| o.id).collect());
        self.pick(ids, true);
        self.is_picked = true;
    }

    /// The object whose size is offered for typing: the one selected, else the last drawn.
    pub fn sized(&self) -> Option<&Object> {
        let object = match self.selection.as_slice() {
            [] => &**self.drawing.objects().last().filter(|o| !o.traits.locked)?,
            [id] => self.drawing.get(*id)?,
            _ => return None,
        };
        size::of(&object.shape, self.unit).map(|_| object)
    }

    /// Gives an object the size typed; nothing happens if it isn't one.
    pub fn resize(&mut self, id: ObjectId, text: &str) {
        self.cancel();
        let before = self.drawing.clone();
        let shape = self
            .drawing
            .get(id)
            .filter(|o| !o.traits.locked)
            .and_then(|o| size::retyped(&o.shape, text, self.unit));
        if let Some(shape) = shape {
            self.drawing.reshape(id, shape);
            self.keep(before);
        }
    }

    /// The size typed so far while a line or rectangle is drawn; `None` if neither is.
    pub fn typed(&self) -> Option<&str> {
        match &self.drag {
            Some((Drag::Shape { typed, .. }, _)) => Some(typed),
            _ => None,
        }
    }

    /// Types a size for the line or rectangle being drawn, instead of pointing at it.
    pub fn type_size(&mut self, change: impl FnOnce(&mut String)) {
        if let Some((
            Drag::Shape {
                from,
                to,
                toward,
                typed,
            },
            _,
        )) = &mut self.drag
        {
            change(typed);
            *to = typed_end(self.tool, *from, *toward, typed, self.unit);
        }
    }

    /// The object being drawn, not yet in the drawing.
    pub fn preview(&self) -> Option<Shape> {
        match &self.drag.as_ref()?.0 {
            Drag::Stroke(points) => Some(Shape::Stroke {
                points: points.clone(),
            }),
            Drag::Shape { from, to, .. } => Some(shape_of(self.tool, *from, *to)),
            Drag::Place(symbol, at) => Some(self.person_at(*symbol, *at)),
            _ => None,
        }
    }

    /// The rectangle being dragged around objects to select them.
    pub fn lasso(&self) -> &[Pt] {
        match &self.drag {
            Some((Drag::Lasso { around, .. }, _)) => around,
            _ => &[],
        }
    }

    pub fn marquee(&self) -> Option<Bounds> {
        match &self.drag.as_ref()?.0 {
            Drag::Marquee { from, to, .. } => Some(Bounds::of(*from, *to)),
            _ => None,
        }
    }

    /// The rectangle around the selection.
    pub fn selection_bounds(&self) -> Option<Bounds> {
        self.drawing.bounds_of(&self.selection)
    }

    /// Has [`Button::Drag`], and two buttons together, move the view rather than what's there.
    /// The view is the caller's to move, while [`Self::is_drag_held`].
    pub fn set_pans(&mut self, pans: bool) {
        self.pans = pans;
    }

    /// Whether [`Button::Drag`] moves the view.
    pub fn pans(&self) -> bool {
        self.pans
    }

    /// Takes the drawing as it's drawn now, for what's pointed at to be looked for where
    /// it's seen. `None` where that's where it is.
    pub fn see(&mut self, seen: Option<Drawing>) {
        self.seen = seen;
    }

    /// The drawing as it's drawn.
    fn as_seen(&self) -> &Drawing {
        self.seen.as_ref().unwrap_or(&self.drawing)
    }

    /// The rectangle around an object as it's drawn.
    fn seen_bounds(&self, o: &Object) -> Bounds {
        let seen = self.seen.as_ref().and_then(|s| s.get(o.id));
        // Two that are only seen differently are equal, so that's asked too.
        let differs =
            |s: &&Object| s.shape != o.shape || s.shape.model().is_some_and(Model::is_eyed);
        seen.filter(differs)
            .and_then(|seen| Bounds::around(seen.shape.lines().into_iter().flatten()))
            .unwrap_or_else(|| o.shape.bounds())
    }

    /// The rectangle around the selection as it's drawn: its frame and handles go there.
    pub fn selection_frame(&self) -> Option<Bounds> {
        let selected = self.drawing.objects().iter();
        selected
            .filter(|o| self.selection.contains(&o.id))
            .map(|o| self.seen_bounds(o))
            .reduce(Bounds::union)
    }

    /// How far what's selected is drawn from where it is.
    pub fn seen_off(&self) -> Pt {
        match (self.selection_frame(), self.selection_bounds()) {
            (Some(seen), Some(is)) => seen.center() - is.center(),
            _ => Pt::default(),
        }
    }

    /// Whether a drag button is down: moving something or the view, or about to.
    pub fn is_drag_held(&self) -> bool {
        self.press.is_some_and(|p| p.button == Button::Drag)
    }

    /// Whether an object is held, to move or turn.
    pub fn holds_object(&self) -> bool {
        matches!(self.drag, Some((Drag::Move { .. }, _)))
    }

    /// Whether [`Button::Select`] is held on an object, to move it or for its menu.
    pub fn is_select_held(&self) -> bool {
        let press = self.press.filter(|p| p.button == Button::Select);
        press.is_some_and(|p| p.on_locked || self.holds_object())
    }

    /// Turns what's held `by` more degrees clockwise about where it's held, in steps of 15°.
    /// A thing in the room turns about its upright axis, also on a wall.
    /// `false` if nothing is.
    pub fn turn_held(&mut self, by: f64, p: Pointer) -> bool {
        let Some((Drag::Move { turn, .. }, _)) = &mut self.drag else {
            return false;
        };
        *turn += by;
        self.moved(p);
        true
    }

    /// How far what's held was turned, degrees clockwise; `None` if it isn't.
    pub fn held_turn(&self) -> Option<f64> {
        match &self.drag.as_ref()?.0 {
            Drag::Move { turn, .. } => Some(snapped_turn(*turn)).filter(|t| *t != 0.0),
            Drag::Handle { way, turn, .. } if *way != Way::Scale => Some(*turn),
            _ => None,
        }
    }

    /// Has the next press and drag, wherever it is, change what's selected this way. Until
    /// then it stays selected, with any tool.
    pub fn handle(&mut self, way: Way) {
        self.cancel();
        self.selection = self.free_selected();
        self.way = self.can_handle(way).then_some(way);
    }

    /// Whether [`Self::handle`] would do something.
    pub fn can_handle(&self, way: Way) -> bool {
        let is_model = |id: &ObjectId| {
            let o = self.drawing.get(*id);
            o.is_some_and(|o| o.shape.model().is_some())
        };
        let free = self.free_selected();
        self.can_scale() && !free.is_empty() && (way != Way::Pivot || free.iter().any(is_model))
    }

    /// Whether something else than notes is selected: those are always as large as real ones,
    /// and upright.
    pub fn can_scale(&self) -> bool {
        let mut selected = self.selection.iter().filter_map(|id| self.drawing.get(*id));
        selected.any(|o| !matches!(o.shape, Shape::Note { .. }))
    }

    /// What the next press does to what's selected.
    pub fn handling(&self) -> Option<Way> {
        self.way
    }

    /// Makes the selection as much larger as the pointer is farther from `fixed` now.
    fn scale_about(&mut self, before: &Drawing, fixed: Pt, from: Pt, p: Pointer) {
        self.drawing = before.clone();
        let Some(b) = self.selection_bounds() else {
            return;
        };
        let was = from.dist(fixed);
        // Close to it, any movement would be a lot.
        let k = 1.0 + (p.at.dist(fixed) - was) / was.max(p.mm(NEAR_PX));
        let size = b.width().max(b.height()).max(f64::MIN_POSITIVE);
        let k = k.clamp(
            (SCALED.start() / size).min(1.0),
            (SCALED.end() / size).max(1.0),
        );
        self.reshape(before, |q| fixed + (q - fixed) * k);
    }

    /// Turns the selection as it was `before`.
    fn turn_about(&mut self, before: &Drawing, way: Way, turn: f64, about: Pt) {
        self.drawing = before.clone();
        if turn == 0.0 {
            return;
        }
        for id in &self.selection {
            let Some(o) = before.get(*id) else {
                continue;
            };
            let mut about = about;
            if let Shape::Model(m) = &o.shape {
                // It tumbles only from the front and the back.
                let is_spun = way == Way::Pivot || !matches!(m.view(), View::Front | View::Back);
                if is_spun && m.view() != View::Above {
                    let spun = Shape::Model(turned_in_room(m, turn, None));
                    self.drawing.reshape(*id, spun);
                    continue;
                }
            }
            if way == Way::Pivot {
                if o.shape.model().is_none() {
                    continue;
                }
                // Each where it stands.
                about = o.shape.frame().center();
            }
            let f = |q: Pt| q.turned(turn, about);
            self.drawing.set_shape(*id, o.shape.turned(turn, about));
            self.drawing.set_traits(*id, o.traits.map(f));
            self.drawing.set_paint(*id, o.painted(f));
            self.drawing.lead_notes(before, *id, f);
        }
    }

    /// Makes the selection a step larger or smaller, from the middle of its bottom edge, so
    /// that what stands on the floor stays on it. With nothing selected, the object at `p`.
    pub fn scale_by_step(&mut self, larger: bool, p: Option<Pointer>) {
        self.cancel();
        if self.selection.is_empty() {
            let hit = p.and_then(|p| self.as_seen().hit(p.at, p.mm(PICK_PX)));
            self.selection = self.drawing.with_groups(hit.into_iter().collect());
        }
        let Some(b) = self.selection_bounds().filter(|_| self.can_scale()) else {
            self.leave_selection();
            return;
        };
        let fixed = pt(b.center().x, b.max.y);
        let k = if larger { SCALE_STEP } else { 1.0 / SCALE_STEP };
        let size = b.width().max(b.height()) * k;
        if !SCALED.contains(&size) {
            self.leave_selection();
            return;
        }
        let before = self.drawing.clone();
        self.reshape(&before, |q| fixed + (q - fixed) * k);
        self.leave_selection();
        self.keep(before);
    }

    /// Ends what the buttons held down are doing, as if it never happened. Letting go of
    /// them then does nothing.
    pub fn drop_press(&mut self) {
        self.cancel();
        self.press = None;
    }

    /// Lets go of what the drag button holds and leaves it selected, as if it was only
    /// pointed at; `false` if it holds no object. See [`Self::leave_selection`].
    pub fn point_out(&mut self) -> bool {
        let holds = self.holds_object();
        let selection = std::mem::take(&mut self.selection);
        self.drop_press();
        if holds {
            self.selection = selection;
        }
        holds
    }

    pub fn is_erasing(&self) -> bool {
        matches!(self.drag, Some((Drag::Erase { .. }, _)))
    }

    /// A button goes down or up at `p`.
    pub fn button(&mut self, button: Button, down: bool, p: Pointer) {
        let was_down = self.held.contains(&button);
        if was_down == down {
            return;
        }
        if !down {
            self.held.retain(|b| *b != button);
            // The first button up ends it; the other one of a pair then does nothing.
            if let Some(press) = self.press
                && (press.button == button || press.button == Button::Drag)
            {
                self.press = None;
                self.release(p);
                if press.again && press.at.dist(p.at) <= p.mm(CLICK_PX) {
                    self.ask = Some(Ask::Menu);
                }
            }
            return;
        }
        self.held.push(button);
        let button = match self.press {
            None if self.held.len() == 1 => button,
            Some(now) if now.button != Button::Drag && now.at.dist(p.at) <= p.mm(JOIN_PX) => {
                Button::Drag
            }
            _ => return,
        };
        self.nudged.clear();
        let (mut again, mut on_locked) = (false, false);
        match button {
            Button::Draw if self.picking => {
                if let Some(color) = self.color_at(p) {
                    self.picking = false;
                    self.ask = Some(Ask::Color(color));
                }
                return;
            }
            Button::Draw => {
                if !self.tool.selects() && self.way.is_none() {
                    self.is_picked = false;
                    self.leave_selection();
                }
                self.press(p);
            }
            Button::Erase => {
                self.is_picked = false;
                self.press_erase(p, false);
            }
            Button::Select => (again, on_locked) = self.press_right(p),
            Button::Drag if self.pans => self.cancel(),
            Button::Drag => self.press_drag(p),
        }
        self.press = Some(Press {
            button,
            at: p.at,
            again,
            on_locked,
        });
    }

    /// Selects what's at `p`, as [`Tool::Select`] would; gives whether that was selected
    /// already, and whether it's locked.
    fn press_right(&mut self, p: Pointer) -> (bool, bool) {
        self.cancel();
        let slack = p.mm(PICK_PX);
        let free = self.as_seen().hit(p.at, slack);
        let hit = free.or_else(|| self.as_seen().hit_locked(p.at, slack));
        let on_locked = free.is_none() && hit.is_some();
        let again = hit.is_some_and(|id| self.selection.contains(&id)) && !p.add;
        self.is_picked = true;
        let before = self.drawing.clone();
        let mut drag = self.press_select(p);
        if let Drag::Move { taps, .. } = &mut drag {
            // It doesn't pause a video.
            *taps = false;
        }
        self.drag = Some((drag, before));
        (again, on_locked)
    }

    /// Has the next press take the color of what's there, or no more. The tool and what's
    /// selected stay as they are.
    pub fn pick_color(&mut self) {
        let is_picking = self.picking;
        self.cancel();
        self.picking = !is_picking;
    }

    pub fn is_picking(&self) -> bool {
        self.picking
    }

    /// The color of the object at `p`, also of one that's locked. A picture and a note have
    /// none to give.
    pub fn color_at(&self, p: Pointer) -> Option<Rgb> {
        let slack = p.mm(PICK_PX);
        let hit = self.as_seen().hit(p.at, slack);
        let id = hit.or_else(|| self.as_seen().hit_locked(p.at, slack))?;
        self.drawing.get(id)?.own_color()
    }

    /// Selects what's at `p` to open its menu, whatever the tool; `false` if there's nothing.
    pub fn select_at(&mut self, p: Pointer) -> bool {
        let Some(id) = self.as_seen().hit(p.at, p.mm(PICK_PX)) else {
            return false;
        };
        self.is_picked = true;
        if !self.selection.contains(&id) {
            self.selection = self.drawing.with_groups(vec![id]);
        }
        true
    }

    /// Moves what's selected by so much; gives whether anything was. All nudges of the same
    /// selection are one step to undo.
    pub fn nudge(&mut self, by: Pt) -> bool {
        if self.drag.is_some() || !self.has_free_selected() {
            return false;
        }
        let before = self.drawing.clone();
        self.reshape(&before, |q| q + by);
        if self.is_plan() || self.holds_model() {
            self.drawing.sort_by_nearness();
        }
        if self.nudged != self.selection {
            self.end_restyle();
            self.history.push(before);
            self.nudged.clone_from(&self.selection);
        }
        true
    }

    /// What's free around what's selected, or being moved, and its neighbors.
    pub fn gaps(&self) -> Vec<Gap> {
        match self.drag {
            None | Some((Drag::Move { .. }, _)) => {
                gaps::around(&self.drawing, &self.selection, self.ceiling)
            }
            Some(_) => Vec::new(),
        }
    }

    /// Moves what's selected so that the gap on one side is as wide as typed, as one step;
    /// nothing happens if that's no length.
    pub fn set_gap(&mut self, toward: Toward, text: &str) {
        let gap = self.gaps().into_iter().find(|g| g.toward == toward);
        if let (Some(gap), Some(wide)) = (gap, self.unit.parse_from_none(text)) {
            self.end_restyle();
            self.nudge(gap.to_be(wide));
            self.end_restyle();
        }
    }

    fn press_erase(&mut self, p: Pointer, whole: bool) {
        self.cancel();
        let before = self.drawing.clone();
        let only_paint = !whole && is_on_paint(&self.drawing, p.at, p.mm(ERASER_PX));
        self.rub(p.at, p, only_paint, whole);
        let last = p.at;
        let held = Drag::Erase {
            last,
            only_paint,
            whole,
        };
        self.drag = Some((held, before));
    }

    fn rub(&mut self, from: Pt, p: Pointer, only_paint: bool, whole: bool) {
        let rub = if whole {
            erase_connected
        } else if only_paint {
            erase_paint
        } else {
            erase
        };
        rub(&mut self.drawing, from, p.at, p.mm(ERASER_PX));
    }

    /// Whether the pen sprays paint.
    pub fn is_spraying(&self) -> bool {
        self.tool == Tool::Pen && self.mode == PenMode::Spray
    }

    /// How far paint spreads around the pointer, millimetres.
    pub fn spread(&self, px_per_mm: f64) -> f64 {
        (self.style.width * SPREAD).max(SPRAY_PX / px_per_mm)
    }

    /// Sprays at `at`, on the object there; gives which that is.
    fn puff(&mut self, at: Pt, radius: f64, on: Option<ObjectId>) -> Option<ObjectId> {
        let id = self.drawing.paintable(at)?;
        let color = self.style.color;
        self.drawing.puff(id, at, radius, color, on != Some(id));
        Some(id)
    }

    /// Takes hold of the object at `p`, with the rest of the selection if it's part of it.
    fn press_drag(&mut self, p: Pointer) {
        self.cancel();
        let Some(id) = self.as_seen().hit(p.at, p.mm(PICK_PX)) else {
            return;
        };
        if !self.selection.contains(&id) {
            self.selection = self.drawing.with_groups(vec![id]);
        }
        let from = p.at;
        let held = Drag::Move {
            from,
            moved: false,
            taps: false,
            turn: 0.0,
        };
        self.drag = Some((held, self.drawing.clone()));
    }

    fn press(&mut self, p: Pointer) {
        if let (Some(way), Some(b)) = (self.way.take(), self.selection_bounds()) {
            let about = match way {
                Way::Scale => pt(b.center().x, b.max.y),
                Way::Rotate | Way::Pivot => b.center(),
            };
            let held = Drag::Handle {
                way,
                from: p.at,
                about,
                turn: 0.0,
            };
            self.drag = Some((held, self.drawing.clone()));
            return;
        }
        self.cancel();
        // It may have been made for the other view.
        self.stamp.aim(self.view);
        let before = self.drawing.clone();
        let drag = match self.tool {
            Tool::Pen if self.mode == PenMode::Spray => Drag::Spray {
                last: p.at,
                on: self.puff(p.at, self.spread(p.px_per_mm), None),
            },
            Tool::Pen => Drag::Stroke(vec![p.at]),
            Tool::Text | Tool::Text3d | Tool::Annotate => Drag::Spot,
            Tool::Stamp => Drag::Stamp(self.stamped_at(p)),
            Tool::Line
            | Tool::Rect
            | Tool::Circle
            | Tool::Hexagon
            | Tool::Triangle
            | Tool::Measure
            | Tool::Known(_) => {
                let from = self.drawn_to(p);
                Drag::Shape {
                    from,
                    to: from,
                    toward: from,
                    typed: String::new(),
                }
            }
            Tool::Symbol(symbol) => Drag::Place(symbol, self.placed(symbol, p)),
            Tool::Eraser => return self.press_erase(p, false),
            Tool::EraseAll => return self.press_erase(p, true),
            Tool::Select | Tool::SelectRect | Tool::SelectColor | Tool::Lasso => {
                self.press_select(p)
            }
        };
        self.drag = Some((drag, before));
    }

    /// The only selected object with the point it turns about in Play, if there's one.
    pub fn pivot(&self) -> Option<(ObjectId, Pt)> {
        let o = self.only_selected().filter(|o| !o.traits.locked)?;
        match o.traits.motion {
            Motion::Hinge(at) | Motion::Motor(at) => Some((o.id, at)),
            _ => None,
        }
    }

    /// Moves that point to `at`, or to the nearest place on its object.
    fn put_pivot(&mut self, at: Pt) {
        let Some((id, _)) = self.pivot() else {
            return;
        };
        let Some(o) = self.drawing.get(id) else {
            return;
        };
        let b = o.shape.bounds();
        let at = pt(at.x.clamp(b.min.x, b.max.x), at.y.clamp(b.min.y, b.max.y));
        let mut traits = o.traits;
        traits.motion = match traits.motion {
            Motion::Motor(_) => Motion::Motor(at),
            _ => Motion::Hinge(at),
        };
        self.drawing.set_traits(id, traits);
    }

    fn press_select(&mut self, p: Pointer) -> Drag {
        let off = self.seen_off();
        let is_on = |(_, at): (_, Pt)| (at + off).dist(p.at) <= p.mm(PICK_PX);
        if self.pivot().is_some_and(is_on) {
            return Drag::Pivot;
        }
        if self.tool == Tool::SelectRect {
            return self.press_marquee(p);
        }
        if let Some((frame, b)) = self
            .selection_frame()
            .zip(self.selection_bounds())
            .filter(|_| self.can_scale() && self.has_free_selected())
        {
            // Taken where it's seen, and scaled from where it is.
            let (seen, c) = (frame.corners(), b.corners());
            if let Some(i) = (0..4).find(|i| seen[*i].dist(p.at) <= p.mm(PICK_PX)) {
                return Drag::Scale {
                    fixed: c[(i + 2) % 4],
                    corner: c[i],
                    off: c[i] - seen[i],
                };
            }
        }
        let hit = self.as_seen().hit(p.at, p.mm(PICK_PX));
        if self.tool == Tool::Lasso && !hit.is_some_and(|id| self.selection.contains(&id)) {
            if !p.add {
                self.selection.clear();
            }
            return Drag::Lasso {
                around: vec![p.at],
                keep: self.selection.clone(),
            };
        }
        let Some(id) = hit else {
            return self.press_marquee(p);
        };
        let is_by_color = self.tool == Tool::SelectColor;
        let picked = if is_by_color {
            self.drawing.in_color_of(id)
        } else {
            vec![id]
        };
        let picked = self.drawing.with_groups(picked);
        match self.selection.contains(&id) {
            true if p.add => self.selection.retain(|s| !picked.contains(s)),
            // The rest in that color, if only this one was.
            true if is_by_color => self.pick(picked, true),
            true => {}
            false => self.pick(picked, p.add),
        }
        Drag::Move {
            from: p.at,
            moved: false,
            taps: !p.add,
            turn: 0.0,
        }
    }

    fn press_marquee(&mut self, p: Pointer) -> Drag {
        if !p.add {
            self.selection.clear();
        }
        Drag::Marquee {
            from: p.at,
            to: p.at,
            keep: self.selection.clone(),
        }
    }

    /// Selects these too, or else only these.
    fn pick(&mut self, ids: Vec<ObjectId>, is_adding: bool) {
        if !is_adding {
            self.selection.clear();
        }
        let selection = &self.selection;
        let new: Vec<_> = ids
            .into_iter()
            .filter(|id| !selection.contains(id))
            .collect();
        self.selection.extend(new);
    }

    pub fn moved(&mut self, p: Pointer) {
        let Some((mut drag, before)) = self.drag.take() else {
            return;
        };
        self.guides.clear();
        match &mut drag {
            Drag::Pivot => self.put_pivot(p.at - self.seen_off()),
            Drag::Stroke(points) => {
                if points.last() != Some(&p.at) {
                    points.push(p.at);
                }
            }
            Drag::Shape {
                from,
                to,
                toward,
                typed,
            } => {
                *toward = if p.constrain {
                    constrained(self.tool, *from, p.at)
                } else {
                    self.drawn_to(p)
                };
                *to = typed_end(self.tool, *from, *toward, typed, self.unit);
            }
            Drag::Place(symbol, at) => *at = self.placed(*symbol, p),
            Drag::Stamp(at) => *at = self.stamped_at(p),
            Drag::Spot => {}
            Drag::Erase {
                last,
                only_paint,
                whole,
            } => {
                self.rub(*last, p, *only_paint, *whole);
                *last = p.at;
            }
            Drag::Spray { last, on } => {
                let radius = self.spread(p.px_per_mm);
                let (from, far) = (*last, last.dist(p.at));
                let step = (radius * APART).max(far / MOST_PUFFS);
                for i in 1..=(far / step) as u32 {
                    *last = from.lerp(p.at, f64::from(i) * step / far);
                    *on = self.puff(*last, radius, *on);
                }
            }
            Drag::Move {
                from, moved, turn, ..
            } => {
                *moved |= from.dist(p.at) > p.mm(CLICK_PX);
                let turn = snapped_turn(*turn);
                if *moved || turn != 0.0 {
                    let mut turned = before.clone();
                    let axis = common_axis(&before, &self.selection);
                    for id in &self.selection {
                        if let Some(o) = before.get(*id).filter(|_| turn != 0.0) {
                            if let Shape::Model(m) = &o.shape
                                && m.view() != View::Above
                            {
                                let spun = Shape::Model(turned_in_room(m, turn, axis));
                                turned.reshape(*id, spun);
                                continue;
                            }
                            turned.set_shape(*id, o.shape.turned(turn, *from));
                            let f = |q: Pt| q.turned(turn, *from);
                            turned.set_traits(*id, o.traits.map(f));
                            turned.set_paint(*id, o.painted(f));
                            turned.lead_notes(&before, *id, f);
                        }
                    }
                    let from = if *moved { *from } else { p.at };
                    self.move_selection(&turned, from, p);
                    if axis.is_some() {
                        // Some may be in front now that weren't.
                        self.drawing.sort_by_nearness();
                    }
                } else {
                    self.drawing = before.clone();
                }
            }
            Drag::Scale { fixed, corner, off } => {
                let at = p.at + *off;
                self.scale_selection(&before, *fixed, *corner, Pointer { at, ..p });
            }
            Drag::Handle {
                way,
                from,
                about,
                turn,
            } => match way {
                Way::Scale => self.scale_about(&before, *about, *from, p),
                Way::Rotate | Way::Pivot => {
                    let far = if *way == Way::Rotate || self.is_plan() {
                        let toward = |p: Pt| (p - *about).y.atan2((p - *about).x);
                        (toward(p.at) - toward(*from)).to_degrees()
                    } else {
                        // Its front follows the pointer.
                        (from.x - p.at.x) * p.px_per_mm * PIVOTS
                    };
                    *turn = if p.constrain {
                        snapped_turn(far)
                    } else {
                        far.round()
                    };
                    self.turn_about(&before, *way, *turn, *about);
                }
            },
            Drag::Marquee { from, to, keep } => {
                *to = p.at;
                let area = Bounds::of(*from, *to);
                let caught = self
                    .drawing
                    .objects()
                    .iter()
                    .filter(|o| !o.traits.locked && self.drawing.reaches(o))
                    .filter(|o| !keep.contains(&o.id))
                    .filter(|o| area.contains(&self.seen_bounds(o)))
                    .map(|o| o.id);
                let caught = keep.iter().copied().chain(caught).collect();
                self.selection = self.drawing.with_groups(caught);
            }
            Drag::Lasso { around, .. } => {
                let is_farther = |last: &Pt| last.dist(p.at) >= p.mm(LASSO_PX);
                if around.last().is_none_or(is_farther) {
                    around.push(p.at);
                }
            }
        }
        self.drag = Some((drag, before));
    }

    /// Lets go at `p`, finishing what the press started as one step to undo.
    fn release(&mut self, p: Pointer) {
        self.moved(p);
        self.guides.clear();
        let Some((drag, mut before)) = self.drag.take() else {
            return;
        };
        match drag {
            Drag::Lasso { around, keep } => {
                self.selection = keep;
                let caught = if around.len() > 2 {
                    self.as_seen().caught(&around)
                } else {
                    // A click picks what's there.
                    self.as_seen()
                        .hit(p.at, p.mm(PICK_PX))
                        .into_iter()
                        .collect()
                };
                let caught = self.drawing.with_groups(caught);
                self.pick(caught, true);
            }
            Drag::Marquee { from, .. } if from.dist(p.at) <= p.mm(CLICK_PX) => {
                // A click picks what's there, also what's locked, to unlock it.
                let slack = p.mm(PICK_PX);
                let hit = self.as_seen().hit(p.at, slack);
                let locked = || self.as_seen().hit_locked(p.at, slack).filter(|_| !p.add);
                let hit = hit.or_else(locked).into_iter().collect();
                let hit = self.drawing.with_groups(hit);
                self.pick(hit, true);
            }
            Drag::Stroke(points) => {
                let shape =
                    recognize(&points, p.mm(SHAPE_PX)).filter(|_| self.mode == PenMode::Shapes);
                let shape = shape.map(|shape| match shape {
                    // Seen from the front, a slanting line is a stair.
                    Shape::Line { a, b } if !self.is_plan() => stair(a, b).unwrap_or(shape),
                    shape => shape,
                });
                let points = simplify(&points, p.mm(SIMPLIFY_PX));
                let id = self.drawing.add(self.style, Shape::Stroke { points });
                if let Some(shape) = shape {
                    // A step of its own: undoing it brings back the stroke as drawn.
                    self.keep(before);
                    before = self.drawing.clone();
                    self.drawing.set_shape(id, shape);
                }
            }
            Drag::Place(symbol, at) => {
                let person = self.person_at(symbol, at);
                let id = self.drawing.add(self.style, person);
                self.settle(id);
            }
            Drag::Move {
                moved: false,
                taps: true,
                turn: 0.0,
                ..
            } => self.tap(p),
            Drag::Stamp(at) => self.put_stamp(at),
            Drag::Spot if self.tool == Tool::Annotate => self.put_note(p),
            Drag::Spot => {
                let is_3d = self.tool == Tool::Text3d;
                self.ask = Some(Ask::Text { at: p.at, is_3d });
            }
            Drag::Move { moved: true, .. } => self.drop_notes(),
            Drag::Shape { from, to, .. }
                if from.dist(to) > p.mm(CLICK_PX)
                    && let Tool::Known(picture) = self.tool =>
            {
                let drawn = from.dist(to);
                self.set_tool(Tool::Select);
                self.selection = vec![picture];
                self.ask = Some(Ask::Known { picture, drawn });
            }
            Drag::Shape { from, to, .. } if from.dist(to) > p.mm(CLICK_PX) => {
                self.drawing.add(self.style, shape_of(self.tool, from, to));
            }
            _ => {}
        }
        self.leave_selection();
        self.keep(before);
    }

    /// Has the video at `p` pause, or go on.
    fn tap(&mut self, p: Pointer) {
        let Some(id) = self.as_seen().hit(p.at, p.mm(PICK_PX)) else {
            return;
        };
        let video = self.drawing.get(id).and_then(|o| match o.shape {
            Shape::Picture { picture, .. } => self.pictures.video(picture).map(|_| o.traits),
            _ => None,
        });
        if let Some(mut traits) = video {
            traits.paused = !traits.paused;
            self.drawing.set_traits(id, traits);
        }
    }

    /// Drops what the press started, as if it never happened.
    pub fn cancel(&mut self) {
        self.guides.clear();
        self.picking = false;
        let had_way = self.way.take().is_some();
        if let Some((_, before)) = self.drag.take() {
            self.drawing = before;
            self.leave_selection();
        } else if had_way {
            self.leave_selection();
        }
    }

    /// Clears a selection that only Select and Lasso would keep.
    pub fn leave_selection(&mut self) {
        if !self.tool.selects() && self.way.is_none() && !self.is_picked {
            self.selection.clear();
        }
    }

    /// What's selected and not locked.
    fn free_selected(&self) -> Vec<ObjectId> {
        let is_free = |id: &ObjectId| self.drawing.get(*id).is_some_and(|o| !o.traits.locked);
        self.selection.iter().copied().filter(is_free).collect()
    }

    pub fn has_free_selected(&self) -> bool {
        !self.free_selected().is_empty()
    }

    pub fn undo(&mut self) {
        self.cancel();
        self.history.undo(&mut self.drawing, &mut self.background);
        self.aim();
        self.forget_gone();
    }

    pub fn redo(&mut self) {
        self.cancel();
        self.history.redo(&mut self.drawing, &mut self.background);
        self.aim();
        self.forget_gone();
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Moves the selection to the front or back of what it's among.
    pub fn order(&mut self, order: Order) {
        self.cancel();
        let before = self.drawing.clone();
        self.drawing.reorder(&self.selection, order);
        self.end_restyle();
        if self.is_plan() {
            self.drawing.stand_apart(&[], &self.selection);
        } else if matches!(order, Order::Back | Order::Backward) {
            self.drawing.stand_apart(&self.selection, &self.selection);
        } else {
            self.drawing.stand_apart(&self.selection, &[]);
        }
        self.keep_only(before);
    }

    /// Whether [`Self::order`] would change anything.
    pub fn can_order(&self, order: Order) -> bool {
        let mut after = self.drawing.clone();
        after.reorder(&self.selection, order);
        after != self.drawing
    }

    pub fn delete_selection(&mut self) {
        self.cancel();
        let before = self.drawing.clone();
        self.drawing.remove(&self.free_selected());
        self.selection.clear();
        self.keep(before);
    }

    /// Copies the selection beside itself by `by`, and selects the copies.
    pub fn duplicate_selection(&mut self, by: Pt) {
        self.cancel();
        let before = self.drawing.clone();
        let copies: Vec<_> = before
            .objects()
            .iter()
            .filter(|o| self.selection.contains(&o.id) || before.is_on(o, &self.selection))
            .map(|o| {
                let f = |p| p + by;
                // Each that joins Seraphim does so by itself, to be given its own screen.
                let traits = Traits {
                    joined: None,
                    ..o.traits.map(f)
                };
                (o.id, o.style, o.shape.map(f), traits, o.painted(f))
            })
            .collect();
        let copied: Vec<_> = copies
            .into_iter()
            .map(|(was, style, shape, traits, paint)| {
                let id = self.drawing.add_with(style, shape, traits);
                self.drawing.set_paint(id, paint);
                (was, id)
            })
            .collect();
        let is_selected = |(was, _): &&(ObjectId, ObjectId)| self.selection.contains(was);
        let selection = copied.iter().filter(is_selected).map(|(_, id)| *id);
        self.selection = selection.collect();
        for (_, id) in &copied {
            // On the copy of what it was on, or else on what's there.
            let on = self.note_on(*id);
            match copied.iter().find(|(was, _)| on == Some(*was)) {
                Some((_, host)) => self.drawing.put_on(*id, Some(*host)),
                None => self.drop_note(*id),
            }
        }
        let copied: Vec<_> = copied.into_iter().map(|(_, id)| id).collect();
        self.drawing.regroup(&copied);
        self.keep(before);
    }

    fn note_on(&self, note: ObjectId) -> Option<ObjectId> {
        match self.drawing.get(note)?.shape {
            Shape::Note { on, .. } => on,
            _ => None,
        }
    }

    /// Has a note be on what its middle is over.
    fn drop_note(&mut self, id: ObjectId) {
        if let Some(Shape::Note { at, .. }) = self.drawing.get(id).map(|o| &o.shape) {
            let on = notes::under(&self.drawing, *at);
            self.drawing.put_on(id, on);
        }
    }

    /// The notes that were dragged are on what they were dropped on, but for those whose object
    /// came along.
    fn drop_notes(&mut self) {
        for id in self.selection.clone() {
            let on = self.note_on(id);
            if on.is_none_or(|on| !self.selection.contains(&on)) {
                self.drop_note(id);
            }
        }
    }

    /// Puts a note here, or takes the one that's here, to be written.
    fn put_note(&mut self, p: Pointer) {
        let there = self.as_seen().hit(p.at, 0.0).filter(|id| {
            let o = self.drawing.get(*id);
            o.is_some_and(|o| matches!(o.shape, Shape::Note { .. }))
        });
        let id = there.unwrap_or_else(|| {
            let shape = Shape::Note {
                text: String::new(),
                at: p.at,
                on: None,
                side: notes::Side(self.note_side),
            };
            let id = self.drawing.add(self.style, shape);
            self.drop_note(id);
            id
        });
        self.ask = Some(Ask::Note(id));
    }

    /// Changes what a note says. Until something else is changed, or [`Self::end_restyle`],
    /// further changes of it are part of the same step.
    pub fn write_note(&mut self, id: ObjectId, text: &str) {
        self.cancel();
        let mut shape = match self.drawing.get(id).map(|o| &o.shape) {
            Some(shape @ Shape::Note { .. }) => shape.clone(),
            _ => return,
        };
        let new = notes::tidy(text);
        match &mut shape {
            Shape::Note { text, .. } if *text != new => *text = new,
            _ => return,
        }
        let before = self.drawing.clone();
        self.drawing.set_shape(id, shape);
        if self.writing != Some(id) {
            self.end_restyle();
            self.history.push(before);
            self.writing = Some(id);
        }
    }

    /// Takes notes from a table, as one step: those that are here say what it says and are
    /// where it says, and others are put down, once. Where most of a table's numbers are for
    /// other notes, it's another drawing's: then only those that say or are the same are taken
    /// for the ones here. How many there are that changed.
    pub fn take_notes(&mut self, told: &[notes::Told]) -> usize {
        /// A table's lengths are rounded: this near it's where it was, millimetres.
        const NEAR: f64 = 10.0;
        self.cancel();
        let before = self.drawing.clone();
        let is_near = |note: &notes::Told, at: Pt| note.at.is_some_and(|to| to.dist(at) <= NEAR);
        let (mut known, mut other) = (0, 0);
        for note in told {
            let here = note.id.and_then(|id| before.get(id));
            if let Some(Shape::Note { text, at, .. }) = here.map(|o| &o.shape) {
                if *text == notes::tidy(&note.text) || is_near(note, *at) {
                    known += 1;
                } else {
                    other += 1;
                }
            }
        }
        let is_own = known > 0 && known >= other;
        let mut count = 0;
        for note in told {
            let new = notes::tidy(&note.text);
            let here = note.id.and_then(|id| self.drawing.get(id));
            let here = here.map(|o| (o.id, o.shape.clone()));
            let is_it = |shape: &Shape| {
                matches!(shape, Shape::Note { text, at, .. }
                    if is_own || text.is_empty() || *text == new
                        || note.at.is_none() || is_near(note, *at))
            };
            let here = here.filter(|(_, shape)| is_it(shape));
            // Put down by an earlier import.
            let is_down = |o: &Object| matches!(&o.shape, Shape::Note { text, at, .. } if *text == new && is_near(note, *at));
            if here.is_none() && self.drawing.objects().iter().any(|o| is_down(o)) {
                continue;
            }
            if let Some((id, Shape::Note { text, at, on, side })) = here {
                let to = note.at.filter(|to| to.dist(at) > NEAR);
                if to.is_none() && text == new {
                    continue;
                }
                let shape = Shape::Note {
                    text: new,
                    at: to.unwrap_or(at),
                    on,
                    side,
                };
                self.drawing.set_shape(id, shape);
                if to.is_some() {
                    self.drop_note(id);
                }
            } else if let Some(at) = note.at.filter(|_| !new.is_empty()) {
                let shape = Shape::Note {
                    text: new,
                    at,
                    on: None,
                    side: notes::Side(self.note_side),
                };
                let id = self.drawing.add(self.style, shape);
                self.drop_note(id);
            } else {
                continue;
            }
            count += 1;
        }
        if count > 0 {
            self.keep(before);
        }
        count
    }

    /// Has notes be as large as real ones where the drawing is seen at one to `scale`.
    pub fn size_notes(&mut self, scale: f64) {
        self.note_side = notes::SIDE * scale;
        self.drawing.size_notes(self.note_side);
    }

    /// Whether what's selected is grouped, so that it can only be ungrouped.
    pub fn is_group_selected(&self) -> bool {
        let group = |id: &ObjectId| self.drawing.get(*id)?.traits.group;
        let mut groups = self.selection.iter().map(group);
        let first = groups.next().flatten();
        self.selection.len() > 1 && first.is_some() && groups.all(|g| g == first)
    }

    /// Makes one group of what's selected, or takes the one that is selected apart.
    pub fn group_selection(&mut self) {
        self.cancel();
        if self.selection.len() < 2 {
            return;
        }
        let before = self.drawing.clone();
        let is_group = !self.is_group_selected();
        self.drawing.set_group(&self.selection, is_group);
        self.keep(before);
    }

    pub fn select_all(&mut self) {
        self.set_tool(Tool::Select);
        let is_free = |o: &&Arc<Object>| !o.traits.locked && self.drawing.reaches(o);
        let free = self.drawing.objects().iter().filter(is_free);
        self.selection = free.map(|o| o.id).collect();
    }

    pub fn deselect(&mut self) {
        self.cancel();
        self.selection.clear();
    }

    /// Changes the selection's style, and not that of new objects.
    pub fn restyle_selection(&mut self, change: impl Fn(&mut Style)) {
        let own = self.style;
        self.end_restyle();
        self.restyle(change);
        self.end_restyle();
        self.style = own;
    }

    /// Changes the style new objects get, and the selection's.
    ///
    /// Until [`Self::end_restyle`], further changes are part of the same undo step.
    pub fn restyle(&mut self, change: impl Fn(&mut Style)) {
        self.cancel();
        self.nudged.clear();
        change(&mut self.style);
        let before = self.drawing.clone();
        for id in &self.selection {
            let free = self.drawing.get(*id).filter(|o| !o.traits.locked);
            if let Some(mut style) = free.map(|o| o.style) {
                change(&mut style);
                self.drawing.set_style(*id, style);
            }
        }
        self.writing = None;
        if !self.restyling && self.drawing != before {
            self.history.push(before);
            self.restyling = true;
        }
    }

    /// The one whose style tells that of what's selected: the first that can be changed, or
    /// else the first.
    fn leading(&self) -> Option<&Object> {
        let selected = || self.selection.iter().filter_map(|id| self.drawing.get(*id));
        let free = selected().find(|o| !o.traits.locked);
        free.or_else(|| selected().next())
    }

    /// How the first selected object's line is broken up, or else new objects'.
    pub fn dash(&self) -> Dash {
        self.leading().map_or(self.style, |o| o.style).dash
    }

    /// Gives new objects, and the selection, the next way to break up a line.
    pub fn next_dash(&mut self) {
        let dash = self.dash().next();
        self.end_restyle();
        self.restyle(|s| s.dash = dash);
        self.end_restyle();
    }

    /// Gives only the selection the next way to break up a line.
    pub fn next_dash_of_selection(&mut self) {
        let dash = self.dash().next();
        self.restyle_selection(|s| s.dash = dash);
    }

    /// The arrowheads of the selected lines, or of the first; `None` if anything else is
    /// selected.
    pub fn heads(&self) -> Option<Heads> {
        let first = self.leading()?;
        self.all_selected(|o| heads::can_have(&o.shape))
            .then_some(first.style.heads)
    }

    /// Gives the selected lines arrowheads, at their other ends, at both or none.
    pub fn next_heads(&mut self) {
        if let Some(heads) = self.heads().map(Heads::next) {
            self.restyle_selection(|s| s.heads = heads);
        }
    }

    /// The color of the first selected object, or else new objects'.
    pub fn color(&self) -> Rgb {
        self.leading().map_or(self.style, |o| o.style).color
    }

    /// Ends a run of restyles: the next one is an undo step of its own.
    pub fn end_restyle(&mut self) {
        self.nudged.clear();
        self.restyling = false;
        self.writing = None;
    }

    fn keep(&mut self, before: Drawing) {
        self.end_restyle();
        if self.drawing == before {
            return;
        }
        if !self.drawing.can_follow(&before) {
            // A file with something that large couldn't be opened again.
            self.drawing = before;
            return;
        }
        let drawing = &self.drawing;
        self.selection.retain(|id| drawing.get(*id).is_some());
        self.drawing.take_notes_along(&before, false);
        let objects = self.drawing.objects().iter();
        let is_changed = |o: &&Arc<Object>| before.get(o.id).is_none_or(|b| b.shape != o.shape);
        let changed: Vec<_> = objects.filter(is_changed).map(|o| o.id).collect();
        self.drawing.stand_apart(&changed, &[]);
        self.keep_only(before);
    }

    fn keep_only(&mut self, before: Drawing) {
        if self.drawing != before {
            self.history.push(before);
        }
    }

    fn forget_gone(&mut self) {
        self.nudged.clear();
        self.restyling = false;
        self.writing = None;
        let drawing = &self.drawing;
        self.selection.retain(|id| drawing.get(*id).is_some());
    }

    /// How far apart the grid's large and small dots are now, millimetres. Seen from afar the
    /// small ones are left out, and then only some of the large ones are shown.
    pub fn grid_steps(&self, px_per_mm: f64) -> [f64; 2] {
        let [large, small] = self.grid_mm;
        let least = GRID_LEAST_PX / px_per_mm;
        let large = if large >= least {
            large
        } else {
            // Every second, fifth or tenth, and so on.
            large * grid_step(1.0, least / large)
        };
        [
            large,
            if small >= least {
                small.min(large)
            } else {
                large
            },
        ]
    }

    fn snapping(&self, p: Pointer) -> Option<Snapping> {
        let has_grid = self.snap_grid && self.grid;
        (has_grid || self.snap_objects).then(|| Snapping {
            reach: p.mm(SNAP_PX),
            grid: has_grid.then(|| self.grid_steps(p.px_per_mm)[1]),
            ceiling: self.ceiling.filter(|_| self.snap_objects),
        })
    }

    /// Whether anything snaps.
    pub fn snaps(&self) -> bool {
        self.snap_grid || self.snap_objects
    }

    /// Has nothing snap, or everything again.
    pub fn toggle_snap(&mut self) {
        let on = !self.snaps();
        (self.snap_grid, self.snap_objects) = (on, on);
    }

    /// The points of a drawing's objects to snap to, if they're wanted, but for those of `skip`.
    fn targets(&self, drawing: &Drawing, skip: &[ObjectId]) -> Vec<Pt> {
        if self.snap_objects {
            targets(drawing, skip)
        } else {
            Vec::new()
        }
    }

    /// Where a line or rectangle goes. A length in a picture is measured as it's pointed
    /// at: the grid has nothing to do with it.
    fn drawn_to(&mut self, p: Pointer) -> Pt {
        if matches!(self.tool, Tool::Known(_)) {
            return p.at;
        }
        self.snapped(p, p.at)
    }

    fn snapped(&mut self, p: Pointer, at: Pt) -> Pt {
        self.snapped_past(p, at, self.tool.selects())
    }

    /// As [`Self::snapped`]; `selected`: not to what's selected, which moves along.
    fn snapped_past(&mut self, p: Pointer, at: Pt, selected: bool) -> Pt {
        let Some(how) = self.snapping(p) else {
            return at;
        };
        let skip = if selected {
            self.selection.as_slice()
        } else {
            &[]
        };
        let s = snap(at, &self.targets(&self.drawing, skip), how);
        self.guides = s.guides;
        s.at
    }

    /// Where a symbol goes for a pointer at `p`: around it, but always on the floor, so
    /// only left and right need aiming.
    fn placed(&mut self, symbol: Symbol, p: Pointer) -> Bounds {
        if !self.view.is_level() {
            let b = symbol.standing_at(p.at.x);
            let on = if self.is_plan() {
                b.center().y
            } else {
                b.max.y
            };
            let up = pt(0.0, p.at.y - on);
            return Bounds::of(b.min + up, b.max + up);
        }
        let bounds = symbol.standing_at(p.at.x);
        let Some(how) = self.snapping(p) else {
            return bounds;
        };
        let person = Model::new(kind_of(symbol), self.view, pt(p.at.x, 0.0), 0);
        if let Some(by) = self
            .stand_beside(&[person], &[], p)
            .filter(|by| by.x != 0.0)
        {
            return symbol.standing_at(p.at.x + by.x);
        }
        let feet = [bounds.min.x, bounds.max.x, bounds.center().x].map(|x| pt(x, 0.0));
        let how = Snapping {
            grid: None,
            ceiling: None,
            ..how
        };
        let (by, guides) =
            snap_any(&feet, &self.targets(&self.drawing, &[]), how).unwrap_or_default();
        self.guides = guides;
        symbol.standing_at(p.at.x + by.x)
    }

    /// Where the stamp goes for a pointer at `p`: its foot there, or on something near.
    fn stamped_at(&mut self, p: Pointer) -> Pt {
        self.guides.clear();
        let Some((how, b)) = self.snapping(p).zip(self.stamp.bounds()) else {
            return p.at;
        };
        let stamped = self.stamp.at(p.at);
        let models: Vec<Model> = stamped.filter_map(|o| o.0.model().cloned()).collect();
        let others: Vec<&Model> = {
            let objects = self.drawing.objects().iter();
            let objects = objects.filter(|_| self.snap_objects);
            objects.filter_map(|o| o.shape.model()).collect()
        };
        let found = beside(&models, &others, p.mm(BESIDE_PX));
        let is_along = found.as_ref().map_or((false, false), |f| f.is_along);
        let by = found.as_ref().map_or(Pt::default(), |f| f.by);
        self.guides = found.map(|f| f.guides).unwrap_or_default();
        // Nothing stands on the ceiling.
        let how = Snapping {
            ceiling: None,
            ..how
        };
        let feet = [b.min.x, b.max.x, b.center().x].map(|x| p.at + by + pt(x, b.max.y));
        p.at + by + self.snap_free(&feet, &self.targets(&self.drawing, &[]), how, is_along)
    }

    /// How far to move things in the room so that they stand beside others or in line with
    /// them, if they nearly do.
    fn stand_beside(&mut self, models: &[Model], skip: &[ObjectId], p: Pointer) -> Option<Pt> {
        if !self.snap_objects {
            return None;
        }
        let objects = self.drawing.objects().iter();
        let others: Vec<&Model> = objects
            .filter(|o| !skip.contains(&o.id))
            .filter_map(|o| o.shape.model())
            .collect();
        let found = beside(models, &others, p.mm(BESIDE_PX))?;
        self.guides = found.guides;
        Some(found.by)
    }

    /// Someone in the room, in the middle of these bounds or at their foot.
    fn person_at(&self, symbol: Symbol, at: Bounds) -> Shape {
        let view = self.view;
        let foot = match view {
            View::Above => at.center(),
            _ => pt(at.center().x, at.max.y),
        };
        Shape::Model(Model::new(kind_of(symbol), view, foot, 0))
    }

    /// Has a thing that's new in the room stand where its place in the order is.
    fn settle(&mut self, id: ObjectId) {
        if self.is_plan() || self.view == View::Isometric {
            self.drawing.sort_by_nearness();
        } else {
            self.drawing.stand_among(id);
        }
    }

    fn put_stamp(&mut self, at: Pt) {
        let ids: Vec<_> = self
            .stamp
            .at(at)
            .map(|(shape, traits, style, paint)| {
                let style = style.unwrap_or(self.style);
                let traits = Traits {
                    joined: None,
                    ..traits
                };
                let id = self.drawing.add_with(style, shape, traits);
                self.drawing.set_paint(id, paint);
                id
            })
            .collect();
        self.drawing.regroup(&ids);
        for id in &ids {
            // It knows its object by its place among them.
            let host = self.note_on(*id).and_then(|on| ids.get(on.0 as usize));
            self.drawing.put_on(*id, host.copied());
        }
        if self.is_plan() || self.view == View::Isometric {
            self.drawing.sort_by_nearness();
        } else if let [id] = ids[..] {
            // Several keep how they stand among themselves.
            self.settle(id);
        }
        // What's from the catalog and stands on the floor falls, when there's nothing else
        // it's for.
        if self.stamp.another.is_some() && !self.is_plan() {
            for id in &ids {
                self.let_fall(*id);
            }
        }
        self.pictures.join(&self.stamp.pictures);
        self.selection = ids;
        self.stamp.change();
    }

    fn let_fall(&mut self, id: ObjectId) {
        let Some(o) = self.drawing.get(id) else {
            return;
        };
        let stands = o.traits.motion == Motion::Fixed
            && o.traits.role.is_none()
            && o.shape.model().is_some()
            && o.shape.bounds().max.y.abs() < ON_FLOOR;
        if stands {
            let mut traits = o.traits;
            traits.motion = Motion::Loose;
            self.drawing.set_traits(id, traits);
        }
    }

    /// Puts ready-made objects with their foot at each of these points, as one step, and
    /// selects the last if the tool keeps a selection.
    pub fn insert(&mut self, mut stamp: Stamp, at: &[Pt]) {
        self.cancel();
        stamp.aim(self.view);
        let before = self.drawing.clone();
        let held = std::mem::replace(&mut self.stamp, stamp);
        for at in at {
            self.put_stamp(*at);
        }
        self.stamp = held;
        self.leave_selection();
        self.keep(before);
    }

    /// The ready-made objects being placed, not yet in the drawing.
    pub fn stamped(&self) -> Vec<(Shape, Style)> {
        let Some((Drag::Stamp(at), _)) = &self.drag else {
            return Vec::new();
        };
        let objects = self.stamp.at(*at);
        objects
            .map(|(shape, _, style, _)| (shape, style.unwrap_or(self.style)))
            .collect()
    }

    /// What must be typed for the last press to go on, once.
    pub fn take_ask(&mut self) -> Option<Ask> {
        self.ask.take()
    }

    /// Puts a text this high with its bottom left at `at`. `ratio` is its width for its
    /// height, which only whoever has the font knows.
    pub fn add_text(&mut self, text: &str, at: Pt, height: f64, ratio: f64) {
        self.cancel();
        let Some(text) = tidy_text(text) else {
            return;
        };
        let before = self.drawing.clone();
        let shape = Shape::Text {
            text,
            a: at - pt(0.0, height),
            b: at + pt(height * ratio, 0.0),
            turn: 0.0,
        };
        self.drawing.add(self.style, shape);
        self.keep(before);
    }

    /// Puts a 3D text with letters as large as in a flat one this high, with its bottom left at
    /// `at`. It falls when it's played.
    pub fn add_text_3d(&mut self, text: &str, at: Pt, high: f64) {
        self.cancel();
        let text = tidy_text(text).map(|t| shortened(&t));
        let view = self.view;
        let model = text.and_then(|t| Model::of_text(&t, view, at, high));
        let Some(model) = model else {
            return;
        };
        let before = self.drawing.clone();
        let traits = Traits {
            motion: Motion::Loose,
            ..Traits::default()
        };
        let shape = Shape::Model(model);
        self.drawing.add_with(self.style, shape, traits);
        self.keep(before);
    }

    /// Changes what a text says, flat or not; its height and start stay.
    pub fn set_text(&mut self, id: ObjectId, new: &str, ratio: f64) {
        self.cancel();
        let Some(new) = tidy_text(new) else {
            return;
        };
        let before = self.drawing.clone();
        let shape = before.get(id).map(|o| &o.shape);
        let changed = shape.and_then(|s| match s {
            Shape::Model(model) => model.reworded(&shortened(&new)).map(Shape::Model),
            _ => s.with_text(new, ratio),
        });
        let Some(shape) = changed else {
            return;
        };
        self.drawing.set_shape(id, shape);
        self.keep(before);
    }

    /// Makes a picture as large as it is once what measured `drawn` in it is `real` long. It
    /// stays where it stands, or where its middle is if it's seen from above.
    pub fn scale_known(&mut self, picture: ObjectId, drawn: f64, real: f64) {
        self.cancel();
        let before = self.drawing.clone();
        let Some(shape) = before.get(picture).map(|o| &o.shape) else {
            return;
        };
        let k = real / drawn;
        let b = shape.bounds();
        let size = b.width().max(b.height()) * k;
        if !is_picture(&before, picture) || !k.is_finite() || !SCALED.contains(&size) {
            return;
        }
        let foot = pt(b.center().x, b.max.y);
        let fixed = if self.is_plan() { b.center() } else { foot };
        let shape = shape.map(|p| fixed + (p - fixed) * k);
        self.drawing.reshape(picture, shape);
        self.keep(before);
    }

    /// Selects what was pointed at elsewhere, as on the map, or nothing. With `adds` it's as well
    /// as the others, or no longer.
    pub fn point_to(&mut self, id: Option<ObjectId>, adds: bool) {
        self.cancel();
        if !self.tool.selects() {
            self.set_tool(Tool::Select);
        }
        let picked = id.map_or_else(Vec::new, |id| self.drawing.with_groups(vec![id]));
        if adds && id.is_some_and(|id| self.selection.contains(&id)) {
            self.selection.retain(|s| !picked.contains(s));
        } else {
            self.pick(picked, adds);
        }
    }

    /// Selects only this.
    pub fn select(&mut self, id: ObjectId) {
        self.set_tool(Tool::Select);
        self.selection = vec![id];
        self.forget_gone();
    }

    /// The one object that's selected; `None` for none or several.
    pub fn only_selected(&self) -> Option<&Object> {
        match self.selection.as_slice() {
            [id] => self.drawing.get(*id),
            _ => None,
        }
    }

    /// Whether every selected object is so; `false` with none.
    pub fn all_selected(&self, is_so: impl Fn(&Object) -> bool) -> bool {
        let mut objects = self.selection.iter().filter_map(|id| self.drawing.get(*id));
        !self.selection.is_empty() && objects.all(is_so)
    }

    /// Whether that's so of any selected object.
    pub fn any_selected(&self, is_so: impl Fn(&Object) -> bool) -> bool {
        let mut objects = self.selection.iter().filter_map(|id| self.drawing.get(*id));
        objects.any(is_so)
    }

    /// Changes something about the selected objects, as one step.
    fn change_traits(&mut self, change: impl Fn(&Object, &mut Traits)) {
        self.cancel();
        let before = self.drawing.clone();
        for id in &self.selection {
            if let Some(o) = before.get(*id) {
                let mut traits = o.traits;
                change(o, &mut traits);
                self.drawing.set_traits(*id, traits);
            }
        }
        self.keep(before);
    }

    /// Locks the selection to draw over it, or unlocks it if it's locked.
    pub fn lock_selection(&mut self) {
        let locked = !self.all_selected(|o| o.traits.locked);
        self.change_traits(|_, t| t.locked = locked);
        if locked {
            self.selection.clear();
        }
    }

    /// Shows the selection faintly, or as it is again.
    pub fn fade_selection(&mut self) {
        let faded = !self.all_selected(|o| o.traits.faded);
        self.change_traits(|_, t| t.faded = faded);
    }

    /// Stops the selected moving pictures, or lets them move again.
    pub fn pause_selection(&mut self) {
        let paused = !self.all_selected(|o| o.traits.paused);
        self.change_traits(|_, t| t.paused = paused);
    }

    /// What the first selected object does while the drawing plays, and what else it could.
    /// `None` for a note, which gravity leaves alone, and for who moves by themselves.
    pub fn motions(&self) -> Option<(Motion, Vec<Motion>)> {
        let first = self.drawing.get(*self.selection.first()?)?;
        if !has_motion(&first.shape) {
            return None;
        }
        let at = Pt::default();
        let mut all = vec![
            Motion::Hinge(at),
            Motion::Slider,
            Motion::Motor(at),
            Motion::Fixed,
            Motion::Loose,
            Motion::Propeller,
        ];
        if is_line(&first.shape) {
            all.extend([Motion::Spring, Motion::Rope]);
        }
        Some((first.traits.motion, all))
    }

    /// Whether the first selected object does what such a one usually does.
    pub fn has_usual_motion(&self) -> bool {
        let first = self.selection.first().and_then(|id| self.drawing.get(*id));
        first.is_some_and(|o| o.traits.motion == usual_motion(&o.shape))
    }

    /// Has what's selected do this while the drawing plays, about `at` if that's on it, and
    /// else about its middle. Only lines can be springs and ropes: the rest stays then.
    pub fn set_motion(&mut self, motion: Motion, at: Option<Pt>) {
        self.change_traits(|o, t| {
            if !has_motion(&o.shape) {
                return;
            }
            let b = o.shape.bounds();
            let inside = at.filter(|p| b.meets(&Bounds::of(*p, *p), PIVOT_OUT));
            let at = inside.unwrap_or(b.center());
            t.motion = match motion {
                Motion::Hinge(_) => Motion::Hinge(at),
                Motion::Motor(_) => Motion::Motor(at),
                Motion::Spring | Motion::Rope if !is_line(&o.shape) => Motion::Fixed,
                other => other,
            };
        });
    }

    /// Takes hold of a locked object at `p`, for its menu; `false` if there's none.
    pub fn select_locked(&mut self, p: Pointer) -> bool {
        self.cancel();
        let hit = self.as_seen().hit_locked(p.at, p.mm(PICK_PX));
        if let Some(id) = hit {
            self.selection = self.drawing.with_groups(vec![id]);
        }
        hit.is_some()
    }

    /// Makes screens of the selected rectangles; gives selected screens the next proportions,
    /// keeping their diagonal.
    pub fn screen_selection(&mut self) {
        self.cancel();
        let before = self.drawing.clone();
        for id in &self.free_selected() {
            let shape = match before.get(*id).map(|o| &o.shape) {
                Some(Shape::Rect { a, b, turn }) => Shape::Screen {
                    a: *a,
                    b: *b,
                    turn: *turn,
                },
                Some(Shape::Screen { a, b, turn }) => {
                    // As it stands: its own are the other way round on its side.
                    let its = Shape::Screen {
                        a: *a,
                        b: *b,
                        turn: *turn,
                    };
                    let next = monitors::ratio(&its).map_or(size::LANDSCAPE, Ratio::next);
                    let next = if monitors::is_on_side(&its) {
                        next.on_side()
                    } else {
                        next
                    };
                    screen_like(Bounds::of(*a, *b), *turn, next)
                }
                _ => continue,
            };
            self.drawing.reshape(*id, shape);
        }
        self.keep(before);
    }

    /// Gives one monitor these proportions, whatever is selected: a screen keeps its diagonal,
    /// and a real monitor is turned. A locked one stays as it is.
    pub fn set_ratio(&mut self, id: ObjectId, ratio: Ratio) {
        self.cancel();
        let before = self.drawing.clone();
        let Some(o) = before.get(id).filter(|o| !o.traits.locked) else {
            return;
        };
        // As it stands: its own are the other way round on its side.
        let ratio = if monitors::is_on_side(&o.shape) {
            ratio.on_side()
        } else {
            ratio
        };
        let shape = match &o.shape {
            Shape::Screen { a, b, turn } => screen_like(Bounds::of(*a, *b), *turn, ratio),
            Shape::Model(model) if model.kind().is_monitor() => {
                Shape::Model(model.with_portrait(ratio == size::PORTRAIT))
            }
            _ => return,
        };
        self.drawing.reshape(id, shape);
        self.keep(before);
    }

    /// Gives a monitor a nickname, or none.
    pub fn name_monitor(&mut self, id: ObjectId, name: &str) {
        self.cancel();
        let before = self.drawing.clone();
        self.drawing.set_nickname(id, monitors::tidy(name));
        self.keep(before);
    }

    /// A monitor is called what Seraphim says. That's no step to undo, and undoing another one
    /// doesn't bring an older name back.
    pub fn follow_name(&mut self, id: ObjectId, name: &str) {
        let name = monitors::tidy(name);
        let joined = |d: &Drawing| d.get(id).and_then(|o| o.traits.joined);
        let its = joined(&self.drawing);
        self.drawing.set_nickname(id, name.clone());
        self.history.amend(|d| {
            if its.is_some() && joined(d) == its {
                d.set_nickname(id, name.clone());
            }
        });
    }

    /// Has a screen show what the frame `joined` does; makes a screen of it if it's a
    /// rectangle. A monitor stays one.
    pub fn join_screen(&mut self, id: ObjectId, joined: u64) {
        self.cancel();
        let before = self.drawing.clone();
        let Some(o) = before.get(id) else {
            return;
        };
        if let Shape::Rect { a, b, turn } = o.shape {
            self.drawing.reshape(id, Shape::Screen { a, b, turn });
        } else if !monitors::is_one(&o.shape) {
            return;
        }
        let traits = Traits {
            joined: Some(joined),
            ..o.traits
        };
        self.drawing.set_traits(id, traits);
        self.keep(before);
    }

    /// Puts the selected picture behind the whole drawing.
    pub fn use_as_background(&mut self) {
        self.cancel();
        let Some(o) = self.only_selected() else {
            return;
        };
        let Shape::Picture {
            picture, inverted, ..
        } = o.shape
        else {
            return;
        };
        let new = Background {
            picture,
            inverted,
            fit: Fit::Cover,
            brightness: BRIGHTNESS,
            tile_mm: o.shape.frame().width().clamp(*TILES.start(), *TILES.end()),
        };
        let before = self.drawing.clone();
        let was = self.background.replace(new);
        self.drawing.remove(&self.selection);
        self.selection.clear();
        self.end_restyle();
        self.history.push_with(before, was, self.background);
    }

    /// Takes the background away.
    pub fn remove_background(&mut self) {
        self.cancel();
        if let Some(was) = self.background.take() {
            self.end_restyle();
            self.history
                .push_with(self.drawing.clone(), Some(was), None);
        }
    }

    /// Takes on what a drawing looked like while it played, as one step.
    pub fn take_on(&mut self, drawing: Drawing) {
        self.cancel();
        let before = std::mem::replace(&mut self.drawing, drawing);
        self.aim();
        self.keep(before);
        self.forget_gone();
    }

    /// Removes everything in the version shown, as one step.
    pub fn clear(&mut self) {
        self.cancel();
        let before = std::mem::take(&mut self.drawing);
        // Ids aren't used again.
        let ids: Vec<_> = before.objects().iter().map(|o| o.id).collect();
        self.drawing = before.clone();
        self.drawing.remove(&ids);
        self.selection.clear();
        self.keep(before);
    }

    /// How far these points are from the grid and the others' lines, where they aren't set
    /// already: what stands beside something stays there.
    fn snap_free(
        &mut self,
        points: &[Pt],
        others: &[Pt],
        how: Snapping,
        is_along: (bool, bool),
    ) -> Pt {
        if is_along == (true, true) {
            return Pt::default();
        }
        let Some((more, guides)) = snap_any(points, others, how) else {
            return Pt::default();
        };
        let is_kept = |g: &Guide| {
            let is_upright = (g.from.x - g.to.x).abs() < (g.from.y - g.to.y).abs();
            !(if is_upright { is_along.0 } else { is_along.1 })
        };
        self.guides.extend(guides.into_iter().filter(is_kept));
        let free = |is_set: bool, v: f64| if is_set { 0.0 } else { v };
        pt(free(is_along.0, more.x), free(is_along.1, more.y))
    }

    fn move_selection(&mut self, before: &Drawing, from: Pt, p: Pointer) {
        let mut by = p.at - from;
        if p.constrain {
            by = if by.x.abs() > by.y.abs() {
                pt(by.x, 0.0)
            } else {
                pt(0.0, by.y)
            };
        }
        if let (Some(how), Some(b), false) = (
            // Notes are put down anywhere.
            self.snapping(p).filter(|_| self.can_scale()),
            before.bounds_of(&self.selection),
            p.constrain,
        ) {
            let held = self.selection.iter().filter_map(|id| before.get(*id));
            let models: Vec<Model> = held
                .filter_map(|o| Some(o.shape.model()?.map(|q| q + by)))
                .collect();
            let others: Vec<&Model> = before
                .objects()
                .iter()
                .filter(|o| self.snap_objects && !self.selection.contains(&o.id))
                .filter_map(|o| o.shape.model())
                .collect();
            let found = beside(&models, &others, p.mm(BESIDE_PX));
            let is_along = found.as_ref().map_or((false, false), |f| f.is_along);
            if let Some(found) = found {
                by = by + found.by;
                self.guides = found.guides;
            }
            let c = b.corners();
            let points = [c[0], c[1], c[2], c[3], b.center()].map(|q| q + by);
            let others = self.targets(before, &self.selection);
            by = by + self.snap_free(&points, &others, how, is_along);
        }
        self.reshape(before, |q| q + by);
    }

    fn scale_selection(&mut self, before: &Drawing, fixed: Pt, corner: Pt, p: Pointer) {
        let to = if p.constrain {
            p.at
        } else {
            // The right button scales with any tool.
            self.snapped_past(p, p.at, true)
        };
        let size = corner - fixed;
        // A flat selection (a level line) has no size that way to scale.
        let factor = |size: f64, to: f64| {
            if size == 0.0 {
                1.0
            } else {
                (to / size).max(MIN_SCALE)
            }
        };
        let mut k = pt(
            factor(size.x, to.x - fixed.x),
            factor(size.y, to.y - fixed.y),
        );
        // Stretched one way, what's turned would no longer be its own shape, and pictures and
        // things as a fan are only ever wanted in their proportions.
        let keeps = |id: &ObjectId| {
            before.get(*id).is_some_and(|o| {
                o.shape.is_slanted()
                    || matches!(o.shape, Shape::Picture { .. } | Shape::Text { .. })
                    || o.shape
                        .model()
                        .is_some_and(|m| m.text().is_some() || m.kind().keeps_proportions())
            })
        };
        if p.constrain || self.selection.iter().any(keeps) {
            let both = if size.x.abs() > size.y.abs() {
                k.x
            } else {
                k.y
            };
            k = pt(both, both);
        }
        self.reshape(before, |q| {
            pt(
                fixed.x + (q.x - fixed.x) * k.x,
                fixed.y + (q.y - fixed.y) * k.y,
            )
        });
    }

    /// Moves every point of the selection from where it was in `before`.
    fn reshape(&mut self, before: &Drawing, f: impl Fn(Pt) -> Pt) {
        for id in &self.selection {
            if let Some(o) = before.get(*id).filter(|o| !o.traits.locked) {
                self.drawing.set_shape(*id, o.shape.map(&f));
                self.drawing.set_traits(*id, o.traits.map(&f));
                self.drawing.set_paint(*id, o.painted(&f));
                self.drawing.lead_notes(before, *id, &f);
            }
        }
    }
}

/// Where someone looking from above sees the middle of several things on the wall, about
/// which they turn together; `None` for one alone, which turns where it stands.
fn common_axis(drawing: &Drawing, held: &[ObjectId]) -> Option<Pt> {
    let models = held.iter().filter_map(|id| drawing.get(*id)?.shape.model());
    let level = models.filter(|m| m.view().is_level());
    let feet: Vec<_> = level.map(|m| pt(m.foot().x, m.nearness())).collect();
    let sum = feet.iter().fold(Pt::default(), |sum, foot| sum + *foot);
    (feet.len() > 1).then(|| sum * (1.0 / feet.len() as f64))
}

/// Something on the wall, turned about its own upright axis and with others about `axis`.
fn turned_in_room(model: &Model, turn: f64, axis: Option<Pt>) -> Model {
    let spun = model.clone().spun(turn);
    let Some(axis) = axis else {
        return spun;
    };
    let was = pt(model.foot().x, model.nearness());
    let foot = was.turned(turn, axis);
    spun.map(|p| p + pt(foot.x - was.x, 0.0)).put_near(foot.y)
}

fn picture_in(picture: PictureId, at: Bounds, inverted: bool) -> Shape {
    Shape::Picture {
        picture,
        a: at.min,
        b: at.max,
        turn: 0.0,
        mirrored: false,
        inverted,
    }
}

/// What such a thing does in Play as long as nothing else is said.
fn usual_motion(shape: &Shape) -> Motion {
    match shape.model().map(Model::kind) {
        Some(Kind::Ball | Kind::Text) => Motion::Loose,
        Some(Kind::Balloon | Kind::Rocket) => Motion::Propeller,
        _ => Motion::Fixed,
    }
}

/// Whether one can say what it does in Play: not for notes, people and animals.
fn has_motion(shape: &Shape) -> bool {
    match shape {
        Shape::Note { .. } => false,
        Shape::Model(m) => !m.kind().is_someone() && !matches!(m.kind(), Kind::Cat | Kind::Dog),
        _ => true,
    }
}

/// Whether two are the same kind of thing: two chairs, two circles, two pictures.
fn is_similar(a: &Shape, b: &Shape) -> bool {
    match (a, b) {
        (Shape::Model(a), Shape::Model(b)) => a.kind() == b.kind() && a.form() == b.form(),
        (Shape::Symbol { symbol: a, .. }, Shape::Symbol { symbol: b, .. }) => a == b,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

/// Whether it can be a spring or a rope.
fn is_line(shape: &Shape) -> bool {
    matches!(
        shape,
        Shape::Line { .. } | Shape::Stroke { .. } | Shape::Figure { .. }
    )
}

fn is_picture(drawing: &Drawing, id: ObjectId) -> bool {
    let shape = drawing.get(id).map(|o| &o.shape);
    matches!(shape, Some(Shape::Picture { .. }))
}

/// Whether it can show something, however it's turned now.
/// A screen in the middle of `frame`, with its diagonal and these proportions.
fn screen_like(frame: Bounds, turn: f64, ratio: Ratio) -> Shape {
    let half = ratio.sized(pt(frame.width(), frame.height())) * 0.5;
    Shape::Screen {
        a: frame.center() - half,
        b: frame.center() + half,
        turn,
    }
}

/// A text without line ends and spaces around it; `None` if nothing's left.
fn tidy_text(text: &str) -> Option<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text: String = text.chars().take(LONGEST_TEXT).collect();
    (!text.is_empty()).then_some(text)
}

/// As much of a text as a 3D one can say.
fn shortened(text: &str) -> String {
    let text: String = text.chars().take(letters::LONGEST).collect();
    text.trim_end().to_owned()
}

fn mirrored(p: Pt, vertical: bool, about: Pt) -> Pt {
    if vertical {
        pt(p.x, 2.0 * about.y - p.y)
    } else {
        pt(2.0 * about.x - p.x, p.y)
    }
}

fn kind_of(symbol: Symbol) -> Kind {
    match symbol {
        Symbol::Person => Kind::Person,
        Symbol::Sitting => Kind::Sitting,
    }
}

/// The corners of shapes, as parts of their width and height, which are across and down.
const HEXAGON: [[f64; 2]; 6] = [
    [0.0, 0.5],
    [0.25, 0.0],
    [0.75, 0.0],
    [1.0, 0.5],
    [0.75, 1.0],
    [0.25, 1.0],
];
const TRIANGLE: [[f64; 2]; 3] = [[0.5, 0.0], [1.0, 1.0], [0.0, 1.0]];

/// How high a shape with equal sides is, of its width.
fn even(tool: Tool) -> f64 {
    match tool {
        Tool::Hexagon | Tool::Triangle => 0.75_f64.sqrt(),
        _ => 1.0,
    }
}

fn shape_of(tool: Tool, a: Pt, b: Pt) -> Shape {
    match tool {
        Tool::Rect => Shape::Rect { a, b, turn: 0.0 },
        Tool::Circle => Shape::Ellipse { a, b, turn: 0.0 },
        Tool::Hexagon | Tool::Triangle => {
            let around = Bounds::of(a, b);
            let size = pt(around.width(), around.height());
            let corners = if tool == Tool::Hexagon {
                &HEXAGON[..]
            } else {
                &TRIANGLE[..]
            };
            let points = corners.iter().map(|[x, y]| pt(x * size.x, y * size.y));
            Shape::Polygon {
                points: points.map(|p| around.min + p).collect(),
            }
        }
        Tool::Measure | Tool::Known(_) => Shape::Measure { a, b },
        _ => Shape::Line { a, b },
    }
}

/// The nearest of the [`DIRECTIONS`] to a turn, degrees.
fn snapped_turn(turn: f64) -> f64 {
    let step = 360.0 / DIRECTIONS;
    (turn / step).round() * step
}

fn constrained(tool: Tool, from: Pt, to: Pt) -> Pt {
    let d = to - from;
    if tool.is_line() {
        let turn = std::f64::consts::TAU / DIRECTIONS;
        let angle = (d.y.atan2(d.x) / turn).round() * turn;
        from + pt(angle.cos(), angle.sin()) * d.len()
    } else {
        let high = even(tool);
        let side = d.x.abs().max(d.y.abs() / high);
        from + pt(side.copysign(d.x), (side * high).copysign(d.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::THINGS;
    use crate::eye::{Eye, Eyed};

    /// One pixel to the millimetre.
    fn at(x: f64, y: f64) -> Pointer {
        Pointer {
            at: pt(x, y),
            px_per_mm: 1.0,
            constrain: false,
            add: false,
        }
    }

    fn board() -> Board {
        Board {
            snap_grid: false,
            snap_objects: false,
            mode: PenMode::Freehand,
            ..Board::default()
        }
    }

    fn drag(b: &mut Board, from: Pointer, to: Pointer) {
        b.press(from);
        b.moved(to);
        b.release(to);
    }

    /// Whether the rectangle's outline was rubbed open.
    fn is_cut(b: &Board) -> bool {
        let shapes = b.drawing().objects().iter().map(|o| &o.shape);
        shapes.into_iter().all(|s| !matches!(s, Shape::Rect { .. }))
    }

    fn only_bounds(b: &Board) -> Bounds {
        assert_eq!(b.drawing().objects().len(), 1);
        b.drawing().objects()[0].shape.bounds()
    }

    fn with_rect() -> Board {
        let mut b = board();
        b.set_tool(Tool::Rect);
        drag(&mut b, at(0.0, 0.0), at(100.0, 50.0));
        b.set_tool(Tool::Select);
        b
    }

    #[test]
    fn how_its_rendered_is_saved_too() {
        let mut b = with_rect();
        b.mark_saved(b.document());
        assert!(!b.is_unsaved());
        b.shader = Shader::Clay;
        assert!(b.is_unsaved());
        b.mark_saved(b.document());
        assert!(!b.is_unsaved());
        b.hand = Hand::Wobbly;
        assert!(b.is_unsaved());
        let document = b.document();
        b.replace(document);
        assert!(!b.is_unsaved());
    }

    #[test]
    fn a_monitor_on_its_side_is_turned_by_how_it_stands() {
        let mut board = Board::default();
        let model = Model::new(Kind::WallMonitor, View::Front, pt(0.0, 0.0), 0);
        let shape = Shape::Model(model).turned(90.0, pt(0.0, 0.0));
        let id = board.drawing.add(board.style, shape);
        board.selection = vec![id];
        assert_eq!(board.selected_portrait(), Some(true));
        board.reroll_selection();
        assert_eq!(board.selected_portrait(), Some(false));
        board.set_ratio(id, size::PORTRAIT);
        assert_eq!(board.selected_portrait(), Some(true));
    }

    #[test]
    fn a_whole_drag_is_one_undo_step() {
        let mut b = with_rect();
        b.press(at(100.0, 20.0));
        for i in 1..=20 {
            b.moved(at(100.0 + f64::from(i), 20.0));
        }
        b.release(at(120.0, 20.0));
        assert_eq!(only_bounds(&b).min, pt(20.0, 0.0));
        b.undo();
        assert_eq!(only_bounds(&b).min, pt(0.0, 0.0));
        b.undo();
        assert!(b.drawing().objects().is_empty());
        assert!(!b.can_undo());
        b.redo();
        b.redo();
        assert_eq!(only_bounds(&b).min, pt(20.0, 0.0));
    }

    #[test]
    fn a_click_selects_without_moving_or_adding_a_step() {
        let mut b = with_rect();
        drag(&mut b, at(100.0, 20.0), at(102.0, 20.0));
        assert_eq!(b.selection().len(), 1);
        assert_eq!(only_bounds(&b).min, pt(0.0, 0.0));
        b.undo();
        assert!(b.drawing().objects().is_empty(), "the click was a step");
    }

    #[test]
    fn a_corner_scales_and_the_opposite_one_stays() {
        let mut b = with_rect();
        drag(&mut b, at(100.0, 20.0), at(100.0, 20.0));
        drag(&mut b, at(100.0, 50.0), at(200.0, 150.0));
        assert_eq!(only_bounds(&b), Bounds::of(pt(0.0, 0.0), pt(200.0, 150.0)));
        let mut to = at(100.0, 0.0);
        to.constrain = true;
        drag(&mut b, at(200.0, 150.0), to);
        assert_eq!(only_bounds(&b), Bounds::of(pt(0.0, 0.0), pt(100.0, 75.0)));
    }

    #[test]
    fn the_erase_button_rubs_out_whatever_the_tool() {
        let mut b = with_rect();
        b.set_tool(Tool::Pen);
        b.button(Button::Erase, true, at(100.0, 20.0));
        b.button(Button::Erase, false, at(100.0, 20.0));
        assert!(is_cut(&b));
    }

    #[test]
    fn both_buttons_drag_an_object_and_leave_no_mark() {
        for (first, second) in [(Button::Draw, Button::Erase), (Button::Erase, Button::Draw)] {
            let mut b = with_rect();
            b.set_tool(Tool::Pen);
            b.button(first, true, at(100.0, 20.0));
            b.button(second, true, at(101.0, 20.0));
            b.moved(at(151.0, 20.0));
            b.button(first, false, at(151.0, 20.0));
            // The second still down draws and erases nothing.
            b.moved(at(300.0, 20.0));
            b.button(second, false, at(300.0, 20.0));
            assert_eq!(only_bounds(&b).min, pt(50.0, 0.0));
            assert!(b.selection().is_empty());
            b.undo();
            assert_eq!(only_bounds(&b).min, pt(0.0, 0.0));
        }
    }

    #[test]
    fn a_slip_on_the_other_button_keeps_the_line_being_drawn() {
        let mut b = board();
        b.button(Button::Draw, true, at(0.0, 0.0));
        b.moved(at(200.0, 0.0));
        b.button(Button::Erase, true, at(200.0, 0.0));
        b.button(Button::Erase, false, at(210.0, 0.0));
        b.button(Button::Draw, false, at(300.0, 0.0));
        assert_eq!(only_bounds(&b).width(), 300.0);
    }

    #[test]
    fn dragging_where_there_is_nothing_does_nothing() {
        let mut b = with_rect();
        b.button(Button::Drag, true, at(50.0, 25.0));
        b.moved(at(90.0, 25.0));
        b.button(Button::Drag, false, at(90.0, 25.0));
        assert_eq!(only_bounds(&b).min, pt(0.0, 0.0));
    }

    #[test]
    fn the_right_button_selects_with_any_tool_and_again_asks_for_the_menu() {
        let mut b = with_rect();
        b.set_tool(Tool::Pen);
        let on = at(100.0, 0.0);
        for asked in [None, Some(())] {
            b.button(Button::Select, true, on);
            b.button(Button::Select, false, on);
            assert_eq!(b.selection().len(), 1);
            assert_eq!(b.take_ask().map(drop), asked);
        }
        assert_eq!(b.drawing().objects().len(), 1, "nothing was rubbed out");
        // Nudged twice, it's one step to undo.
        assert!(b.nudge(pt(10.0, 0.0)) && b.nudge(pt(10.0, 0.0)));
        assert_eq!(only_bounds(&b).min.x, 20.0);
        b.undo();
        assert_eq!(only_bounds(&b).min.x, 0.0);
        // Drawing lets go of it.
        b.button(Button::Draw, true, at(500.0, 500.0));
        assert!(b.selection().is_empty());
    }

    #[test]
    fn cancel_puts_back_what_the_eraser_took() {
        let mut b = with_rect();
        b.set_tool(Tool::Eraser);
        b.press(at(100.0, 20.0));
        assert!(is_cut(&b));
        b.cancel();
        assert_eq!(b.drawing().objects().len(), 1);
    }

    #[test]
    fn a_click_stands_a_person_on_the_floor_at_real_size() {
        let mut b = board();
        b.set_tool(Tool::Symbol(Symbol::Person));
        drag(&mut b, at(500.0, -1234.0), at(500.0, -1234.0));
        let bounds = only_bounds(&b);
        assert_eq!(bounds.max.y, 0.0);
        assert!((bounds.center().x - 500.0).abs() < 1e-6);
        assert!((bounds.height() - 2260.0).abs() < 1e-6);
    }

    #[test]
    fn a_marquee_selects_what_is_fully_inside() {
        let mut b = with_rect();
        drag(&mut b, at(-50.0, -50.0), at(60.0, 60.0));
        assert!(b.selection().is_empty());
        drag(&mut b, at(-50.0, -50.0), at(160.0, 60.0));
        assert_eq!(b.selection().len(), 1);
        b.delete_selection();
        assert!(b.drawing().objects().is_empty());
    }

    #[test]
    fn constrained_lines_keep_to_15_degrees() {
        let mut b = board();
        b.set_tool(Tool::Line);
        let mut to = at(100.0, 4.0);
        to.constrain = true;
        drag(&mut b, at(0.0, 0.0), to);
        assert!(only_bounds(&b).height() < 1e-9);
    }

    #[test]
    fn dragging_a_slider_is_one_step_and_the_next_change_another() {
        let mut b = with_rect();
        let width = b.style.width;
        b.select_all();
        for w in [11.0, 12.0, 13.0] {
            b.restyle(|s| s.width = w);
        }
        b.end_restyle();
        b.restyle(|s| s.color = Rgb([255, 0, 0]));
        let style = |b: &Board| b.drawing().objects()[0].style;
        b.undo();
        assert_eq!((style(&b).color, style(&b).width), (Rgb::WHITE, 13.0));
        b.undo();
        assert_eq!(style(&b).width, width);
    }

    #[test]
    fn a_nearly_straight_stroke_becomes_a_line_and_undo_brings_it_back() {
        let mut b = board();
        b.mode = PenMode::Shapes;
        b.press(at(0.0, 0.0));
        b.moved(at(50.0, 2.0));
        b.release(at(100.0, 0.0));
        let shape = |b: &Board| b.drawing().objects()[0].shape.clone();
        assert!(matches!(shape(&b), Shape::Line { .. }));
        b.undo();
        assert!(matches!(shape(&b), Shape::Stroke { .. }));
        b.undo();
        assert!(b.drawing().objects().is_empty());
    }

    #[test]
    fn a_slanting_stroke_becomes_a_stair_and_a_level_one_a_line() {
        let drawn = |to: Pointer, plan: bool| {
            let mut b = board();
            (b.mode, b.view) = (PenMode::Shapes, View::of(plan));
            drag(&mut b, at(0.0, 0.0), to);
            b.drawing().objects()[0].shape.clone()
        };
        let Shape::Stroke { points } = drawn(at(2800.0, -1720.0), false) else {
            panic!("a stair is a stroke");
        };
        // Ten steps, each a riser and a tread.
        assert_eq!(points.len(), 21);
        assert!(points[20].dist(pt(2800.0, -1720.0)) < 1.0);
        assert!(
            points
                .windows(2)
                .all(|w| w[0].x == w[1].x || w[0].y == w[1].y)
        );
        for (to, plan) in [
            (at(2800.0, 0.0), false),
            (at(2800.0, -300.0), false),
            (at(300.0, -2800.0), false),
            (at(2800.0, -1720.0), true),
        ] {
            assert!(matches!(drawn(to, plan), Shape::Line { .. }));
        }
    }

    #[test]
    fn line_styles_go_round_for_the_selection_each_an_undo_step() {
        let mut b = with_rect();
        b.select_all();
        b.next_dash();
        b.next_dash();
        let drawn = |b: &Board| b.drawing().objects()[0].style.dash;
        assert_eq!((drawn(&b), b.style.dash), (Dash::Dotted, Dash::Dotted));
        b.undo();
        assert_eq!(drawn(&b), Dash::Dashed);
    }

    #[test]
    fn shapes_are_drawn_between_two_corners_and_shift_makes_their_sides_equal() {
        for tool in [Tool::Circle, Tool::Hexagon, Tool::Triangle] {
            for constrain in [false, true] {
                // Whichever corners those are.
                for to in [at(400.0, 300.0), at(-400.0, -300.0), at(300.0, -900.0)] {
                    let mut b = board();
                    b.set_tool(tool);
                    drag(&mut b, at(0.0, 0.0), Pointer { constrain, ..to });
                    let shape = &b.drawing().objects()[0].shape;
                    let bounds = shape.bounds();
                    if !constrain {
                        assert_eq!(bounds, Bounds::of(pt(0.0, 0.0), to.at));
                        continue;
                    }
                    let Shape::Polygon { points } = shape else {
                        assert!(crate::size::is_round(shape));
                        continue;
                    };
                    let next = points.iter().cycle().skip(1);
                    let sides: Vec<_> = points.iter().zip(next).map(|(p, q)| p.dist(*q)).collect();
                    let same = |s: &f64| (s - sides[0]).abs() < 1e-6;
                    assert!(sides.iter().all(same), "{tool:?} {sides:?}");
                    if tool == Tool::Triangle {
                        // It stands on its side.
                        assert!((points[0].y - bounds.min.y).abs() < 1e-6);
                    }
                }
            }
        }
        // And by a size.
        let mut b = board();
        b.set_tool(Tool::Hexagon);
        b.button(Button::Draw, true, at(0.0, 0.0));
        b.moved(at(40.0, 30.0));
        b.type_size(|t| t.push_str("800x600"));
        b.button(Button::Draw, false, at(40.0, 30.0));
        let bounds = b.drawing().objects()[0].shape.bounds();
        assert_eq!(bounds, Bounds::of(pt(0.0, 0.0), pt(800.0, 600.0)));
    }

    #[test]
    fn an_object_held_still_can_be_ordered_with_any_tool() {
        let mut b = with_rect();
        b.set_tool(Tool::Rect);
        drag(&mut b, at(50.0, 10.0), at(200.0, 80.0));
        b.button(Button::Drag, true, at(0.0, 20.0));
        assert!(b.point_out());
        assert!(b.can_order(Order::Front) && !b.can_order(Order::Back));
        b.order(Order::Front);
        assert_eq!(b.selection(), [b.drawing().objects()[1].id]);
        assert_eq!(b.drawing().objects()[1].shape.bounds().min.x, 0.0);
        b.leave_selection();
        assert!(b.selection().is_empty());
        b.undo();
        assert_eq!(b.drawing().objects()[0].shape.bounds().min.x, 0.0);

        b.button(Button::Drag, false, at(0.0, 20.0));
        b.button(Button::Drag, true, at(900.0, 900.0));
        assert!(!b.point_out(), "nothing there");
    }

    #[test]
    fn while_the_view_pans_a_drag_takes_nothing() {
        let mut b = with_rect();
        let before = b.drawing().objects()[0].shape.bounds();
        b.set_pans(true);
        b.button(Button::Drag, true, at(0.0, 20.0));
        assert!(b.is_drag_held() && !b.is_dragging() && b.selection().is_empty());
        b.moved(at(300.0, 200.0));
        b.button(Button::Drag, false, at(300.0, 200.0));
        assert!(!b.is_drag_held());

        // Two buttons together are the same, and drop what the first one began.
        b.set_tool(Tool::Rect);
        b.button(Button::Draw, true, at(500.0, 500.0));
        b.button(Button::Erase, true, at(500.0, 500.0));
        assert!(b.is_drag_held() && !b.is_dragging());
        b.moved(at(700.0, 600.0));
        b.button(Button::Draw, false, at(700.0, 600.0));
        b.button(Button::Erase, false, at(700.0, 600.0));
        assert_eq!(b.drawing().objects().len(), 1);
        assert_eq!(b.drawing().objects()[0].shape.bounds(), before);
    }

    #[test]
    fn versions_are_kept_apart_with_their_own_undo() {
        let mut b = with_rect();
        b.add_version();
        assert_eq!((b.shown(), b.drawing().objects().len()), ((1, 2), 1));
        assert_eq!(
            b.previous().map(|(i, d)| (i, d.objects().len())),
            Some((0, 1))
        );
        b.set_tool(Tool::Line);
        drag(&mut b, at(0.0, 0.0), at(300.0, 0.0));
        b.cycle_version(true);
        assert_eq!((b.shown(), b.drawing().objects().len()), ((0, 2), 1));
        assert_eq!(
            b.previous().map(|(i, d)| (i, d.objects().len())),
            Some((1, 2))
        );
        assert!(b.can_undo());
        b.cycle_version(false);
        assert_eq!((b.shown(), b.drawing().objects().len()), ((1, 2), 2));
        b.undo();
        assert!(!b.can_undo());
        assert_eq!(b.drawing().objects().len(), 1);
        assert_eq!(b.document().versions.len(), 2);
    }

    #[test]
    fn a_version_left_empty_is_dropped() {
        let mut b = with_rect();
        b.add_version();
        b.add_version();
        b.cycle_version(false);
        b.select_all();
        b.delete_selection();
        assert_eq!(b.shown(), (1, 3));
        b.cycle_version(true);
        assert_eq!(b.shown(), (1, 2));
        assert!(!b.drawing().objects().is_empty());
        b.mark_saved(b.document());
        assert!(!b.is_unsaved());
        b.cycle_version(true);
        assert!(!b.is_unsaved(), "looking at another version isn't a change");
    }

    #[test]
    fn a_size_typed_while_drawing_wins_over_the_pointer() {
        let mut b = board();
        b.set_tool(Tool::Line);
        b.button(Button::Draw, true, at(0.0, 0.0));
        b.moved(at(100.0, 0.0));
        b.type_size(|t| t.push_str("240"));
        b.type_size(|t| t.push('0'));
        b.moved(at(0.0, -100.0));
        b.button(Button::Draw, false, at(0.0, -100.0));
        assert!((only_bounds(&b).height() - 2400.0).abs() < 1e-6);
        assert!(b.typed().is_none());
        let id = b.sized().unwrap().id;
        b.resize(id, "1000");
        assert!((only_bounds(&b).height() - 1000.0).abs() < 1e-6);
        b.resize(id, "nonsense");
        b.undo();
        assert!((only_bounds(&b).height() - 2400.0).abs() < 1e-6);
    }

    #[test]
    fn undoing_back_to_the_saved_drawing_leaves_nothing_to_save() {
        let mut b = with_rect();
        assert!(b.is_unsaved());
        b.mark_saved(b.document());
        b.set_tool(Tool::Pen);
        drag(&mut b, at(0.0, 0.0), at(9.0, 9.0));
        assert!(b.is_unsaved());
        b.undo();
        assert!(!b.is_unsaved());
    }

    fn only(b: &Board) -> &Shape {
        &b.drawing().objects()[0].shape
    }

    #[test]
    fn turning_what_is_held_snaps_and_keeps_its_size() {
        let mut b = board();
        b.set_tool(Tool::Rect);
        drag(&mut b, at(0.0, 0.0), at(900.0, 2100.0));
        assert!(!b.turn_held(45.0, at(0.0, 0.0)), "nothing is held");
        b.button(Button::Drag, true, at(0.0, 1000.0));
        assert!(b.turn_held(20.0, at(0.0, 1000.0)));
        assert!(b.turn_held(20.0, at(0.0, 1000.0)));
        assert_eq!(b.held_turn(), Some(45.0));
        b.button(Button::Drag, false, at(0.0, 1000.0));
        assert_eq!(only(&b).turn(), 45.0);
        assert_eq!(crate::size::of(only(&b), Unit::Mm).unwrap(), "900 × 2100");
        // Still under the pointer where it was held.
        assert!(only(&b).distance(pt(0.0, 1000.0)) < 1e-6);
        b.undo();
        assert_eq!(only(&b).turn(), 0.0);
    }

    #[test]
    fn a_quarter_turn_swaps_the_sides_and_a_whole_one_changes_nothing() {
        let mut b = board();
        b.set_tool(Tool::Rect);
        drag(&mut b, at(0.0, 0.0), at(900.0, 2100.0));
        let before = only(&b).clone();
        let turned = before.turned(90.0, pt(0.0, 0.0));
        assert_eq!(turned.turn(), 0.0);
        assert_eq!(crate::size::of(&turned, Unit::Mm).unwrap(), "2100 × 900");
        let bounds = turned.bounds();
        assert!(bounds.min.dist(pt(-2100.0, 0.0)) < 1e-6, "{bounds:?}");
        b.button(Button::Drag, true, at(0.0, 1000.0));
        b.turn_held(90.0, at(0.0, 1000.0));
        b.turn_held(-90.0, at(0.0, 1000.0));
        b.button(Button::Drag, false, at(0.0, 1000.0));
        assert_eq!(*only(&b), before);
    }

    #[test]
    fn a_group_on_the_wall_is_turned_and_scaled_as_one() {
        let mut b = board();
        let ids = [0.0, 1000.0].map(|x| {
            let chair = Model::new(Kind::Chair, View::Front, pt(x, 0.0), 0).put_from_wall(2000.0);
            b.drawing.add(b.style, Shape::Model(chair))
        });
        b.selection = ids.to_vec();
        b.group_selection();
        b.selection.clear();
        let models =
            |b: &Board| ids.map(|id| b.drawing().get(id).unwrap().shape.model().unwrap().clone());
        let before = models(&b);
        let on = at(0.0, -before[0].frame().height() / 2.0);
        b.scale_by_step(true, Some(on));
        for (was, is) in before.iter().zip(models(&b)) {
            assert!(is.frame().height() > was.frame().height());
        }
        b.undo();
        b.button(Button::Drag, true, on);
        assert!(b.turn_held(90.0, on));
        b.button(Button::Drag, false, on);
        // They stand one behind the other now, as far apart as before.
        let [p, q] = models(&b);
        assert!((p.foot().x - q.foot().x).abs() < 1e-6);
        assert!((q.from_wall() - p.from_wall() - 1000.0).abs() < 1e-6);
        b.undo();
        assert_eq!(models(&b), before);
    }

    #[test]
    fn scaling_by_steps_keeps_things_on_the_floor() {
        let mut b = board();
        b.set_tool(Tool::Symbol(Symbol::Person));
        drag(&mut b, at(500.0, -900.0), at(500.0, -900.0));
        b.select_all();
        let before = b.selection_bounds().unwrap();
        b.scale_by_step(true, None);
        let after = b.selection_bounds().unwrap();
        assert_eq!(after.max.y, 0.0);
        assert!((after.height() / before.height() - SCALE_STEP).abs() < 1e-9);
        assert!((after.center().x - before.center().x).abs() < 1e-9);
        b.scale_by_step(false, None);
        assert!((b.selection_bounds().unwrap().height() - before.height()).abs() < 1e-6);
        b.undo();
        b.undo();
        assert_eq!(b.selection_bounds().unwrap(), before);
        // Pointed at rather than selected, with another tool.
        b.set_tool(Tool::Pen);
        b.scale_by_step(true, Some(at(-500.0, -900.0)));
        assert_eq!(b.drawing().objects()[0].shape.bounds(), before);
        let on_it = b.drawing().objects()[0].shape.lines()[0][0];
        b.scale_by_step(true, Some(at(on_it.x, on_it.y)));
        assert!(b.drawing().objects()[0].shape.bounds().height() > before.height());
        assert_eq!(b.selection_bounds(), None);
    }

    #[test]
    fn the_last_two_tools_swap() {
        let mut b = board();
        assert_eq!(b.last_tool(), None);
        b.swap_tool();
        assert_eq!(b.tool(), Tool::Pen);
        b.set_tool(Tool::Rect);
        b.set_tool(Tool::Rect);
        b.swap_tool();
        assert_eq!(b.tool(), Tool::Pen);
        b.swap_tool();
        assert_eq!(b.tool(), Tool::Rect);
    }

    #[test]
    fn a_color_is_picked_with_any_tool_and_changes_nothing_else() {
        let red = Rgb([255, 0, 0]);
        let mut b = Board::default();
        for (y, color) in [(-100.0, red), (-300.0, Rgb::WHITE)] {
            let line = Shape::Line {
                a: pt(0.0, y),
                b: pt(100.0, y),
            };
            b.drawing.add(Style { color, ..b.style }, line);
        }
        b.set_tool(Tool::Select);
        drag_along(&mut b, &[(50.0, -300.0)], false);
        let (was, selected) = (b.drawing().objects().len(), b.selection().to_vec());
        b.pick_color();
        // There's nothing here, so it goes on.
        drag_along(&mut b, &[(50.0, -900.0)], false);
        assert!(b.is_picking() && b.take_ask().is_none());
        drag_along(&mut b, &[(50.0, -100.0)], false);
        assert!(matches!(b.take_ask(), Some(Ask::Color(c)) if c == red));
        assert!(!b.is_picking());
        assert_eq!(b.selection(), selected);
        assert_eq!((b.tool(), b.drawing().objects().len()), (Tool::Select, was));
        // Pressed again, or with another tool, it's over.
        b.pick_color();
        b.pick_color();
        assert!(!b.is_picking());
        b.pick_color();
        b.set_tool(Tool::Pen);
        assert!(!b.is_picking());
    }

    #[test]
    fn each_mode_of_the_pen_is_a_tool_to_go_back_to() {
        let mut b = board();
        b.take_pen(PenMode::Freehand);
        b.take_pen(PenMode::Spray);
        b.take_pen(PenMode::Spray);
        assert_eq!(b.last_tool(), Some((Tool::Pen, PenMode::Freehand)));
        b.swap_tool();
        assert_eq!((b.tool(), b.mode), (Tool::Pen, PenMode::Freehand));
        // Another tool leaves the pen's mode as it was.
        b.set_tool(Tool::Rect);
        b.take_pen(PenMode::Shapes);
        b.swap_tool();
        assert_eq!((b.tool(), b.mode), (Tool::Rect, PenMode::Shapes));
    }

    #[test]
    fn the_tool_used_last_of_a_family_is_remembered() {
        let mut b = board();
        assert_eq!(b.latest(Family::Shape), Tool::Rect);
        b.set_tool(Tool::Hexagon);
        b.set_tool(Tool::Lasso);
        b.set_tool(Tool::Pen);
        assert_eq!(b.latest(Family::Shape), Tool::Hexagon);
        assert_eq!(b.latest(Family::Select), Tool::Lasso);
        assert_eq!(b.latest(Family::Text), Tool::Text);
        b.replace(Document::default());
        assert_eq!(b.latest(Family::Shape), Tool::Hexagon);
    }

    #[test]
    fn a_rectangle_selects_from_on_top_of_an_object_and_a_click_what_is_there() {
        let (mut b, ids) = room(true, &[("riser", 0.0, 0.0), ("riser", 2000.0, 0.0)]);
        b.set_tool(Tool::SelectRect);
        let was = b.drawing().get(ids[0]).unwrap().shape.bounds();
        // From the middle of the first, around the second.
        drag_along(&mut b, &[(0.0, -900.0), (3000.0, 900.0)], false);
        assert_eq!(b.selection(), &ids[1..]);
        // It never moves or scales anything.
        drag_along(&mut b, &[(2000.0, 0.0), (9000.0, 9000.0)], false);
        assert!(b.selection().is_empty());
        assert_eq!(b.drawing().get(ids[0]).unwrap().shape.bounds(), was);
        drag_along(&mut b, &[(0.0, 0.0)], false);
        assert_eq!(b.selection(), &ids[..1]);
        drag_along(&mut b, &[(2000.0, 0.0)], true);
        assert_eq!(b.selection(), ids);
    }

    #[test]
    fn a_click_selects_everything_in_that_color() {
        let red = Rgb([255, 0, 0]);
        let mut b = Board::default();
        let line = |y: f64| Shape::Line {
            a: pt(0.0, y),
            b: pt(100.0, y),
        };
        for (y, color) in [
            (-100.0, red),
            (-300.0, Rgb::WHITE),
            (-500.0, red),
            (-700.0, red),
        ] {
            b.drawing.add(Style { color, ..b.style }, line(y));
        }
        let ids: Vec<_> = b.drawing().objects().iter().map(|o| o.id).collect();
        b.selection = vec![ids[3]];
        b.lock_selection();
        b.set_tool(Tool::SelectColor);
        drag_along(&mut b, &[(50.0, -100.0)], false);
        // Not what's locked.
        assert_eq!(b.selection(), [ids[0], ids[2]]);
        drag_along(&mut b, &[(50.0, -300.0)], true);
        assert_eq!(b.selection(), [ids[0], ids[2], ids[1]]);
        drag_along(&mut b, &[(50.0, -500.0)], true);
        assert_eq!(b.selection(), [ids[1]]);
        // Picked alone with another tool, it brings the rest.
        b.selection = vec![ids[2]];
        drag_along(&mut b, &[(50.0, -500.0)], false);
        assert_eq!(b.selection(), [ids[2], ids[0]]);
    }

    fn rect_board() -> (Board, ObjectId) {
        let mut b = Board::default();
        let rect = Shape::Rect {
            a: pt(0.0, -1000.0),
            b: pt(1000.0, 0.0),
            turn: 0.0,
        };
        let id = b.drawing.add(b.style, rect);
        b.set_tool(Tool::Select);
        b.selection = vec![id];
        (b, id)
    }

    #[test]
    fn a_locked_object_is_drawn_over_and_can_be_unlocked() {
        let (mut b, id) = rect_board();
        b.lock_selection();
        b.select_all();
        assert!(b.selection().is_empty());
        b.button(Button::Drag, true, at(0.0, -500.0));
        assert!(!b.holds_object());
        b.drop_press();
        assert!(b.select_locked(at(0.0, -500.0)));
        assert_eq!(b.selection(), [id]);
        b.set_tool(Tool::Pen);
        assert!(b.selection().is_empty());
        // A click selects it, but it can't be moved.
        b.set_tool(Tool::Select);
        drag(&mut b, at(0.0, -500.0), at(0.0, -500.0));
        assert_eq!(b.selection(), [id]);
        let was = b.drawing().clone();
        drag(&mut b, at(0.0, -500.0), at(300.0, -500.0));
        b.screen_selection();
        assert_eq!(b.drawing(), &was);
        assert!(b.select_locked(at(0.0, -500.0)));
        b.delete_selection();
        assert!(b.drawing().get(id).is_some());
        assert!(b.select_locked(at(0.0, -500.0)));
        let was = b.drawing().get(id).unwrap().shape.clone();
        b.resize(id, "5 x 5");
        assert_eq!(b.drawing().get(id).unwrap().shape, was);
        b.lock_selection();
        assert!(!b.drawing().get(id).unwrap().traits.locked);
        b.undo();
        assert!(b.drawing().get(id).unwrap().traits.locked);
    }

    #[test]
    fn what_the_menu_holds_is_scaled_and_rotated_by_the_next_drag() {
        let (mut b, id) = rect_board();
        // With any tool: it stays selected until then.
        b.set_tool(Tool::Pen);
        b.selection = vec![id];
        b.handle(Way::Scale);
        b.leave_selection();
        assert_eq!((b.handling(), b.selection()), (Some(Way::Scale), &[id][..]));
        let bounds = |b: &Board| b.drawing().get(id).unwrap().shape.bounds();
        let was = bounds(&b);
        let fixed = pt(was.center().x, was.max.y);
        let from = fixed + pt(0.0, -400.0);
        drag(&mut b, at(from.x, from.y), at(from.x, from.y - 400.0));
        let now = bounds(&b);
        assert!((now.width() - was.width() * 2.0).abs() < 1e-6);
        assert!((now.max.y - was.max.y).abs() < 1e-6);
        // Once, and nothing was drawn.
        assert!(b.handling().is_none() && b.selection().is_empty());
        assert_eq!(b.drawing().objects().len(), 1);
        b.undo();
        assert_eq!(bounds(&b), was);

        b.selection = vec![id];
        b.handle(Way::Rotate);
        let c = was.center();
        drag(&mut b, at(c.x + 300.0, c.y), at(c.x + 260.0, c.y + 150.0));
        let turn = b.drawing().get(id).unwrap().shape.turn();
        assert!((turn - 30.0).abs() < 1e-6, "{turn}");
        // A rectangle has no upright axis, and what's locked stays.
        b.selection = vec![id];
        assert!(!b.can_handle(Way::Pivot));
        b.lock_selection();
        b.selection = vec![id];
        assert!(!b.can_handle(Way::Scale));
        // Dropped without a drag.
        b.lock_selection();
        b.selection = vec![id];
        b.handle(Way::Rotate);
        b.cancel();
        assert!(b.handling().is_none() && b.selection().is_empty());
    }

    #[test]
    fn furniture_pivots_where_it_stands() {
        for view in [View::Front, View::Above] {
            let mut b = board();
            b.set_plan(view == View::Above);
            let chair = Model::new(Kind::Chair, view, pt(0.0, 0.0), 0);
            let id = b.drawing.add(b.style, Shape::Model(chair));
            b.selection = vec![id];
            let model = |b: &Board| b.drawing().get(id).unwrap().shape.model().unwrap().clone();
            let was = model(&b);
            b.handle(Way::Pivot);
            drag(&mut b, at(300.0, 0.0), at(212.0, 212.0));
            let now = model(&b);
            assert!((now.yaw() - was.yaw()).abs() > 20.0, "{view:?}");
            assert_eq!(now.size(), was.size());
            assert!((now.foot().x - was.foot().x).abs() < 1.0);
        }
    }

    #[test]
    fn a_pivot_goes_where_its_object_goes() {
        let (mut b, id) = rect_board();
        b.set_motion(Motion::Hinge(Pt::default()), Some(pt(0.0, -900.0)));
        let pivot = |b: &Board, id| b.drawing().get(id).unwrap().traits.motion;
        assert_eq!(pivot(&b, id), Motion::Hinge(pt(0.0, -900.0)));
        b.flip_selection(false);
        assert_eq!(pivot(&b, id), Motion::Hinge(pt(1000.0, -900.0)));
        b.duplicate_selection(pt(10.0, 0.0));
        let copy = b.selection()[0];
        assert_eq!(pivot(&b, copy), Motion::Hinge(pt(1010.0, -900.0)));
    }

    #[test]
    fn a_pivot_is_dragged_but_not_off_its_object() {
        let (mut b, id) = rect_board();
        b.set_motion(Motion::Hinge(Pt::default()), Some(pt(200.0, -900.0)));
        b.set_tool(Tool::Select);
        b.selection = vec![id];
        let was = b.drawing().get(id).unwrap().shape.clone();
        drag(&mut b, at(200.0, -900.0), at(400.0, -5000.0));
        let o = b.drawing().get(id).unwrap();
        let top = o.shape.bounds().min.y;
        assert_eq!(o.traits.motion, Motion::Hinge(pt(400.0, top)));
        assert_eq!(o.shape, was);
        b.undo();
        assert_eq!(b.pivot(), Some((id, pt(200.0, -900.0))));
    }

    #[test]
    fn several_pivot_each_where_it_stands() {
        for view in [View::Front, View::Above] {
            let mut b = board();
            b.set_plan(view == View::Above);
            let ids = [0.0, 2000.0].map(|x| {
                let chair = Model::new(Kind::Chair, view, pt(x, 0.0), 0);
                b.drawing.add(b.style, Shape::Model(chair))
            });
            b.selection = ids.to_vec();
            b.handle(Way::Pivot);
            drag(&mut b, at(1300.0, 0.0), at(1000.0, 300.0));
            for (id, x) in ids.into_iter().zip([0.0, 2000.0]) {
                let m = b.drawing().get(id).unwrap().shape.model().unwrap().clone();
                assert!(m.yaw() != 0.0, "{view:?}");
                let c = b.drawing().get(id).unwrap().shape.frame().center();
                assert!((c.x - x).abs() < 60.0, "{view:?} {}", c.x);
            }
        }
    }

    #[test]
    fn people_and_animals_have_no_motion() {
        let mut b = board();
        for kind in [Kind::Person, Kind::Child, Kind::Cat, Kind::Dog] {
            let shape = Shape::Model(Model::new(kind, View::Front, pt(0.0, 0.0), 0));
            let id = b.drawing.add(b.style, shape);
            b.selection = vec![id];
            assert!(b.motions().is_none());
            b.set_motion(Motion::Loose, None);
            assert_eq!(b.drawing().get(id).unwrap().traits.motion, Motion::Fixed);
        }
    }

    #[test]
    fn a_pivot_stays_at_its_place_when_a_size_is_typed() {
        let (mut b, id) = rect_board();
        b.set_motion(Motion::Hinge(Pt::default()), Some(pt(500.0, -500.0)));
        b.resize(id, "2000 x 1000");
        let pivot = b.drawing().get(id).unwrap().traits.motion;
        assert_eq!(pivot, Motion::Hinge(pt(1000.0, -500.0)));
    }

    #[test]
    fn the_grid_and_the_objects_snap_each_by_itself() {
        let mut b = board();
        b.grid_mm = [1000.0, 100.0];
        b.set_tool(Tool::Line);
        drag(&mut b, at(0.0, 0.0), at(430.0, 0.0));
        let end = |b: &mut Board| {
            drag(b, at(1000.0, -500.0), at(403.0, -196.0));
            let end = match b.drawing().objects().last().unwrap().shape {
                Shape::Line { b, .. } => b,
                _ => panic!(),
            };
            b.undo();
            end
        };
        (b.grid, b.snap_grid, b.snap_objects) = (true, true, false);
        let is_at = |p: Pt, x, y| assert!(p.dist(pt(x, y)) < 1e-6, "{p:?}");
        is_at(end(&mut b), 400.0, -200.0);
        drag(&mut b, at(0.0, -700.0), at(405.0, -700.0));
        b.snap_objects = true;
        b.snap_grid = false;
        // In line with the end of the one above, but not with the grid.
        is_at(end(&mut b), 400.0, -196.0);
        b.toggle_snap();
        assert!(!b.snaps());
        is_at(end(&mut b), 403.0, -196.0);
        b.toggle_snap();
        assert!(b.snap_grid && b.snap_objects);
    }

    #[test]
    fn a_known_length_makes_a_picture_true_where_it_stands() {
        let mut b = Board::default();
        let around = Bounds::of(pt(0.0, -500.0), pt(500.0, 0.0));
        b.add_picture(b"p".as_slice().into(), around, false);
        let id = b.selection()[0];
        b.set_tool(Tool::Known(id));
        b.toggle_snap();
        b.button(Button::Draw, true, at(100.0, -400.0));
        b.button(Button::Draw, false, at(100.0, -200.0));
        let Some(Ask::Known { picture, drawn }) = b.take_ask() else {
            panic!()
        };
        assert_eq!((picture, b.tool()), (id, Tool::Select));
        b.swap_tool();
        assert!(!matches!(b.tool(), Tool::Known(_)));
        assert!((drawn - 200.0).abs() < 1e-9);
        b.scale_known(picture, drawn, 800.0);
        let now = b.drawing().get(id).unwrap().shape.frame();
        assert_eq!(now, Bounds::of(pt(-750.0, -2000.0), pt(1250.0, 0.0)));
        b.use_as_background();
        assert!(b.drawing().objects().is_empty() && b.is_unsaved());
        assert_eq!(b.document().pictures.iter().count(), 1);
        let first = b.background;
        let around = Bounds::of(pt(0.0, -500.0), pt(500.0, 0.0));
        b.add_picture(b"q".as_slice().into(), around, false);
        b.use_as_background();
        assert_ne!(b.background, first);
        b.undo();
        assert_eq!((b.background, b.drawing().objects().len()), (first, 1));
        b.redo();
        assert_ne!(b.background, first);
        b.remove_background();
        b.undo();
        assert!(b.background.is_some());
        // Another version's stays when this one's is undone.
        b.add_version();
        b.add_picture(b"r".as_slice().into(), around, false);
        b.use_as_background();
        let theirs = b.background;
        b.cycle_version(false);
        b.undo();
        assert_eq!(b.background, theirs);
    }

    #[test]
    fn a_plan_lies_behind_and_is_measured_if_need_be() {
        let mut b = with_rect();
        let around = Bounds::of(pt(0.0, -2000.0), pt(4000.0, 0.0));
        b.add_plan(b"p".as_slice().into(), around, true, false);
        let plan = Arc::clone(&b.drawing().objects()[0]);
        assert!(is_picture(b.drawing(), plan.id));
        assert!(plan.traits.locked && plan.traits.faded && b.is_plan());
        assert_eq!(b.tool(), Tool::Known(plan.id));
        drag(&mut b, at(1000.0, -500.0), at(1400.0, -500.0));
        let Some(Ask::Known { picture, drawn }) = b.take_ask() else {
            panic!("nothing asked");
        };
        b.scale_known(picture, drawn, 4000.0);
        let real = b.drawing().get(plan.id).unwrap().shape.bounds();
        assert!((real.width() - 40_000.0).abs() < 1e-6);
        assert!(real.center().dist(around.center()) < 1e-6);
        b.undo();
        b.undo();
        assert_eq!(b.drawing().objects().len(), 1);
    }

    #[test]
    fn a_plan_that_is_undone_leaves_nothing_to_save() {
        let mut b = Board::default();
        let car = crate::catalog::THINGS
            .iter()
            .find(|t| t.id == "thing-car")
            .unwrap();
        let stamp = Stamp::of_thing(car, None, None, 0, View::Front);
        b.insert(stamp, &[pt(0.0, 0.0)]);
        b.add_version();
        b.mark_saved(b.document());
        assert!(!b.is_unsaved());
        let around = Bounds::of(pt(0.0, -1000.0), pt(2000.0, 0.0));
        b.add_plan(b"p".as_slice().into(), around, false, true);
        assert!(b.is_unsaved());
        b.undo();
        assert!(!b.is_unsaved());
    }

    #[test]
    fn what_turns_is_saved_from_the_side_too() {
        let mut b = Board::default();
        b.look_from(View::Left);
        let car = crate::catalog::THINGS
            .iter()
            .find(|t| t.id == "thing-car")
            .unwrap();
        let stamp = Stamp::of_thing(car, None, None, 0, View::Left);
        b.insert(stamp, &[pt(1000.0 / 7.0, 0.0)]);
        b.select_all();
        b.set_motion(Motion::Hinge(Pt::default()), None);
        assert!(b.is_unsaved());
        b.mark_saved(b.document());
        assert!(!b.is_unsaved());
    }

    #[test]
    fn what_is_stamped_takes_the_pens_color_and_saves_back() {
        let (mut b, _) = rect_board();
        let document = b.document();
        let mut stamp = Stamp::of(document);
        assert_eq!(stamp.objects[0].0.frame().max, pt(500.0, 0.0));
        stamp.objects[0].2 = None;
        b.set_tool(Tool::Stamp);
        b.stamp = stamp;
        b.style.color = Rgb([1, 2, 3]);
        b.button(Button::Draw, true, at(5100.0, -3.0));
        assert_eq!(b.stamped().len(), 1);
        b.button(Button::Draw, false, at(5100.0, -3.0));
        let placed = b.drawing().objects().last().unwrap();
        assert_eq!(placed.style.color, Rgb([1, 2, 3]));
        assert_eq!(placed.shape.frame().max.x, 5600.0);
        b.undo();
        assert_eq!(b.drawing().objects().len(), 1);
    }

    #[test]
    fn a_turned_one_is_stamped_as_large_as_asked() {
        let rect = Shape::Picture {
            picture: crate::picture::PictureId::of(b""),
            a: pt(-50.0, -150.0),
            b: pt(50.0, 50.0),
            turn: 90.0,
            mirrored: false,
            inverted: false,
        };
        let stamp = Stamp {
            objects: vec![(rect, Traits::default(), None, None)],
            ..Stamp::default()
        };
        let b = stamp.sized(400.0, Some(100.0)).bounds().unwrap();
        assert!((b.width() - 400.0).abs() < 1e-6 && (b.height() - 100.0).abs() < 1e-6);
    }

    #[test]
    fn an_upright_line_is_stamped_as_long_as_asked() {
        let line = Shape::Line {
            a: pt(0.0, -500.0),
            b: pt(0.0, 0.0),
        };
        let stamp = Stamp {
            objects: vec![(line, Traits::default(), None, None)],
            ..Stamp::default()
        };
        let long = |s: Stamp| s.bounds().unwrap().height();
        assert_eq!(long(stamp.clone().sized(2400.0, None)), 2400.0);
        assert_eq!(long(stamp.clone().sized(100.0, Some(900.0))), 900.0);
        assert_eq!(long(stamp.tall(700.0)), 700.0);
    }

    #[test]
    fn a_text_keeps_its_start_and_height_when_it_changes() {
        let mut b = Board::default();
        b.set_tool(Tool::Text);
        b.button(Button::Draw, true, at(10.0, 20.0));
        b.button(Button::Draw, false, at(10.0, 20.0));
        assert_eq!(
            b.take_ask(),
            Some(Ask::Text {
                at: pt(10.0, 20.0),
                is_3d: false
            })
        );
        b.add_text("  \n ", pt(0.0, 0.0), 100.0, 3.0);
        assert!(b.drawing().objects().is_empty());
        b.add_text("two\nlines", pt(0.0, 0.0), 100.0, 3.0);
        let id = b.drawing().objects()[0].id;
        b.set_text(id, "longer", 5.0);
        let frame = b.drawing().get(id).unwrap().shape.frame();
        assert_eq!(frame, Bounds::of(pt(0.0, -100.0), pt(500.0, 0.0)));
    }

    #[test]
    fn a_rectangle_becomes_a_screen_and_changes_its_proportions() {
        let (mut b, id) = rect_board();
        b.screen_selection();
        let size = |b: &Board| b.drawing().get(id).unwrap().shape.frame();
        let diagonal = |f: Bounds| f.min.dist(f.max);
        let before = diagonal(size(&b));
        b.screen_selection();
        assert!((size(&b).width() / size(&b).height() - 16.0 / 9.0).abs() < 1e-9);
        assert!((diagonal(size(&b)) - before).abs() < 1e-6);
    }

    #[test]
    fn spraying_paints_only_objects_and_the_paint_goes_along() {
        let (mut b, id) = rect_board();
        b.mode = PenMode::Spray;
        b.set_tool(Tool::Pen);
        let paint = |b: &Board, id| b.drawing().get(id).unwrap().paint.clone();
        // Beside everything it does nothing, not even a step to undo.
        let before = b.drawing().clone();
        drag(&mut b, at(9000.0, -100.0), at(9900.0, -100.0));
        assert_eq!(*b.drawing(), before);
        let bounds = b.drawing().get(id).unwrap().shape.bounds();
        let c = bounds.center();
        drag(&mut b, at(c.x, c.y), at(bounds.max.x + 500.0, c.y));
        assert_eq!(b.drawing().objects().len(), 1);
        let dots = |b: &Board, id| {
            let o = b.drawing().get(id).unwrap();
            o.paint.as_ref().unwrap().dots(&o.shape)
        };
        let was = dots(&b, id);
        assert!(!was.is_empty());
        // A copy has it too, and it's saved.
        b.selection = vec![id];
        b.duplicate_selection(pt(3000.0, 0.0));
        let copy = b.selection()[0];
        let first = dots(&b, copy)[0].at - was[0].at;
        assert!((first - pt(3000.0, 0.0)).len() < 1e-6);
        b.flip_selection(false);
        assert!(!dots(&b, copy).is_empty());
        let document = b.document();
        let text = crate::file::to_json(&document).unwrap();
        assert_eq!(crate::file::from_json(&text).unwrap(), document);
        b.undo();
        b.undo();
        // The eraser takes the paint and leaves the object, even over its outline.
        b.set_tool(Tool::Eraser);
        drag(&mut b, at(c.x, c.y), at(bounds.max.x + 500.0, c.y));
        assert_eq!(paint(&b, id), None);
        b.undo();
        assert!(paint(&b, id).is_some());
        b.undo();
        assert_eq!(*b.drawing(), before);
    }

    /// Has these things in the room, by the words for them, seen from there.
    fn room(is_plan: bool, things: &[(&str, f64, f64)]) -> (Board, Vec<ObjectId>) {
        let mut b = board();
        b.set_plan(is_plan);
        let ids = things.iter().map(|(word, x, y)| {
            let thing = crate::catalog::THINGS
                .iter()
                .find(|t| t.words.contains(word));
            let stamp = Stamp::of_thing(thing.unwrap(), None, None, 0, View::of(is_plan));
            b.insert(stamp, &[pt(*x, *y)]);
            b.drawing
                .objects()
                .iter()
                .map(|o| o.id.0)
                .max()
                .map(ObjectId)
                .unwrap()
        });
        let ids = ids.collect();
        b.mark_saved(b.document());
        (b, ids)
    }

    fn order_of(b: &Board) -> Vec<ObjectId> {
        b.drawing.objects().iter().map(|o| o.id).collect()
    }

    #[test]
    fn things_side_by_side_on_the_floor_stay_so_whatever_is_done_on_the_wall() {
        let (mut b, ids) = room(true, &[("riser", 0.0, 1000.0), ("riser", 1000.0, 1000.0)]);
        b.set_plan(false);
        let line = Shape::Line {
            a: pt(9000.0, 0.0),
            b: pt(9000.0, -500.0),
        };
        let before = b.drawing.clone();
        b.drawing.add(b.style, line);
        b.keep(before);
        for id in ids {
            let shape = &b.drawing.get(id).unwrap().shape;
            assert_eq!(shape.model().unwrap().from_wall(), 1000.0);
        }
    }

    #[test]
    fn what_was_sent_back_on_the_floor_stays_there() {
        let (mut b, ids) = room(true, &[("table", 0.0, 0.0), ("shelf", 0.0, 0.0)]);
        assert_eq!(order_of(&b), ids);
        b.selection = vec![ids[1]];
        b.order(Order::Back);
        assert_eq!(order_of(&b), [ids[1], ids[0]]);
        let chair = crate::catalog::THINGS
            .iter()
            .find(|t| t.words.contains(&"chair"));
        let stamp = Stamp::of_thing(chair.unwrap(), None, None, 0, View::Above);
        b.insert(stamp, &[pt(9000.0, 0.0)]);
        b.set_plan(false);
        b.set_plan(true);
        let order = order_of(&b);
        let place = |id| order.iter().position(|o| *o == id);
        assert!(place(ids[1]) < place(ids[0]));
        // Between two that are as high as each other too.
        let (mut b, ids) = room(
            true,
            &[("riser", 0.0, 0.0), ("riser", 0.0, 90.0), ("bed", 0.0, 0.0)],
        );
        b.selection = vec![ids[2]];
        b.order(Order::Backward);
        assert_eq!(order_of(&b), [ids[0], ids[2], ids[1]]);
        b.drawing.sort_by_nearness();
        assert_eq!(order_of(&b), [ids[0], ids[2], ids[1]]);
    }

    #[test]
    fn only_looking_from_elsewhere_is_no_change() {
        let (mut b, ids) = room(
            true,
            &[
                ("riser", 0.0, 1000.0),
                ("riser", 90.0, 500.0),
                ("shelf", 7.0, 3.0),
            ],
        );
        b.drawing
            .puff(ids[2], pt(33.3, 1.7), 50.0, Rgb::WHITE, true);
        b.add_version();
        b.mark_saved(b.document());
        let order = order_of(&b);
        for _ in 0..3 {
            b.set_plan(false);
            b.cycle_version(true);
            b.set_plan(true);
            assert!(!b.is_unsaved());
            assert_eq!(order_of(&b), order);
        }
        b.set_plan(false);
        b.set_plan(true);
        b.replace(b.document());
        b.cycle_version(true);
        assert!(!b.is_unsaved());
    }

    #[test]
    fn paint_goes_up_with_the_screen_it_is_on() {
        let (mut b, ids) = room(false, &[("monitor", 0.0, 0.0)]);
        b.drawing
            .puff(ids[0], pt(0.0, -900.0), 50.0, Rgb::WHITE, true);
        b.selection = ids.clone();
        b.lift_selection();
        b.lift_selection();
        let o = b.drawing.get(ids[0]).unwrap();
        let dots = o.paint.as_ref().unwrap().dots(&o.shape);
        assert!(!dots.is_empty());
        assert!(
            dots.iter().all(|d| (d.at.y + 1880.0).abs() < 60.0),
            "{dots:?}"
        );
    }

    #[test]
    fn from_afar_the_grid_has_fewer_dots() {
        let b = board();
        assert_eq!(b.grid_steps(1.0), [1000.0, 200.0]);
        assert_eq!(b.grid_steps(0.02), [1000.0, 1000.0]);
        assert_eq!(b.grid_steps(0.005), [2000.0, 2000.0]);
    }

    #[test]
    fn the_grid_stays_as_it_was_set_with_another_drawing() {
        let mut b = board();
        b.grid_mm = [500.0, 250.0];
        b.replace(Document::default());
        assert_eq!(b.grid_mm, [500.0, 250.0]);
    }

    #[test]
    fn who_lives_is_as_high_as_one_says() {
        for word in ["person", "child", "tree", "monstera"] {
            let thing = crate::catalog::THINGS
                .iter()
                .find(|t| t.words.contains(&word))
                .unwrap();
            for view in [View::Front, View::Above] {
                let (shape, _) = thing
                    .placed_as(pt(0.0, 0.0), Some((1800.0, None)), 0, view)
                    .remove(0);
                let high = |s: &Shape| s.model().unwrap().size()[2].round();
                assert_eq!(high(&shape), 1800.0, "{word}");
                let shape = crate::size::retyped(&shape, "1200", Unit::Mm).unwrap();
                assert_eq!(high(&shape), 1200.0, "{word}");
            }
        }
    }

    /// Draws along these with the button held.
    fn drag_along(b: &mut Board, points: &[(f64, f64)], add: bool) {
        let p = |(x, y): (f64, f64)| Pointer { add, ..at(x, y) };
        b.button(Button::Draw, true, p(points[0]));
        points.iter().for_each(|q| b.moved(p(*q)));
        b.button(Button::Draw, false, p(points[points.len() - 1]));
    }

    #[test]
    fn a_lasso_selects_what_is_mostly_inside_it_and_a_click_what_is_there() {
        let (mut b, ids) = room(
            true,
            &[
                ("riser", 0.0, 0.0),
                ("riser", 2000.0, 0.0),
                ("riser", 2000.0, 2000.0),
            ],
        );
        b.set_tool(Tool::Lasso);
        // Around the corner between the first and the last, over the second.
        let around = [
            (-900.0, -900.0),
            (3000.0, -900.0),
            (3000.0, 900.0),
            (-900.0, 900.0),
        ];
        drag_along(&mut b, &around, false);
        assert_eq!(b.selection(), &ids[..2]);
        assert!(b.lasso().is_empty());
        drag_along(&mut b, &[(1600.0, 1800.0)], true);
        assert_eq!(b.selection(), ids);
        // What's selected is moved, not drawn around.
        let was = b.drawing().get(ids[0]).unwrap().shape.bounds();
        drag_along(&mut b, &[(400.0, 0.0), (400.0, -5000.0)], false);
        assert!(b.drawing().get(ids[0]).unwrap().shape.bounds().max.y < was.min.y);
        assert_eq!(b.selection(), ids);
        drag_along(&mut b, &[(9000.0, 9000.0)], false);
        assert!(b.selection().is_empty());
    }

    #[test]
    fn a_group_is_picked_moved_and_copied_as_one_and_taken_apart() {
        let (mut b, ids) = room(
            true,
            &[
                ("riser", 0.0, 0.0),
                ("riser", 2000.0, 0.0),
                ("riser", 5000.0, 0.0),
            ],
        );
        b.set_tool(Tool::Select);
        b.selection = vec![ids[0]];
        b.group_selection();
        assert!(!b.is_unsaved(), "one alone is no group");
        b.selection = ids[..2].to_vec();
        b.group_selection();
        assert!(b.is_group_selected());
        b.deselect();
        drag_along(&mut b, &[(450.0, 0.0)], false);
        assert_eq!(b.selection(), &ids[..2]);
        b.duplicate_selection(pt(0.0, 3000.0));
        let copies = b.selection().to_vec();
        let group = |b: &Board, id| b.drawing().get(id).unwrap().traits.group;
        assert!(b.is_group_selected());
        assert_ne!(group(&b, copies[0]), group(&b, ids[0]));
        // The button that drags takes hold of all of it too.
        b.deselect();
        b.button(Button::Drag, true, at(450.0, 0.0));
        assert_eq!(b.selection(), &ids[..2]);
        b.button(Button::Drag, false, at(450.0, 0.0));
        b.selection.clone_from(&copies);
        // With the button that adds, all of it goes from the selection.
        drag_along(&mut b, &[(450.0, 3000.0)], true);
        assert!(b.selection().is_empty());
        drag_along(&mut b, &[(450.0, 0.0)], false);
        b.group_selection();
        assert_eq!(group(&b, ids[1]), None);
        assert_eq!(group(&b, copies[1]), group(&b, copies[0]));
        b.undo();
        assert!(group(&b, ids[1]).is_some());
    }

    #[test]
    fn a_group_can_be_made_beside_the_highest_there_may_be() {
        let (mut b, ids) = room(true, &[("riser", 0.0, 0.0), ("riser", 2000.0, 0.0)]);
        let mut objects: Vec<_> = b
            .drawing()
            .objects()
            .iter()
            .map(|o| (**o).clone())
            .collect();
        objects[0].traits.group = Some(u64::MAX / 2);
        b.drawing = Drawing::from_objects(objects).unwrap();
        b.duplicate_selection(pt(0.0, 3000.0));
        b.selection = ids;
        b.group_selection();
        let objects = b.drawing().objects().iter().map(|o| (**o).clone());
        assert!(Drawing::from_objects(objects.collect()).is_some());
    }

    #[test]
    fn a_text_is_fitted_to_its_letters_without_a_change() {
        let mut drawing = Drawing::default();
        let style = Board::default().style;
        let text = Shape::Text {
            text: "mill".into(),
            a: pt(100.0, 0.0),
            b: pt(300.0, 100.0),
            turn: 0.0,
        };
        let id = drawing.add(style, text);
        let mut b = Board::default();
        let file = Document {
            versions: vec![drawing],
            ..Document::default()
        };
        b.replace(file.clone());
        b.fit_texts(|_| 3.0);
        let frame = b.drawing().get(id).unwrap().shape.frame();
        assert!(frame.min.dist(pt(100.0, 0.0)) < 1e-6);
        assert!(frame.max.dist(pt(400.0, 100.0)) < 1e-6);
        assert!(!b.is_unsaved());
        // Its file is compared once it's read, which may be later.
        b.fit_texts(|_| 1.0 / 0.7);
        b.mark_saved(file);
        b.fit_texts(|_| 1.0 / 0.7);
        assert!(!b.is_unsaved());
    }

    #[test]
    fn a_plant_is_rerolled_where_it_stands() {
        for plan in [false, true] {
            let things = [
                ("strelitzia", 0.0, 0.0),
                ("tree", 4000.0, 0.0),
                ("table", 9000.0, 0.0),
            ];
            let (mut b, ids) = room(plan, &things);
            b.selection = vec![ids[2]];
            assert!(!b.can_reroll());
            b.selection = ids.clone();
            assert!(b.can_reroll());
            let was = b.drawing().clone();
            b.reroll_selection();
            for (i, id) in ids.iter().enumerate() {
                let [old, new] = [&was, b.drawing()].map(|d| d.get(*id).unwrap());
                let [a, z] = [old, new].map(|o| o.shape.model().unwrap());
                assert_eq!(old.shape == new.shape, i == 2);
                assert!(i == 0 || (a.size()[2] - z.size()[2]).abs() < 1e-6);
                assert_eq!(a.pot().is_some(), i == 0);
                if let (Some(was), Some(is)) = (a.pot(), z.pot()) {
                    // The pot is as it was, whatever the leaves are.
                    assert!((was - is).abs() < 1e-6, "{was} {is}");
                }
                assert_eq!(a.yaw(), z.yaw());
                let by = old.shape.bounds().max.y - new.shape.bounds().max.y;
                assert!(plan || by.abs() < 1.0, "{by}");
            }
            b.undo();
            assert_eq!(b.drawing().objects(), was.objects());
        }
    }

    #[test]
    fn it_pivots_and_does_not_tumble_from_everywhere() {
        for view in [
            View::Front,
            View::Left,
            View::Back,
            View::Right,
            View::Above,
            View::Isometric,
        ] {
            let (mut b, ids) = room(false, &[("chair", 0.0, 0.0)]);
            b.look_from(view);
            b.selection = vec![ids[0]];
            let yaw_and_tilt = |b: &mut Board| {
                b.look_from(View::Front);
                let model = b.drawing().get(ids[0]).unwrap().shape.model().unwrap();
                let is = (model.yaw(), model.tilt());
                b.look_from(view);
                is
            };
            b.pivot_selection(90.0);
            assert_eq!(yaw_and_tilt(&mut b), (90.0, 0.0), "{view:?}");
            b.face_front();
            assert_eq!(yaw_and_tilt(&mut b), (0.0, 0.0), "{view:?}");
        }
    }

    #[test]
    fn what_is_flat_is_not_caught_from_the_side() {
        let (mut b, ids) = room(false, &[("chair", 0.0, 0.0)]);
        let flat = b.drawing.add(
            b.style,
            Shape::Line {
                a: pt(-100.0, -300.0),
                b: pt(100.0, -300.0),
            },
        );
        for view in [View::Left, View::Back, View::Isometric] {
            b.look_from(view);
            b.set_tool(Tool::SelectRect);
            drag(&mut b, at(-5000.0, -5000.0), at(5000.0, 5000.0));
            assert_eq!(b.selection(), [ids[0]], "{view:?}");
            assert!(!b.drawing().in_color_of(ids[0]).contains(&flat));
        }
    }

    #[test]
    fn what_no_file_could_hold_is_not_made() {
        let (mut b, ids) = room(false, &[("ball", 0.0, 0.0)]);
        // As good as flat, so that keeping its proportions takes it very far.
        b.resize(ids[0], "0.001 x 100000");
        let thin = b.drawing().clone();
        b.resize(ids[0], "100000");
        assert_eq!(*b.drawing(), thin);
        let kept = crate::file::to_json(&b.document()).unwrap();
        crate::file::from_json(&kept).unwrap();
    }

    #[test]
    fn what_is_rubbed_out_is_not_selected_any_more() {
        let mut b = with_rect();
        b.select_all();
        assert_eq!(b.selection().len(), 1);
        b.button(Button::Erase, true, at(0.0, 0.0));
        for (x, y) in [(100.0, 0.0), (100.0, 50.0), (0.0, 50.0), (0.0, 0.0)] {
            b.moved(at(x, y));
        }
        b.button(Button::Erase, false, at(0.0, 0.0));
        assert!(b.drawing().objects().is_empty());
        assert!(b.selection().is_empty());
    }

    #[test]
    fn a_gap_typed_moves_what_is_selected_as_one_step() {
        let (mut b, ids) = room(false, &[("chair", 0.0, 0.0), ("table", 4000.0, 0.0)]);
        b.set_tool(Tool::Select);
        assert!(b.gaps().is_empty(), "nothing is selected");
        b.point_to(Some(ids[0]), false);
        let was = b.drawing().clone();
        for (text, wide) in [("90 cm", 900.0), ("nonsense", 900.0), ("0.5m", 500.0)] {
            b.set_gap(Toward::Right, text);
            let gaps = b.gaps();
            assert_eq!(gaps.len(), 1, "it stands on the floor");
            assert!((gaps[0].wide() - wide).abs() < 1e-6, "{text}");
        }
        b.undo();
        assert!((b.gaps()[0].wide() - 900.0).abs() < 1e-6);
        b.undo();
        assert_eq!(*b.drawing(), was);
        b.lock_selection();
        b.select(ids[0]);
        let was = b.drawing().clone();
        b.set_gap(Toward::Right, "100");
        assert_eq!(*b.drawing(), was, "it's locked");
    }

    #[test]
    fn nudges_of_something_else_are_another_step() {
        let (mut b, ids) = room(false, &[("chair", 0.0, 0.0), ("table", 4000.0, 0.0)]);
        b.set_tool(Tool::Select);
        let was = b.drawing().clone();
        b.point_to(Some(ids[0]), false);
        assert!(b.nudge(pt(10.0, 0.0)) && b.nudge(pt(10.0, 0.0)));
        let one = b.drawing().clone();
        b.point_to(Some(ids[1]), false);
        assert!(b.nudge(pt(10.0, 0.0)));
        b.undo();
        assert_eq!(*b.drawing(), one);
        b.undo();
        assert_eq!(*b.drawing(), was);
    }

    #[test]
    fn walls_open_one_end_then_both_then_none() {
        let (mut b, ids) = room(false, &[("wall", 0.0, 0.0), ("table", 4000.0, 0.0)]);
        b.selection = vec![ids[1]];
        assert_eq!(b.open_ends(), None);
        b.selection = ids.clone();
        let was = b.drawing().clone();
        for open in [1, 2, 0, 1] {
            b.open_next_end();
            assert_eq!(b.open_ends(), Some(open));
        }
        let saved = serde_json::to_string(b.drawing().get(ids[0]).unwrap()).unwrap();
        let read: Object = serde_json::from_str(&saved).unwrap();
        assert_eq!(read.shape.model().unwrap().open_ends(), Some(1));
        for _ in 0..4 {
            b.undo();
        }
        assert_eq!(b.drawing().objects(), was.objects());
    }

    #[test]
    fn a_wall_monitor_is_placed_fixed_to_the_wall() {
        let (b, ids) = room(false, &[("wall monitor", 0.0, 0.0)]);
        let wall = b.drawing().get(ids[0]).unwrap();
        assert_eq!(wall.traits.motion, Motion::Fixed);
    }

    #[test]
    fn a_monitor_gets_the_other_screen() {
        let (mut b, ids) = room(false, &[("monitor", 0.0, 0.0)]);
        b.join_screen(ids[0], 7);
        b.selection = ids.clone();
        assert!(b.can_reroll());
        let mut seen = Vec::new();
        for _ in 0..5 {
            seen.push((b.selected_inches().unwrap(), b.selected_portrait().unwrap()));
            b.reroll_selection();
        }
        let all = [
            (85, false),
            (75, false),
            (75, true),
            (85, true),
            (85, false),
        ];
        assert_eq!(seen, all);
        assert_eq!(b.drawing().get(ids[0]).unwrap().traits.joined, Some(7));
        b.undo();
        assert_eq!(b.selected_inches(), Some(85));
        // The one on the wall only turns.
        let (mut b, ids) = room(false, &[("wall monitor", 0.0, 0.0)]);
        b.selection = ids;
        b.reroll_selection();
        assert_eq!(
            (b.selected_inches(), b.selected_portrait()),
            (None, Some(true))
        );
        b.reroll_selection();
        assert_eq!(b.selected_portrait(), Some(false));
    }

    #[test]
    fn a_monitor_joins_and_stays_a_monitor() {
        let (mut b, ids) = room(false, &[("monitor", 0.0, 0.0), ("table", 5000.0, 0.0)]);
        b.join_screen(ids[0], 7);
        b.join_screen(ids[1], 8);
        let o = b.drawing().get(ids[0]).unwrap();
        assert_eq!(o.traits.joined, Some(7));
        assert!(o.shape.glass().is_some());
        assert_eq!(b.drawing().get(ids[1]).unwrap().traits.joined, None);
        b.selection = vec![ids[0]];
        b.lift_selection();
        assert_eq!(b.drawing().get(ids[0]).unwrap().traits.joined, Some(7));
    }

    #[test]
    fn each_monitor_is_its_own() {
        let (mut b, ids) = room(
            false,
            &[("monitor", 0.0, 0.0), ("wall monitor", 5000.0, 0.0)],
        );
        let named = |b: &Board| -> Vec<Option<String>> {
            let all = monitors::all(b.drawing()).into_iter();
            all.map(|o| o.nickname.clone()).collect()
        };
        b.join_screen(ids[0], 7);
        b.join_screen(ids[1], 8);
        b.name_monitor(ids[0], " Lectern ");
        // A copy joins for itself, under a name of its own.
        b.selection = vec![ids[0]];
        b.duplicate_selection(pt(2000.0, 0.0));
        let all = monitors::all(b.drawing());
        let joined: Vec<_> = all.iter().map(|o| o.traits.joined).collect();
        assert_eq!(joined, [Some(7), Some(8), None]);
        assert_eq!(named(&b), [Some("Lectern".to_owned()), None, None]);
        assert_eq!(
            monitors::free_name(b.drawing(), &[], "Lectern"),
            "Lectern 2"
        );
        assert_eq!(monitors::free_name(b.drawing(), &[], "Ophanim"), "Ophanim");
        // One is turned, and the others stay as they were.
        b.set_ratio(ids[1], size::PORTRAIT);
        let ratios: Vec<_> = monitors::all(b.drawing())
            .iter()
            .map(|o| monitors::ratio(&o.shape))
            .collect();
        let (wide, high) = (Some(size::LANDSCAPE), Some(size::PORTRAIT));
        assert_eq!(ratios, [wide, high, wide]);
        // What Seraphim says isn't undone, and is kept in the file.
        b.follow_name(ids[1], "Stage left");
        b.undo();
        let nickname = |b: &Board| b.drawing().get(ids[1]).unwrap().nickname.clone();
        assert_eq!(nickname(&b).as_deref(), Some("Stage left"));
        assert_eq!(
            monitors::ratio(&b.drawing().get(ids[1]).unwrap().shape),
            wide
        );
        b.follow_name(ids[1], "Stage left");
        let saved = serde_json::to_string(b.drawing().get(ids[1]).unwrap()).unwrap();
        let read: Object = serde_json::from_str(&saved).unwrap();
        assert_eq!(read.nickname.as_deref(), Some("Stage left"));
    }

    #[test]
    fn a_screen_keeps_its_diagonal_in_other_proportions() {
        let mut b = Board::default();
        let id = b.drawing.add(
            b.style,
            Shape::Screen {
                a: pt(0.0, 0.0),
                b: pt(1600.0, 900.0),
                turn: 0.0,
            },
        );
        let long = pt(1600.0, 900.0).len();
        for ratio in size::RATIOS {
            b.set_ratio(id, ratio);
            let shape = &b.drawing.get(id).unwrap().shape;
            assert_eq!(monitors::ratio(shape), Some(ratio));
            let frame = shape.frame();
            assert!((pt(frame.width(), frame.height()).len() - long).abs() < 1e-6);
            assert!(frame.center().dist(pt(800.0, 450.0)) < 1e-6);
        }
    }

    fn note(b: &Board, id: ObjectId) -> (Pt, Option<ObjectId>, String) {
        match b.drawing().get(id).map(|o| &o.shape) {
            Some(Shape::Note { text, at, on, .. }) => (*at, *on, text.clone()),
            other => panic!("no note but {other:?}"),
        }
    }

    /// Presses here with the tool, and gives the note that's then to be written.
    fn put_down(b: &mut Board, x: f64, y: f64) -> ObjectId {
        b.set_tool(Tool::Annotate);
        drag(b, at(x, y), at(x, y));
        match b.take_ask() {
            Some(Ask::Note(id)) => id,
            other => panic!("asked for {other:?}"),
        }
    }

    #[test]
    fn a_note_belongs_to_what_it_is_dropped_on() {
        let (mut b, rect) = rect_board();
        let middle = b.drawing().get(rect).unwrap().shape.bounds().center();
        let id = put_down(&mut b, middle.x, middle.y);
        assert_eq!(note(&b, id), (middle, Some(rect), String::new()));
        // Pressing it again writes the same one.
        assert_eq!(put_down(&mut b, middle.x + 10.0, middle.y), id);
        // Dropped elsewhere it's by itself, and there's no snapping.
        b.set_tool(Tool::Select);
        b.snap_objects = true;
        drag(&mut b, at(middle.x, middle.y), at(-3003.0, -3007.0));
        assert_eq!(note(&b, id).1, None);
        assert_eq!(note(&b, id).0, pt(-3003.0, -3007.0));
        b.undo();
        assert_eq!(note(&b, id).0, middle);
        assert_eq!(note(&b, id).1, Some(rect));
    }

    #[test]
    fn notes_come_back_from_a_table() {
        let (mut b, rect) = rect_board();
        let middle = b.drawing().get(rect).unwrap().shape.bounds().center();
        let id = put_down(&mut b, middle.x, middle.y);
        b.end_restyle();
        let told = |id, text: &str, at| notes::Told {
            id,
            text: text.to_owned(),
            at: Some(at),
        };
        let all = [
            told(Some(id), "same place", middle + pt(3.0, 0.0)),
            told(Some(ObjectId(900)), "new", pt(-4000.0, -100.0)),
            told(None, "", middle),
        ];
        assert_eq!(b.take_notes(&all), 2);
        assert_eq!(note(&b, id), (middle, Some(rect), "same place".to_owned()));
        assert_eq!(notes::all(b.drawing()).len(), 2);
        assert_eq!(b.take_notes(&all[..1]), 0);
        // Another drawing's note with that number is one more, once.
        let other = [told(Some(id), "else", pt(-9000.0, 0.0))];
        assert_eq!(b.take_notes(&other), 1);
        assert_eq!(b.take_notes(&other), 0);
        assert_eq!(note(&b, id).2, "same place");
        assert_eq!(notes::all(b.drawing()).len(), 3);
        b.undo();
        b.undo();
        assert_eq!(note(&b, id).2, "");
        assert_eq!(notes::all(b.drawing()).len(), 1);
    }

    #[test]
    fn a_note_rewritten_and_moved_in_its_own_table_is_the_same_one() {
        let (mut b, _) = rect_board();
        let far = pt(-9000.0, 0.0);
        let one = put_down(&mut b, -5000.0, 0.0);
        let two = put_down(&mut b, -7000.0, 0.0);
        b.write_note(one, "one");
        b.write_note(two, "two");
        let told = |id, text: &str, at| notes::Told {
            id: Some(id),
            text: text.to_owned(),
            at: Some(at),
        };
        let table = [told(one, "one", note(&b, one).0), told(two, "2", far)];
        assert_eq!(b.take_notes(&table), 1);
        assert_eq!(note(&b, two).2, "2");
        assert_eq!(notes::all(b.drawing()).len(), 2);
    }

    #[test]
    fn a_corner_pulled_with_a_pen_in_hand_isnt_held_by_itself() {
        let (mut b, rect) = rect_board();
        (b.snap_objects, b.snap_grid) = (true, false);
        b.set_tool(Tool::Pen);
        let edge = at(500.0, 0.0);
        b.button(Button::Select, true, edge);
        b.button(Button::Select, false, edge);
        assert_eq!(b.selection(), [rect]);
        let was = b.drawing().get(rect).unwrap().shape.bounds();
        let corner = at(was.max.x, was.max.y);
        b.button(Button::Select, true, corner);
        b.moved(at(corner.at.x + 100.0, corner.at.y + 100.0));
        b.moved(at(corner.at.x + 103.0, corner.at.y + 103.0));
        let now = b.drawing().get(rect).unwrap().shape.bounds();
        assert!((now.max.x - corner.at.x - 103.0).abs() < 1e-6, "{now:?}");
        assert!((now.min.x - was.min.x).abs() < 1e-6, "scaled, not moved");
    }

    #[test]
    fn a_note_goes_and_is_copied_and_deleted_with_its_object() {
        let (mut b, rect) = rect_board();
        let was = b.drawing().get(rect).unwrap().shape.bounds();
        let from = was.center() + pt(was.width() / 4.0, 0.0);
        let id = put_down(&mut b, from.x, from.y);
        b.set_tool(Tool::Select);
        // By its edge, away from the note, and back while it's still held.
        let edge = at(was.min.x, was.center().y);
        b.button(Button::Draw, true, edge);
        b.moved(at(edge.at.x + 400.0, edge.at.y));
        assert_eq!(note(&b, id).0, from + pt(400.0, 0.0));
        b.moved(edge);
        assert_eq!(note(&b, id).0, from);
        b.moved(at(edge.at.x, edge.at.y + 400.0));
        b.button(Button::Draw, false, at(edge.at.x, edge.at.y + 400.0));
        assert_eq!(note(&b, id).0, from + pt(0.0, 400.0));
        b.undo();
        assert_eq!(note(&b, id).0, from);
        // Both held at once go as far.
        b.select_all();
        assert_eq!(b.selection().len(), 2);
        drag(&mut b, edge, at(edge.at.x + 200.0, edge.at.y));
        assert_eq!(note(&b, id).0, from + pt(200.0, 0.0));
        assert_eq!(note(&b, id).1, Some(rect));
        b.undo();
        // Turned by a quarter about its middle.
        b.selection = vec![rect];
        b.handle(Way::Rotate);
        let c = was.center();
        drag(&mut b, at(c.x + 1000.0, c.y), at(c.x, c.y + 1000.0));
        assert!(note(&b, id).0.dist(from.turned(90.0, c)) < 0.01);
        b.undo();
        b.selection = vec![rect];
        b.flip_selection(false);
        // A copy has a note of its own.
        b.duplicate_selection(pt(50.0, 0.0));
        let copy = b.selection()[0];
        let notes = notes::all(b.drawing());
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[1].on, Some(copy));
        assert_eq!(notes[1].at, notes[0].at + pt(50.0, 0.0));
        b.delete_selection();
        assert_eq!(notes::all(b.drawing()).len(), 1);
        b.undo();
        assert_eq!(notes::all(b.drawing()).len(), 2);
    }

    #[test]
    fn a_note_on_what_is_mirrored_goes_to_the_other_side() {
        let mut b = board();
        let lines = vec![vec![
            pt(0.0, 0.0),
            pt(400.0, 0.0),
            pt(400.0, -200.0),
            pt(0.0, 0.0),
        ]];
        let id = b.drawing.add(b.style, Shape::Figure { lines });
        let note_id = put_down(&mut b, 350.0, -50.0);
        assert_eq!(note(&b, note_id).1, Some(id));
        b.selection = vec![id];
        b.flip_selection(false);
        assert_eq!(note(&b, note_id).0, pt(50.0, -50.0));
    }

    #[test]
    fn what_is_written_is_one_step_and_zooming_none() {
        let mut b = board();
        let id = put_down(&mut b, 100.0, -100.0);
        b.write_note(id, "H");
        b.write_note(id, "Hi\nyou ");
        assert_eq!(note(&b, id).2, "Hi\nyou ");
        b.undo();
        assert_eq!(note(&b, id).2, "");
        b.redo();
        b.write_note(id, "Hi");
        b.end_restyle();
        b.write_note(id, "Ho");
        b.undo();
        assert_eq!(note(&b, id).2, "Hi");
        let document = b.document();
        b.mark_saved(document);
        b.size_notes(10.0);
        let around = b.drawing().get(id).unwrap().shape.bounds();
        assert_eq!(around.width(), 760.0);
        assert!(!b.is_unsaved());
        // Always as large as a real one, and upright.
        b.selection = vec![id];
        assert!(!b.can_handle(Way::Scale) && !b.can_handle(Way::Rotate));
        b.scale_by_step(true, None);
        assert!(!b.is_unsaved());
    }

    #[test]
    fn a_note_goes_with_a_thing_seen_from_elsewhere_and_back() {
        let (mut b, ids) = room(false, &[("chair", 0.0, 0.0), ("table", 1500.0, 0.0)]);
        let c = b.drawing().get(ids[1]).unwrap().shape.bounds().center();
        let id = put_down(&mut b, c.x + 100.0, c.y + 20.0);
        assert_eq!(note(&b, id).1, Some(ids[1]));
        let was = note(&b, id).0;
        b.set_plan(true);
        let above = b.drawing().get(ids[1]).unwrap().shape.bounds();
        let now = note(&b, id).0;
        assert!(
            above.contains(&Bounds::of(now, now)),
            "{now:?} {above:?} {was:?} {c:?}"
        );
        b.set_plan(false);
        assert!(note(&b, id).0.dist(was) < 0.001);
        assert!(b.can_undo());
    }

    #[test]
    fn a_3d_text_is_typed_scaled_turned_and_said_otherwise() {
        let mut b = Board::default();
        b.set_tool(Tool::Text3d);
        b.press(at(100.0, -200.0));
        b.release(at(100.0, -200.0));
        let asked = Ask::Text {
            at: pt(100.0, -200.0),
            is_3d: true,
        };
        assert_eq!(b.take_ask(), Some(asked));
        b.add_text_3d("  Kitchen ", pt(100.0, -200.0), 1300.0);
        b.add_text_3d(" ", Pt::default(), 1300.0);
        let [o] = b.drawing().objects() else {
            panic!("one text");
        };
        let (id, o) = (o.id, Object::clone(o));
        let model = o.shape.model().unwrap();
        assert_eq!(model.text(), Some("Kitchen"));
        assert_eq!(o.traits.motion, Motion::Loose);
        let around = o.shape.bounds();
        assert!((around.min.x - 100.0).abs() < 1.0 && (around.max.y + 200.0).abs() < 1.0);
        // The font is 1000 high, and its k a bit more than the capitals.
        let [wide, deep, high] = model.size();
        assert!((700.0..800.0).contains(&high), "{high}");
        assert!((deep - high / 5.0).abs() < 1.0, "{deep}");
        assert!((3900.0..4300.0).contains(&wide), "{wide}");

        // Letters as large, from the same start, also when it's turned.
        b.set_text(id, "Kitchens", 1.0);
        let now = b.drawing().get(id).unwrap().shape.clone();
        assert!((now.bounds().min.x - around.min.x).abs() < 30.0);
        let [w, d, h] = now.model().unwrap().size();
        assert!((w - wide - 600.0).abs() < 60.0 && (h - high).abs() < 20.0);
        assert!((d - deep).abs() < 5.0);

        // Dragged by a corner it keeps its proportions.
        b.select(id);
        let c = now.bounds();
        let (from, to) = (pt(c.max.x, c.min.y), pt(c.max.x + w, c.min.y));
        b.press(at(from.x, from.y));
        b.moved(at(to.x, to.y));
        b.release(at(to.x, to.y));
        let is = b.drawing().get(id).unwrap().shape.model().unwrap().size();
        assert!((is[0] / w - 2.0).abs() < 0.01, "{is:?} {w}");
        assert!((is[1] / d - 2.0).abs() < 0.01 && (is[2] / h - 2.0).abs() < 0.01);
        b.undo();
        b.undo();
        assert_eq!(b.drawing().get(id).unwrap().shape, o.shape);
        assert!(b.drawing().get(id).unwrap().shape.model().is_some());
    }

    #[test]
    fn a_picture_is_swapped_where_it_was_asked_for_and_back() {
        let mut b = Board::default();
        let around = Bounds::of(pt(0.0, 0.0), pt(100.0, 50.0));
        let was = b.add_picture(vec![1].into(), around, false);
        let id = b.selection()[0];
        let other = b.add_picture(vec![1].into(), around, false);
        assert_eq!(was, other);
        b.select(id);
        assert_eq!(b.selected_pictures(), [was]);
        b.swap_picture(&[id], was, vec![2].into(), true);
        let shows = |b: &Board| -> Vec<(PictureId, bool)> {
            let objects = b.drawing().objects().iter();
            let shown = objects.map(|o| match o.shape {
                Shape::Picture {
                    picture, inverted, ..
                } => (picture, inverted),
                _ => panic!("a picture"),
            });
            shown.collect()
        };
        let new = PictureId::of(&[2]);
        assert_eq!(shows(&b), [(new, true), (was, false)]);
        assert_eq!(b.drawing().get(id).unwrap().shape.bounds(), around);
        b.undo();
        assert_eq!(shows(&b), [(was, false), (was, false)]);
        // It isn't there any more when the answer comes.
        let undone = b.drawing().clone();
        b.swap_picture(&[ObjectId(77)], was, vec![3].into(), false);
        assert_eq!(*b.drawing(), undone);
    }

    #[test]
    fn a_stamp_brings_its_notes_on_its_own_objects() {
        let (mut b, rect) = rect_board();
        let c = b.drawing().get(rect).unwrap().shape.bounds().center();
        put_down(&mut b, c.x, c.y);
        let stamp = Stamp::of(b.document());
        let mut other = with_rect();
        other.insert(stamp, &[pt(9000.0, 0.0)]);
        let placed = notes::all(other.drawing());
        let on = other.drawing().get(placed[0].on.unwrap()).unwrap();
        assert_eq!(on.shape.bounds().center(), placed[0].at);
    }

    #[test]
    fn notes_stay_in_front_and_what_is_left_of_a_line_keeps_its_own() {
        let mut b = board();
        b.set_tool(Tool::Line);
        drag(&mut b, at(0.0, -500.0), at(1000.0, -500.0));
        let id = put_down(&mut b, 800.0, -500.0);
        assert!(note(&b, id).1.is_some());
        b.set_tool(Tool::Rect);
        drag(&mut b, at(0.0, 0.0), at(300.0, -300.0));
        assert_eq!(b.drawing().objects().last().unwrap().id, id);
        b.set_tool(Tool::Eraser);
        drag(&mut b, at(200.0, -520.0), at(200.0, -480.0));
        // The longer piece is the right one.
        let on = b.drawing().get(note(&b, id).1.unwrap()).unwrap();
        assert!(on.shape.bounds().min.x > 200.0);
    }

    fn model(b: &Board, id: ObjectId) -> &Model {
        b.drawing.get(id).and_then(|o| o.shape.model()).unwrap()
    }

    fn long_line() -> Shape {
        Shape::Line {
            a: pt(0.0, 0.0),
            b: pt(1000.0, 0.0),
        }
    }

    #[test]
    fn a_lift_stops_halfway_between_its_ends() {
        let (mut b, ids) = room(false, &[("monitor", 0.0, 0.0)]);
        b.selection = ids;
        let mut seen = Vec::new();
        for _ in 0..5 {
            let next = b.next_lift().unwrap();
            b.lift_selection();
            seen.push((next, b.selected_lift().unwrap()));
        }
        use Lifting::{Halfway, Lower, Raise};
        let round = [(Halfway, 0.5), (Raise, 1.0), (Halfway, 0.5), (Lower, 0.0)];
        assert_eq!(seen[..4], round);
        assert_eq!(seen[4], round[0]);
        // One step each.
        b.undo();
        assert_eq!(b.selected_lift(), Some(0.0));
    }

    #[test]
    fn a_selection_is_styled_without_the_pen() {
        let mut b = board();
        let id = b.drawing.add(b.style, long_line());
        b.selection = vec![id];
        let pen = b.style;
        b.next_dash_of_selection();
        b.restyle_selection(|s| s.color = Rgb([1, 2, 3]));
        b.next_heads();
        let now = |b: &Board| b.drawing.get(id).unwrap().style;
        assert_eq!(now(&b).dash, Dash::Dashed);
        assert_eq!((now(&b).color, b.color()), (Rgb([1, 2, 3]), Rgb([1, 2, 3])));
        assert_eq!(b.heads(), Some(Heads::End));
        assert_eq!(b.style, pen);
        b.undo();
        assert_eq!(b.heads(), Some(Heads::None));
        b.undo();
        assert_eq!(now(&b).color, pen.color);
        b.undo();
        assert_eq!(now(&b), pen);
        assert!(!b.can_undo());
    }

    #[test]
    fn the_right_button_holds_what_is_locked_for_its_menu() {
        let mut b = with_rect();
        let on = at(100.0, 0.0);
        b.button(Button::Select, true, on);
        assert!(b.is_select_held());
        b.button(Button::Select, false, on);
        b.lock_selection();
        b.leave_selection();
        b.button(Button::Select, true, on);
        assert!(b.is_select_held() && !b.holds_object());
        // As when it's held for long.
        assert!(!b.point_out() && b.select_locked(on));
        assert!(!b.is_select_held() && b.selection().len() == 1);
        b.button(Button::Select, false, on);
        b.button(Button::Select, true, at(900.0, 900.0));
        assert!(!b.is_select_held());
    }

    #[test]
    fn a_locked_line_does_not_hold_up_the_others() {
        let mut b = board();
        let locked = Traits {
            locked: true,
            ..Traits::default()
        };
        let still = b.drawing.add_with(b.style, long_line(), locked);
        let free = b.drawing.add(b.style, long_line());
        b.selection = vec![still, free];
        for heads in [Heads::End, Heads::Start, Heads::Both, Heads::None] {
            b.next_heads();
            assert_eq!(b.drawing.get(free).unwrap().style.heads, heads);
        }
        b.next_dash_of_selection();
        b.next_dash_of_selection();
        let style = b.drawing.get(free).unwrap().style;
        assert_eq!(style.dash, Dash::Solid.next().next());
        assert_eq!(b.drawing.get(still).unwrap().style, b.style);
    }

    #[test]
    fn what_is_erased_keeps_the_arrowheads_at_its_ends() {
        let mut b = board();
        let style = Style {
            heads: Heads::Both,
            ..b.style
        };
        b.drawing.add(style, long_line());
        let middle = b.drawing.objects()[0].shape.bounds().center();
        crate::erase::erase(&mut b.drawing, middle, middle, 5.0);
        let heads: Vec<_> = b.drawing.objects().iter().map(|o| o.style.heads).collect();
        assert_eq!(heads, [Heads::Start, Heads::End]);
    }

    #[test]
    fn similar_ones_are_of_the_same_kind() {
        let things = [
            ("chair", 0.0, 0.0),
            ("table", 2000.0, 0.0),
            ("chair", 4000.0, 0.0),
        ];
        let (mut b, ids) = room(false, &things);
        let locked = b.drawing.get(ids[2]).unwrap().clone();
        let traits = Traits {
            locked: true,
            ..locked.traits
        };
        let fourth = b.drawing.add_with(locked.style, locked.shape, traits);
        b.selection = vec![ids[0]];
        b.select_similar();
        assert_eq!(b.selection, [ids[0], ids[2]]);
        assert!(!b.selection.contains(&fourth));
        // It stays selected with the menu closed, whatever the tool.
        b.leave_selection();
        assert_eq!(b.selection.len(), 2);
    }

    #[test]
    fn a_step_of_pivoting_turns_each_where_it_stands() {
        let (mut b, ids) = room(false, &[("chair", 0.0, 0.0), ("table", 2000.0, 0.0)]);
        b.selection = ids.clone();
        let yaw = |b: &Board, i: usize| model(b, ids[i]).yaw();
        let was = ids
            .iter()
            .map(|id| b.drawing.get(*id).unwrap().shape.bounds());
        let was: Vec<_> = was.map(|b| b.center().x).collect();
        assert!(!b.is_pivoted());
        b.pivot_selection(15.0);
        assert!((yaw(&b, 0) - 15.0).abs() < 1e-9 && (yaw(&b, 1) - 15.0).abs() < 1e-9);
        for (id, x) in ids.iter().zip(was) {
            let now = b.drawing.get(*id).unwrap().shape.bounds().center().x;
            assert!((now - x).abs() < 300.0);
        }
        assert_eq!(b.selection, ids);
        b.pivot_selection(-15.0);
        assert!(yaw(&b, 0).abs() < 1e-9);
        b.pivot_selection(-15.0);
        b.pivot_selection(-15.0);
        assert!(b.is_pivoted());
        b.face_front();
        assert!(!b.is_pivoted());
        // One step each, for all of them.
        b.undo();
        assert!(yaw(&b, 0) != 0.0 && yaw(&b, 1) != 0.0);
    }

    #[test]
    fn flat_shapes_get_as_deep_as_their_shorter_side() {
        for (plan, round) in [(false, Kind::Roll), (true, Kind::Cylinder)] {
            let mut b = board();
            b.set_plan(plan);
            let (p, q) = (pt(100.0, -900.0), pt(500.0, -100.0));
            let turn = 0.0;
            let rect = Shape::Rect { a: p, b: q, turn };
            let circle = Shape::Ellipse {
                a: p,
                b: pt(500.0, -500.0),
                turn,
            };
            let id = b.drawing.add(b.style, rect);
            let other = b.drawing.add(b.style, circle);
            b.selection = vec![id, other];
            assert!(b.can_be_solid() && b.can_be_ball());
            let was = b.drawing.clone();
            b.make_solid(false);
            assert_eq!(
                (model(&b, id).kind(), model(&b, other).kind()),
                (Kind::Block, round)
            );
            let [w, d, h] = model(&b, id).size();
            let size = if plan { [w, h, d] } else { [w, d, h] };
            assert_eq!(size, [400.0, 400.0, 800.0]);
            for id in [id, other] {
                let [now, was] = [&b.drawing, &was].map(|d| d.get(id).unwrap().shape.bounds());
                assert!(now.min.dist(was.min) < 2.0, "{now:?} {was:?}");
                assert!(now.max.dist(was.max) < 2.0, "{now:?} {was:?}");
            }
            assert!(!b.can_be_solid());
            b.undo();
            // A ball only of the circle.
            b.make_solid(true);
            assert_eq!(b.drawing.get(id), was.get(id));
            assert_eq!(model(&b, other).kind(), Kind::Ball);
            assert_eq!(b.drawing.get(other).unwrap().traits.motion, Motion::Loose);
            assert!(b.drawing.get(id).unwrap().traits.motion == Motion::Fixed);
        }
    }

    #[test]
    fn a_turned_rectangle_stays_turned_as_a_box() {
        for plan in [false, true] {
            let mut b = board();
            b.set_plan(plan);
            let rect = Shape::Rect {
                a: pt(100.0, -900.0),
                b: pt(700.0, -700.0),
                turn: 30.0,
            };
            let was = rect.bounds();
            let id = b.drawing.add(b.style, rect);
            b.selection = vec![id];
            b.make_solid(false);
            let now = b.drawing.get(id).unwrap().shape.bounds();
            assert!(now.min.dist(was.min) < 2.0, "{plan} {now:?} {was:?}");
            assert!(now.max.dist(was.max) < 2.0, "{plan} {now:?} {was:?}");
        }
    }

    #[test]
    fn a_picture_is_replaced_within_its_frame() {
        let mut b = board();
        let first = b.pictures.add(vec![1].into());
        let at = Bounds::of(pt(0.0, -400.0), pt(800.0, 0.0));
        let id = b.drawing.add(b.style, picture_in(first, at, false));
        let paused = Traits {
            paused: true,
            ..Traits::default()
        };
        b.drawing.set_traits(id, paused);
        b.replace_picture(id, vec![2].into(), 1.0, false).unwrap();
        let o = b.drawing.get(id).unwrap();
        let frame = o.shape.frame();
        assert_eq!((frame.width(), frame.height()), (400.0, 400.0));
        assert_eq!(frame.center(), at.center());
        assert!(!o.traits.paused);
        assert!(
            b.replace_picture(id, vec![3].into(), f64::NAN, false)
                .is_none()
        );
        b.undo();
        assert_eq!(b.drawing.get(id).unwrap().shape.frame(), at);
    }

    #[test]
    fn a_fan_is_turned_off_and_on() {
        let (mut b, ids) = room(false, &[("fan", 0.0, 0.0), ("chair", 3000.0, 0.0)]);
        b.selection = vec![ids[0]];
        assert_eq!(b.fans(), Some(true));
        b.pause_selection();
        assert_eq!(b.fans(), Some(false));
        b.pause_selection();
        assert_eq!(b.fans(), Some(true));
        b.selection = ids;
        assert_eq!(b.fans(), None);
    }

    #[test]
    fn the_frame_of_everything_goes_around_what_is_drawn_of_it() {
        let eyes = [
            Eye {
                at: pt(1500.0, 0.0),
                far: 5000.0,
                plane: None,
            },
            Eye {
                at: pt(1500.0, -1600.0),
                far: 5000.0,
                plane: Some(800.0),
            },
        ];
        let kinds = THINGS.iter().filter_map(Thing::kind);
        for (kind, eye) in kinds.flat_map(|k| eyes.map(|e| (k, e))) {
            let mut b = Board::default();
            let model = Model::new(kind, View::Front, pt(0.0, 0.0), 0).put_from_wall(900.0);
            let id = b.drawing.add(b.style, Shape::Model(model));
            b.selection = vec![id];
            let seen = Eyed::default().see(&b.drawing, Some(eye));
            let lines = Bounds::around(seen.objects()[0].shape.lines().into_iter().flatten());
            b.see(Some(seen));
            assert_eq!(b.selection_frame(), lines, "{kind:?} {eye:?}");
        }
    }
}
