//! The toolbar, and the lines of text around the canvas.

use egui::{Align2, Area, Color32, Context, Frame, Id, Response, Sense, Stroke, StrokeKind, Ui};
use ophanim_core::board::{GRID_MIN_PX, Tool};
use ophanim_core::drawing::Rgb;
use ophanim_core::symbol::Symbol;
use ophanim_core::units::metric;
use ophanim_core::view::grid_step;

use crate::app::{App, Command, is_full_screen};
use crate::icons::Icon;
use crate::theme;

/// Line widths offered, millimetres: a fine line on a desk to a thick one on a big wall.
const WIDTHS: std::ops::RangeInclusive<f64> = 0.1..=500.0;
/// The color picker's side, points: large enough to aim at from afar.
const PICKER: f32 = 280.0;
/// From the window's edges, points.
const MARGIN: f32 = 12.0;
/// Below the toolbar's place at the top, points.
const BELOW_TOOLBAR: f32 = MARGIN * 2.0 + theme::BUTTON + theme::GAP * 2.0;

/// Draws the toolbar; gives what was clicked.
pub fn show(app: &mut App, ctx: &Context) -> Vec<Command> {
    let mut commands = Vec::new();
    let mut grip = None;
    let area = Area::new(Id::unique("toolbar"));
    let area = match app.toolbar_at {
        // Kept inside the window, also when that gets smaller.
        Some(at) => area.fixed_pos(at).constrain(true),
        None => area.anchor(Align2::CENTER_TOP, [0.0, MARGIN]),
    };
    let shown = area.show(ctx, |ui| {
        Frame::new()
            .fill(theme::PANEL)
            .stroke(Stroke::new(1.0, theme::LINE))
            .corner_radius(theme::RADIUS + 4)
            .inner_margin(theme::GAP)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = theme::GAP;
                ui.horizontal(|ui| {
                    grip = Some(handle(app, ui));
                    buttons(app, ui, &mut commands);
                });
            });
    });
    if let Some(grip) = grip
        && grip.dragged()
    {
        app.toolbar_at = Some(shown.response.rect.min + grip.drag_delta());
    } else if app.toolbar_at.is_some() {
        // Where it was kept inside the window, not where the pointer went.
        app.toolbar_at = Some(shown.response.rect.min);
    }
    labels(app, ctx);
    commands
}

/// The toolbar's grip: drag to move it, double-click to put it back.
fn handle(app: &mut App, ui: &mut Ui) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        [theme::ICON + 4.0, theme::BUTTON].into(),
        Sense::click_and_drag(),
    );
    let at = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(theme::ICON));
    Icon::Draggable.paint(ui, at, theme::TEXT2);
    if resp.double_clicked() {
        app.toolbar_at = None;
    }
    resp.on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text(app.i18n.t("move-toolbar"))
}

fn buttons(app: &mut App, ui: &mut Ui, commands: &mut Vec<Command>) {
    for tool in Tool::ALL {
        let (icon, text) = match tool {
            Tool::Select => (Icon::Cursor1, "tool-select"),
            Tool::Pen => (Icon::Pen, "tool-pen"),
            Tool::Line => (Icon::HorizontalLineSolid, "tool-line"),
            Tool::Rect => (Icon::SquareOutline, "tool-rect"),
            Tool::Symbol(Symbol::Person) => (Icon::Person, "tool-person"),
            Tool::Symbol(Symbol::Table) => (Icon::Table, "tool-table"),
            Tool::Eraser => (Icon::Erase, "tool-eraser"),
        };
        if button(app, ui, icon, text, app.board.tool() == tool, true).clicked() {
            commands.push(Command::Tool(tool));
        }
    }
    ui.separator();
    style(app, ui);
    ui.separator();
    let full = is_full_screen(ui.ctx());
    let selected = !app.board.selection().is_empty();
    let (undo, redo) = (app.board.can_undo(), app.board.can_redo());
    let (grid, snap) = (app.board.grid, app.board.snap);
    let full_icon = if full { Icon::Minimize } else { Icon::Maximize };
    for (icon, text, on, enabled, command) in [
        (Icon::Undo, "undo", false, undo, Command::Undo),
        (Icon::Redo, "redo", false, redo, Command::Redo),
        (Icon::Copy, "duplicate", false, selected, Command::Duplicate),
        (Icon::TrashCan, "delete", false, selected, Command::Delete),
        (Icon::Grid, "grid", grid, true, Command::Grid),
        (Icon::CenterCircle, "snap", snap, true, Command::Snap),
        (Icon::Document, "new", false, true, Command::New),
        (Icon::Folder, "open", false, true, Command::Open(None)),
        (Icon::Save, "save-key", false, true, Command::Save),
        (full_icon, "full-screen", full, true, Command::FullScreen),
    ] {
        if button(app, ui, icon, text, on, enabled).clicked() {
            commands.push(command);
        }
    }
}

