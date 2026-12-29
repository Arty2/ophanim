//! The one look all boxes and panels share, as Windows' own dialogs have it: a title, what
//! it's about, an × at the top right, and the buttons at the bottom right. What goes on comes
//! first there, and Cancel last, if there's something to cancel: the × does the same. One that
//! has nothing to cancel is closed by its × alone. Buttons at the bottom left don't close it. A box is moved by its title, or
//! anywhere with the middle button or both others, which are A and B on the remote.

use egui::{
    Align, Align2, Area, Color32, Context, Frame, Id, Key, Layout, Order, PointerButton, Rect,
    Response, RichText, Sense, Stroke, TextStyle, Ui, UiBuilder, Vec2, pos2, vec2,
};

use crate::icons::Icon;
use crate::theme;

/// For a question or a line of text.
pub const SMALL: f32 = 320.0;
/// For most.
pub const MEDIUM: f32 = 400.0;
/// For what's long: the report, and the settings in their columns.
pub const LARGE: f32 = 480.0;
/// For what goes from left to right: the objects.
pub const WIDE: f32 = 640.0;
/// For the controls: keys beside pictures.
pub const WIDEST: f32 = 1212.0;

const TITLE: f32 = 20.0;
/// As narrow as a button gets, so that they look alike.
const BUTTON: f32 = 80.0;
const GAP: f32 = 8.0;
/// As wide and high as the × at the top right is, points.
const CLOSE: f32 = 36.0;
/// Room for the names of choices.
const NAMES: f32 = 96.0;
/// How far a low one is from the bottom, of the window's height.
const LOW: f32 = 0.08;

/// The buttons, each with what it stands for.
pub struct Buttons<T> {
    /// The name of the ×, and its answer.
    close: (String, T),
    answer: Option<T>,
    left: Vec<Button<T>>,
    right: Vec<Button<T>>,
    /// Their row's room is kept though there are none.
    keeps_row: bool,
}

struct Button<T> {
    text: String,
    answer: T,
    is_on: bool,
    /// Enter presses it.
    is_main: bool,
    /// The one that's picked, of several.
    is_picked: bool,
}

impl<T> Buttons<T> {
    /// Only the × yet, with its name and what it stands for.
    pub fn new(close: String, answer: T) -> Self {
        Self {
            close: (close, answer),
            answer: None,
            left: Vec::new(),
            right: Vec::new(),
            keeps_row: false,
        }
    }

    /// What Enter does too, if it `is_on`.
    pub fn main(mut self, text: String, answer: T, is_on: bool) -> Self {
        self.right.push(Button {
            text,
            answer,
            is_on,
            is_main: true,
            is_picked: false,
        });
        self
    }

    /// The next one at the right.
    pub fn then(mut self, text: String, answer: T) -> Self {
        self.right.push(Button {
            text,
            answer,
            is_on: true,
            is_main: false,
            is_picked: false,
        });
        self
    }

    /// The next one at the right, which can only be pressed if it `is_on`.
    pub fn then_if(self, text: String, answer: T, is_on: bool) -> Self {
        let mut all = self.then(text, answer);
        if let Some(button) = all.right.last_mut() {
            button.is_on = is_on;
        }
        all
    }

    /// Room for the row of buttons though there are none, for a box that had some a step
    /// before: nothing in it moves.
    pub fn keep_row(mut self) -> Self {
        self.keeps_row = true;
        self
    }

    /// Something in the box itself was pressed, which is the answer.
    pub fn answered(mut self, answer: T) -> Self {
        self.answer = Some(answer);
        self
    }

    /// One of several to pick from, at the right.
    pub fn pick(mut self, text: String, answer: T, is_picked: bool) -> Self {
        self.right.push(Button {
            text,
            answer,
            is_on: true,
            is_main: false,
            is_picked,
        });
        self
    }

    /// One apart, at the left.
    pub fn apart(mut self, text: String, answer: T) -> Self {
        self.left.push(Button {
            text,
            answer,
            is_on: true,
            is_main: false,
            is_picked: false,
        });
        self
    }
}

