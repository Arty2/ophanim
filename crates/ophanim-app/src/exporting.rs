//! Exporting: an SVG in millimetres, or a PNG, which is that same SVG drawn.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::{Context, Ui};
use ophanim_core::export;
use ophanim_core::file::write_atomic;

use crate::app::App;
use crate::pictures::{PngJob, png};
use crate::theme;

/// The widths a PNG can have, pixels.
const WIDTHS: [u32; 4] = [2000, 4000, 8000, 16000];

/// What's chosen in the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Choice {
    is_png: bool,
    /// Black, or nothing behind the lines.
    is_black: bool,
    width: u32,
}

/// The drawing on its way into a file.
enum Work {
    /// The dialog is open.
    Asking(Receiver<Option<PathBuf>>, String, Choice),
    Drawing(PngJob, PathBuf),
    Writing(Receiver<std::io::Result<()>>),
}

pub struct Exporting {
    choice: Choice,
    work: Option<Work>,
    /// How the last one went, by its text's id.
    end: Option<&'static str>,
}

impl Default for Exporting {
    fn default() -> Self {
        Self {
            choice: Choice {
                is_png: false,
                is_black: true,
                width: WIDTHS[1],
            },
            work: None,
            end: None,
        }
    }
}

pub fn panel(app: &mut App, ui: &mut Ui) {
    let t = |id| app.i18n.t(id);
    let c = &mut app.exporting.choice;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut c.is_png, false, t("export-svg"));
        ui.selectable_value(&mut c.is_png, true, t("export-png"));
    });
    ui.horizontal(|ui| {
        ui.selectable_value(&mut c.is_black, true, t("export-black"));
        ui.selectable_value(&mut c.is_black, false, t("export-clear"));
    });
    if c.is_png {
        ui.horizontal(|ui| {
            for width in WIDTHS {
                ui.selectable_value(&mut c.width, width, format!("{width} px"));
            }
        });
    }
    let is_empty = app.board.drawing().objects().is_empty();
    let is_free = app.exporting.work.is_none() && !is_empty;
    let button = egui::Button::new(t("export-to"));
    let clicked = ui.add_enabled(is_free, button).clicked();
    let (id, color) = match (&app.exporting.work, app.exporting.end) {
        (Some(_), _) => ("exporting", theme::TEXT2),
        (None, Some("exported")) => ("exported", theme::ACCENT),
        (None, Some(id)) => (id, theme::WARNING),
        (None, None) if is_empty => ("export-empty", theme::TEXT2),
        (None, None) => ("export-what", theme::TEXT2),
    };
    ui.colored_label(color, t(id));
    if clicked {
        start(app, ui.ctx());
    }
}

impl Exporting {
    /// Whether a file was chosen and isn't complete yet.
    pub fn is_writing(&self) -> bool {
        matches!(self.work, Some(Work::Drawing(..) | Work::Writing(_)))
    }
}

fn start(app: &mut App, ctx: &Context) {
    let drawing = app.board.drawing();
    let Some(area) = export::area(drawing, app.board.unit) else {
        return;
    };
    let choice = app.exporting.choice;
    let svg = export::svg(
        drawing,
        app.board.pictures(),
        area,
        choice.is_black,
        app.board.unit,
    );
    let (tx, rx) = channel();
    let kind = if choice.is_png { "png" } else { "svg" };
    let name = format!("{}.{kind}", app.name());
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let dialog = rfd::FileDialog::new().add_filter(kind.to_uppercase(), &[kind]);
        // Fails only if the app is gone.
        let _ = tx.send(dialog.set_file_name(name).save_file());
        ctx.request_repaint();
    });
    app.exporting.end = None;
    app.exporting.work = Some(Work::Asking(rx, svg, choice));
}

fn write(ctx: &Context, path: PathBuf, bytes: Vec<u8>) -> Work {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        // Fails only if the app is gone.
        let _ = tx.send(write_atomic(&path, &bytes));
        ctx.request_repaint();
    });
    Work::Writing(rx)
}

/// Goes on with the work, step by step. Call it each frame.
pub fn poll(app: &mut App, ctx: &Context) {
    let e = &mut app.exporting;
    let Some(work) = e.work.take() else {
        return;
    };
    let ended = |e: &mut Exporting, id| {
        e.end = Some(id);
        None
    };
    e.work = match work {
        Work::Asking(rx, svg, choice) => match rx.try_recv() {
            Err(TryRecvError::Empty) => Some(Work::Asking(rx, svg, choice)),
            Ok(Some(path)) if choice.is_png => match png(ctx, svg, choice.width) {
                Ok(job) => Some(Work::Drawing(job, path)),
                Err(why) => {
                    tracing::warn!("exporting: {why}");
                    ended(e, "export-failed-png")
                }
            },
            Ok(Some(path)) => Some(write(ctx, path, svg.into_bytes())),
            // Closed without a choice.
            Ok(None) | Err(TryRecvError::Disconnected) => None,
        },
        Work::Drawing(job, path) => match job.poll(ctx) {
            None => Some(Work::Drawing(job, path)),
            Some(Ok(Some(bytes))) => Some(write(ctx, path, bytes)),
            Some(_) => ended(e, "export-failed-png"),
        },
        Work::Writing(rx) => match rx.try_recv() {
            Err(TryRecvError::Empty) => Some(Work::Writing(rx)),
            Ok(Ok(())) => ended(e, "exported"),
            Ok(Err(why)) => {
                tracing::warn!("exporting: {why}");
                ended(e, "export-failed-write")
            }
            Err(TryRecvError::Disconnected) => ended(e, "export-failed-write"),
        },
    };
}
