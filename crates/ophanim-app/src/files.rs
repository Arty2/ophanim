//! Opening and saving, on a thread of its own: neither the file dialogs nor a slow disk
//! ever hold up the drawing.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use ophanim_core::drawing::Drawing;
use ophanim_core::file::{self, EXTENSION, OpenError};

/// How a job ended.
#[derive(Debug)]
pub enum Done {
    /// The dialog was closed without a choice.
    Cancelled,
    Opened(PathBuf, Vec<Drawing>),
    Saved(PathBuf, Vec<Drawing>),
    OpenFailed(PathBuf, OpenError),
    SaveFailed(PathBuf, std::io::Error),
}

/// The one job at a time.
#[derive(Debug, Default)]
pub struct Files {
    job: Option<Receiver<Done>>,
}

impl Files {
    pub fn is_busy(&self) -> bool {
        self.job.is_some()
    }

    /// The job's end, once.
    pub fn poll(&mut self) -> Option<Done> {
        let done = match self.job.as_ref()?.try_recv() {
            Ok(done) => done,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            // The thread ended without an answer: it panicked, and said so on its own.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Done::Cancelled,
        };
        self.job = None;
        Some(done)
    }

    /// Opens `path`, or asks for a file.
    pub fn open(&mut self, ctx: &egui::Context, path: Option<PathBuf>, kind: String) {
        self.run(ctx, move || {
            let Some(path) = path.or_else(|| dialog(&kind).pick_file()) else {
                return Done::Cancelled;
            };
            match file::open(&path) {
                Ok(versions) => Done::Opened(path, versions),
                Err(e) => Done::OpenFailed(path, e),
            }
        });
    }

    /// Saves to `path`, or asks where.
    pub fn save(
        &mut self,
        ctx: &egui::Context,
        versions: Vec<Drawing>,
        path: Option<PathBuf>,
        kind: String,
        name: String,
    ) {
        self.run(ctx, move || {
            let ask = || {
                dialog(&kind)
                    .set_file_name(format!("{name}.{EXTENSION}"))
                    .save_file()
            };
            let Some(path) = path.or_else(ask) else {
                return Done::Cancelled;
            };
            match file::save(&versions, &path) {
                Ok(()) => Done::Saved(path, versions),
                Err(e) => Done::SaveFailed(path, e),
            }
        });
    }

    fn run(&mut self, ctx: &egui::Context, job: impl FnOnce() -> Done + Send + 'static) {
        if self.is_busy() {
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // Fails only if the app is gone, and then nobody's waiting.
            let _ = tx.send(job());
            ctx.request_repaint();
        });
        self.job = Some(rx);
    }
}

fn dialog(kind: &str) -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter(kind, &[EXTENSION])
}

/// A file's name without its folder and extension.
pub fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
