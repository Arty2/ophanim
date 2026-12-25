//! The lines of text around the canvas.

use egui::{Align2, Area, Context, Frame, Id};
use ophanim_core::board::GRID_MIN_PX;
use ophanim_core::units::metric;
use ophanim_core::view::grid_step;

use crate::app::{App, is_full_screen};
use crate::chrome::{self, MARGIN};
use crate::theme;

/// Under the top row.
const TOP: f32 = MARGIN + chrome::ROW + 4.0;
/// The versions' letters, large enough to read from afar.
const VERSION: f32 = 32.0;

/// The version shown, the scale and the grid, at the top left. In full screen only the
/// version, if there are several.
pub fn show(app: &App, ctx: &Context) {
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
            ui.colored_label(theme::WARNING, app.i18n.t("not-calibrated"));
            if app.pictures.is_reading() {
                ui.colored_label(theme::TEXT2, app.i18n.t("reading-pictures"));
            }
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
        .anchor(Align2::CENTER_TOP, [0.0, TOP])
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
