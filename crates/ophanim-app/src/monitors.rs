//! The panel of all monitors in the drawing: what each is called, its proportions, and its
//! connection to Seraphim; and showing on each what it's called, to tell which is which.

use std::collections::HashMap;

use egui::{
    Button, ComboBox, Context, FontId, Key, Painter, Rect, RichText, ScrollArea, TextEdit, Ui,
    Vec2, vec2,
};
use ophanim_core::drawing::{Object, ObjectId};
use ophanim_core::monitors::{self, LONGEST};

use crate::app::App;
use crate::dialog::{self, Buttons};
use crate::panels::{Panel, Press};
use crate::{canvas, link, theme};

/// Wide enough for a nickname beside its two buttons.
pub const WIDTH: f32 = 440.0;
/// The proportions, and the button beside them, points.
const RATIO: f32 = 72.0;
const CONNECT: f32 = 100.0;
/// The most of the window's height that the list takes.
const PART: f32 = 0.6;

/// A name on a monitor: its size, as a part of the glass's height, and at least, points.
const HIGH: f32 = 0.2;
const LEAST: f32 = 12.0;
/// egui keeps every letter of every size: no larger ones than this.
const MOST: f32 = 128.0;
/// How much of the glass's width it may take, and the room around it, as parts of its height.
const WIDE: f32 = 0.8;
const AROUND: Vec2 = vec2(0.5, 0.25);

#[derive(Debug, Default)]
pub struct Monitors {
    /// Their names show on them.
    pub identifies: bool,
    /// The nicknames that are being typed, and whose they are: a click from one field into
    /// another leaves two for a moment.
    typing: HashMap<ObjectId, String>,
}

/// What a monitor is called, or else its number among them.
fn name(app: &App, o: &Object, i: usize) -> String {
    let number = || (app.i18n).t_args("monitors-number", &[("n", (i + 1).into())]);
    o.nickname.clone().unwrap_or_else(number)
}

/// Has every monitor be called what Seraphim says. Only those that are listened for are known.
pub fn follow_names(app: &mut App) {
    if app.board.is_dragging() {
        return;
    }
    let told = |o: &Object| {
        let name = app.links.name(o)?;
        (o.nickname.as_ref() != Some(&name)).then_some((o.id, name))
    };
    let objects = app.board.drawing().objects().iter();
    let news: Vec<_> = objects.filter_map(|o| told(o)).collect();
    for (id, name) in news {
        app.board.follow_name(id, &name);
    }
}

/// Paints on each monitor what it's called, always upright and towards who looks.
pub fn identify(app: &App, ctx: &Context, painter: &Painter) {
    if !app.monitors.identifies {
        return;
    }
    let drawing = app.shown_drawing();
    for (i, o) in monitors::all(drawing).into_iter().enumerate() {
        let place = canvas::screen_place(app, ctx, o);
        let text = name(app, o, i);
        let laid = |high: f32| {
            let font = FontId::proportional(high);
            painter.layout_no_wrap(text.clone(), font, theme::CANVAS)
        };
        let high = (place.height() * HIGH).clamp(LEAST, MOST);
        let mut galley = laid(high);
        let fits = place.width() * WIDE / galley.size().x.max(1.0);
        if fits < 1.0 && high > LEAST {
            galley = laid((high * fits).max(LEAST));
        }
        let around = AROUND * galley.size().y;
        let card = Rect::from_center_size(place.center(), galley.size() + 2.0 * around);
        painter.rect_filled(card, f32::from(theme::RADIUS), theme::ACCENT);
        painter.galley(card.min + around, galley, theme::CANVAS);
    }
}

pub fn panel(app: &mut App, ui: &mut Ui) -> Buttons<Press> {
    let close = Buttons::new(app.i18n.t("close"), Press::Close);
    // A copy, as the rows change the drawing.
    let drawing = app.board.drawing().clone();
    let all = monitors::all(&drawing);
    if all.is_empty() {
        ui.colored_label(theme::TEXT2, app.i18n.t("monitors-none"));
        return close;
    }
    let most = ui.ctx().content_rect().height() * PART;
    // What plays is a copy: what's changed meanwhile would be lost with it.
    let is_still = app.playing.is_none();
    ScrollArea::vertical().max_height(most).show(ui, |ui| {
        if !is_still {
            ui.disable();
        }
        for (i, o) in all.into_iter().enumerate() {
            ui.push_id(o.id.0, |ui| row(app, ui, o, i));
        }
    });
    close.pick(
        app.i18n.t("monitors-identify"),
        Press::Identify,
        app.monitors.identifies,
    )
}

