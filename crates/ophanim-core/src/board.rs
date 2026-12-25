//! The drawing board: what each tool does as a pointer presses, moves and lets go.
//!
//! It knows nothing of mice or remotes: both only send positions, already in millimetres.

use std::sync::Arc;

use crate::dash::Dash;
use crate::drawing::{Drawing, Object, ObjectId, Order, Rgb, Shape, Style};
use crate::erase::erase;
use crate::file::Document;
use crate::geom::{Bounds, Pt, pt, simplify};
use crate::history::History;
use crate::picture::Pictures;
use crate::recognize::recognize;
use crate::size;
use crate::snap::{Guide, Snapping, snap, snap_any, targets};
use crate::symbol::Symbol;
use crate::view::grid_step;

/// How far from an outline a press still picks it, pixels.
const PICK_PX: f64 = 8.0;
/// How near a point must come to snap, pixels.
const SNAP_PX: f64 = 10.0;
/// Least distance between grid dots, pixels.
pub const GRID_MIN_PX: f64 = 24.0;
/// The eraser's radius, pixels: the same on screen at any zoom.
pub const ERASER_PX: f64 = 14.0;
/// How far a finished stroke may differ from the hand's, pixels.
const SIMPLIFY_PX: f64 = 0.4;
/// Movement under this is a click, pixels: hands shake.
const CLICK_PX: f64 = 3.0;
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

/// How far a press may have moved and still turn into a drag when the other button joins
/// it, pixels. Past this it's a line being drawn, and a slip on the other button must not
/// lose it.
const JOIN_PX: f64 = 20.0;

/// A button on whatever points: a mouse's left, right and middle, or a remote's A and B.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// Uses the tool in hand.
    Draw,
    /// Rubs out, whatever the tool.
    Erase,
    /// Moves the object under the pointer, or the view where there's none. [`Self::Draw`]
    /// and [`Self::Erase`] together do the same.
    Drag,
}

/// Where a line or rectangle ends: the size typed, towards the pointer, else at it.
fn typed_end(tool: Tool, from: Pt, toward: Pt, typed: &str) -> Pt {
    let end = if tool == Tool::Line {
        size::line_end(from, toward, typed)
    } else {
        size::rect_end(from, toward, typed)
    };
    end.unwrap_or(toward)
}

/// What the buttons held down are doing.
#[derive(Debug, Clone, Copy)]
struct Press {
    button: Button,
    at: Pt,
    /// Moving the view, which isn't the board's: see [`Board::is_panning`].
    pans: bool,
}

/// The tool in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Pen,
    Line,
    Rect,
    /// Stands a person, or one at a desk, on the floor, at its real size.
    Symbol(Symbol),
    Eraser,
}

/// A pointer's position and what's held with it.
#[derive(Debug, Clone, Copy)]
pub struct Pointer {
    pub at: Pt,
    /// The view's scale, so reaches stay the same on screen.
    pub px_per_mm: f64,
    /// Keep shapes regular (Shift): 15° steps, squares, circles, proportions.
    pub constrain: bool,
    /// Add to the selection (Ctrl).
    pub add: bool,
}

impl Pointer {
    fn mm(&self, px: f64) -> f64 {
        px / self.px_per_mm
    }
}

/// What a press started.
#[derive(Debug)]
enum Drag {
    Place(Symbol, Bounds),
    Stroke(Vec<Pt>),
    Shape {
        from: Pt,
        to: Pt,
        /// Where the pointer is, which `to` leaves when a size is typed.
        toward: Pt,
        typed: String,
    },
    Erase {
        last: Pt,
    },
    Move {
        from: Pt,
        moved: bool,
        /// How far it was turned while held, degrees clockwise, before it snaps.
        turn: f64,
    },
    Scale {
        fixed: Pt,
        corner: Pt,
    },
    Marquee {
        from: Pt,
        to: Pt,
        keep: Vec<ObjectId>,
    },
}

/// The most versions of a drawing: A to Z.
pub const MAX_VERSIONS: usize = 26;

