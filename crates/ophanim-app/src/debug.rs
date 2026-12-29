//! Debug: what's useful for finding out what's wrong, as text to copy into a bug report.
//!
//! Nothing personal goes in: no names of people, computers or drawings, no serial numbers or
//! device paths. The finished text is searched once more for the user's name and folders.

use std::fmt::Write as _;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use egui::{Context, FontId, ScrollArea};
use ophanim_core::devices::{self, Device, Display};

use crate::app::{App, Command};
use crate::dialog::{self, Buttons};
use crate::{errors, theme};

/// How often what's connected is read again while the panel is open.
const EVERY: Duration = Duration::from_secs(2);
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
    let mut asked = Vec::new();
    let high = ctx.content_rect().height() * 0.5;
    let t = |id| app.i18n.t(id);
    let copy = dialog::show(ctx, "debug", &t("debug"), dialog::LARGE, |ui| {
        if app.updates.is_release() {
            ui.horizontal(|ui| {
                if ui.button(t("check-for-updates")).clicked() {
                    asked.push(Command::CheckUpdates);
                }
                if let Some(was) = &app.updates.previous {
                    let args = [("version", was.clone().into())];
                    if ui.button(app.i18n.t_args("go-back", &args)).clicked() {
                        asked.push(Command::GoBack);
                    }
                }
            });
        }
        ScrollArea::vertical()
            .max_height(high)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let text = egui::RichText::new(&app.debug.text)
                    .font(FontId::monospace(TEXT))
                    .color(theme::TEXT2);
                ui.add(egui::Label::new(text).selectable(true).wrap());
            });
        Buttons::new(t("close"), Some(Command::Debug)).then(t("copy"), None)
    });
    match copy {
        Some(None) => ctx.copy_text(app.debug.text.clone()),
        Some(Some(command)) => asked.push(command),
        None => {}
    }
    for command in asked {
        app.run(ctx, command);
    }
}

fn report(app: &App, ctx: &Context) -> String {
    let mut text = String::new();
    // Writing to a String can't fail.
    let _ = write_report(&mut text, app, ctx);
    scrub(&text, &secrets(|name| std::env::var(name).ok()))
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
    if let Some(speed) = app.lit.render().and_then(crate::graphics::speed) {
        writeln!(s, "Style: {speed}")?;
    }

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
        "Canvas: {w} × {h} pixels of {mm:.3} × {:.3} mm, calibrated: {}, squared up: {}",
        app.screen.mm_down(),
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

/// What mustn't be in the report, with what goes in its place: `var` gives a variable of the
/// environment.
fn secrets(var: impl Fn(&str) -> Option<String>) -> Vec<(String, &'static str)> {
    // The user's folder may be named otherwise than the user is, as after a change of name.
    let folder = var("USERPROFILE").and_then(|f| Some(f.rsplit(['\\', '/']).next()?.to_owned()));
    let mut found: Vec<(String, &str)> = [
        ("USERPROFILE", "%USERPROFILE%"),
        ("HOME", "~"),
        ("USERNAME", "<user>"),
        ("USER", "<user>"),
        ("COMPUTERNAME", "<computer>"),
    ]
    .into_iter()
    .filter_map(|(name, instead)| Some((var(name)?, instead)))
    .chain(folder.map(|name| (name, "<user>")))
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

    #[test]
    fn a_folder_named_otherwise_than_its_user_is_replaced_too() {
        let var = |name: &str| match name {
            "USERPROFILE" => Some(r"C:\Users\jdoe".to_owned()),
            "USERNAME" => Some("Jane".to_owned()),
            _ => None,
        };
        // As written inside of quotes, where the whole folder isn't found.
        assert_eq!(
            scrub(r#"Jane: "C:\\Users\\jdoe\\x""#, &secrets(var)),
            r#"<user>: "C:\\Users\\<user>\\x""#
        );
    }
}
