//! The notes on the drawing: how one looks, the list of them at the right, and writing on one
//! in full screen, where there's no list.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::{
    Align, Area, Button, Color32, Context, FontId, Frame, Id, Layout, Margin, Order, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, UiBuilder, Vec2, pos2, vec2,
};
use ophanim_core::catalog;
use ophanim_core::drawing::{Drawing, Object, ObjectId, Shape};
use ophanim_core::file::write_atomic;
use ophanim_core::geom::{Bounds, Pt};
use ophanim_core::notes::{self, Note};

use crate::app::{App, Command};
use crate::chrome::MARGIN;
use crate::icons::Icon;
use crate::panels::unit_name;
use crate::screen::is_full_screen;
use crate::{canvas, dialog, labels, theme};

/// How wide the list is, points.
const WIDE: f32 = 320.0;
const PAD: f32 = 12.0;
const TITLE: f32 = 18.0;
const TEXT: f32 = 15.0;
const PLACE: f32 = 13.0;
/// How many lines a note in the list has at least.
const LINES: usize = 3;
/// The icon that opens and closes it.
const ICON: f32 = 36.0;
/// How large what's written on the canvas is at least, points: a real note may be too small.
const WRITTEN: Vec2 = vec2(220.0, 140.0);

#[derive(Debug, Default)]
pub struct Notes {
    pub is_open: bool,
    /// The one to go on writing, once.
    wanted: Option<ObjectId>,
    /// The one that's written on the canvas.
    on_canvas: Option<ObjectId>,
    /// Whether one was being written until this frame, whose keys are its own then: Esc only
    /// ends it.
    pub is_writing: bool,
    /// The file it's being exported to.
    saving: Option<Receiver<Option<std::io::Result<()>>>>,
}

/// Has a note be written: in the list, or on the canvas where that doesn't show.
pub fn write(app: &mut App, ctx: &Context, id: ObjectId) {
    app.notes.wanted = Some(id);
    if has_list(app, ctx) {
        app.notes.is_open = true;
    } else {
        app.notes.on_canvas = Some(id);
    }
}

/// Whether there's a list to open: not in full screen, nor while it's played.
fn has_list(app: &App, ctx: &Context) -> bool {
    app.controls && app.playing.is_none() && !is_full_screen(ctx)
}

fn list_place(window: Rect) -> Rect {
    let wide = WIDE.min(window.width());
    // Under the window's buttons.
    let corner = pos2(window.right() - wide, window.top() + labels::TOP);
    Rect::from_min_max(corner, window.max)
}

fn icon_place(window: Rect) -> Rect {
    let corner = window.max - Vec2::splat(MARGIN);
    Rect::from_min_max(corner - Vec2::splat(ICON), corner)
}

/// How much of the window's right side the list covers, points.
pub fn covers(app: &App, ctx: &Context, window: Rect) -> f32 {
    if app.notes.is_open && has_list(app, ctx) {
        list_place(window).width()
    } else {
        0.0
    }
}

/// Whether the pointer is on the list or its icon, which then isn't the canvas's.
pub fn has_pointer(app: &App, ctx: &Context, window: Rect) -> bool {
    if app.notes.on_canvas.is_some() {
        // A press beside it only ends the writing.
        return true;
    }
    if !has_list(app, ctx) || app.board.is_dragging() || app.board.is_panning() {
        return false;
    }
    let is_on = |p: Pos2| {
        app.notes.is_open && list_place(window).contains(p) || icon_place(window).contains(p)
    };
    ctx.pointer_latest_pos().is_some_and(is_on)
}

pub fn show(app: &mut App, ctx: &Context, window: Rect) {
    poll(app);
    app.notes.is_writing = false;
    if has_list(app, ctx) {
        app.notes.on_canvas = None;
        if app.notes.is_open {
            list(app, ctx, window);
        }
        icon(app, ctx, window);
    } else {
        on_canvas(app, ctx, window);
    }
}

fn icon(app: &mut App, ctx: &Context, window: Rect) {
    let (icon, name) = if app.notes.is_open {
        (Icon::RightPanelClose, "notes-hide")
    } else {
        (Icon::RightPanelOpen, "notes-show")
    };
    let name = app.i18n.t(name);
    let pressed = Area::new(Id::unique("notes icon"))
        .order(Order::Foreground)
        .fixed_pos(icon_place(window).min)
        .show(ctx, |ui| {
            dialog::icon(ui, Vec2::splat(ICON), icon, theme::TEXT, &name)
        });
    if pressed.inner {
        app.run(ctx, Command::Notes);
    }
}

fn list(app: &mut App, ctx: &Context, window: Rect) {
    let place = list_place(window);
    Area::new(Id::unique("notes"))
        .order(Order::Middle)
        .fixed_pos(place.min)
        .show(ctx, |ui| {
            // What's beside its texts isn't the canvas's either.
            ui.allocate_rect(place, Sense::click_and_drag());
            ui.painter().rect_filled(place, 0.0, theme::PANEL);
            let edge = Stroke::new(1.0, theme::LINE);
            ui.painter().vline(place.left(), place.y_range(), edge);
            ui.painter().hline(place.x_range(), place.top(), edge);
            let inner = place.shrink2(vec2(PAD, 8.0));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(inner));
            rows(app, &mut ui);
        });
}

