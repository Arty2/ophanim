//! Sizes written on the drawing, and typing over them in place.
//!
//! As in Seraphim: a size sits on its line in a cleared patch, grey until pointed at. A
//! click types a new one; Enter or a click elsewhere sets it, Esc doesn't.

use egui::{Align2, Area, Context, CursorIcon, Event, FontId, Id, Order, Painter};
use egui::{PointerButton, Pos2, Rect, TextEdit, Vec2, vec2};
use ophanim_core::area::{self, Area as Inside};
use ophanim_core::board::Tool;
use ophanim_core::drawing::{Object, ObjectId, Shape};
use ophanim_core::size;
use ophanim_core::units::Unit;

use crate::app::App;
use crate::canvas::Map;
use crate::theme;

const FONT: f32 = 15.0;
/// Around the text, cleared of the line behind it.
const PAD: Vec2 = Vec2::new(4.0, 1.0);
/// How far a rectangle's size sits below it, or above its bottom edge where there's no room.
const DROP: f32 = 4.0;
/// The narrowest a field is while typed in.
const FIELD_MIN: f32 = 96.0;
/// The widest line that can be typed, millimetres.
const WIDEST: f64 = 1000.0;

/// What's being typed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    Size(ObjectId),
    /// The line's width.
    Width,
}

pub struct Editing {
    what: What,
    text: String,
    /// As it was before it's typed over.
    was: String,
    /// Where, if not beside the object.
    at: Option<Rect>,
    font: f32,
    /// Whether its field has had the focus yet.
    focused: bool,
}

impl Editing {
    pub fn new(what: What, text: String, at: Option<Rect>, font: f32) -> Self {
        Self {
            what,
            was: text.clone(),
            text,
            at,
            font,
            focused: false,
        }
    }

    pub fn what(&self) -> What {
        self.what
    }

    /// Whether it's typed in the dial, not on the drawing.
    pub fn in_dial(&self) -> bool {
        self.at.is_some()
    }
}

/// A size and where it's written.
struct Label {
    id: ObjectId,
    /// It can't be typed over then.
    locked: bool,
    text: String,
    rect: Rect,
}

fn labels(app: &App, painter: &Painter, map: &Map) -> Vec<Label> {
    let shown = |o: &&std::sync::Arc<Object>| {
        // People's sizes are known; theirs shows only when asked for by selecting them.
        let known = matches!(o.shape, Shape::Symbol { .. });
        (app.board.sizes && !known)
            || matches!(o.shape, Shape::Measure { .. })
            || app.board.selection() == [o.id]
    };
    app.board
        .drawing()
        .objects()
        .iter()
        .filter(shown)
        .filter_map(|o| {
            let text = size::of(&o.shape, app.board.unit)?;
            let rect = place(painter, map, &o.shape, &text)?;
            Some(Label {
                id: o.id,
                locked: o.traits.locked,
                text,
                rect,
            })
        })
        .collect()
}

fn text_size(painter: &Painter, text: &str) -> Vec2 {
    let font = FontId::proportional(FONT);
    painter
        .layout_no_wrap(text.to_owned(), font, theme::TEXT)
        .size()
        + PAD * 2.0
}

/// In the middle of a line, under a rectangle's bottom-left corner. `None` where it
/// wouldn't fit the shape or is out of sight.
fn place(painter: &Painter, map: &Map, shape: &Shape, text: &str) -> Option<Rect> {
    let size = text_size(painter, text);
    let window = painter.clip_rect();
    let rect = if let Shape::Line { a, b } | Shape::Measure { a, b } = shape {
        let (a, b) = (map.pos(*a), map.pos(*b));
        if a.distance(b) < size.x * 1.5 {
            return None;
        }
        Rect::from_center_size(a.lerp(b, 0.5), size)
    } else {
        let corner = map.rect(shape.bounds()).left_bottom();
        let below = Rect::from_min_size(corner + vec2(0.0, DROP), size);
        if below.max.y <= window.max.y {
            below
        } else {
            below.translate(vec2(DROP, -size.y - 2.0 * DROP))
        }
    };
    window.intersects(rect).then_some(rect)
}

/// Takes clicks on the sizes while the Select tool is in hand; gives whether it has the
/// pointer, which then isn't the canvas's.
pub fn input(app: &mut App, ui: &egui::Ui, map: &Map) -> bool {
    if app.editing.is_some() {
        return true;
    }
    if app.board.tool() != Tool::Select || app.board.is_dragging() {
        return false;
    }
    let pressed = ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } => Some(*pos),
            _ => None,
        })
    });
    let Some(at) = pressed else {
        return false;
    };
    let hit = labels(app, ui.painter(), map)
        .into_iter()
        .rev()
        .find(|l| !l.locked && l.rect.contains(at));
    let Some(l) = hit else {
        return false;
    };
    app.editing = Some(Editing::new(What::Size(l.id), l.text, None, FONT));
    true
}

