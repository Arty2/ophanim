//! Debug: what's useful for finding out what's wrong, as text to copy into a bug report.
//!
//! Nothing personal goes in: no names of people, computers or drawings, no serial numbers or
//! device paths. The finished text is searched once more for the user's name and folders.

use std::fmt::Write as _;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use egui::{Area, Context, FontId, Frame, Id, ScrollArea};
use ophanim_core::devices::{self, Device, Display};

use crate::app::{App, Command};
use crate::{chrome, errors, theme};

/// How often what's connected is read again while the panel is open.
const EVERY: Duration = Duration::from_secs(2);
const WIDTH: f32 = 620.0;
const TEXT: f32 = 12.0;

struct Connected {
    devices: Vec<(Device, usize)>,
    displays: Vec<Display>,
}

/// The panel.
#[derive(Default)]
pub struct Debug {
    pub open: bool,
    connected: Option<Connected>,
    job: Option<Receiver<Connected>>,
    text: String,
    written: Option<Instant>,
}

impl Debug {
    /// Reads what's connected, now and then, on a thread: a device may take long to answer.
    fn poll(&mut self, ctx: &Context) -> bool {
        if let Some(job) = &self.job {
            use std::sync::mpsc::TryRecvError;
            match job.try_recv() {
                Ok(connected) => self.connected = Some(connected),
                Err(TryRecvError::Empty) => return self.written.is_none(),
                Err(TryRecvError::Disconnected) => {}
            }
            self.job = None;
            self.written = Some(Instant::now());
            ctx.request_repaint_after(EVERY);
            return true;
        }
        if self.written.is_some_and(|w| w.elapsed() < EVERY) {
            ctx.request_repaint_after(EVERY);
            return false;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Connected {
                devices: devices::tidy(ophanim_win::devices::connected()),
                displays: ophanim_win::os::displays(),
            });
            ctx.request_repaint();
        });
        self.job = Some(rx);
        self.written.is_none()
    }
}

pub fn show(app: &mut App, ctx: &Context) {
    if !app.debug.open {
        return;
    }
    if app.debug.poll(ctx) || app.debug.text.is_empty() {
        app.debug.text = report(app, ctx);
    }
    let window = ctx.content_rect();
    let top = chrome::MARGIN + chrome::ROW + 8.0;
    let mut asked = Vec::new();
    Area::new(Id::unique("debug"))
        .order(egui::Order::Foreground)
        .fixed_pos(window.min + egui::vec2(chrome::MARGIN, top))
        .show(ctx, |ui| {
            Frame::window(ui.style()).show(ui, |ui| {
                ui.set_width(WIDTH.min(window.width() - 4.0 * chrome::MARGIN));
                ui.horizontal_wrapped(|ui| {
                    let mut button = |ui: &mut egui::Ui, id, command| {
                        if ui.button(app.i18n.t(id)).clicked() {
                            asked.push(command);
                        }
                    };
                    if ui.button(app.i18n.t("copy")).clicked() {
                        ctx.copy_text(app.debug.text.clone());
                    }
                    if app.updates.is_release() {
                        button(ui, "check-for-updates", Command::CheckUpdates);
                    }
                    button(ui, "releases", Command::ReleasePage);
                    if let Some(was) = &app.updates.previous {
                        let args = [("version", was.clone().into())];
                        if ui.button(app.i18n.t_args("go-back", &args)).clicked() {
                            asked.push(Command::GoBack);
                        }
                    }
                    if ui.button(app.i18n.t("close")).clicked() {
                        asked.push(Command::Debug);
                    }
                });
                if app.updates.is_release() {
                    let mut on = app.settings.check_updates;
                    if ui.checkbox(&mut on, app.i18n.t("check-at-start")).changed() {
                        asked.push(Command::CheckAtStart(on));
                    }
                }
                ui.separator();
                ScrollArea::vertical()
                    .max_height((window.height() - top - 140.0).max(80.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let text = egui::RichText::new(&app.debug.text)
                            .font(FontId::monospace(TEXT))
                            .color(theme::TEXT2);
                        ui.add(egui::Label::new(text).selectable(true).wrap());
                    });
            });
        });
    for command in asked {
        app.run(ctx, command);
    }
}

fn report(app: &App, ctx: &Context) -> String {
    let mut text = String::new();
    // Writing to a String can't fail.
    let _ = write_report(&mut text, app, ctx);
    scrub(&text, &secrets())
}

