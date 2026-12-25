//! The canvas: hands the pointer to the board, and paints the drawing.
//!
//! The view works in display pixels, egui in points; [`Map`] goes between them.

use egui::{CursorIcon, Event, PointerButton, Pos2, Rect, Sense, Shape, Stroke, Ui};
use ophanim_core::board::{Board, Button, ERASER_PX, GRID_MIN_PX, Pointer, Tool};
use ophanim_core::drawing::{self, Style};
use ophanim_core::geom::{Bounds, Pt, pt};
use ophanim_core::size;
use ophanim_core::view::{View, grid_step};

use crate::app::App;
use crate::pictures::{Pictures, Read};
use crate::{sizes, theme};

/// Zoom per point scrolled: a wheel's notch is about a tenth.
const ZOOM_PER_POINT: f32 = 0.002;
/// Lines thinner than this look broken on a projector, points.
const THINNEST: f32 = 1.0;
const HANDLE: f32 = 8.0;
/// How far a notch of the wheel turns what's held, degrees.
const TURN: f64 = 15.0;
/// Scrolling that counts as a notch, points, for touchpads.
const TURN_SCROLL: f32 = 50.0;
/// The part of the window a picture with no size of its own is placed at.
const PLACED: f64 = 0.5;
/// The least side of a numbered square, pixels.
const SQUARE_MIN_PX: f64 = 200.0;
/// Taken off a round end's radius, points: egui softens a circle's edge outwards, which
/// would make it look wider than its line.
const CAP_INSET: f32 = 0.35;

/// Between the drawing and the window.
#[derive(Clone, Copy)]
pub struct Map {
    view: View,
    /// The canvas's bottom-left corner: where the floor starts.
    corner: Pos2,
    /// Pixels per point.
    ppp: f64,
}

impl Map {
    fn new(app: &App, canvas: Rect, ppp: f32) -> Self {
        Self {
            view: app.view,
            corner: canvas.left_bottom(),
            ppp: f64::from(ppp),
        }
    }

    fn screen(&self, p: Pos2) -> Pt {
        let v = p - self.corner;
        pt(f64::from(v.x) * self.ppp, f64::from(v.y) * self.ppp)
    }

    fn world(&self, p: Pos2) -> Pt {
        self.view.to_world(self.screen(p))
    }

    pub fn pos(&self, world: Pt) -> Pos2 {
        let s = self.view.to_screen(world) * (1.0 / self.ppp);
        self.corner + egui::vec2(s.x as f32, s.y as f32)
    }

    fn length(&self, mm: f64) -> f32 {
        (mm * self.view.px_per_mm() / self.ppp) as f32
    }

    fn rect(&self, b: Bounds) -> Rect {
        Rect::from_min_max(self.pos(b.min), self.pos(b.max))
    }
}

/// Shows the canvas, and gives where things are on it. When the pointer is `taken` by the
/// puck, it does nothing here.
pub fn show(app: &mut App, ui: &mut Ui, taken: bool) -> Map {
    let rect = ui.max_rect();
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let mut map = Map::new(app, rect, ui.pixels_per_point());
    let taken = taken || sizes::input(app, ui, &map);
    let pan_key = ui.input(|i| i.key_down(egui::Key::Space));
    if !taken {
        navigate(app, ui, &resp, &mut map);
    }
    draw(app, ui, &resp, &mut map, taken || pan_key);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme::CANVAS);
    if app.board.grid {
        grid(&painter, rect, &map);
    }
    if app.board.squares {
        squares(&painter, rect, &map);
    }
    floor(&painter, rect, &map);
    for o in app.board.drawing().objects() {
        if let drawing::Shape::Picture { .. } = o.shape {
            picture(&mut app.pictures, &app.board, &painter, &map, &o.shape);
        } else {
            object(&painter, &map, &o.shape, o.style);
        }
    }
    app.pictures.tidy();
    if let Some(shape) = app.board.preview() {
        object(&painter, &map, &shape, app.board.style);
    }
    selection(app, &painter, &map);
    let thin = Stroke::new(1.0, theme::ACCENT);
    for g in app.board.guides() {
        painter.line_segment([map.pos(g.from), map.pos(g.to)], thin);
    }
    let free = resp.hover_pos().filter(|_| !taken);
    sizes::show(app, &painter, &map, free);
    if taken {
        return map;
    }
    let Some(pointer) = resp.hover_pos().or_else(|| {
        app.board
            .is_dragging()
            .then(|| ui.ctx().pointer_latest_pos())
            .flatten()
    }) else {
        return map;
    };
    size_label(app, &painter, pointer);
    let cursor = match app.board.tool() {
        _ if app.board.is_panning() => CursorIcon::Grabbing,
        _ if pan_key => CursorIcon::Grab,
        tool if tool == Tool::Eraser || app.board.is_erasing() => {
            let radius = (ERASER_PX / map.ppp) as f32;
            painter.circle_stroke(pointer, radius, Stroke::new(1.0, theme::TEXT2));
            CursorIcon::None
        }
        // Over a size it was set already.
        Tool::Select => return map,
        _ => CursorIcon::Crosshair,
    };
    ui.ctx().set_cursor_icon(cursor);
    map
}