/// Shows a dialog in the middle of the window; gives the answer of the button pressed.
pub fn show<T>(
    ctx: &Context,
    id: &str,
    title: &str,
    width: f32,
    body: impl FnOnce(&mut Ui) -> Buttons<T>,
) -> Option<T> {
    show_at(ctx, id, (Align2::CENTER_CENTER, 0.0), title, width, body)
}

/// Shows one at the bottom, where the middle is needed for something else.
pub fn show_low<T>(
    ctx: &Context,
    id: &str,
    title: &str,
    width: f32,
    body: impl FnOnce(&mut Ui) -> Buttons<T>,
) -> Option<T> {
    let up = -ctx.content_rect().height() * LOW;
    show_at(ctx, id, (Align2::CENTER_BOTTOM, up), title, width, body)
}

fn show_at<T>(
    ctx: &Context,
    id: &str,
    (align, down): (Align2, f32),
    title: &str,
    width: f32,
    body: impl FnOnce(&mut Ui) -> Buttons<T>,
) -> Option<T> {
    let id = Id::unique(id);
    let shown = Area::new(id)
        .order(Order::Foreground)
        .anchor(align, vec2(0.0, down) + moved(ctx, id))
        .show(ctx, |ui| {
            frame(ui.style())
                .show(ui, |ui| inside(ui, title, width, body))
                .inner
        });
    follow(ctx, id, &shown.response);
    shown.inner
}

/// Where a box was moved to, while it's open.
#[derive(Debug, Clone, Copy, Default)]
struct Moved {
    by: Vec2,
    /// It's held by its title.
    by_title: bool,
    /// The buttons went down on it.
    is_held: bool,
    /// The frame it was last shown in. Closed since, it opens in its usual place.
    shown: u64,
}

/// How far the box was moved. For its area, before it's shown.
pub fn moved(ctx: &Context, id: Id) -> Vec2 {
    let now = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        let its = d.get_temp_mut_or_default::<Moved>(id);
        if its.shown + 1 < now {
            *its = Moved::default();
        }
        its.shown = now;
        its.by
    })
}

/// Moves the box with the pointer that holds it. For its area, once it's shown.
pub fn follow(ctx: &Context, id: Id, area: &Response) {
    let (delta, holds, pressed) = ctx.input(|i| {
        let p = &i.pointer;
        let both = p.primary_down() && p.secondary_down();
        (p.delta(), p.middle_down() || both, p.any_pressed())
    });
    let at = ctx.pointer_latest_pos();
    let is_on = pressed && at.and_then(|at| ctx.layer_id_at(at)) == Some(area.layer_id);
    let mut its = ctx.data(|d| d.get_temp::<Moved>(id)).unwrap_or_default();
    its.is_held = holds && (its.is_held || is_on);
    if (its.is_held || its.by_title) && delta != Vec2::ZERO {
        its.by += kept_in(area.rect, delta, ctx.content_rect());
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, its));
}

/// As much of `delta` as leaves the box in the window.
fn kept_in(rect: Rect, delta: Vec2, window: Rect) -> Vec2 {
    let along = |low: f32, high: f32, by: f32, from: f32, to: f32| {
        // One that's larger than the window stays where it is.
        by.clamp((from - low).min(0.0), (to - high).max(0.0))
    };
    vec2(
        along(rect.min.x, rect.max.x, delta.x, window.min.x, window.max.x),
        along(rect.min.y, rect.max.y, delta.y, window.min.y, window.max.y),
    )
}

pub fn frame(style: &egui::Style) -> Frame {
    Frame::window(style).inner_margin(theme::PAD)
}