fn write_report(s: &mut String, app: &App, ctx: &Context) -> std::fmt::Result {
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let version = ophanim_core::update::current();
    writeln!(s, "Ophanim {version} ({build}, {})", std::env::consts::ARCH)?;
    match ophanim_win::os::windows_build() {
        Some(build) => writeln!(s, "Windows build {build}")?,
        None => writeln!(s, "System: {}", std::env::consts::OS)?,
    }
    let threads = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
    writeln!(s, "Processor threads: {threads}")?;
    writeln!(s, "Graphics: {}", app.graphics)?;

    writeln!(s, "\n[Last run]")?;
    let last = &app.last_run;
    match (&last.report, &last.older) {
        (Some(report), _) if last.cut_short => writeln!(s, "{}", report.trim_end())?,
        (Some(report), _) => {
            writeln!(
                s,
                "A part of it failed, and it went on:\n{}",
                report.trim_end()
            )?;
        }
        (None, older) => {
            if last.cut_short {
                writeln!(
                    s,
                    "It was cut short, with no sign of a crash: Windows shut down, the power \
                     went, or it was ended from Task Manager."
                )?;
            } else {
                writeln!(s, "It closed normally.")?;
            }
            if let Some(older) = older {
                writeln!(s, "\n[An earlier crash]\n{}", older.trim_end())?;
            }
        }
    }

    writeln!(s, "\n[Warnings and errors since it started]")?;
    let recent = errors::recent();
    for line in &recent {
        writeln!(s, "{line}")?;
    }
    if recent.is_empty() {
        writeln!(s, "None.")?;
    }

    writeln!(s, "\n[Displays]")?;
    let connected = app.debug.connected.as_ref();
    let displays = connected.map_or(&[][..], |c| &c.displays);
    for d in displays {
        writeln!(s, "{d}")?;
    }
    if displays.is_empty() {
        writeln!(s, "None listed.")?;
    }
    let ppp = ctx.pixels_per_point();
    let size = app.window.size() * ppp;
    writeln!(
        s,
        "Window: {:.0} × {:.0} pixels, scale {:.0}%, full screen: {}",
        size.x,
        size.y,
        ppp * 100.0,
        crate::screen::is_full_screen(ctx)
    )?;

    let [w, h] = app.screen.canvas();
    let mm = app.screen.mm_per_px();
    writeln!(
        s,
        "Canvas: {w} × {h} pixels of {mm:.3} mm, calibrated: {}, squared up: {}",
        app.screen.is_calibrated(),
        app.screen.warp().is_some_and(|w| !w.is_straight())
    )?;
    writeln!(
        s,
        "Wii Remote: {:?}, Nunchuk: {}, sees the sensor bar: {}, aimed: {}",
        app.remote.state,
        app.remote.input.nunchuk.is_some(),
        app.remote.seen.is_some(),
        app.settings.aim(app.screen.key()).is_some()
    )?;

    writeln!(s, "\n[Mice, keyboards, gamepads and remotes]")?;
    let devices = connected.map_or(&[][..], |c| &c.devices);
    for (device, times) in devices {
        let times = if *times > 1 {
            format!(" ×{times}")
        } else {
            String::new()
        };
        writeln!(s, "{device}{times}")?;
    }
    if devices.is_empty() {
        writeln!(s, "None listed.")?;
    }

    writeln!(s, "\n[Drawing]")?;
    let document = app.board.document();
    let objects: Vec<usize> = document
        .versions
        .iter()
        .map(|d| d.objects().len())
        .collect();
    let bytes: usize = document.pictures.iter().map(|(_, data)| data.len()).sum();
    writeln!(
        s,
        "Objects in each version: {objects:?}, pictures: {} ({} KB)",
        document.pictures.iter().count(),
        bytes / 1024
    )?;
    writeln!(
        s,
        "Tool: {:?}, zoom {:.0}%, in a file: {}, unsaved: {}, kept by itself: {}",
        app.board.tool(),
        app.view.zoom() * 100.0,
        app.path.is_some(),
        app.board.is_unsaved(),
        app.keeps_session()
    )?;

    writeln!(s, "\n[Updates]")?;
    if app.updates.is_release() {
        let on = if app.settings.check_updates {
            "on"
        } else {
            "off"
        };
        writeln!(s, "Check at start: {on}. {}", app.updates.describe())
    } else {
        writeln!(s, "Not a release: it never looks for updates.")
    }
}

/// What mustn't be in the report, with what goes in its place.
fn secrets() -> Vec<(String, &'static str)> {
    let mut found: Vec<(String, &str)> = [
        ("USERPROFILE", "%USERPROFILE%"),
        ("HOME", "~"),
        ("USERNAME", "<user>"),
        ("USER", "<user>"),
        ("COMPUTERNAME", "<computer>"),
    ]
    .into_iter()
    .filter_map(|(name, instead)| Some((std::env::var(name).ok()?, instead)))
    // Very short ones would blank ordinary words.
    .filter(|(secret, _)| secret.trim().chars().count() >= 3)
    .collect();
    // The longest first, so that a folder goes before a name in it.
    found.sort_by_key(|(secret, _)| std::cmp::Reverse(secret.len()));
    found
}

/// `text` with every secret replaced, in capitals or not.
fn scrub(text: &str, secrets: &[(String, &str)]) -> String {
    let mut out = text.to_owned();
    for (secret, instead) in secrets {
        let (lower, secret) = (out.to_ascii_lowercase(), secret.to_ascii_lowercase());
        let mut clean = String::with_capacity(out.len());
        let mut last = 0;
        for (i, _) in lower.match_indices(&secret) {
            clean.push_str(&out[last..i]);
            clean.push_str(instead);
            last = i + secret.len();
        }
        clean.push_str(&out[last..]);
        out = clean;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_folders_are_replaced() {
        let secrets = [
            (r"C:\Users\Jane".to_owned(), "%USERPROFILE%"),
            ("Jane".to_owned(), "<user>"),
        ];
        assert_eq!(
            scrub(r"at c:\users\jane\x; JANE’s", &secrets),
            r"at %USERPROFILE%\x; <user>’s"
        );
    }
}
