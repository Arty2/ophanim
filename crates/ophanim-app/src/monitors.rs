//! The panel of all monitors in the drawing: what each is called, its proportions, and its
//! connection to Seraphim; and showing on each what it's called, to tell which is which.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use egui::{
    Button, Color32, ComboBox, Context, FontId, Galley, Image, Key, Painter, Pos2, Rect, Response,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextStyle, Ui, Vec2, vec2,
};
use ophanim_core::drawing::{Object, ObjectId};
use ophanim_core::monitors::{self, LONGEST};

use crate::app::App;
use crate::dialog::{self, Buttons};
use crate::icons::{self, Icon};
use crate::panels::{Panel, Press};
use crate::{canvas, link, theme};

/// Wide enough for a nickname beside its two buttons.
pub const WIDTH: f32 = 440.0;
/// The proportions, and the button beside them, points.
const RATIO: f32 = 72.0;
const CONNECT: f32 = 120.0;
/// The most of the window's height that the list takes.
const PART: f32 = 0.6;

/// A name on a monitor: its size, as a part of the glass's height, and at least, points.
const HIGH: f32 = 0.2;
const LEAST: f32 = 12.0;
/// egui keeps every letter of every size: no larger ones than this.
const MOST: f32 = 128.0;
/// How much of the glass's width it may take.
const WIDE: f32 = 0.8;
/// The side of a number's square, for the height of its letters, and how much of it they fill.
const SQUARE: f32 = 1.8;
const FILLS: f32 = 0.8;
/// Between the square and the nickname, and at both sides of that, as parts of the side.
const GAP: f32 = 0.1;
const AROUND: f32 = 0.3;

#[derive(Debug, Default)]
pub struct Monitors {
    /// Their names show on them.
    pub identifies: bool,
    /// The nicknames that are being typed, and whose they are: a click from one field into
    /// another leaves two for a moment.
    typing: HashMap<ObjectId, String>,
}

/// Has every monitor be called what Seraphim says, and tells it how each stands. Only those
/// that are listened for are known.
pub fn follow(app: &mut App) {
    if app.board.is_dragging() {
        return;
    }
    let told = |o: &Object| {
        let name = app.links.name(o)?;
        (o.nickname.as_ref() != Some(&name)).then_some((o.id, name))
    };
    let objects = app.board.drawing().objects().iter();
    // In older drawings a copy shares its connection: the first one counts.
    let mut said = HashSet::new();
    for o in monitors::all(app.board.drawing()) {
        if o.traits.joined.is_some_and(|id| said.insert(id)) {
            app.links.stand(o);
        }
    }
    let news: Vec<_> = objects.filter_map(|o| told(o)).collect();
    for (id, name) in news {
        app.board.follow_name(id, &name);
    }
}

/// Paints on each monitor its number, and beside it its nickname if it has one, always upright
/// and towards who looks.
pub fn identify(app: &App, ctx: &Context, painter: &Painter) {
    if !app.monitors.identifies {
        return;
    }
    // Numbered as in the panel: what plays may have lost some, seen from the side.
    let drawing = app.shown_drawing();
    for (i, o) in monitors::all(app.board.drawing()).iter().enumerate() {
        let Some(o) = drawing.get(o.id) else {
            continue;
        };
        let place = canvas::screen_place(app, ctx, o);
        let laid = |high: f32| Label::new(painter, i, o.nickname.as_deref(), high);
        let high = (place.height() * HIGH).clamp(LEAST, MOST);
        let mut label = laid(high);
        let fits = place.width() * WIDE / label.size().x.max(1.0);
        if fits < 1.0 && high > LEAST {
            label = laid((high * fits).max(LEAST));
        }
        label.paint(painter, place.center());
    }
}

/// A number in a square, and a nickname on a card beside it.
struct Label {
    number: Arc<Galley>,
    side: f32,
    name: Option<Arc<Galley>>,
}

impl Label {
    fn new(painter: &Painter, i: usize, nickname: Option<&str>, high: f32) -> Self {
        let laid = |text: String, high: f32| {
            let font = FontId::proportional(high);
            painter.layout_no_wrap(text, font, theme::CANVAS)
        };
        let number = numeral(painter, i, high, theme::CANVAS);
        let side = high * SQUARE;
        let name = nickname.map(|name| laid(name.to_owned(), high));
        Self { number, side, name }
    }

    fn name_width(&self) -> f32 {
        let around = 2.0 * AROUND * self.side;
        (self.name.as_ref()).map_or(0.0, |name| name.size().x + around)
    }

    fn size(&self) -> Vec2 {
        let gap = if self.name.is_some() {
            GAP * self.side
        } else {
            0.0
        };
        vec2(self.side + gap + self.name_width(), self.side)
    }

    fn paint(self, painter: &Painter, middle: Pos2) {
        let all = Rect::from_center_size(middle, self.size());
        let card = |rect: Rect, text: Arc<Galley>| {
            painter.rect_filled(rect, f32::from(theme::RADIUS), theme::ACCENT);
            painter.galley(rect.center() - text.size() / 2.0, text, theme::CANVAS);
        };
        let wide = self.name_width();
        card(
            Rect::from_min_size(all.min, Vec2::splat(self.side)),
            self.number,
        );
        if let Some(name) = self.name {
            let size = vec2(wide, self.side);
            card(Rect::from_min_size(all.max - size, size), name);
        }
    }
}