/// What's in a dialog's frame.
pub fn inside<T>(
    ui: &mut Ui,
    title: &str,
    width: f32,
    body: impl FnOnce(&mut Ui) -> Buttons<T>,
) -> Option<T> {
    // A line of text lets go of the focus on Enter, any other control keeps it: then Enter
    // is that one's.
    let is_free = ui.memory(|m| m.focused().is_none()) || ui.ctx().text_edit_focused();
    let enter = is_free && ui.input(|i| i.key_pressed(Key::Enter));
    ui.set_width(width.min(ui.ctx().content_rect().width() - 64.0));
    let text = egui::Label::new(RichText::new(title).size(TITLE)).selectable(false);
    let title = ui.scope(|ui| {
        // Beside the ×.
        ui.set_max_width(ui.available_width() - CLOSE);
        ui.add(text).rect
    });
    let title = title.inner;
    // Up to the frame's edges. What's added later, such as the × there, goes before it.
    let bar = Rect::from_min_max(title.min, pos2(ui.max_rect().right(), title.max.y));
    let bar = bar.expand(f32::from(theme::PAD.top));
    let bar = bar.with_max_y(title.max.y + GAP / 2.0);
    let area = ui.layer_id().id;
    let held = ui.interact(bar, area.with("title"), Sense::drag());
    let by_title = held.dragged_by(PointerButton::Primary);
    ui.data_mut(|d| d.get_temp_mut_or_default::<Moved>(area).by_title = by_title);
    ui.add_space(GAP);
    let Buttons {
        close,
        mut answer,
        left,
        right,
        keeps_row,
    } = body(ui);
    if cross(ui, title, &close.0) {
        answer = Some(close.1);
    }
    if left.is_empty() && right.is_empty() {
        if keeps_row {
            ui.add_space(2.0 * GAP);
            // As high as a button, in a row as the buttons' own.
            ui.horizontal(|ui| ui.allocate_space(vec2(0.0, button_height(ui))));
        }
        return answer;
    }
    ui.add_space(2.0 * GAP);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for button in left {
            answer = press(ui, button, enter).or(answer.take());
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for button in right.into_iter().rev() {
                answer = press(ui, button, enter).or(answer.take());
            }
        });
    });
    answer
}

/// The × at the right of the title's first line. Whether it was pressed.
fn cross(ui: &mut Ui, title: Rect, name: &str) -> bool {
    let line = title.height().min(TITLE * 1.5);
    let right = ui.max_rect().right();
    let middle = pos2(right - CLOSE / 2.0, title.top() + line / 2.0);
    let at = Rect::from_center_size(middle, Vec2::splat(CLOSE));
    let mut ui = ui.new_child(UiBuilder::new().max_rect(at));
    icon(&mut ui, at.size(), Icon::Close, theme::TEXT, name)
}

/// Two columns, as wide as each other, all across.
pub fn halves(ui: &mut Ui, add: impl FnOnce(&mut Ui, &mut Ui)) {
    ui.spacing_mut().item_spacing.x = GAP;
    ui.columns_const(|[left, right]| add(left, right));
}

/// A reading: its name, and what it says in the middle of the column.
pub fn reading(ui: &mut Ui, name: String, value: impl Into<RichText>) {
    let half = ui.available_width() / 2.0;
    let start = ui.cursor().min.x;
    ui.horizontal(|ui| {
        ui.colored_label(theme::TEXT2, name);
        ui.add_space((start + half - ui.cursor().min.x).max(0.0));
        ui.add(egui::Label::new(value.into()).truncate());
    });
}

/// A tip under what it's about, with room for `lines`, so that nothing moves when another
/// one takes its place.
pub fn tip(ui: &mut Ui, lines: u8, add: impl FnOnce(&mut Ui)) {
    ui.add_space(GAP);
    let line = ui.text_style_height(&TextStyle::Body) + ui.spacing().item_spacing.y;
    ui.vertical(|ui| {
        ui.set_min_height(line * f32::from(lines));
        add(ui);
    });
}

/// A row as high as a button from its start: text before one would stand too high otherwise.
pub fn row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let high = button_height(ui);
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = high;
        ui.horizontal(add).inner
    })
    .inner
}

fn button_height(ui: &Ui) -> f32 {
    let text = 2.0 * ui.spacing().button_padding.y + ui.text_style_height(&TextStyle::Button);
    text.max(ui.spacing().interact_size.y)
}

/// A row for a choice, with its name before it, as wide as the others' names.
pub fn choice(ui: &mut Ui, name: String, add: impl FnOnce(&mut Ui)) {
    row(ui, |ui| {
        let start = ui.cursor().min.x;
        ui.label(name);
        ui.add_space((start + NAMES - ui.cursor().min.x).max(0.0));
        add(ui);
    });
}

