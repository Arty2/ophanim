//! The menu of an object: its place in front of or behind the others, and copying and
//! deleting it. Holding the drag button still on the object opens it.

use egui::{Align2, Event, FontId, Id, LayerId, Order as Layer, PointerButton, Pos2, Rect, Ui};
use egui::{CursorIcon, Stroke, StrokeKind, Vec2, pos2, vec2};
use ophanim_core::board::Tool;
use ophanim_core::drawing::{Motion, Object, Order, Shape};
use ophanim_core::model::Kind;

use crate::app::{App, Command};
use crate::icons::Icon;
use crate::{puck, theme};

// Sizes in the puck's units, which grow with the window. Rows are tall enough to point at
// from afar.
const ROW: Vec2 = vec2(190.0, 40.0);
/// Between the edge and the rows, and around what a row shows.
const PAD: f32 = 6.0;
const CORNER: f32 = 8.0;
const ICON: f32 = 24.0;
const TEXT: f32 = 15.0;
/// The space that sets copying and deleting apart.
const GAP: f32 = 10.0;
/// From the pointer, so that nothing is pointed at yet.
const BESIDE: f32 = 14.0;

/// Where it's open, and with which rows beside it.
#[derive(Debug, Clone, Copy)]
pub struct Open {
    pub at: Pos2,
    more: Option<More>,
}

/// The rows that are kept apart, to keep the menu short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum More {
    Arrange,
    Picture,
}

enum Does {
    Run(Command),
    Open(More),
}

struct Row {
    icon: Icon,
    text: &'static str,
    does: Does,
    /// A gap goes before it.
    apart: bool,
}

fn row(icon: Icon, text: &'static str, command: Command) -> Row {
    Row {
        icon,
        text,
        does: Does::Run(command),
        apart: false,
    }
}

fn opens(icon: Icon, text: &'static str, more: More) -> Row {
    Row {
        icon,
        text,
        does: Does::Open(more),
        apart: false,
    }
}

fn first(row: Row) -> Row {
    Row { apart: true, ..row }
}

/// What it's among and how it looks, then what holds for it, deleting last.
fn rows(app: &App) -> Vec<Row> {
    let mut rows = vec![opens(Icon::BringToFront, "arrange", More::Arrange)];
    if app.board.has_picture_selected() {
        rows.push(opens(Icon::Image, "picture", More::Picture));
    }
    if let Some(o) = app.board.only_selected() {
        match o.shape {
            Shape::Text { .. } => {
                rows.push(row(Icon::TextCreation, "edit-text", Command::Reword(o.id)));
            }
            Shape::Rect { .. } => {
                rows.push(row(Icon::Screen, "make-screen", Command::Screen));
                rows.push(row(Icon::Link, "link", Command::Link));
            }
            Shape::Screen { .. } => {
                rows.push(row(Icon::Screen, "next-proportions", Command::Screen));
                rows.push(joins(app, o));
            }
            Shape::Model(ref model) if model.kind() == Kind::Monitor => rows.push(joins(app, o)),
            _ => {}
        }
    }
    let (icon, text) = if app.board.all_selected(|o| o.traits.locked) {
        (Icon::Unlocked, "unlock")
    } else {
        (Icon::Locked, "lock")
    };
    rows.push(first(row(icon, text, Command::Lock)));
    rows.push(row(Icon::Opacity, "fade", Command::Fade));
    let selected = app.board.selection().first();
    if let Some(o) = selected.and_then(|id| app.board.drawing().get(*id)) {
        rows.push(row(
            Icon::Activity,
            motion(o.traits.motion),
            Command::Motion,
        ));
    }
    if let Some(lift) = app.board.selected_lift() {
        rows.push(if lift < 0.5 {
            row(Icon::ArrowUp, "raise", Command::Lift)
        } else {
            row(Icon::ArrowDown, "lower", Command::Lift)
        });
    }
    if app.board.can_reroll() {
        rows.push(row(Icon::Renew, "reroll", Command::Reroll));
    }
    if app.board.can_stand_up() {
        rows.push(row(Icon::RotateClockwise, "stand-up", Command::StandUp));
    }
    if app.board.selection().len() > 1 {
        let text = if app.board.is_group_selected() {
            "ungroup"
        } else {
            "group"
        };
        rows.push(row(Icon::GroupObjects, text, Command::Group));
    }
    rows.push(first(row(Icon::Copy, "duplicate", Command::Duplicate)));
    rows.push(row(Icon::TrashCan, "delete", Command::Delete));
    rows
}