/// The wheel zooms at the pointer; Space and the left button pans.
fn navigate(app: &mut App, ui: &Ui, resp: &egui::Response, map: &mut Map) {
    if app.board.holds_object() {
        turn(app, ui, map);
    } else if let Some(p) = resp.hover_pos() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
        let factor = f64::from((scroll * ZOOM_PER_POINT).exp() * pinch);
        if factor != 1.0 {
            app.view.zoom_at(map.screen(p), factor);
        }
    }
    let panning = resp.dragged_by(PointerButton::Primary)
        && !app.board.is_dragging()
        && ui.input(|i| i.key_down(egui::Key::Space));
    if panning {
        let d = resp.drag_delta();
        app.view
            .pan(pt(f64::from(d.x) * map.ppp, f64::from(d.y) * map.ppp));
    }
    map.view = app.view;
}

fn pointer_at(map: &Map, at: Pos2, modifiers: egui::Modifiers) -> Pointer {
    Pointer {
        at: map.world(at),
        px_per_mm: map.view.px_per_mm(),
        constrain: modifiers.shift,
        add: modifiers.command,
    }
}

/// Where the pointer is on the canvas, with no keys held.
pub fn pointer(app: &App, ctx: &egui::Context) -> Option<Pointer> {
    let map = Map::new(app, app.window, ctx.pixels_per_point());
    Some(pointer_at(&map, app.pointer?, egui::Modifiers::NONE))
}

/// The wheel turns what's held, a step a notch: up is counterclockwise.
fn turn(app: &mut App, ui: &Ui, map: &Map) {
    let steps: f32 = ui.input(|i| {
        let notches = i.events.iter().map(|e| match e {
            Event::MouseWheel { unit, delta, .. } => match unit {
                egui::MouseWheelUnit::Point => delta.y / TURN_SCROLL,
                _ => delta.y,
            },
            _ => 0.0,
        });
        notches.sum()
    });
    if let (Some(at), true) = (app.pointer, steps != 0.0) {
        let at = pointer_at(map, at, ui.input(|i| i.modifiers));
        app.board.turn_held(-TURN * f64::from(steps), at);
    }
}

/// Puts a picture that was read in the drawing, in the middle of `at`: at the size it says
/// it has, or half the window's.
pub fn place(app: &mut App, read: Read, at: Option<Pos2>, ppp: f32) {
    let map = Map::new(app, app.window, ppp);
    let at = at.unwrap_or(app.window.center());
    let window = Bounds::of(map.world(app.window.min), map.world(app.window.max));
    let fits = |size: Pt, part: f64| {
        let (w, h) = (window.width() * part, window.height() * part);
        (w / size.x.max(1e-9)).min(h / size.y.max(1e-9))
    };
    let [w, h] = read.about.size;
    let size = match read.about.real {
        Some([w, h]) if fits(pt(w, h), 1.0) >= 1.0 => pt(w, h),
        _ => pt(w, h) * fits(pt(w, h), PLACED),
    };
    // All of it in sight.
    let half = size * 0.5;
    let middle = map.world(at);
    let within = |v: f64, from: f64, to: f64| v.min(to).max(from);
    let middle = pt(
        within(middle.x, window.min.x + half.x, window.max.x - half.x),
        within(middle.y, window.min.y + half.y, window.max.y - half.y),
    );
    let at = Bounds::of(middle - half, middle + half);
    app.board.add_picture(read.data, at, read.about.inverted);
}