fn row(app: &mut App, ui: &mut Ui, o: &Object, i: usize) {
    let stands = app.links.stands(ui.ctx(), o);
    ui.separator();
    dialog::row(ui, |ui| {
        let gaps = 2.0 * ui.spacing().item_spacing.x;
        let wide = ui.available_width() - RATIO - CONNECT - gaps;
        let may_name = stands.as_ref().is_none_or(|s| s.may_rename);
        nickname(app, ui, o, (name(app, o, i), wide, may_name));
        ratio(app, ui, o);
        let text = if stands.is_some_and(|s| s.is_on) {
            "monitors-disconnect"
        } else {
            "link-connect"
        };
        let button = Button::new(app.i18n.t(text)).min_size(vec2(CONNECT, 0.0));
        if ui.add(button).clicked() {
            link::toggle_for(app, ui.ctx(), o.id);
        }
    });
    let t = |id| app.i18n.t(id);
    let words = match &stands {
        None => t("monitors-apart"),
        Some(s) if !s.is_shown => t(s.words),
        Some(s) => {
            let args = [("address", s.address.to_string().into())];
            let connected = app.i18n.t_args("monitors-connected", &args);
            if s.may_rename {
                connected
            } else {
                format!("{connected} {}", t("monitors-named"))
            }
        }
    };
    let is_wrong = stands.is_some_and(|s| !s.is_shown && s.words != "monitors-apart");
    let color = if is_wrong {
        theme::WARNING
    } else {
        theme::TEXT2
    };
    let button = Button::new(RichText::new(words).small().color(color));
    let find = ui.add(button.frame(false).truncate());
    if find.on_hover_text(t("monitors-find")).clicked() {
        app.board.select(o.id);
    }
}

/// The field of a nickname, `wide`, with `shown` where there's none. What's typed counts once
/// it's left, but for Esc.
fn nickname(app: &mut App, ui: &mut Ui, o: &Object, (shown, wide, may_name): (String, f32, bool)) {
    let mut text = (app.monitors.typing.get(&o.id).cloned())
        .unwrap_or_else(|| o.nickname.clone().unwrap_or_default());
    let field = TextEdit::singleline(&mut text)
        .hint_text(shown)
        .char_limit(LONGEST);
    let high = ui.spacing().interact_size.y;
    let resp = ui.add_enabled_ui(may_name, |ui| ui.add_sized(vec2(wide, high), field));
    // Also while another window has the keys, when it hasn't by `Response::has_focus`.
    if ui.memory(|m| m.has_focus(resp.inner.id)) {
        app.monitors.typing.insert(o.id, text);
    } else if let Some(text) = app.monitors.typing.remove(&o.id)
        && may_name
        && !ui.input(|i| i.key_pressed(Key::Escape))
    {
        call(app, ui.ctx(), o, &text);
    }
}

/// Gives it the nickname that was typed, in Seraphim too if it's connected.
fn call(app: &mut App, ctx: &Context, o: &Object, text: &str) {
    if text.trim() == o.nickname.as_deref().unwrap_or_default() {
        return;
    }
    if !app.links.is_on(o) {
        app.board.name_monitor(o.id, text);
    } else if let Some(name) = monitors::tidy(text) {
        // It's called that once Seraphim says so.
        app.links.rename(ctx, o, name);
    }
}

fn ratio(app: &mut App, ui: &mut Ui, o: &Object) {
    let now = monitors::ratio(&o.shape);
    let mut picked = now;
    ui.add_enabled_ui(!o.traits.locked, |ui| {
        ComboBox::from_id_salt("ratio")
            .width(RATIO)
            .selected_text(now.map_or("–".to_owned(), |r| r.to_string()))
            .show_ui(ui, |ui| {
                for ratio in monitors::ratios(&o.shape) {
                    ui.selectable_value(&mut picked, Some(*ratio), ratio.to_string());
                }
            });
    });
    if let Some(ratio) = picked.filter(|_| picked != now) {
        app.board.set_ratio(o.id, ratio);
    }
}

/// Once per frame: names never stay on the wall after the panel is gone, and one that was still
/// being typed counts, but for Esc.
pub fn follow_panel(app: &mut App, ctx: &Context) {
    if app.panel == Some(Panel::Monitors) {
        return;
    }
    let typed = std::mem::take(&mut app.monitors).typing;
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        return;
    }
    for (id, text) in typed {
        let Some(o) = app.board.drawing().get(id).cloned() else {
            continue;
        };
        if (app.links.stands(ctx, &o)).is_none_or(|s| s.may_rename) {
            call(app, ctx, &o, &text);
        }
    }
}