/// Joins Seraphim, or leaves it.
fn joins(app: &App, screen: &Object) -> Row {
    if app.links.has(screen) {
        row(Icon::Unlink, "unlink", Command::Link)
    } else {
        row(Icon::Link, "link", Command::Link)
    }
}

fn more_rows(app: &App, more: More) -> Vec<Row> {
    match more {
        More::Arrange => {
            let order = |icon, text, order| row(icon, text, Command::Order(order));
            let flip = |icon, text, vertical| row(icon, text, Command::Flip { vertical });
            vec![
                order(Icon::BringToFront, "bring-to-front", Order::Front),
                order(Icon::BringForward, "bring-forward", Order::Forward),
                order(Icon::SendBackward, "send-backward", Order::Backward),
                order(Icon::SendToBack, "send-to-back", Order::Back),
                first(flip(Icon::ReflectHorizontal, "flip-horizontal", false)),
                flip(Icon::ReflectVertical, "flip-vertical", true),
            ]
        }
        More::Picture => {
            let (icon, text) = if app.board.all_selected(|o| o.traits.paused) {
                (Icon::Play, "let-move")
            } else {
                (Icon::PauseFilled, "pause")
            };
            let mut rows = vec![
                row(Icon::Contrast, "invert", Command::Invert),
                row(icon, text, Command::Pause),
            ];
            if let Some(o) = app.board.only_selected() {
                let known = Command::Tool(Tool::Known(o.id));
                rows.push(row(Icon::RulerAlt, "known-length", known));
                rows.push(row(Icon::Image, "as-background", Command::AsBackground));
            }
            rows
        }
    }
}

/// What it does while the drawing plays.
fn motion(motion: Motion) -> &'static str {
    match motion {
        Motion::Fixed => "motion-fixed",
        Motion::Loose => "motion-loose",
        Motion::Hinge(_) => "motion-hinge",
        Motion::Motor(_) => "motion-motor",
        Motion::Slider => "motion-slider",
        Motion::Propeller => "motion-propeller",
        Motion::Spring => "motion-spring",
        Motion::Rope => "motion-rope",
    }
}

/// Opens it beside the pointer, for the selection.
pub fn open(app: &mut App) {
    app.menu = app.pointer.map(|at| Open { at, more: None });
}

pub fn close(app: &mut App) {
    if app.menu.take().is_some() {
        app.board.leave_selection();
    }
}

/// Rows with their places in the window.
struct Placed {
    rows: Vec<Row>,
    all: Rect,
    places: Vec<Rect>,
    scale: f32,
}

impl Placed {
    /// As large as the puck, or as fits the window. `at` gives the top left of so large a
    /// menu.
    fn new(rows: Vec<Row>, window: Rect, at: impl FnOnce(Vec2, f32) -> Pos2) -> Self {
        let gaps = rows.iter().filter(|r| r.apart).count() as f32 * GAP;
        let size = vec2(ROW.x, ROW.y * rows.len() as f32 + gaps) + Vec2::splat(2.0 * PAD);
        let scale = puck::scale(window).min(window.height() / size.y);
        let size = size * scale;
        let most = (window.max - size).max(window.min);
        let min = at(size, scale).clamp(window.min, most);
        let mut top = min + Vec2::splat(PAD * scale);
        let places = rows
            .iter()
            .map(|r| {
                if r.apart {
                    top.y += GAP * scale;
                }
                let row = Rect::from_min_size(top, ROW * scale);
                top.y += ROW.y * scale;
                row
            })
            .collect();
        Self {
            rows,
            all: Rect::from_min_size(min, size),
            places,
            scale,
        }
    }

    fn at(&self, pos: Pos2) -> Option<&Row> {
        let i = self.places.iter().position(|r| r.contains(pos))?;
        self.rows.get(i)
    }
}

/// The menu, and what's open beside it.
fn placed(app: &App, open: Open, window: Rect) -> (Placed, Option<Placed>) {
    let main = Placed::new(rows(app), window, |_, scale| {
        pos2(open.at.x + BESIDE * scale, open.at.y)
    });
    let more = open.more.and_then(|more| {
        let is_it = |r: &Row| matches!(r.does, Does::Open(m) if m == more);
        let from = main.places[main.rows.iter().position(is_it)?];
        Some(Placed::new(more_rows(app, more), window, |size, scale| {
            // At its right as Windows' are, or at its left where that has no room.
            let right = main.all.max.x;
            let x = if right + size.x > window.max.x {
                main.all.min.x - size.x
            } else {
                right
            };
            pos2(x, from.min.y - PAD * scale)
        }))
    });
    (main, more)
}