/// A picture, or its outline until it can be shown.
fn picture(
    pictures: &mut Pictures,
    board: &Board,
    painter: &egui::Painter,
    map: &Map,
    shape: &drawing::Shape,
) {
    let drawing::Shape::Picture {
        picture,
        mirrored,
        inverted,
        ..
    } = shape
    else {
        return;
    };
    if !painter.clip_rect().intersects(map.rect(shape.bounds())) {
        return;
    }
    let frame = shape.frame();
    let px = frame.width().max(frame.height()) * map.view.px_per_mm();
    let texture = board
        .pictures()
        .get(*picture)
        .and_then(|data| pictures.texture(painter.ctx(), (*picture, *inverted), data, px));
    let corners = frame
        .corners()
        .map(|p| map.pos(p.turned(shape.turn(), frame.center())));
    let Some(texture) = texture else {
        let thin = Stroke::new(1.0, theme::LINE);
        painter.add(Shape::closed_line(corners.to_vec(), thin));
        return;
    };
    let mut mesh = egui::Mesh::with_texture(texture.id());
    let parts = if *mirrored {
        [(1.0, 0.0), (0.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
    } else {
        [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
    };
    for (pos, (u, v)) in corners.into_iter().zip(parts) {
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv: egui::pos2(u, v),
            color: egui::Color32::WHITE,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
}

/// Every pointer event, in order: a frame can hold several, and a quick curve drawn from
/// only the last of each would have corners.
fn draw(app: &mut App, ui: &Ui, resp: &egui::Response, map: &mut Map, elsewhere: bool) {
    let events = ui.input(|i| {
        i.events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    Event::PointerMoved(_) | Event::PointerButton { .. } | Event::PointerGone
                )
            })
            .cloned()
            .collect::<Vec<_>>()
    });
    let modifiers = ui.input(|i| i.modifiers);
    let at = |map: &Map, p: Pos2| pointer_at(map, p, modifiers);
    let mut last = app.pointer;
    for e in events {
        match e {
            Event::PointerButton {
                pos,
                button,
                pressed,
                ..
            } => {
                let button = match button {
                    PointerButton::Primary => Button::Draw,
                    PointerButton::Secondary => Button::Erase,
                    PointerButton::Middle => Button::Drag,
                    _ => continue,
                };
                // Letting go counts anywhere, pressing only on the canvas.
                if !pressed || (resp.contains_pointer() && !elsewhere) {
                    app.board.button(button, pressed, at(map, pos));
                }
                last = Some(pos);
            }
            Event::PointerMoved(pos) => {
                if app.board.is_panning()
                    && let Some(last) = last
                {
                    app.view.pan(map.screen(pos) - map.screen(last));
                    map.view = app.view;
                }
                app.board.moved(at(map, pos));
                last = Some(pos);
            }
            _ => {}
        }
    }
    app.pointer = last;
}

/// The floor's line, where the view was moved so that it isn't the bottom edge.
fn floor(painter: &egui::Painter, rect: Rect, map: &Map) {
    let y = map.pos(Pt::default()).y;
    if y < rect.max.y - 1.0 {
        painter.hline(rect.x_range(), y, Stroke::new(1.0, theme::LINE));
    }
}

fn grid(painter: &egui::Painter, rect: Rect, map: &Map) {
    let step = grid_step(map.view.px_per_mm(), GRID_MIN_PX);
    let (from, to) = (map.world(rect.min), map.world(rect.max));
    let along = |a: f64, b: f64| (a / step).ceil() as i64..=(b / step).floor() as i64;
    let side = (1.0 / map.ppp) as f32;
    // One mesh: a big projection has thousands of dots.
    let mut mesh = egui::Mesh::default();
    for y in along(from.y, to.y) {
        for x in along(from.x, to.x) {
            let p = map.pos(pt(x as f64 * step, y as f64 * step));
            // Every tenth stands out.
            let r = if x % 10 == 0 && y % 10 == 0 { 1.5 } else { 1.0 };
            let dot = Rect::from_center_size(p, egui::Vec2::splat(2.0 * r * side));
            mesh.add_colored_rect(dot, theme::GRID_DOT);
        }
    }
    painter.add(mesh);
}

/// Large squares with their names, to copy a drawing by hand: letters to the right, numbers
/// up from the floor, `A1` at the bottom left.
fn squares(painter: &egui::Painter, rect: Rect, map: &Map) {
    let step = grid_step(map.view.px_per_mm(), SQUARE_MIN_PX);
    let (from, to) = (map.world(rect.min), map.world(rect.max));
    let line = Stroke::new(1.0, theme::LINE);
    for x in (from.x / step).ceil() as i64..=(to.x / step).floor() as i64 {
        painter.vline(map.pos(pt(x as f64 * step, 0.0)).x, rect.y_range(), line);
    }
    for y in (from.y / step).ceil() as i64..=(to.y / step).floor() as i64 {
        painter.hline(rect.x_range(), map.pos(pt(0.0, y as f64 * step)).y, line);
    }
    let font = egui::FontId::proportional(16.0);
    let columns = (from.x / step).floor().max(0.0) as u32..=(to.x / step).floor().max(0.0) as u32;
    let rows = (-to.y / step).floor().max(0.0) as u32..=(-from.y / step).floor().max(0.0) as u32;
    for (x, y) in columns.flat_map(|x| rows.clone().map(move |y| (x, y))) {
        // At the top, as sizes sit at the bottom of what stands on the floor.
        let corner = map.pos(pt(f64::from(x) * step, -f64::from(y + 1) * step));
        let name = format!("{}{}", column(x), y + 1);
        let at = corner + egui::vec2(6.0, 4.0);
        painter.text(at, egui::Align2::LEFT_TOP, name, font.clone(), theme::TEXT2);
    }
}

/// `A` to `Z`, then `AA`, `AB` and so on, as in a spreadsheet.
fn column(mut i: u32) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, char::from(b'A' + (i % 26) as u8));
        if i < 26 {
            return name;
        }
        i = i / 26 - 1;
    }
}