/// A drawing being worked on, in one or several versions to compare, with its tools,
/// selection and history.
#[derive(Debug)]
pub struct Board {
    /// The version shown.
    drawing: Drawing,
    history: History,
    /// Every version with its own history; the one shown is out, and its place is empty.
    versions: Vec<(Drawing, History)>,
    shown: usize,
    saved: Vec<Drawing>,
    /// Every picture placed since the drawing was opened, for undo to bring back.
    pictures: Pictures,
    selection: Vec<ObjectId>,
    tool: Tool,
    /// The tool before this one.
    last_tool: Tool,
    pub style: Style,
    pub grid: bool,
    pub snap: bool,
    /// Whether sizes are written beside lines and rectangles.
    pub sizes: bool,
    /// Whether the squares are drawn and numbered.
    pub squares: bool,
    /// Whether a pen stroke that's nearly a regular shape becomes one.
    pub shapes: bool,
    drag: Option<(Drag, Drawing)>,
    held: Vec<Button>,
    press: Option<Press>,
    /// The last change was a restyle that may still be going on (a slider being dragged).
    restyling: bool,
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
            saved,
            drawing,
            history: History::default(),
            versions: versions
                .into_iter()
                .map(|d| (d, History::default()))
                .collect(),
            shown: 0,
            pictures: Pictures::default(),
            selection: Vec::new(),
            tool: Tool::Pen,
            last_tool: Tool::Select,
            style: Style {
                color: Rgb::WHITE,
                width: 5.0,
                dash: Dash::Solid,
            },
            grid: true,
            snap: true,
            sizes: true,
            squares: false,
            shapes: true,
            drag: None,
            held: Vec::new(),
            press: None,
            restyling: false,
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
            board.saved.clear();
        }
        board
    }

    /// Puts another drawing on the board; the tool and settings stay.
    pub fn replace(&mut self, document: Document) {
        *self = Self {
            pictures: document.pictures,
            tool: self.tool,
            last_tool: self.last_tool,
            style: self.style,
            grid: self.grid,
            snap: self.snap,
            sizes: self.sizes,
            squares: self.squares,
            shapes: self.shapes,
            ..Self::new(document.versions)
        };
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
        self.cancel();
        if tool != self.tool {
            self.last_tool = self.tool;
        }
        self.tool = tool;
        if tool != Tool::Select {
            self.selection.clear();
        }
    }

    /// Goes back to the tool before this one; again, to this one.
    pub fn swap_tool(&mut self) {
        self.set_tool(self.last_tool);
    }

    /// The lines showing what's being lined up with.
    pub fn guides(&self) -> &[Guide] {
        &self.guides
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Whether anything changed since it was saved or opened.
    pub fn is_unsaved(&self) -> bool {
        self.versions.len() != self.saved.len()
            || (0..self.versions.len()).any(|i| *self.version(i) != self.saved[i])
    }

    /// Notes that these versions are now in the file. They may have changed again since.
    pub fn mark_saved(&mut self, versions: Vec<Drawing>) {
        self.saved = versions;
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
        let versions: Vec<Drawing> = (0..self.versions.len())
            .map(|i| self.version(i).clone())
            .collect();
        let pictures = self
            .pictures
            .only(versions.iter().flat_map(Drawing::pictures));
        Document { versions, pictures }
    }

    pub fn pictures(&self) -> &Pictures {
        &self.pictures
    }

    /// Puts a picture in the drawing, in front of the others, and selects it.
    pub fn add_picture(&mut self, data: Arc<[u8]>, at: Bounds, inverted: bool) {
        self.set_tool(Tool::Select);
        let before = self.drawing.clone();
        let shape = Shape::Picture {
            picture: self.pictures.add(data),
            a: at.min,
            b: at.max,
            turn: 0.0,
            mirrored: false,
            inverted,
        };
        self.selection = vec![self.drawing.add(self.style, shape)];
        self.keep(before);
    }

    /// Swaps left and right of the selection as a whole, or top and bottom if it's `vertical`.
    pub fn flip_selection(&mut self, vertical: bool) {
        self.cancel();
        let Some(bounds) = self.selection_bounds() else {
            return;
        };
        let before = self.drawing.clone();
        for id in &self.selection {
            if let Some(o) = before.get(*id) {
                let flipped = o.shape.flipped(vertical, bounds.center());
                self.drawing.set_shape(*id, flipped);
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

    /// Shows the selected pictures' dark parts light and the light ones dark, or as they are.
    pub fn invert_selection(&mut self) {
        self.cancel();
        let before = self.drawing.clone();
        for id in &self.selection {
            let Some(mut shape) = before.get(*id).map(|o| o.shape.clone()) else {
                continue;
            };
            if let Shape::Picture { inverted, .. } = &mut shape {
                *inverted = !*inverted;
                self.drawing.set_shape(*id, shape);
            }
        }
        self.keep(before);
    }

    /// Which version is shown, of how many.
    pub fn shown(&self) -> (usize, usize) {
        (self.shown, self.versions.len())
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
        self.restyling = false;
        self.selection.clear();
        let drawing = std::mem::take(&mut self.versions[i].0);
        let history = std::mem::take(&mut self.versions[i].1);
        self.versions[self.shown] = (
            std::mem::replace(&mut self.drawing, drawing),
            std::mem::replace(&mut self.history, history),
        );
        self.shown = i;
    }

    /// The object whose size is offered for typing: the one selected, else the last drawn.
    pub fn sized(&self) -> Option<&Object> {
        let object = match self.selection.as_slice() {
            [] => &**self.drawing.objects().last()?,
            [id] => self.drawing.get(*id)?,
            _ => return None,
        };
        size::of(&object.shape).map(|_| object)
    }

    /// Gives an object the size typed; nothing happens if it isn't one.
    pub fn resize(&mut self, id: ObjectId, text: &str) {
        self.cancel();
        let before = self.drawing.clone();
        let shape = self
            .drawing
            .get(id)
            .and_then(|o| size::retyped(&o.shape, text));
        if let Some(shape) = shape {
            self.drawing.set_shape(id, shape);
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
            *to = typed_end(self.tool, *from, *toward, typed);
        }
    }

    /// The object being drawn, not yet in the drawing.
    pub fn preview(&self) -> Option<Shape> {
        match &self.drag.as_ref()?.0 {
            Drag::Stroke(points) => Some(Shape::Stroke {
                points: points.clone(),
            }),
            Drag::Shape { from, to, .. } => Some(shape_of(self.tool, *from, *to)),
            Drag::Place(symbol, at) => Some(symbol_in(*symbol, *at)),
            _ => None,
        }
    }

    /// The rectangle being dragged around objects to select them.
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

    /// Whether the pointer is moving the view, which whoever owns the view then does.
    pub fn is_panning(&self) -> bool {
        self.press.is_some_and(|p| p.pans)
    }

    /// Whether a drag button is down: moving something, or the view, or about to.
    pub fn is_drag_held(&self) -> bool {
        self.press.is_some_and(|p| p.button == Button::Drag)
    }

    /// Whether an object is held, to move or turn.
    pub fn holds_object(&self) -> bool {
        matches!(self.drag, Some((Drag::Move { .. }, _)))
    }

    /// Turns what's held `by` more degrees clockwise about where it's held, in steps of 15°.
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
            _ => None,
        }
    }

    /// Makes the selection a step larger or smaller, from the middle of its bottom edge, so
    /// that what stands on the floor stays on it. With nothing selected, the object at `p`.
    pub fn scale_by_step(&mut self, larger: bool, p: Option<Pointer>) {
        self.cancel();
        if self.selection.is_empty() {
            let hit = p.and_then(|p| self.drawing.hit(p.at, p.mm(PICK_PX)));
            self.selection.extend(hit);
        }
        let Some(b) = self.selection_bounds() else {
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
        let pans = match button {
            Button::Draw => {
                self.press(p);
                false
            }
            Button::Erase => {
                self.press_erase(p);
                false
            }
            Button::Drag => !self.press_drag(p),
        };
        self.press = Some(Press {
            button,
            at: p.at,
            pans,
        });
    }

    fn press_erase(&mut self, p: Pointer) {
        self.cancel();
        let before = self.drawing.clone();
        erase(&mut self.drawing, p.at, p.at, p.mm(ERASER_PX));
        self.drag = Some((Drag::Erase { last: p.at }, before));
    }

    /// Takes hold of the object at `p`, with the rest of the selection if it's part of it;
    /// `false` if there's none.
    fn press_drag(&mut self, p: Pointer) -> bool {
        self.cancel();
        let Some(id) = self.drawing.hit(p.at, p.mm(PICK_PX)) else {
            return false;
        };
        if !self.selection.contains(&id) {
            self.selection = vec![id];
        }
        let from = p.at;
        let held = Drag::Move {
            from,
            moved: false,
            turn: 0.0,
        };
        self.drag = Some((held, self.drawing.clone()));
        true
    }

    fn press(&mut self, p: Pointer) {
        self.cancel();
        let before = self.drawing.clone();
        let drag = match self.tool {
            Tool::Pen => Drag::Stroke(vec![p.at]),
            Tool::Line | Tool::Rect => {
                let from = self.snapped(p, p.at);
                Drag::Shape {
                    from,
                    to: from,
                    toward: from,
                    typed: String::new(),
                }
            }
            Tool::Symbol(symbol) => Drag::Place(symbol, self.placed(symbol, p)),
            Tool::Eraser => return self.press_erase(p),
            Tool::Select => self.press_select(p),
        };
        self.drag = Some((drag, before));
    }

    fn press_select(&mut self, p: Pointer) -> Drag {
        if let Some(b) = self.selection_bounds() {
            let c = b.corners();
            if let Some(i) = (0..4).find(|i| c[*i].dist(p.at) <= p.mm(PICK_PX)) {
                return Drag::Scale {
                    fixed: c[(i + 2) % 4],
                    corner: c[i],
                };
            }
        }
        let Some(id) = self.drawing.hit(p.at, p.mm(PICK_PX)) else {
            if !p.add {
                self.selection.clear();
            }
            return Drag::Marquee {
                from: p.at,
                to: p.at,
                keep: self.selection.clone(),
            };
        };
        match self.selection.iter().position(|s| *s == id) {
            Some(i) if p.add => {
                self.selection.remove(i);
            }
            Some(_) => {}
            None => {
                if !p.add {
                    self.selection.clear();
                }
                self.selection.push(id);
            }
        }
        Drag::Move {
            from: p.at,
            moved: false,
            turn: 0.0,
        }
    }

    pub fn moved(&mut self, p: Pointer) {
        let Some((mut drag, before)) = self.drag.take() else {
            return;
        };
        self.guides.clear();
        match &mut drag {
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
                    self.snapped(p, p.at)
                };
                *to = typed_end(self.tool, *from, *toward, typed);
            }
            Drag::Place(symbol, at) => *at = self.placed(*symbol, p),
            Drag::Erase { last } => {
                erase(&mut self.drawing, *last, p.at, p.mm(ERASER_PX));
                *last = p.at;
            }
            Drag::Move { from, moved, turn } => {
                *moved |= from.dist(p.at) > p.mm(CLICK_PX);
                let turn = snapped_turn(*turn);
                if *moved || turn != 0.0 {
                    let mut turned = before.clone();
                    for id in &self.selection {
                        if let Some(o) = before.get(*id).filter(|_| turn != 0.0) {
                            turned.set_shape(*id, o.shape.turned(turn, *from));
                        }
                    }
                    let from = if *moved { *from } else { p.at };
                    self.move_selection(&turned, from, p);
                } else {
                    self.drawing = before.clone();
                }
            }
            Drag::Scale { fixed, corner } => {
                self.scale_selection(&before, *fixed, *corner, p);
            }
            Drag::Marquee { from, to, keep } => {
                *to = p.at;
                let area = Bounds::of(*from, *to);
                let caught = self
                    .drawing
                    .objects()
                    .iter()
                    .filter(|o| !keep.contains(&o.id) && area.contains(&o.shape.bounds()))
                    .map(|o| o.id);
                self.selection = keep.iter().copied().chain(caught).collect();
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
            Drag::Stroke(points) => {
                let shape = recognize(&points, p.mm(SHAPE_PX)).filter(|_| self.shapes);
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
                self.drawing.add(self.style, symbol_in(symbol, at));
            }
            Drag::Shape { from, to, .. } if from.dist(to) > p.mm(CLICK_PX) => {
                self.drawing.add(self.style, shape_of(self.tool, from, to));
            }
            _ => {}
        }
        self.leave_selection();
        self.keep(before);
    }

    /// Drops what the press started, as if it never happened.
    pub fn cancel(&mut self) {
        self.guides.clear();
        if let Some((_, before)) = self.drag.take() {
            self.drawing = before;
            self.leave_selection();
        }
    }

    /// Clears a selection that only the Select tool would keep.
    pub fn leave_selection(&mut self) {
        if self.tool != Tool::Select {
            self.selection.clear();
        }
    }

    pub fn undo(&mut self) {
        self.cancel();
        self.history.undo(&mut self.drawing);
        self.forget_gone();
    }

    pub fn redo(&mut self) {
        self.cancel();
        self.history.redo(&mut self.drawing);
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
        self.keep(before);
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
        self.drawing.remove(&self.selection);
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
            .filter(|o| self.selection.contains(&o.id))
            .map(|o| (o.style, o.shape.map(|p| p + by)))
            .collect();
        self.selection = copies
            .into_iter()
            .map(|(style, shape)| self.drawing.add(style, shape))
            .collect();
        self.keep(before);
    }

    pub fn select_all(&mut self) {
        self.set_tool(Tool::Select);
        self.selection = self.drawing.objects().iter().map(|o| o.id).collect();
    }

    pub fn deselect(&mut self) {
        self.cancel();
        self.selection.clear();
    }

    /// Changes the style new objects get, and the selection's.
    ///
    /// Until [`Self::end_restyle`], further changes are part of the same undo step.
    pub fn restyle(&mut self, change: impl Fn(&mut Style)) {
        self.cancel();
        change(&mut self.style);
        let before = self.drawing.clone();
        for id in &self.selection {
            if let Some(mut style) = self.drawing.get(*id).map(|o| o.style) {
                change(&mut style);
                self.drawing.set_style(*id, style);
            }
        }
        if !self.restyling && self.drawing != before {
            self.history.push(before);
            self.restyling = true;
        }
    }

    /// How the first selected object's line is broken up, or else new objects'.
    pub fn dash(&self) -> Dash {
        let selected = self.selection.first().and_then(|id| self.drawing.get(*id));
        selected.map_or(self.style, |o| o.style).dash
    }

    /// Gives new objects, and the selection, the next way to break up a line.
    pub fn next_dash(&mut self) {
        let dash = self.dash().next();
        self.end_restyle();
        self.restyle(|s| s.dash = dash);
        self.end_restyle();
    }

    /// Ends a run of restyles: the next one is an undo step of its own.
    pub fn end_restyle(&mut self) {
        self.restyling = false;
    }

    fn keep(&mut self, before: Drawing) {
        self.restyling = false;
        if self.drawing != before {
            self.history.push(before);
        }
    }

    fn forget_gone(&mut self) {
        self.restyling = false;
        let drawing = &self.drawing;
        self.selection.retain(|id| drawing.get(*id).is_some());
    }

    fn snapping(&self, p: Pointer) -> Option<Snapping> {
        self.snap.then(|| Snapping {
            reach: p.mm(SNAP_PX),
            grid: self.grid.then(|| grid_step(p.px_per_mm, GRID_MIN_PX)),
        })
    }

    fn snapped(&mut self, p: Pointer, at: Pt) -> Pt {
        let Some(how) = self.snapping(p) else {
            return at;
        };
        let skip = if self.tool == Tool::Select {
            self.selection.as_slice()
        } else {
            &[]
        };
        let s = snap(at, &targets(&self.drawing, skip), how);
        self.guides = s.guides;
        s.at
    }

    /// Where a symbol goes for a pointer at `p`: around it, but always on the floor, so
    /// only left and right need aiming.
    fn placed(&mut self, symbol: Symbol, p: Pointer) -> Bounds {
        let bounds = symbol.standing_at(p.at.x);
        let Some(how) = self.snapping(p) else {
            return bounds;
        };
        let feet = [bounds.min.x, bounds.max.x, bounds.center().x].map(|x| pt(x, 0.0));
        let how = Snapping { grid: None, ..how };
        let (by, guides) = snap_any(&feet, &targets(&self.drawing, &[]), how).unwrap_or_default();
        self.guides = guides;
        symbol.standing_at(p.at.x + by.x)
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
            self.snapping(p),
            before.bounds_of(&self.selection),
            p.constrain,
        ) {
            let c = b.corners();
            let points = [c[0], c[1], c[2], c[3], b.center()].map(|q| q + by);
            let others = targets(before, &self.selection);
            if let Some((more, guides)) = snap_any(&points, &others, how) {
                by = by + more;
                self.guides = guides;
            }
        }
        self.reshape(before, |q| q + by);
    }

    fn scale_selection(&mut self, before: &Drawing, fixed: Pt, corner: Pt, p: Pointer) {
        let to = if p.constrain {
            p.at
        } else {
            self.snapped(p, p.at)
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
        // Stretched one way, what's turned would no longer be its own shape, and pictures are
        // only ever wanted in their proportions.
        let keeps = |id: &ObjectId| {
            is_picture(before, *id) || before.get(*id).is_some_and(|o| o.shape.turn() != 0.0)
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
            if let Some(o) = before.get(*id) {
                self.drawing.set_shape(*id, o.shape.map(&f));
            }
        }
    }
}

fn is_picture(drawing: &Drawing, id: ObjectId) -> bool {
    let shape = drawing.get(id).map(|o| &o.shape);
    matches!(shape, Some(Shape::Picture { .. }))
}

fn symbol_in(symbol: Symbol, at: Bounds) -> Shape {
    Shape::Symbol {
        symbol,
        a: at.min,
        b: at.max,
        turn: 0.0,
        mirrored: false,
    }
}

fn shape_of(tool: Tool, a: Pt, b: Pt) -> Shape {
    match tool {
        Tool::Rect => Shape::Rect { a, b, turn: 0.0 },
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
    if tool == Tool::Line {
        let turn = std::f64::consts::TAU / DIRECTIONS;
        let angle = (d.y.atan2(d.x) / turn).round() * turn;
        from + pt(angle.cos(), angle.sin()) * d.len()
    } else {
        let side = d.x.abs().max(d.y.abs());
        from + pt(side.copysign(d.x), side.copysign(d.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            snap: false,
            shapes: false,
            ..Board::default()
        }
    }

    fn drag(b: &mut Board, from: Pointer, to: Pointer) {
        b.press(from);
        b.moved(to);
        b.release(to);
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
        assert!(b.drawing().objects().is_empty());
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
    fn dragging_where_there_is_nothing_moves_the_view() {
        let mut b = with_rect();
        b.button(Button::Drag, true, at(50.0, 25.0));
        assert!(b.is_panning());
        b.button(Button::Drag, false, at(90.0, 25.0));
        assert!(!b.is_panning());
        assert_eq!(only_bounds(&b).min, pt(0.0, 0.0));
    }

    #[test]
    fn cancel_puts_back_what_the_eraser_took() {
        let mut b = with_rect();
        b.set_tool(Tool::Eraser);
        b.press(at(100.0, 20.0));
        assert!(b.drawing().objects().is_empty());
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
        b.shapes = true;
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
    fn versions_are_kept_apart_with_their_own_undo() {
        let mut b = with_rect();
        b.add_version();
        assert_eq!((b.shown(), b.drawing().objects().len()), ((1, 2), 1));
        b.set_tool(Tool::Line);
        drag(&mut b, at(0.0, 0.0), at(300.0, 0.0));
        b.cycle_version(true);
        assert_eq!((b.shown(), b.drawing().objects().len()), ((0, 2), 1));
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
        b.mark_saved(b.document().versions);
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
        b.mark_saved(b.document().versions);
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
        assert_eq!(crate::size::of(only(&b)).unwrap(), "900 × 2100");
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
        assert_eq!(crate::size::of(&turned).unwrap(), "2100 × 900");
        let bounds = turned.bounds();
        assert!(bounds.min.dist(pt(-2100.0, 0.0)) < 1e-6, "{bounds:?}");
        b.button(Button::Drag, true, at(0.0, 1000.0));
        b.turn_held(90.0, at(0.0, 1000.0));
        b.turn_held(-90.0, at(0.0, 1000.0));
        b.button(Button::Drag, false, at(0.0, 1000.0));
        assert_eq!(*only(&b), before);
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
        b.set_tool(Tool::Rect);
        b.set_tool(Tool::Rect);
        b.swap_tool();
        assert_eq!(b.tool(), Tool::Pen);
        b.swap_tool();
        assert_eq!(b.tool(), Tool::Rect);
    }
}