/// The columns what's beside the names stands in, and what's between two of them, points.
const COLUMNS: f32 = 8.0;
const GUTTER: f32 = 6.0;

/// A row for a choice whose parts stand in columns: with it comes how wide one that takes so
/// many of them is.
pub fn cells(ui: &mut Ui, name: String, add: impl FnOnce(&mut Ui, &dyn Fn(f32) -> f32)) {
    choice(ui, name, |ui| {
        ui.spacing_mut().item_spacing.x = GUTTER;
        ui.spacing_mut().button_padding.x = 4.0;
        let one = (ui.available_width() + GUTTER) / COLUMNS;
        add(ui, &|many| (many * one - GUTTER).floor());
    });
}

/// One of several to pick from, as [`pick`], so wide.
pub fn pick_in<T: PartialEq>(
    ui: &mut Ui,
    wide: f32,
    value: &mut T,
    this: T,
    text: impl Into<String>,
) -> bool {
    let high = ui.spacing().interact_size.y;
    let add = |ui: &mut Ui| pick(ui, value, this, text);
    let layout = egui::Layout::centered_and_justified(egui::Direction::LeftToRight);
    ui.allocate_ui_with_layout(vec2(wide, high), layout, add)
        .inner
}

/// One of several to pick from: the picked one is outlined, as keys on the keyboard are.
/// Whether it was clicked, also if it's the picked one.
pub fn pick<T: PartialEq>(ui: &mut Ui, value: &mut T, this: T, text: impl Into<String>) -> bool {
    let text = RichText::new(text);
    let button = if *value == this {
        egui::Button::new(text.color(theme::ACCENT)).stroke(Stroke::new(1.0, theme::ACCENT))
    } else {
        egui::Button::new(text)
    };
    let is_clicked = ui.add(button).clicked();
    if is_clicked {
        *value = this;
    }
    is_clicked
}

/// On or off. Whether it was changed.
pub fn check(ui: &mut Ui, value: &mut bool, text: String) -> bool {
    ui.scope(|ui| {
        let looks = &mut ui.visuals_mut().widgets;
        for look in [&mut looks.inactive, &mut looks.hovered, &mut looks.active] {
            look.bg_fill = theme::CANVAS;
            look.fg_stroke.color = theme::ACCENT;
        }
        ui.checkbox(value, text).changed()
    })
    .inner
}

/// An icon to click, in the accent color when it's pointed at. Whether it was clicked.
pub fn icon(ui: &mut Ui, size: Vec2, icon: Icon, color: Color32, name: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let color = if resp.hovered() { theme::ACCENT } else { color };
    let part = Vec2::splat(size.y * 0.56);
    icon.paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), part),
        color,
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    resp.on_hover_text(name).clicked()
}

fn press<T>(ui: &mut Ui, button: Button<T>, enter: bool) -> Option<T> {
    let is_lit = button.is_picked || (button.is_main && button.is_on);
    let text = RichText::new(button.text);
    let mut shown = if is_lit {
        egui::Button::new(text.color(theme::ACCENT)).stroke(Stroke::new(1.0, theme::ACCENT))
    } else {
        egui::Button::new(text)
    };
    shown = shown.min_size(vec2(BUTTON, 0.0));
    let is_clicked = ui.add_enabled(button.is_on, shown).clicked();
    (is_clicked || (enter && button.is_main && button.is_on)).then_some(button.answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_stays_in_the_window() {
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let rect = Rect::from_min_size(pos2(100.0, 100.0), vec2(400.0, 300.0));
        let by = |x, y| kept_in(rect, vec2(x, y), window);
        assert_eq!(by(50.0, -20.0), vec2(50.0, -20.0));
        assert_eq!(by(900.0, 900.0), vec2(300.0, 200.0));
        assert_eq!(by(-900.0, -900.0), vec2(-100.0, -100.0));
        let large = Rect::from_min_size(pos2(-10.0, 0.0), vec2(820.0, 300.0));
        assert_eq!(kept_in(large, vec2(5.0, 0.0), window), vec2(0.0, 0.0));
    }
}
