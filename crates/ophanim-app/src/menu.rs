//! The menu of an object: its place in front of or behind the others, scaling and turning it,
//! what it does in Play, and copying and deleting it. Holding the drag button still on the
//! object opens it. Some rows open others under themselves.
//!
//! A selected screen has an icon in its middle that connects it to Seraphim.

use egui::{Align2, Context, Event, FontId, Id, LayerId, Order as Layer, PointerButton, Pos2};
use egui::{Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use ophanim_core::board::{Tool, Way};
use ophanim_core::drawing::{Motion, Object, Order, Shape};
use ophanim_core::geom::pt;
use ophanim_core::model::Kind;
use ophanim_core::size;

use crate::app::{App, Command};
use crate::icons::Icon;
use crate::{canvas, theme};

// Sizes in the puck's units, which grow with the window. Rows are tall enough to point at
// from afar.
const HIGH: f32 = 40.0;
/// Between the edge and the rows, and around what a row shows.
const PAD: f32 = 6.0;
const CORNER: f32 = 8.0;
const ICON: f32 = 24.0;
const TEXT: f32 = 15.0;
/// What a row is now, at its end, and at least so far from its name.
const VALUE: f32 = 13.0;
const APART: f32 = 16.0;
/// The arrow of a row that opens others.
const ARROW: f32 = 16.0;
/// How far in the rows are that another one opened.
const INDENT: f32 = 14.0;
/// The dot beside what's chosen.
const DOT: f32 = 3.0;
/// The space that sets copying and deleting apart, and the line in it.
const GAP: f32 = 11.0;
/// From the pointer, so that nothing is pointed at yet.
const BESIDE: f32 = 14.0;
/// The icon on a selected screen, and how far around it a press still counts.
const LINK: f32 = 28.0;
const LINK_REACH: f32 = 22.0;

/// Where it's open, and which of its sections is.
#[derive(Debug, Clone, Copy)]
pub struct Open {
    pub at: Pos2,
    section: Option<Section>,
}

/// The rows that are kept apart, to keep the menu short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Arrange,
    Transform,
    Picture,
    Motion,
}

const SECTIONS: [Section; 4] = [
    Section::Arrange,
    Section::Transform,
    Section::Picture,
    Section::Motion,
];

enum Does {
    Run(Command),
    Open(Section),
}

struct Row {
    icon: Option<Icon>,
    text: &'static str,
    /// What it is now.
    value: Option<String>,
    does: Does,
    /// A gap goes before it.
    apart: bool,
    /// Another one opened it.
    inner: bool,
}

fn row(icon: Icon, text: &'static str, command: Command) -> Row {
    Row {
        icon: Some(icon),
        text,
        value: None,
        does: Does::Run(command),
        apart: false,
        inner: false,
    }
}

fn opens(icon: Icon, text: &'static str, section: Section) -> Row {
    Row {
        does: Does::Open(section),
        ..row(icon, text, Command::Escape)
    }
}

fn first(row: Row) -> Row {
    Row { apart: true, ..row }
}

/// What it's among and how it looks, then what holds for it, deleting last. With the rows of
/// the section that's open under its own.
fn rows(app: &App, section: Option<Section>) -> Vec<Row> {
    let mut rows = Vec::new();
    for row in outer_rows(app) {
        let open = match row.does {
            Does::Open(of) if section == Some(of) => inner_rows(app, of),
            _ => Vec::new(),
        };
        rows.push(row);
        rows.extend(open.into_iter().map(|r| Row { inner: true, ..r }));
    }
    rows
}

