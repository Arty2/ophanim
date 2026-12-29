//! Sizes written on the drawing, and how far what's selected is from its neighbors; and typing
//! over them in place.
//!
//! As in Seraphim: a size sits on its line in a cleared patch, grey until pointed at. A
//! click types a new one; Enter or a click elsewhere sets it, Esc doesn't.

use egui::{Align2, Area, Context, CursorIcon, Event, Id, Order, Painter};
use egui::{PointerButton, Pos2, Rect, Stroke, TextEdit, Vec2, vec2};
use ophanim_core::area::{self, Area as Inside};
use ophanim_core::drawing::{Object, ObjectId, Shape};
use ophanim_core::gaps::Toward;
use ophanim_core::size;

use crate::app::App;
use crate::canvas::{self, Map};
use crate::theme;

const FONT: f32 = 15.0;
/// Around the text, cleared of the line behind it.
const PAD: Vec2 = Vec2::new(4.0, 1.0);
/// How far a rectangle's size sits below it, or above its bottom edge where there's no room.
const DROP: f32 = 4.0;
/// The narrowest a field is while typed in.
const FIELD_MIN: f32 = 96.0;

/// How long the dashes to a neighbor are, and what's between them, points.
const DASH: f32 = 4.0;

/// What a number is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Of {
    Size(ObjectId),
    /// How far what's selected is from its neighbor there.
    Gap(Toward),
}

/// A number being typed.
pub struct Editing {
    of: Of,
    text: String,
    /// As it was before it's typed over.
    was: String,
    /// Whether its field has had the focus yet.
    focused: bool,
}

/// A size and where it's written.
struct Label {
    of: Of,
    /// It can't be typed over then.
    locked: bool,
    text: String,
    rect: Rect,
}

fn labels(app: &App, painter: &Painter, map: &Map) -> Vec<Label> {
    let shown = |o: &&std::sync::Arc<Object>| {
        if !app.board.drawing().is_within_reach(o.id) {
            return false;
        }
        size::is_told(&o.shape)
            && (app.board.sizes
                || matches!(o.shape, Shape::Measure { .. })
                || app.board.selection() == [o.id])
    };
    app.board
        .drawing()
        .objects()
        .iter()
        .filter(shown)
        .filter_map(|o| {
            let text = size::of(&o.shape, app.board.unit)?;
            let map = canvas::map_of(app, map, o);
            let rect = place(painter, &map, &o.shape, &text)?;
            Some(Label {
                of: Of::Size(o.id),
                locked: o.traits.locked,
                text,
                rect,
            })
        })
        .collect()
}

fn text_size(painter: &Painter, text: &str) -> Vec2 {
    let font = theme::written(FONT);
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

/// A gap as it's shown: its number, and the ends of the line to the neighbor.
fn gaps(app: &App, painter: &Painter, map: &Map) -> Vec<(Label, [Pos2; 2])> {
    let drawing = app.board.drawing();
    let Some(held) = app
        .board
        .selection()
        .first()
        .and_then(|id| drawing.get(*id))
    else {
        return Vec::new();
    };
    let map_there = canvas::map_of(app, map, held);
    let window = painter.clip_rect();
    let shown = app.board.gaps().into_iter().filter_map(|gap| {
        let other = gap.other.and_then(|id| drawing.get(id));
        let map_to = other.map_or(map_there, |o| canvas::map_of(app, map, o));
        let ends = [map_there.pos(gap.from), map_to.pos(gap.to)];
        let text = app.board.unit.text(gap.wide());
        let size = text_size(painter, &text);
        let way = ends[1] - ends[0];
        let middle = ends[0] + way / 2.0;
        // Beside the line where that's too short to have it on it.
        let is_level = way.x.abs() > way.y.abs();
        let by = match is_level {
            true if way.x.abs() < size.x + 2.0 * DASH => vec2(0.0, -size.y),
            false if way.y.abs() < size.y + 2.0 * DASH => vec2(size.x / 2.0 + DASH, 0.0),
            _ => Vec2::ZERO,
        };
        let rect = Rect::from_center_size(middle + by, size);
        let label = Label {
            of: Of::Gap(gap.toward),
            locked: !app.board.has_free_selected(),
            text,
            rect,
        };
        window.intersects(rect).then_some((label, ends))
    });
    shown.collect()
}

/// Takes clicks on the sizes while the Select tool is in hand; gives whether it has the
/// pointer, which then isn't the canvas's.
pub fn input(app: &mut App, ui: &egui::Ui, map: &Map) -> bool {
    if app.editing.is_some() {
        return true;
    }
    if !app.board.tool().selects() || app.board.is_dragging() || app.board.is_picking() {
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
    let around = gaps(app, ui.painter(), map).into_iter().map(|(l, _)| l);
    let hit = labels(app, ui.painter(), map)
        .into_iter()
        .chain(around)
        .rev()
        .find(|l| !l.locked && l.rect.contains(at));
    let Some(l) = hit else {
        return false;
    };
    app.editing = Some(Editing {
        of: l.of,
        was: l.text.clone(),
        text: l.text,
        focused: false,
    });
    true
}

pub fn show(app: &App, painter: &Painter, map: &Map, pointer: Option<Pos2>) {
    if app.board.areas {
        areas(app, painter, map);
    }
    let editable =
        app.board.tool().selects() && !app.board.is_dragging() && !app.board.is_picking();
    let around = gaps(app, painter, map);
    let line = Stroke::new(1.0, theme::ACCENT);
    for (_, ends) in &around {
        painter.extend(egui::Shape::dashed_line(ends, line, DASH, DASH));
    }
    let around = around.into_iter().map(|(l, _)| (l, theme::ACCENT));
    let sizes = labels(app, painter, map).into_iter();
    for (l, color) in sizes.map(|l| (l, theme::TEXT2)).chain(around) {
        let typed = app.editing.as_ref().is_some_and(|e| e.of == l.of);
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
            theme::written(FONT),
            if hot { theme::TEXT } else { color },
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
            painter.text(at, Align2::CENTER_CENTER, text, theme::written(FONT), color);
        }
    }
}

/// The field being typed in, over everything else.
pub fn field(app: &mut App, ctx: &Context, map: &Map, painter: &Painter) {
    let Some(e) = &app.editing else {
        return;
    };
    let at = match e.of {
        Of::Size(id) => app.board.drawing().get(id).and_then(|o| {
            // Where its label is, which the perspective moves.
            let map = canvas::map_of(app, map, o);
            place(
                painter,
                &map,
                &o.shape,
                &size::of(&o.shape, app.board.unit)?,
            )
        }),
        Of::Gap(_) => {
            let mut around = gaps(app, painter, map).into_iter();
            around.find(|(l, _)| l.of == e.of).map(|(l, _)| l.rect)
        }
    };
    let at = at.map(|at| {
        let size = vec2(at.width().max(FIELD_MIN), at.height() + 4.0);
        Rect::from_center_size(at.center(), size)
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
                .font(theme::written(FONT))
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
    let (of, text) = (e.of, std::mem::take(&mut e.text));
    // What's shown is rounded: leaving it alone mustn't round the object too.
    let is_same = text == e.was;
    app.editing = None;
    if escape || is_same {
        return;
    }
    match of {
        Of::Size(id) => app.board.resize(id, &text),
        Of::Gap(toward) => app.board.set_gap(toward, &text),
    }
}