fn rows(app: &mut App, ui: &mut Ui) {
    let is_empty = notes::all(app.board.drawing()).is_empty();
    let mut exports = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(app.i18n.t("notes")).size(TITLE));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let is_free = !is_empty && app.notes.saving.is_none();
            let button = Button::new(app.i18n.t("export-to"));
            exports = ui.add_enabled(is_free, button).clicked();
        });
    });
    if exports {
        export(app, ui.ctx());
    }
    ui.add_space(8.0);
    if is_empty {
        ui.colored_label(theme::TEXT2, app.i18n.t("notes-empty"));
        return;
    }
    // A copy, as writing changes the drawing.
    let drawing = app.board.drawing().clone();
    let wanted = app.notes.wanted.take();
    ScrollArea::vertical()
        // Clear of the icon at the bottom.
        .max_height(ui.available_height() - ICON)
        .auto_shrink(false)
        .show(ui, |ui| {
            for note in notes::all(&drawing) {
                let text = field(app, ui, note, LINES, wanted == Some(note.id));
                if wanted == Some(note.id) {
                    text.scroll_to_me(None);
                }
                let place = RichText::new(place(app, &drawing, note))
                    .size(PLACE)
                    .color(theme::TEXT2);
                let button = Button::new(place).frame(false).truncate();
                let tip = app.i18n.t("notes-find");
                if ui.add(button).on_hover_text(tip).clicked() {
                    find(app, ui.ctx(), note);
                }
                ui.add_space(12.0);
            }
        });
}

/// A note's text to write, black on its yellow. All that's written in one go is one step.
fn field(app: &mut App, ui: &mut Ui, note: Note<'_>, lines: usize, wanted: bool) -> egui::Response {
    let mut text = note.text.to_owned();
    let hint = RichText::new(app.i18n.t("notes-hint")).color(theme::NOTE_HINT);
    let framed = Frame::new()
        .fill(theme::color(notes::PAPER))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            // The cursor is as dark as the text.
            ui.visuals_mut().text_cursor.stroke.color = theme::color(notes::INK);
            ui.visuals_mut().selection.bg_fill = theme::NOTE_CHOSEN;
            ui.visuals_mut().selection.stroke.color = theme::color(notes::INK);
            let edit = TextEdit::multiline(&mut text)
                .id(Id::unique(("note", note.id.0)))
                .frame(Frame::NONE)
                .font(FontId::proportional(TEXT))
                .text_color(theme::color(notes::INK))
                .hint_text(hint)
                .char_limit(notes::LONGEST)
                .desired_rows(lines)
                .desired_width(f32::INFINITY);
            ui.add(edit)
        });
    let resp = framed.inner;
    if wanted {
        resp.request_focus();
    }
    if resp.has_focus() {
        app.notes.is_writing = true;
        let edge = Stroke::new(2.0, theme::ACCENT);
        let place = framed.response.rect;
        let outside = egui::StrokeKind::Inside;
        ui.painter().rect_stroke(place, 0.0, edge, outside);
    }
    if resp.changed() {
        app.board.write_note(note.id, &text);
    }
    if resp.lost_focus() {
        app.board.end_restyle();
    }
    resp
}

/// Where a note is: what it's on, or how far across and up from the floor.
fn place(app: &App, drawing: &Drawing, note: Note<'_>) -> String {
    if let Some(o) = note.on.and_then(|on| drawing.get(on)) {
        return on(app, o);
    }
    let unit = app.board.unit;
    let length = |mm: f64| unit.text(mm) + &unit_name(unit, &app.i18n);
    let args = [
        ("across", length(note.at.x).into()),
        ("up", length(-note.at.y).into()),
    ];
    app.i18n.t_args("notes-at", &args)
}

fn on(app: &App, o: &Object) -> String {
    let args = [
        ("name", app.i18n.t(name(o)).into()),
        ("number", o.id.0.to_string().into()),
    ];
    app.i18n.t_args("notes-on", &args)
}

/// What an object is called.
fn name(o: &Object) -> &'static str {
    match &o.shape {
        Shape::Model(model) if model.text().is_some() => "tool-text-3d",
        Shape::Model(model) => catalog::name_of(model.kind()).unwrap_or("object"),
        Shape::Symbol { .. } => "tool-person",
        Shape::Line { .. } | Shape::Stroke { .. } => "tool-line",
        Shape::Rect { .. } => "tool-rect",
        Shape::Ellipse { .. } => "tool-circle",
        Shape::Polygon { points } => match points.len() {
            3 => "tool-triangle",
            6 => "tool-hexagon",
            _ => "object",
        },
        Shape::Picture { .. } => "picture",
        Shape::Text { .. } => "tool-text",
        Shape::Screen { .. } => "object-screen",
        Shape::Figure { .. } | Shape::Measure { .. } | Shape::Note { .. } => "object",
    }
}

