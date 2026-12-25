//! The drawing board: what each tool does as a pointer presses, moves and lets go.
//!
//! It knows nothing of mice or remotes: both only send positions, already in millimetres.

use crate::drawing::{Drawing, ObjectId, Rgb, Shape, Style};
use crate::erase::erase;
use crate::geom::{Bounds, Pt, pt, simplify};
use crate::history::History;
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
/// Directions a constrained line can take, per full turn (every 15°).
const DIRECTIONS: f64 = 24.0;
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

impl Tool {
    /// In the toolbar's order.
    pub const ALL: [Self; 7] = [
        Self::Select,
        Self::Pen,
        Self::Line,
        Self::Rect,
        Self::Symbol(Symbol::Person),
        Self::Symbol(Symbol::Desk),
        Self::Eraser,
    ];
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
    },
    Erase {
        last: Pt,
    },
    Move {
        from: Pt,
        moved: bool,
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

/// A drawing being worked on, with its tools, selection and history.
#[derive(Debug)]
pub struct Board {
    drawing: Drawing,
    saved: Drawing,
    history: History,
    selection: Vec<ObjectId>,
    tool: Tool,
    pub style: Style,
    pub grid: bool,
    pub snap: bool,
    drag: Option<(Drag, Drawing)>,
    held: Vec<Button>,
    press: Option<Press>,
    /// The last change was a restyle that may still be going on (a slider being dragged).
    restyling: bool,
    guides: Vec<Guide>,
}

impl Default for Board {
    fn default() -> Self {
        Self::new(Drawing::default())
    }
}

impl Board {
    /// A board with a drawing as it was saved.
    pub fn new(drawing: Drawing) -> Self {
        Self {
            saved: drawing.clone(),
            drawing,
            history: History::default(),
            selection: Vec::new(),
            tool: Tool::Pen,
            style: Style {
                color: Rgb::WHITE,
                width: 10.0,
            },
            grid: true,
            snap: true,
            drag: None,
            held: Vec::new(),
            press: None,
            restyling: false,
            guides: Vec::new(),
        }
    }

    /// Puts another drawing on the board; the tool and settings stay.
    pub fn replace(&mut self, drawing: Drawing) {
        *self = Self {
            tool: self.tool,
            style: self.style,
            grid: self.grid,
            snap: self.snap,
            ..Self::new(drawing)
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
        self.tool = tool;
        if tool != Tool::Select {
            self.selection.clear();
        }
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
        self.drawing != self.saved
    }

    /// Notes that `drawing` is now in its file. It may have changed again since.
    pub fn mark_saved(&mut self, drawing: Drawing) {
        self.saved = drawing;
    }

    /// The object being drawn, not yet in the drawing.
    pub fn preview(&self) -> Option<Shape> {
        match &self.drag.as_ref()?.0 {
            Drag::Stroke(points) => Some(Shape::Stroke {
                points: points.clone(),
            }),
            Drag::Shape { from, to } => Some(shape_of(self.tool, *from, *to)),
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
        self.drag = Some((Drag::Move { from, moved: false }, self.drawing.clone()));
        true
    }

    fn press(&mut self, p: Pointer) {
        self.cancel();
        let before = self.drawing.clone();
        let drag = match self.tool {
            Tool::Pen => Drag::Stroke(vec![p.at]),
            Tool::Line | Tool::Rect => {
                let from = self.snapped(p, p.at);
                Drag::Shape { from, to: from }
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
            Drag::Shape { from, to } => {
                *to = if p.constrain {
                    constrained(self.tool, *from, p.at)
                } else {
                    self.snapped(p, p.at)
                };
            }
            Drag::Place(symbol, at) => *at = self.placed(*symbol, p),
            Drag::Erase { last } => {
                erase(&mut self.drawing, *last, p.at, p.mm(ERASER_PX));
                *last = p.at;
            }
            Drag::Move { from, moved } => {
                *moved |= from.dist(p.at) > p.mm(CLICK_PX);
                if *moved {
                    self.move_selection(&before, *from, p);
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
        let Some((drag, before)) = self.drag.take() else {
            return;
        };
        match drag {
            Drag::Stroke(points) => {
                let points = simplify(&points, p.mm(SIMPLIFY_PX));
                self.drawing.add(self.style, Shape::Stroke { points });
            }
            Drag::Place(symbol, at) => {
                self.drawing.add(self.style, symbol_in(symbol, at));
            }
            Drag::Shape { from, to } if from.dist(to) > p.mm(CLICK_PX) => {
                self.drawing.add(self.style, shape_of(self.tool, from, to));
            }
            _ => {}
        }
        self.drop_borrowed();
        self.keep(before);
    }

    /// Drops what the press started, as if it never happened.
    pub fn cancel(&mut self) {
        self.guides.clear();
        if let Some((_, before)) = self.drag.take() {
            self.drawing = before;
            self.drop_borrowed();
        }
    }

    /// Only the Select tool leaves things selected after a drag.
    fn drop_borrowed(&mut self) {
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
        if p.constrain {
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

fn symbol_in(symbol: Symbol, at: Bounds) -> Shape {
    Shape::Symbol {
        symbol,
        a: at.min,
        b: at.max,
    }
}

fn shape_of(tool: Tool, a: Pt, b: Pt) -> Shape {
    match tool {
        Tool::Rect => Shape::Rect { a, b },
        _ => Shape::Line { a, b },
    }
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
        assert_eq!(style(&b).width, 10.0);
    }

    #[test]
    fn undoing_back_to_the_saved_drawing_leaves_nothing_to_save() {
        let mut b = with_rect();
        assert!(b.is_unsaved());
        b.mark_saved(b.drawing().clone());
        b.set_tool(Tool::Pen);
        drag(&mut b, at(0.0, 0.0), at(9.0, 9.0));
        assert!(b.is_unsaved());
        b.undo();
        assert!(!b.is_unsaved());
    }
}