fn object(painter: &egui::Painter, map: &Map, shape: &drawing::Shape, style: Style) {
    let width = map.length(style.width).max(THINNEST);
    if !painter
        .clip_rect()
        .intersects(map.rect(shape.bounds()).expand(width))
    {
        return;
    }
    let color = theme::color(style.color);
    let stroke = Stroke::new(width, color);
    if !style.dash.is_solid() {
        // By the width as seen, or hairlines' dots would run together.
        let unit = style.width.max(f64::from(THINNEST / map.length(1.0)));
        for line in shape.lines() {
            for part in style.dash.parts(&line, unit) {
                open_line(painter, part.iter().map(|p| map.pos(*p)).collect(), stroke);
            }
        }
        return;
    }
    for line in shape.lines() {
        let mut points: Vec<Pos2> = line.iter().map(|p| map.pos(*p)).collect();
        // A stroke stays open even when its ends happen to meet.
        let closed = points.len() > 2
            && line.first() == line.last()
            && !matches!(shape, drawing::Shape::Stroke { .. });
        if closed {
            points.pop();
            painter.add(Shape::closed_line(points, stroke));
            continue;
        }
        open_line(painter, points, stroke);
    }
}

/// A line with round ends, which also make a single point a dot.
pub fn open_line(painter: &egui::Painter, points: Vec<Pos2>, stroke: Stroke) {
    for end in [points.first(), points.last()].into_iter().flatten() {
        painter.circle_filled(*end, stroke.width / 2.0 - CAP_INSET, stroke.color);
    }
    painter.add(Shape::line(points, stroke));
}

fn selection(app: &App, painter: &egui::Painter, map: &Map) {
    let thin = Stroke::new(1.0, theme::ACCENT);
    let outline = |b: Bounds| {
        painter.rect_stroke(map.rect(b), 0.0, thin, egui::StrokeKind::Middle);
    };
    if let Some(b) = app.board.marquee() {
        outline(b);
    }
    let Some(b) = app.board.selection_bounds() else {
        return;
    };
    outline(b);
    for c in b.corners() {
        let handle = Rect::from_center_size(map.pos(c), egui::Vec2::splat(HANDLE));
        painter.rect(handle, 0.0, theme::CANVAS, thin, egui::StrokeKind::Middle);
    }
}

/// The size of what's being drawn or scaled, beside the pointer.
fn size_label(app: &App, painter: &egui::Painter, pointer: Pos2) {
    if !app.board.is_dragging() {
        return;
    }
    let text = match app.board.preview() {
        Some(drawing::Shape::Line { a, b }) => {
            format!("{} @ {:.0}°", size::text(a.dist(b)), size::angle(a, b))
        }
        Some(drawing::Shape::Stroke { .. }) => return,
        Some(s) => size_of(s.bounds()),
        None if app.board.held_turn().is_some() => {
            let turn = app.board.held_turn().unwrap_or_default();
            // Counterclockwise is up, as with lines' angles.
            format!("{:+.0}°", 180.0 - (turn + 180.0).rem_euclid(360.0))
        }
        None => match app.board.selection_bounds() {
            Some(b) if app.board.marquee().is_none() => size_of(b),
            _ => return,
        },
    };
    // What's typed so far, instead of what it makes.
    let text = match app.board.typed() {
        Some(typed) if !typed.is_empty() => format!("{typed}|"),
        _ => text,
    };
    let font = egui::FontId::proportional(16.0);
    let galley = painter.layout_no_wrap(text, font, theme::TEXT);
    let at = pointer + egui::vec2(16.0, -16.0 - galley.size().y);
    let back = Rect::from_min_size(at, galley.size()).expand(4.0);
    painter.rect_filled(back, theme::RADIUS, theme::PANEL);
    painter.galley(at, galley, theme::TEXT);
}

fn size_of(b: Bounds) -> String {
    size::text_of(pt(b.width(), b.height()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_named_as_in_a_spreadsheet() {
        for (i, name) in [(0, "A"), (25, "Z"), (26, "AA"), (51, "AZ"), (52, "BA")] {
            assert_eq!(column(i), name);
        }
    }
}