/// The number of the monitor `i`, for a square that suits letters as `high`: a long one is
/// smaller.
fn numeral(painter: &Painter, i: usize, high: f32, color: Color32) -> Arc<Galley> {
    let laid = |high: f32| {
        let font = FontId::proportional(high);
        painter.layout_no_wrap(monitors::numeral(i + 1), font, color)
    };
    let number = laid(high);
    let fits = high * SQUARE * FILLS / number.size().x.max(1.0);
    if fits < 1.0 {
        laid(high * fits)
    } else {
        number
    }
}

pub fn panel(app: &mut App, ui: &mut Ui) -> Buttons<Press> {
    let mut buttons = Buttons::new(app.i18n.t("close"), Press::Close);
    // A copy, as the rows change the drawing.
    let drawing = app.board.drawing().clone();
    let all = monitors::all(&drawing);
    if all.is_empty() {
        ui.colored_label(theme::TEXT2, app.i18n.t("monitors-none"));
        return buttons;
    }
    let (are_off, are_on) = app.links.standings(all.iter().copied());
    let most = ui.ctx().content_rect().height() * PART;
    // What plays is a copy: what's changed meanwhile would be lost with it.
    let is_still = app.playing.is_none();
    ScrollArea::vertical().max_height(most).show(ui, |ui| {
        if !is_still {
            ui.disable();
        }
        // As far apart down as across.
        ui.spacing_mut().item_spacing.y = ui.spacing().item_spacing.x;
        for (i, o) in all.into_iter().enumerate() {
            ui.push_id(o.id.0, |ui| row(app, ui, o, i));
        }
    });
    let text = if are_off {
        "monitors-reconnect-all"
    } else {
        "monitors-disconnect-all"
    };
    let can = is_still && (are_off || are_on);
    buttons = buttons.then_if(app.i18n.t(text), Press::ConnectAll(are_off), can);
    buttons.pick(
        app.i18n.t("monitors-identify"),
        Press::Identify,
        app.monitors.identifies,
    )
}

fn row(app: &mut App, ui: &mut Ui, o: &Object, i: usize) {
    let stands = app.links.stands(ui.ctx(), o);
    dialog::row(ui, |ui| {
        number(ui, i);
        let gaps = 2.0 * ui.spacing().item_spacing.x;
        let wide = ui.available_width() - RATIO - CONNECT - gaps;
        let may_name = stands.as_ref().is_none_or(|s| s.may_rename);
        nickname(app, ui, o, (wide, may_name));
        ratio(app, ui, o);
        // As the Context Ring has them.
        let (icon, text) = if stands.as_ref().is_some_and(|s| s.is_on) {
            (Icon::Unlink, "monitors-disconnect")
        } else {
            (Icon::Link, "link-connect")
        };
        let mut resp = connect(ui, icon, app.i18n.t(text));
        if let Some(s) = stands.filter(|s| s.is_on) {
            resp = resp.on_hover_text(s.address.to_string());
        }
        if resp.clicked() {
            link::toggle_for(app, ui.ctx(), o.id);
        }
    });
    // The button says whether it's connected: only what keeps it from showing anything.
    if let Some(s) = stands.filter(|s| s.is_on && !s.is_shown) {
        let words = RichText::new(app.i18n.t(s.words)).small();
        ui.label(words.color(theme::WARNING));
    }
}

/// The button that connects or disconnects one, with its icon before the words.
fn connect(ui: &mut Ui, icon: Icon, text: String) -> Response {
    let side = ui.text_style_height(&TextStyle::Button);
    let px = icons::pixels(ui.ctx(), side);
    let button = match icon.texture(ui.ctx(), [px; 2]) {
        Some(tex) => {
            let image = Image::new((tex.id(), Vec2::splat(side))).tint(theme::TEXT);
            Button::image_and_text(image, text)
        }
        None => Button::new(text),
    };
    ui.add(button.min_size(vec2(CONNECT, 0.0)))
}

/// Its number in a square, as Identify shows it.
fn number(ui: &mut Ui, i: usize) {
    let side = ui.spacing().interact_size.y;
    let (square, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    let stroke = Stroke::new(1.0, theme::EDGE);
    let radius = f32::from(theme::RADIUS);
    ui.painter()
        .rect_stroke(square, radius, stroke, StrokeKind::Inside);
    let text = numeral(ui.painter(), i, side / SQUARE, theme::TEXT);
    let at = square.center() - text.size() / 2.0;
    ui.painter().galley(at, text, theme::TEXT);
}

/// The field of a nickname, `wide`. What's typed counts once it's left, but for Esc.
fn nickname(app: &mut App, ui: &mut Ui, o: &Object, (wide, may_name): (f32, bool)) {
    let mut text = (app.monitors.typing.get(&o.id).cloned())
        .unwrap_or_else(|| o.nickname.clone().unwrap_or_default());
    let field = TextEdit::singleline(&mut text)
        .hint_text(app.i18n.t("monitors-nickname"))
        .char_limit(LONGEST);
    let high = ui.spacing().interact_size.y;
    let resp = ui.add_enabled_ui(may_name, |ui| ui.add_sized(vec2(wide, high), field));
    let is_named = (app.links.stands(ui.ctx(), o)).is_some_and(|s| s.is_shown || !s.is_on);
    if is_named {
        let why = app.i18n.t("monitors-named");
        resp.inner.clone().on_disabled_hover_text(why);
    }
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