pub fn show(app: &App, painter: &Painter, map: &Map, pointer: Option<Pos2>) {
    if app.board.areas {
        areas(app, painter, map);
    }
    let editable = app.board.tool() == Tool::Select && !app.board.is_dragging();
    for l in labels(app, painter, map) {
        let typed = app
            .editing
            .as_ref()
            .is_some_and(|e| e.what == What::Size(l.id) && !e.in_dial());
        if typed {
            continue;
        }
        let hot = editable && !l.locked && pointer.is_some_and(|p| l.rect.contains(p));
        if hot {
            painter.ctx().set_cursor_icon(CursorIcon::Text);
        }
        painter.rect_filled(l.rect, 0.0, theme::CANVAS);
        painter.text(
            l.rect.center(),
            Align2::CENTER_CENTER,
            l.text,
            FontId::proportional(FONT),
            if hot { theme::TEXT } else { theme::TEXT2 },
        );
    }
}

/// Areas and the ways around, in the middle of what they're of.
fn areas(app: &App, painter: &Painter, map: &Map) {
    for o in app.board.drawing().objects() {
        let Some(area) = area::of(&o.shape) else {
            continue;
        };
        let unit = app.board.unit;
        let around = |mm: f64| [("around", unit.text(mm).into())];
        let (first, second) = match area {
            Inside::Of { inside, around: mm } => {
                (unit.area(inside), app.i18n.t_args("around", &around(mm)))
            }
            Inside::Crossed { around: mm } => (
                app.i18n.t("area-crossed"),
                app.i18n.t_args("around", &around(mm)),
            ),
        };
        let place = map.rect(o.shape.bounds());
        let size = text_size(painter, &first).max(text_size(painter, &second));
        // As with sizes, not where it wouldn't fit.
        if place.width() < size.x || place.height() < 3.0 * size.y {
            continue;
        }
        let half = vec2(0.0, size.y / 2.0);
        for (at, text, color) in [
            (place.center() - half, first, theme::TEXT),
            (place.center() + half, second, theme::TEXT2),
        ] {
            let back = Rect::from_center_size(at, text_size(painter, &text));
            painter.rect_filled(back, 0.0, theme::CANVAS);
            painter.text(
                at,
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(FONT),
                color,
            );
        }
    }
}

/// The field being typed in, over everything else.
pub fn field(app: &mut App, ctx: &Context, map: &Map, painter: &Painter) {
    let Some(e) = &app.editing else {
        return;
    };
    let at = e.at.or_else(|| match e.what {
        What::Size(id) => {
            let shape = &app.board.drawing().get(id)?.shape;
            let at = place(painter, map, shape, &size::of(shape, app.board.unit)?)?;
            let size = vec2(at.width().max(FIELD_MIN), at.height() + 4.0);
            Some(Rect::from_center_size(at.center(), size))
        }
        What::Width => None,
    });
    let (Some(at), Some(e)) = (at, &mut app.editing) else {
        app.editing = None;
        return;
    };
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let field = Area::new(Id::unique("size field"))
        .order(Order::Foreground)
        .fixed_pos(at.min)
        .show(ctx, |ui| {
            let edit = TextEdit::singleline(&mut e.text)
                .font(FontId::proportional(e.font))
                .align(Align2::CENTER_CENTER)
                .margin(vec2(2.0, 1.0));
            ui.add_sized(at.size(), edit)
        })
        .inner;
    if !e.focused {
        // Letting go of the click that opened it would take the focus away again.
        if ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            ctx.request_repaint();
            return;
        }
        field.request_focus();
        // All of it, so typing replaces it.
        let mut state = egui::text_edit::TextEditState::load(ctx, field.id).unwrap_or_default();
        let all = egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(e.text.chars().count()),
        );
        state.cursor.set_char_range(Some(all));
        state.store(ctx, field.id);
        e.focused = true;
        return;
    }
    if !field.lost_focus() {
        return;
    }
    let (what, text) = (e.what, std::mem::take(&mut e.text));
    // What's shown is rounded: leaving it alone mustn't round the object too.
    let is_same = text == e.was;
    app.editing = None;
    if escape || is_same {
        return;
    }
    match what {
        What::Size(id) => app.board.resize(id, &text),
        What::Width => {
            // Always in millimetres, as it's shown.
            if let Some(width) = Unit::Mm.parse(&text) {
                app.board.restyle(|s| s.width = width.min(WIDEST));
                app.board.end_restyle();
            }
        }
    }
}