fn outer_rows(app: &App) -> Vec<Row> {
    let mut rows = vec![opens(Icon::BringToFront, "arrange", Section::Arrange)];
    if app.board.can_scale() {
        rows.push(opens(Icon::AreaCustom, "transform", Section::Transform));
    }
    if app.board.has_picture_selected() {
        rows.push(opens(Icon::Image, "picture", Section::Picture));
    }
    if let Some(o) = app.board.only_selected() {
        match &o.shape {
            Shape::Text { .. } => {
                rows.push(row(Icon::TextCreation, "edit-text", Command::Reword(o.id)));
            }
            Shape::Model(model) if model.text().is_some() => {
                rows.push(row(Icon::TextCreation, "edit-text", Command::Reword(o.id)));
            }
            Shape::Note { .. } => {
                rows.push(row(
                    Icon::TextCreation,
                    "edit-text",
                    Command::WriteNote(o.id),
                ));
            }
            Shape::Rect { .. } => {
                rows.push(row(Icon::Screen, "make-screen", Command::Screen));
            }
            Shape::Screen { .. } => {
                let b = o.shape.frame();
                rows.push(Row {
                    value: size::proportions(pt(b.width(), b.height())),
                    ..row(Icon::Screen, "next-proportions", Command::Screen)
                });
            }
            _ => {}
        }
    }
    let (icon, text) = if app.board.all_selected(|o| o.traits.locked) {
        (Icon::Unlocked, "unlock")
    } else {
        (Icon::Locked, "lock")
    };
    rows.push(first(row(icon, text, Command::Lock)));
    if let Some((now, _)) = app.board.motions() {
        rows.push(Row {
            value: Some(app.i18n.t(motion(now))),
            ..opens(Icon::Activity, "motion", Section::Motion)
        });
    }
    if let Some(lift) = app.board.selected_lift() {
        rows.push(if lift < 0.5 {
            row(Icon::ArrowUp, "raise", Command::Lift)
        } else {
            row(Icon::ArrowDown, "lower", Command::Lift)
        });
    }
    if let Some(open) = app.board.open_ends() {
        let value = match open {
            0 => "open-ends-none",
            1 => "open-ends-one",
            _ => "open-ends-two",
        };
        rows.push(Row {
            value: Some(app.i18n.t(value)),
            ..row(Icon::Compare, "open-ends", Command::OpenEnd)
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

fn inner_rows(app: &App, section: Section) -> Vec<Row> {
    match section {
        Section::Arrange => {
            let order = |icon, text, order| row(icon, text, Command::Order(order));
            vec![
                order(Icon::BringToFront, "bring-to-front", Order::Front),
                order(Icon::BringForward, "bring-forward", Order::Forward),
                order(Icon::SendBackward, "send-backward", Order::Backward),
                order(Icon::SendToBack, "send-to-back", Order::Back),
            ]
        }
        Section::Transform => {
            let flip = |icon, text, vertical| row(icon, text, Command::Flip { vertical });
            let handle = |icon, text, way| row(icon, text, Command::Handle(way));
            let mut rows = vec![
                flip(Icon::ReflectHorizontal, "flip-horizontal", false),
                flip(Icon::ReflectVertical, "flip-vertical", true),
                handle(Icon::Scale, "way-scale", Way::Scale),
                handle(Icon::RotateClockwise, "way-rotate", Way::Rotate),
            ];
            if app.board.can_handle(Way::Pivot) {
                rows.push(handle(Icon::Rotate, "way-pivot", Way::Pivot));
            }
            rows
        }
        Section::Picture => {
            let (icon, text) = if app.board.all_selected(|o| o.traits.paused) {
                (Icon::Play, "let-move")
            } else {
                (Icon::PauseFilled, "pause")
            };
            let mut rows = vec![
                row(Icon::CutOut, "remove-background", Command::RemoveBackground),
                row(icon, text, Command::Pause),
            ];
            if let Some(o) = app.board.only_selected() {
                let known = Command::Tool(Tool::Known(o.id));
                rows.push(row(Icon::RulerAlt, "known-length", known));
                rows.push(row(Icon::Image, "as-background", Command::AsBackground));
            }
            rows
        }
        Section::Motion => {
            let (_, all) = app.board.motions().unwrap_or_default();
            let rows = all.into_iter().map(|m| Row {
                icon: None,
                ..row(Icon::Activity, motion(m), Command::Motion(m))
            });
            rows.collect()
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
    app.menu = app.pointer.map(|at| Open { at, section: None });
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

/// How wide the menu is for all its texts to be on one line, also those of sections that are
/// closed, so that it's as wide when they open.
fn width(app: &App, ctx: &Context) -> f32 {
    let long = |text: String, size: f32| {
        let font = FontId::proportional(size);
        ctx.fonts_mut(|f| f.layout_no_wrap(text, font, theme::DIAL).size().x)
    };
    let row = |row: &Row| {
        let indent = if row.inner { INDENT } else { 0.0 };
        let value = row.value.clone().map_or(0.0, |v| APART + long(v, VALUE));
        let arrow = match row.does {
            Does::Open(_) => PAD + ARROW,
            Does::Run(_) => 0.0,
        };
        indent + PAD + ICON + 2.0 * PAD + long(app.i18n.t(row.text), TEXT) + value + arrow + PAD
    };
    let all = SECTIONS.iter().flat_map(|s| rows(app, Some(*s)));
    all.map(|r| row(&r)).fold(0.0, f32::max).ceil()
}

/// The menu, as large as the puck, or as fits the window.
fn placed(app: &App, ctx: &Context, open: Open, window: Rect) -> Placed {
    let rows = rows(app, open.section);
    let row = vec2(width(app, ctx), HIGH);
    let gaps = rows.iter().filter(|r| r.apart).count() as f32 * GAP;
    let size = vec2(row.x, row.y * rows.len() as f32 + gaps) + Vec2::splat(2.0 * PAD);
    let scale = app.puck.unit(window).min(window.height() / size.y);
    let size = size * scale;
    let most = (window.max - size).max(window.min);
    let min = pos2(open.at.x + BESIDE * scale, open.at.y).clamp(window.min, most);
    let mut top = min + Vec2::splat(PAD * scale);
    let places = rows
        .iter()
        .map(|r| {
            if r.apart {
                top.y += GAP * scale;
            }
            let place = Rect::from_min_size(top, row * scale);
            top.y += row.y * scale;
            place
        })
        .collect();
    Placed {
        rows,
        all: Rect::from_min_size(min, size),
        places,
        scale,
    }
}

/// Does what's asked of it this frame; gives whether it has the pointer, which then isn't
/// the canvas's.
pub fn input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    if link_input(app, ui, window) {
        return true;
    }
    let Some(open) = app.menu else {
        return false;
    };
    if app.board.selection().is_empty() {
        close(app);
        return true;
    }
    let menu = placed(app, ui.ctx(), open, window);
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
        if !menu.all.contains(pos) {
            close(app);
            break;
        }
        let on = menu.places.iter().position(|r| r.contains(pos));
        let row = on.and_then(|i| menu.rows.get(i));
        let Some(row) = row.filter(|_| button == PointerButton::Primary) else {
            continue;
        };
        match &row.does {
            Does::Open(section) => {
                app.menu = Some(Open {
                    section: Some(*section).filter(|s| open.section != Some(*s)),
                    ..open
                });
                // The rows are elsewhere now.
                break;
            }
            Does::Run(command) if app.state(command).1 => {
                app.run(ui.ctx(), command.clone());
                // A step is often wanted several times over.
                if !matches!(
                    command,
                    Command::Order(Order::Forward | Order::Backward)
                        | Command::Motion(_)
                        | Command::Reroll
                        | Command::OpenEnd
                        | Command::StandUp
                        | Command::Screen
                ) {
                    close(app);
                }
                break;
            }
            Does::Run(_) => {}
        }
    }
    true
}

pub fn show(app: &App, ui: &Ui, window: Rect) {
    link_icon(app, ui, window);
    let Some(open) = app.menu else {
        return;
    };
    ui.ctx().set_cursor_icon(CursorIcon::Default);
    if app.board.selection().is_empty() {
        return;
    }
    let menu = placed(app, ui.ctx(), open, window);
    let pointer = ui.ctx().pointer_latest_pos();
    let painter = ui
        .ctx()
        .layer_painter(LayerId::new(Layer::Middle, Id::unique("menu")));
    let scale = menu.scale;
    let corner = CORNER * scale;
    painter.rect(
        menu.all,
        corner + PAD * scale,
        theme::PANEL,
        Stroke::new(1.0, theme::EDGE),
        StrokeKind::Inside,
    );
    for (row, place) in menu.rows.iter().zip(&menu.places) {
        if row.apart {
            let y = place.top() - GAP * scale / 2.0;
            let ends = place.shrink(PAD * scale).x_range();
            painter.hline(ends, y, Stroke::new(1.0, theme::LINE));
        }
        let (is_on, is_able) = match &row.does {
            Does::Run(command) => app.state(command),
            Does::Open(_) => (false, true),
        };
        let is_hot = is_able && pointer.is_some_and(|p| place.contains(p));
        if is_hot {
            painter.rect_filled(*place, corner, theme::DIAL);
        }
        let color = match (is_hot, is_able) {
            (true, _) => theme::CANVAS,
            (_, false) => theme::OFF,
            _ if row.inner && !is_on => theme::TEXT2,
            _ => theme::DIAL,
        };
        let indent = if row.inner { INDENT * scale } else { 0.0 };
        let side = ICON * scale;
        let icon = place.left_center() + vec2(indent + PAD * scale + side / 2.0, 0.0);
        let square = |at, side| Rect::from_center_size(at, Vec2::splat(side));
        if let Some(face) = row.icon {
            face.paint(&painter, square(icon, side), color);
        } else if is_on {
            painter.circle_filled(icon, DOT * scale, color);
        }
        painter.text(
            icon + vec2(side / 2.0 + 2.0 * PAD * scale, 0.0),
            Align2::LEFT_CENTER,
            app.i18n.t(row.text),
            FontId::proportional(TEXT * scale),
            color,
        );
        let mut end = place.right_center() - vec2(PAD * scale, 0.0);
        if let Does::Open(section) = row.does {
            let side = ARROW * scale;
            let face = if open.section == Some(section) {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            };
            face.paint(&painter, square(end - vec2(side / 2.0, 0.0), side), color);
            end.x -= side + PAD * scale;
        }
        if let Some(value) = &row.value {
            let color = if is_hot { color } else { theme::TEXT2 };
            let font = FontId::proportional(VALUE * scale);
            painter.text(end, Align2::RIGHT_CENTER, value, font, color);
        }
    }
}

/// Whether it can show what Seraphim does.
fn is_screen(o: &Object) -> bool {
    match &o.shape {
        Shape::Screen { .. } => true,
        Shape::Model(model) => model.kind() == Kind::Monitor,
        _ => false,
    }
}

/// Where the icon is that connects the selected screen, and which that is.
fn link_place<'a>(app: &'a App, ctx: &Context) -> Option<(&'a Object, Pos2)> {
    let is_free = app.board.handling().is_none()
        && !app.board.is_dragging()
        && !app.panning
        && !app.puck.is_open();
    let o = app
        .board
        .only_selected()
        .filter(|o| is_free && is_screen(o))?;
    let b = canvas::on_window(app, ctx, o.shape.bounds());
    Some((o, b.center()))
}

/// Connects the selected screen, or disconnects it, when its icon is clicked.
fn link_input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    let ctx = ui.ctx();
    let Some((_, at)) = link_place(app, ctx) else {
        return false;
    };
    let is_covered = app.menu.is_some_and(|open| {
        let menu = placed(app, ctx, open, window);
        menu.all.contains(at)
    });
    let reach = LINK_REACH * app.puck.unit(window);
    let is_pressed = ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(e, Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } if pos.distance(at) <= reach)
        })
    });
    if !is_pressed || is_covered {
        return false;
    }
    app.run(ctx, Command::Link);
    close(app);
    true
}

fn link_icon(app: &App, ui: &Ui, window: Rect) {
    let ctx = ui.ctx();
    let Some((o, at)) = link_place(app, ctx) else {
        return;
    };
    let (icon, tip) = if app.links.has(o) {
        (Icon::Unlink, "unlink")
    } else {
        (Icon::Link, "link")
    };
    let scale = app.puck.unit(window);
    let around = |side: f32| Rect::from_center_size(at, Vec2::splat(side * scale));
    let id = Id::unique("link icon");
    let resp = ui.interact(around(2.0 * LINK_REACH), id, Sense::hover());
    let mut color: Color32 = theme::TEXT;
    if resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
        color = theme::ACCENT;
        resp.on_hover_text(app.i18n.t(tip));
    }
    icon.paint(ui.painter(), around(LINK), color);
}