/// Selects a note, and moves the view to it if it's out of sight or behind the list.
fn find(app: &mut App, ctx: &Context, note: Note<'_>) {
    app.board.select(note.id);
    let seen = Rect::from_min_max(
        app.window.min,
        pos2(list_place(app.window).left(), app.window.bottom()),
    );
    let at = canvas::on_window(app, ctx, Bounds::of(note.at, note.at)).center();
    // Where the list is as wide as the window there's nowhere else.
    if seen.width() > 1.0 && !seen.contains(at) {
        let by = canvas::pixel(app, ctx, seen.center()) - canvas::pixel(app, ctx, at);
        app.view.pan(by);
    }
}

/// Writes a note where it is, until something else is pressed.
fn on_canvas(app: &mut App, ctx: &Context, window: Rect) {
    let Some(id) = app.notes.on_canvas else {
        return;
    };
    let wanted = app.notes.wanted.take() == Some(id);
    let drawing = app.board.drawing().clone();
    let note = notes::all(&drawing).into_iter().find(|n| n.id == id);
    let around = drawing.get(id).map(|o| o.shape.bounds());
    let (Some(note), Some(around)) = (note, around) else {
        app.notes.on_canvas = None;
        return;
    };
    let place = canvas::on_window(app, ctx, around);
    let size = place.size().max(WRITTEN);
    let most = (window.max - size).max(window.min);
    let min = (place.center() - size / 2.0).clamp(window.min, most);
    let lines = ((size.y - 16.0) / (TEXT * 1.3)).max(1.0) as usize;
    let written = Area::new(Id::unique("written note"))
        .order(Order::Foreground)
        .fixed_pos(min)
        .show(ctx, |ui| {
            ui.set_width(size.x);
            field(app, ui, note, lines, wanted)
        });
    if written.inner.lost_focus() {
        app.notes.on_canvas = None;
    }
}

/// Asks where to, and writes all notes there as a table.
fn export(app: &mut App, ctx: &Context) {
    let t = |id| app.i18n.t(id);
    let unit = app.board.unit;
    let length = |id| {
        let name = unit_name(unit, &app.i18n);
        let name = name.trim();
        if name.is_empty() {
            t(id)
        } else {
            format!("{} ({name})", t(id))
        }
    };
    let mut rows = vec![vec![
        t("notes-number"),
        t("notes-text"),
        t("notes-object"),
        t("notes-object-number"),
        length("notes-across"),
        length("notes-up"),
    ]];
    let drawing = app.board.drawing();
    rows.extend(notes::all(drawing).into_iter().map(|note| {
        let o = note.on.and_then(|on| drawing.get(on));
        vec![
            note.id.0.to_string(),
            note.text.to_owned(),
            o.map(|o| t(name(o))).unwrap_or_default(),
            o.map(|o| o.id.0.to_string()).unwrap_or_default(),
            unit.text(note.at.x),
            unit.text(-note.at.y),
        ]
    }));
    let text = notes::csv(&rows);
    let args = [("name", app.name().into())];
    let file = app.i18n.t_args("notes-file", &args) + ".csv";
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let dialog = rfd::FileDialog::new().add_filter("CSV", &["csv"]);
        let path: Option<PathBuf> = dialog.set_file_name(file).save_file();
        // Fails only if the app is gone.
        let _ = tx.send(path.map(|path| write_atomic(&path, text.as_bytes())));
        ctx.request_repaint();
    });
    app.notes.saving = Some(rx);
}

fn poll(app: &mut App) {
    let Some(saving) = app.notes.saving.take() else {
        return;
    };
    match saving.try_recv() {
        Err(TryRecvError::Empty) => app.notes.saving = Some(saving),
        // Closed without a choice.
        Ok(None) | Err(TryRecvError::Disconnected) => {}
        Ok(Some(Ok(()))) => app.message = Some(app.i18n.t("exported")),
        Ok(Some(Err(why))) => {
            tracing::warn!("exporting the notes: {why}");
            app.message = Some(app.i18n.t("export-failed-write"));
        }
    }
}

/// Paints a note of which so much is seen, of 1: with its corners, clockwise from the top left,
/// and what's written on it where `on` says parts of its side are.
pub fn paint(
    painter: &egui::Painter,
    text: &str,
    on: impl Fn(Pt) -> Pos2,
    line: impl Fn(&str, [Pos2; 3], Color32),
    seen: f32,
) {
    let corners = Bounds::of(Pt::default(), ophanim_core::geom::pt(1.0, 1.0)).corners();
    let corners = corners.map(&on).to_vec();
    let paper = theme::color(notes::PAPER).gamma_multiply(seen);
    let ink = theme::color(notes::INK).gamma_multiply(seen);
    painter.add(egui::Shape::convex_polygon(corners, paper, Stroke::NONE));
    for (text, at) in notes::Written::of(text).places(1.0) {
        let [a, b, _, d] = at.corners();
        line(text, [on(a), on(b), on(d)], ink);
    }
}