/// Does what's asked of it this frame; gives whether it has the pointer, which then isn't
/// the canvas's.
pub fn input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    let Some(open) = app.menu else {
        return false;
    };
    if app.board.selection().is_empty() {
        close(app);
        return true;
    }
    let (main, more) = placed(app, open, window);
    let over = |pos| {
        let beside = more.as_ref().filter(|m| m.all.contains(pos));
        let menu = beside.or(main.all.contains(pos).then_some(&main));
        menu.map(|m| m.at(pos))
    };
    // Pointing is enough to open what's beside it. It stays on the way there, across others.
    if let Some(Some(row)) = ui.ctx().pointer_latest_pos().and_then(over)
        && let Does::Open(more) = row.does
    {
        app.menu = Some(Open {
            more: Some(more),
            ..open
        });
    }
    for e in ui.input(|i| i.events.clone()) {
        let Event::PointerButton {
            pos,
            button,
            pressed: true,
            ..
        } = e
        else {
            continue;
        };
        let Some(row) = over(pos) else {
            close(app);
            break;
        };
        let Some(row) = row.filter(|_| button == PointerButton::Primary) else {
            continue;
        };
        match &row.does {
            Does::Open(more) => {
                app.menu = Some(Open {
                    more: Some(*more),
                    ..open
                });
            }
            Does::Run(command) if app.state(command).1 => {
                app.run(ui.ctx(), command.clone());
                // A step is often wanted several times over.
                if !matches!(
                    command,
                    Command::Order(Order::Forward | Order::Backward)
                        | Command::Motion
                        | Command::Reroll
                        | Command::StandUp
                        | Command::Screen
                ) {
                    close(app);
                    break;
                }
            }
            Does::Run(_) => {}
        }
    }
    true
}

pub fn show(app: &App, ui: &Ui, window: Rect) {
    let Some(open) = app.menu else {
        return;
    };
    ui.ctx().set_cursor_icon(CursorIcon::Default);
    if app.board.selection().is_empty() {
        return;
    }
    let (main, more) = placed(app, open, window);
    let pointer = ui.ctx().pointer_latest_pos();
    // Only the one on top is pointed at.
    let is_beside = pointer.is_some_and(|p| more.as_ref().is_some_and(|m| m.all.contains(p)));
    paint(app, ui, &main, open.more, pointer.filter(|_| !is_beside));
    if let Some(more) = &more {
        paint(app, ui, more, None, pointer);
    }
}

/// One of the two, with the row whose rows are open beside it lit.
fn paint(app: &App, ui: &Ui, placed: &Placed, more: Option<More>, pointer: Option<Pos2>) {
    let painter = ui
        .ctx()
        .layer_painter(LayerId::new(Layer::Middle, Id::unique("menu")));
    let scale = placed.scale;
    let corner = CORNER * scale;
    let around = corner + PAD * scale;
    painter.rect(
        placed.all,
        around,
        theme::PANEL,
        Stroke::new(1.0, theme::EDGE),
        StrokeKind::Inside,
    );
    for (row, place) in placed.rows.iter().zip(&placed.places) {
        let (is_on, is_open) = match &row.does {
            Does::Run(command) => (app.state(command).1, false),
            Does::Open(m) => (true, more == Some(*m)),
        };
        let is_hot = is_on && (is_open || pointer.is_some_and(|p| place.contains(p)));
        if is_hot {
            painter.rect_filled(*place, corner, theme::DIAL);
        }
        let color = match (is_hot, is_on) {
            (true, _) => theme::CANVAS,
            (_, true) => theme::DIAL,
            _ => theme::OFF,
        };
        let side = ICON * scale;
        let icon = place.left_center() + vec2(PAD * scale + side / 2.0, 0.0);
        let square = |at, side| Rect::from_center_size(at, Vec2::splat(side));
        row.icon.paint(&painter, square(icon, side), color);
        painter.text(
            icon + vec2(side / 2.0 + 2.0 * PAD * scale, 0.0),
            Align2::LEFT_CENTER,
            app.i18n.t(row.text),
            FontId::proportional(TEXT * scale),
            color,
        );
        if matches!(row.does, Does::Open(_)) {
            let at = place.right_center() - vec2(PAD * scale + side / 3.0, 0.0);
            Icon::ChevronRight.paint(&painter, square(at, side * 0.66), color);
        }
    }
}
