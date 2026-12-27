//! The lines of text around the canvas.

use std::time::{Duration, Instant};

use egui::{Align2, Area, Context, FontId, Frame, Id, LayerId, Order, Vec2, vec2};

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

/// How often that's looked at.
const LOOKS: Duration = Duration::from_secs(2);
/// And how often the pictures are counted: sooner, as they change with what's done.
const COUNTS: Duration = Duration::from_secs(1);

/// What Ophanim takes of the PC.
#[derive(Debug, Default)]
pub struct Usage {
    /// When it was last looked at, and the processor's seconds until then.
    last: Option<(Instant, f64)>,
    /// The part of all cores it took since, and its memory, bytes.
    now: Option<(f64, u64)>,
    /// When the pictures were last counted, how many there had been by then, and how many a
    /// second there were since.
    counted: Option<(Instant, u64)>,
    pictures: f64,
}

impl Usage {
    /// Counts the pictures shown, of which there have been so many.
    fn count(&mut self, shown: u64) {
        if let Some((at, before)) = self.counted {
            let since = at.elapsed();
            if since < COUNTS {
                return;
            }
            self.pictures = shown.saturating_sub(before) as f64 / since.as_secs_f64();
        }
        self.counted = Some((Instant::now(), shown));
    }

    fn look(&mut self) {
        let is_new = self.last.is_none_or(|(at, _)| at.elapsed() >= LOOKS);
        if !is_new {
            return;
        }
        let Some((spent, memory)) = ophanim_win::os::usage() else {
            return;
        };
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let part = self.last.map_or(0.0, |(at, before)| {
            (spent - before) / at.elapsed().as_secs_f64() / cores as f64
        });
        self.last = Some((Instant::now(), spent));
        self.now = Some((part.clamp(0.0, 1.0), memory));
    }
}

/// The version shown, at the top left, and in the middle whether it's calibrated, and what
/// Ophanim takes of the PC. In full screen only the version, if there are several.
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
    // Under the drawing's name, how busy the PC is with it.
    app.usage.look();
    app.usage.count(ctx.cumulative_frame_nr());
    let shown = Area::new(Id::unique("usage"))
        .anchor(Align2::CENTER_TOP, [0.0, TOP])
        .interactable(false)
        .show(ctx, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            if let Some((cpu, memory)) = app.usage.now {
                let megabytes = format!("{:.0}", memory as f64 / 1_048_576.0);
                let args = [
                    ("cpu", format!("{:.0}", cpu * 100.0).into()),
                    ("ram", megabytes.into()),
                    ("fps", format!("{:.0}", app.usage.pictures).into()),
                ];
                ui.colored_label(theme::TEXT2, app.i18n.t_args("usage", &args));
            }
        });
    // It's looked at again even if nothing else changes.
    ctx.request_repaint_after(LOOKS);
    app.top = shown.response.rect.bottom() + BETWEEN;
}

/// How long who came is named, and the end of it in which that fades, seconds.
const NAMED: f64 = 2.0;
const FADES: f64 = 0.5;
/// How large that is, points, and what's under it.
const PLAYER: f32 = 44.0;
const START: f32 = 22.0;
/// How long the buttons stay after the pointer moved, seconds.
const STAYS: f32 = 3.0;

/// Who came to play, and, once the pointer moves, the buttons that end it.
pub fn playing(app: &mut App, ctx: &Context) {
    let Some(playing) = &app.playing else {
        return;
    };
    let window = ctx.content_rect();
    let came: Vec<_> = playing
        .came()
        .into_iter()
        .enumerate()
        .filter_map(|(player, ago)| Some((player, ago.filter(|ago| *ago < NAMED)?)))
        .collect();
    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("came")));
    for (player, ago) in &came {
        // In the middle and clear of what's at the top; two at once are side by side.
        let aside = if came.len() > 1 {
            (*player as f32 - 0.5) * PLAYER * 6.0
        } else {
            0.0
        };
        let at = window.center_top() + vec2(aside, window.height() / 3.0);
        let shown = ((NAMED - ago) / FADES).min(1.0) as f32;
        // As they are drawn.
        let color = [theme::TEXT, theme::ACCENT][*player].gamma_multiply(shown);
        let name = [("n", (player + 1).to_string().into())];
        let write = |down: f32, text: String, size: f32| {
            let font = FontId::proportional(size);
            painter.text(
                at + vec2(0.0, down),
                Align2::CENTER_CENTER,
                text,
                font,
                color,
            );
        };
        write(0.0, app.i18n.t_args("player", &name), PLAYER);
        write(PLAYER, app.i18n.t("player-start"), START);
    }

    let id = Id::unique("playing");
    let is_over = ctx.memory(|m| m.area_rect(id)).is_some_and(|rect| {
        let at = ctx.pointer_latest_pos();
        at.is_some_and(|at| rect.contains(at))
    });
    let is_still = ctx.input(|i| i.pointer.time_since_last_movement()) > STAYS;
    if is_still && !is_over {
        return;
    }
    let mut asked = None;
    let shown = Area::new(id)
        // Clear of the floor, where the figure walks.
        .anchor(Align2::CENTER_TOP, [0.0, app.top])
        .show(ctx, |ui| {
            dialog::row(ui, |ui| {
                if ui.button(app.i18n.t("play-keep")).clicked() {
                    asked = Some(Command::KeepPlay);
                }
                if ui.button(app.i18n.t("play-stop")).clicked() {
                    asked = Some(Command::Play);
                }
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
                    let size = Vec2::splat(ui.spacing().interact_size.y);
                    let close = app.i18n.t("close");
                    if dialog::icon(ui, size, Icon::Close, theme::TEXT, &close) {
                        app.message = None;
                    }
                });
            });
        });
}