/// The line's color and width, for new objects and the selection.
fn style(app: &mut App, ui: &mut Ui) {
    // A drag on the picker or the width is one step to undo, each click its own.
    if !ui.input(|i| i.pointer.any_down()) {
        app.board.end_restyle();
    }
    let now = app.board.style;
    for rgb in theme::SWATCHES {
        let (rect, resp) =
            ui.allocate_exact_size([theme::BUTTON * 0.6, theme::BUTTON].into(), Sense::click());
        let dot = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(20.0));
        let [r, g, b] = rgb;
        ui.painter()
            .rect_filled(dot, theme::RADIUS, Color32::from_rgb(r, g, b));
        if now.color == Rgb(rgb) || resp.hovered() {
            ui.painter().rect_stroke(
                dot.expand(3.0),
                theme::RADIUS + 2,
                Stroke::new(1.5, theme::ACCENT),
                StrokeKind::Middle,
            );
        }
        if resp.clicked() {
            app.board.restyle(|s| s.color = Rgb(rgb));
        }
    }
    let custom = !theme::SWATCHES.contains(&now.color.0);
    let picker = button(app, ui, Icon::ColorPalette, "color", custom, true);
    egui::Popup::menu(&picker)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().slider_width = PICKER;
            let [r, g, b] = now.color.0;
            let mut color = Color32::from_rgb(r, g, b);
            let opaque = egui::color_picker::Alpha::Opaque;
            if egui::color_picker::color_picker_color32(ui, &mut color, opaque) {
                let rgb = Rgb([color.r(), color.g(), color.b()]);
                app.board.restyle(|s| s.color = rgb);
            }
        });
    let mut width = now.width;
    let drag = egui::DragValue::new(&mut width)
        .range(WIDTHS)
        // Finer when thin, faster when thick.
        .speed((now.width * 0.02).max(0.02))
        .max_decimals(1)
        .suffix(" mm");
    let resp = ui
        .add_sized([72.0, 32.0], drag)
        .on_hover_text(app.i18n.t("width"));
    if resp.changed() {
        app.board.restyle(|s| s.width = width);
    }
}

fn button(app: &App, ui: &mut Ui, icon: Icon, text: &str, on: bool, enabled: bool) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::splat(theme::BUTTON), sense);
    if resp.hovered() && enabled {
        ui.painter().rect_filled(rect, theme::RADIUS, theme::HOVER);
    }
    if on {
        ui.painter()
            .rect_filled(rect, theme::RADIUS, theme::ACCENT.gamma_multiply(0.2));
    }
    let color = match (on, enabled) {
        (true, _) => theme::ACCENT,
        (_, true) => theme::TEXT,
        _ => theme::LINE,
    };
    let at = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(theme::ICON));
    icon.paint(ui, at, color);
    let label = app.i18n.t(text);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &label));
    resp.on_hover_text(&label)
}

/// The scale and grid, on the left under the toolbar's place.
fn labels(app: &App, ctx: &Context) {
    Area::new(Id::unique("labels"))
        .anchor(Align2::LEFT_TOP, [MARGIN, BELOW_TOOLBAR])
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_width(400.0);
            ui.colored_label(theme::WARNING, app.i18n.t("not-calibrated"));
            let zoom = format!("{:.0}", app.view.zoom() * 100.0);
            ui.colored_label(
                theme::TEXT2,
                app.i18n.t_args("zoom", &[("percent", zoom.into())]),
            );
            if app.board.grid {
                let step = metric(grid_step(app.view.px_per_mm(), GRID_MIN_PX));
                ui.colored_label(
                    theme::TEXT2,
                    app.i18n.t_args("grid-step", &[("step", step.into())]),
                );
            }
        });
}

/// What went wrong last, until it's closed. Shown even while the controls are hidden.
pub fn message(app: &mut App, ctx: &Context) {
    let Some(text) = app.message.clone() else {
        return;
    };
    Area::new(Id::unique("message"))
        .anchor(Align2::CENTER_TOP, [0.0, BELOW_TOOLBAR])
        .show(ctx, |ui| {
            Frame::window(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(text);
                    if ui.button(app.i18n.t("close")).clicked() {
                        app.message = None;
                    }
                });
            });
        });
}
