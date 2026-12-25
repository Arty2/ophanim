//! The menu of an object: its place in front of or behind the others, and copying and
//! deleting it. Holding the drag button still on the object opens it.

use egui::{Align2, Event, FontId, Id, LayerId, Order as Layer, PointerButton, Pos2, Rect, Ui};
use egui::{CursorIcon, Vec2, pos2, vec2};
use ophanim_core::board::Tool;
use ophanim_core::drawing::{Motion, Order, Shape};

use crate::app::{App, Command};
use crate::icons::Icon;
use crate::{puck, theme};

// Sizes in the puck's units, which grow with the window. Rows are tall enough to point at
// from afar.
const ROW: Vec2 = vec2(210.0, 40.0);
/// Between the edge and the rows, and around what a row shows.
const PAD: f32 = 6.0;
const CORNER: f32 = 8.0;
const ICON: f32 = 24.0;
const TEXT: f32 = 15.0;
/// The space that sets copying and deleting apart.
const GAP: f32 = 10.0;
/// From the pointer, so that nothing is pointed at yet.
const BESIDE: f32 = 14.0;

struct Row {
    icon: Icon,
    text: &'static str,
    command: Command,
    /// A gap goes before it.
    apart: bool,
}

/// Front to back, how it looks, then the rest, deleting last.
fn rows(app: &App) -> Vec<Row> {
    let row = |icon, text, command| Row {
        icon,
        text,
        command,
        apart: false,
    };
    let order = |icon, text, order| row(icon, text, Command::Order(order));
    let first = |row| Row { apart: true, ..row };
    let flip = |icon, text, vertical| row(icon, text, Command::Flip { vertical });
    let mut rows = vec![
        order(Icon::BringToFront, "bring-to-front", Order::Front),
        order(Icon::BringForward, "bring-forward", Order::Forward),
        order(Icon::SendBackward, "send-backward", Order::Backward),
        order(Icon::SendToBack, "send-to-back", Order::Back),
        first(flip(Icon::ReflectHorizontal, "flip-horizontal", false)),
        flip(Icon::ReflectVertical, "flip-vertical", true),
    ];
    let only = app.board.only_selected();
    if app.board.has_picture_selected() {
        rows.push(row(Icon::Contrast, "invert", Command::Invert));
        let (icon, text) = if app.board.all_selected(|o| o.traits.paused) {
            (Icon::Play, "let-move")
        } else {
            (Icon::PauseFilled, "pause")
        };
        rows.push(row(icon, text, Command::Pause));
    }
    if let Some(o) = only {
        match o.shape {
            Shape::Picture { .. } => {
                let known = Command::Tool(Tool::Known(o.id));
                rows.push(row(Icon::RulerAlt, "known-length", known));
                rows.push(row(Icon::Image, "as-background", Command::AsBackground));
            }
            Shape::Text { .. } => {
                rows.push(row(Icon::TextCreation, "edit-text", Command::Reword(o.id)));
            }
            Shape::Rect { .. } => rows.push(row(Icon::Screen, "make-screen", Command::Screen)),
            Shape::Screen { .. } => {
                rows.push(row(Icon::Screen, "next-proportions", Command::Screen));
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
    rows.push(row(Icon::Opacity, "fade", Command::Fade));
    if let Some(id) = app.board.drawing().get(app.board.selection()[0]) {
        rows.push(row(
            Icon::Activity,
            motion(id.traits.motion),
            Command::Motion,
        ));
    }
    rows.push(row(Icon::Catalog, "keep-object", Command::KeepObject));
    rows.push(first(row(Icon::Copy, "duplicate", Command::Duplicate)));
    rows.push(row(Icon::TrashCan, "delete", Command::Delete));
    rows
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
    app.menu = app.pointer;
}

pub fn close(app: &mut App) {
    if app.menu.take().is_some() {
        app.board.leave_selection();
    }
}

/// As large as the puck, or as fits the window.
fn scale(rows: &[Row], window: Rect) -> f32 {
    let gaps = rows.iter().filter(|r| r.apart).count() as f32 * GAP;
    let high = ROW.y * rows.len() as f32 + gaps + 2.0 * PAD;
    puck::scale(window).min(window.height() / high)
}

/// All of it, and each row, inside the window.
fn places(rows: &[Row], at: Pos2, window: Rect) -> (Rect, Vec<Rect>) {
    let scale = scale(rows, window);
    let gaps = rows.iter().filter(|r| r.apart).count() as f32 * GAP;
    let size = vec2(ROW.x, ROW.y * rows.len() as f32 + gaps) + Vec2::splat(2.0 * PAD);
    let size = size * scale;
    let most = (window.max - size).max(window.min);
    let min = pos2(at.x + BESIDE * scale, at.y).clamp(window.min, most);
    let mut top = min + Vec2::splat(PAD * scale);
    let each = rows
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
    (Rect::from_min_size(min, size), each)
}

/// Does what's asked of it this frame; gives whether it has the pointer, which then isn't
/// the canvas's.
pub fn input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    let Some(at) = app.menu else {
        return false;
    };
    if app.board.selection().is_empty() {
        close(app);
        return true;
    }
    let rows = rows(app);
    let (all, places) = places(&rows, at, window);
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
        let row = places.iter().position(|r| r.contains(pos));
        match row {
            Some(i) if button == PointerButton::Primary => {
                let row = &rows[i];
                if !app.state(&row.command).1 {
                    continue;
                }
                app.run(ui.ctx(), row.command.clone());
                // A step is often wanted several times over.
                if !matches!(
                    row.command,
                    Command::Order(Order::Forward | Order::Backward)
                        | Command::Motion
                        | Command::Screen
                ) {
                    close(app);
                    break;
                }
            }
            _ if all.contains(pos) => {}
            _ => {
                close(app);
                break;
            }
        }
    }
    true
}

pub fn show(app: &App, ui: &Ui, window: Rect) {
    let Some(at) = app.menu else {
        return;
    };
    let painter = ui
        .ctx()
        .layer_painter(LayerId::new(Layer::Middle, Id::unique("menu")));
    let pointer = ui.ctx().pointer_latest_pos();
    ui.ctx().set_cursor_icon(CursorIcon::Default);
    if app.board.selection().is_empty() {
        return;
    }
    let rows = rows(app);
    let scale = scale(&rows, window);
    let (all, places) = places(&rows, at, window);
    let corner = CORNER * scale;
    painter.rect_filled(all, corner + PAD * scale, theme::VEIL);
    for (row, place) in rows.iter().zip(places) {
        let enabled = app.state(&row.command).1;
        let is_hot = enabled && pointer.is_some_and(|p| place.contains(p));
        if is_hot {
            painter.rect_filled(place, corner, theme::DIAL);
        }
        let color = match (is_hot, enabled) {
            (true, _) => theme::CANVAS,
            (_, true) => theme::DIAL,
            _ => theme::OFF,
        };
        let side = ICON * scale;
        let icon = place.left_center() + vec2(PAD * scale + side / 2.0, 0.0);
        row.icon.paint(
            &painter,
            Rect::from_center_size(icon, Vec2::splat(side)),
            color,
        );
        painter.text(
            icon + vec2(side / 2.0 + 2.0 * PAD * scale, 0.0),
            Align2::LEFT_CENTER,
            app.i18n.t(row.text),
            FontId::proportional(TEXT * scale),
            color,
        );
    }
}
