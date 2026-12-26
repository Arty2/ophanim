//! Calibrating where the remote points: four targets to aim at, and a fifth that shows how
//! far off it is.

use egui::{Context, Pos2, Rect, Stroke, Ui, vec2};
use ophanim_core::aim::{Aim, CHECK, TARGETS, on_canvas};
use ophanim_core::geom::Pt;

use crate::app::App;
use crate::dialog::{self, Buttons};
use crate::screen::{fill, unfill};
use crate::{remote, theme};

const TARGET: f32 = 28.0;
/// The hand shook too much to tell where it aimed: the spread of about a second, in the
/// camera's steps.
const SHAKY: f64 = 12.0;

/// As much of the window's height as the camera's picture may take: the box stays clear of
/// the target in the middle.
const CAMERA_PART: f32 = 0.16;

/// How far it got.
#[derive(Debug)]
pub struct Aiming {
    seen: Vec<Pt>,
    /// Why the last press didn't count.
    trouble: Option<&'static str>,
    /// The window filled the display before.
    was_full: bool,
}

fn place(window: Rect, part: Pt) -> Pos2 {
    window.min + vec2(part.x as f32, part.y as f32) * window.size()
}

pub fn start(app: &mut App, ctx: &Context) {
    app.board.cancel();
    app.panel = None;
    app.remote.steadiness.clear();
    app.aiming = Some(Aiming {
        seen: Vec::with_capacity(TARGETS.len()),
        trouble: None,
        was_full: fill(ctx),
    });
}

pub fn close(app: &mut App, ctx: &Context) {
    if let Some(aiming) = app.aiming.take() {
        unfill(ctx, aiming.was_full);
    }
}

/// Takes the presses. All of the window is its own while it's open.
pub fn input(app: &mut App, ctx: &Context) {
    let pressed = app.remote.pressed;
    let Some(aiming) = &mut app.aiming else {
        return;
    };
    if !pressed {
        return;
    }
    if aiming.seen.len() == TARGETS.len() {
        close(app, ctx);
        return;
    }
    let steadiness = &app.remote.steadiness;
    aiming.trouble = match (app.remote.seen, steadiness.spread(), steadiness.middle()) {
        (None, _, _) => Some("aim-no-bar"),
        (_, Some(spread), Some(middle)) if spread <= SHAKY => {
            aiming.seen.push(middle);
            None
        }
        _ => Some("aim-shaky"),
    };
    app.remote.steadiness.clear();
    let Ok(seen) = <[Pt; 4]>::try_from(aiming.seen.as_slice()) else {
        return;
    };
    let aim = Aim {
        display: app.screen.key().to_owned(),
        seen,
    };
    if aim.warp().is_some() {
        app.settings.set_aim(aim);
        app.save_settings();
    } else {
        // The points were in the wrong order, or one was the lamp's.
        aiming.seen.clear();
        aiming.trouble = Some("aim-no-sense");
    }
}

pub fn show(app: &App, ui: &Ui, window: Rect) {
    let Some(aiming) = &app.aiming else {
        return;
    };
    let painter = ui.painter_at(window);
    painter.rect_filled(window, 0.0, theme::CANVAS);
    let step = aiming.seen.len();
    let is_check = step == TARGETS.len();
    for (i, target) in TARGETS.iter().enumerate() {
        let color = if i < step { theme::ACCENT } else { theme::LINE };
        cross(&painter, place(window, *target), color, i == step);
    }
    if is_check {
        let target = place(window, CHECK);
        cross(&painter, target, theme::TEXT, true);
        if let Some(at) = pointed(app, window) {
            painter.circle_filled(at, 5.0, theme::ACCENT);
            painter.line_segment([target, at], Stroke::new(1.0, theme::ACCENT));
        }
    }
}

/// Where the remote points, as it's aligned now.
fn pointed(app: &App, window: Rect) -> Option<Pos2> {
    let warp = app.settings.aim(app.screen.key()).and_then(Aim::warp);
    let seen = app.remote.steadiness.middle()?;
    Some(place(window, on_canvas(warp.as_ref(), seen)))
}

fn cross(painter: &egui::Painter, at: Pos2, color: egui::Color32, is_now: bool) {
    let r = if is_now { TARGET } else { TARGET / 2.0 };
    let line = Stroke::new(2.0, if is_now { theme::DIAL } else { color });
    painter.circle_stroke(at, r, line);
    painter.line_segment([at - vec2(r * 1.5, 0.0), at + vec2(r * 1.5, 0.0)], line);
    painter.line_segment([at - vec2(0.0, r * 1.5), at + vec2(0.0, r * 1.5)], line);
}

/// What to do, how it went, and the way out for the mouse.
pub fn guide(app: &mut App, ctx: &Context) {
    let Some(aiming) = &app.aiming else {
        return;
    };
    let window = app.window;
    let step = aiming.seen.len();
    let is_check = step == TARGETS.len();
    let t = |id| app.i18n.t(id);
    let answer = dialog::show_low(ctx, "aiming", &t("aim"), dialog::MEDIUM, |ui| {
        remote::view(&app.remote, ui, window.height() * CAMERA_PART);
        let text = if is_check { "aim-check" } else { "aim-target" };
        let args = [("n", (step + 1).to_string().into())];
        let to_do = app.i18n.t_args(text, &args);
        let said = if !app.remote.is_connected() {
            Some((t("remote-looking"), theme::WARNING))
        } else if let Some(trouble) = aiming.trouble {
            Some((t(trouble), theme::WARNING))
        } else if is_check {
            pointed(app, window).map(|at| {
                let px = f64::from(place(window, CHECK).distance(at) * ctx.pixels_per_point());
                let off = app.board.unit.text(px * app.screen.mm_per_px());
                let args = [("off", off.into())];
                (app.i18n.t_args("aim-off-by", &args), theme::ACCENT)
            })
        } else {
            None
        };
        dialog::tip(ui, 2, |ui| {
            ui.label(to_do);
            if let Some((text, color)) = said {
                ui.colored_label(color, text);
            }
        });
        if is_check {
            Buttons::new()
                .main(t("ok"), (), true)
                .closes(t("close"), ())
        } else {
            Buttons::new().closes(t("close"), ())
        }
    });
    if answer.is_some() {
        close(app, ctx);
    }
}
