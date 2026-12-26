//! The lines of text around the canvas.

use egui::{Align2, Area, Context, Frame, Id};
use ophanim_core::board::GRID_MIN_PX;
use ophanim_core::view::grid_step;

use crate::app::{App, Command};
use crate::chrome::{self, MARGIN};
use crate::icons::Icon;
use crate::screen::is_full_screen;
use crate::{dialog, theme};

/// Under the top row.
pub const TOP: f32 = MARGIN + chrome::ROW + 4.0;
/// Between the lines at the top in the middle.
const BETWEEN: f32 = 4.0;
/// The versions' letters, large enough to read from afar.
const VERSION: f32 = 32.0;

/// The version shown, at the top left, and in the middle whether it's calibrated, the scale
/// and the grid. In full screen only the version, if there are several.
pub fn show(app: &mut App, ctx: &Context) {
    let is_full = is_full_screen(ctx);
    let top = if is_full { MARGIN } else { TOP };
    Area::new(Id::unique("labels"))
        .anchor(Align2::LEFT_TOP, [MARGIN, top])
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_width(400.0);
            let (shown, of) = app.board.shown();
            if of > 1 {
                ui.horizontal(|ui| {
                    for i in 0..of {
                        let name = char::from(b'A' + i as u8);
                        let color = if i == shown { theme::TEXT } else { theme::LINE };
                        ui.label(egui::RichText::new(name).size(VERSION).color(color));
                    }
                });
            }
            if is_full {
                return;
            }
            if app.pictures.is_reading() {
                ui.colored_label(theme::TEXT2, app.i18n.t("reading-pictures"));
            }
        });
    if is_full {
        return;
    }
    let mut top = TOP;
    // Under the drawing's name, to be clicked, and under that the scale.
    let mut calibrate = false;
    if !app.screen.is_calibrated() {
        let shown = Area::new(Id::unique("not calibrated"))
            .anchor(Align2::CENTER_TOP, [0.0, top])
            .show(ctx, |ui| {
                let text = egui::RichText::new(app.i18n.t("not-calibrated")).color(theme::WARNING);
                calibrate = ui.add(egui::Button::new(text)).clicked();
            });
        top = shown.response.rect.bottom() + BETWEEN;
    }
    let shown = Area::new(Id::unique("scale and grid"))
        .anchor(Align2::CENTER_TOP, [0.0, top])
        .interactable(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let scale = app.view.scale_text();
                ui.colored_label(
                    theme::TEXT2,
                    app.i18n.t_args("scale-now", &[("scale", scale.into())]),
                );
                if app.board.grid {
                    let step = app
                        .board
                        .unit
                        .text(grid_step(app.view.px_per_mm(), GRID_MIN_PX));
                    ui.colored_label(
                        theme::TEXT2,
                        app.i18n.t_args("grid-step", &[("step", step.into())]),
                    );
                }
            });
        });
    app.top = shown.response.rect.bottom() + BETWEEN;
    if calibrate {
        app.run(ctx, Command::Calibrate);
    }
}

/// What can be done while the drawing plays, and with which keys.
pub fn playing(app: &mut App, ctx: &Context) {
    let Some(playing) = &app.playing else {
        return;
    };
    let hint = if playing.has_second() {
        "play-two"
    } else if playing.has_figure() && app.board.plan {
        "play-walk-plan"
    } else if playing.has_figure() && app.remote.is_connected() {
        "play-walk-remote"
    } else if playing.has_figure() {
        "play-walk"
    } else {
        "play-watch"
    };
    let mut asked = None;
    let shown = Area::new(Id::unique("playing"))
        // Clear of the floor, where the figure walks.
        .anchor(Align2::CENTER_TOP, [0.0, app.top])
        .show(ctx, |ui| {
            Frame::window(ui.style()).show(ui, |ui| {
                dialog::row(ui, |ui| {
                    ui.colored_label(theme::TEXT2, app.i18n.t(hint));
                    if ui.button(app.i18n.t("play-keep")).clicked() {
                        asked = Some(Command::KeepPlay);
                    }
                    if ui.button(app.i18n.t("play-stop")).clicked() {
                        asked = Some(Command::Play);
                    }
                });
            });
        });
    app.top = shown.response.rect.bottom() + BETWEEN;
    if let Some(command) = asked {
        app.run(ctx, command);
    }
}

/// What went wrong last, until it's closed. Shown even while the controls are hidden.
pub fn message(app: &mut App, ctx: &Context) {
    let Some(text) = app.message.clone() else {
        return;
    };
    Area::new(Id::unique("message"))
        .anchor(Align2::CENTER_TOP, [0.0, app.top])
        .show(ctx, |ui| {
            Frame::window(ui.style()).show(ui, |ui| {
                dialog::row(ui, |ui| {
                    ui.label(text);
                    let size = egui::Vec2::splat(ui.spacing().interact_size.y);
                    let name = app.i18n.t("close");
                    if dialog::icon(ui, size, Icon::Close, theme::TEXT, &name) {
                        app.message = None;
                    }
                });
            });
        });
}
