//! Opening and saving, on a thread of its own: neither the file dialogs nor a slow disk
//! ever hold up the drawing.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use ophanim_core::drawing::ObjectId;
use ophanim_core::file::{self, Document, EXTENSION, OpenError};
use ophanim_core::picture::VIDEOS;

use crate::pictures::is_plan;
use crate::tray::KINDS;

/// The kinds of files that are one picture.
const PICTURES: [&str; 7] = ["svg", "png", "jpg", "jpeg", "gif", "webp", "bmp"];

/// How a job ended.
#[derive(Debug)]
pub enum Done {
    /// The dialog was closed without a choice.
    Cancelled,
    Opened(PathBuf, Document),
    /// Pictures, plans and 3D files were chosen to be placed. They aren't read here.
    Import(Vec<PathBuf>),
    /// A picture or video was chosen to be shown in place of this one. It isn't read here.
    Replace(PathBuf, ObjectId),
    /// A plan was chosen, which isn't read here.
    Plan(PathBuf),
    Saved(PathBuf, Document),
    /// What's in the file now: nothing if it's gone.
    Compared(PathBuf, Result<Document, OpenError>),
    OpenFailed(PathBuf, OpenError),
    SaveFailed(PathBuf, std::io::Error),
}

/// The one job at a time.
#[derive(Debug, Default)]
pub struct Files {
    job: Option<Receiver<Done>>,
    /// Whether that job writes.
    is_saving: bool,
}

impl Files {
    pub fn is_busy(&self) -> bool {
        self.job.is_some()
    }

    /// Whether a drawing is being saved.
    pub fn is_saving(&self) -> bool {
        self.job.is_some() && self.is_saving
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

    /// Opens `path`, or asks for a file: a drawing, or a plan. `kinds` names both.
    pub fn open(&mut self, ctx: &egui::Context, path: Option<PathBuf>, kinds: [String; 2]) {
        self.run(ctx, move || {
            let [kind, plan] = kinds;
            let ask = || {
                let dialog = dialog(&kind).add_filter(plan, &[ophanim_core::plan::EXTENSION]);
                dialog.pick_file()
            };
            let Some(path) = path.or_else(ask) else {
                return Done::Cancelled;
            };
            if is_plan(&path) {
                return Done::Plan(path);
            }
            match file::open(&path) {
                Ok(document) => Done::Opened(path, document),
                Err(e) => Done::OpenFailed(path, e),
            }
        });
    }

    /// Asks for pictures, plans and 3D files to place. `kind` names them all.
    pub fn import(&mut self, ctx: &egui::Context, kind: String) {
        self.run(ctx, move || {
            let kinds: Vec<_> = KINDS
                .into_iter()
                .filter(|kind| *kind != EXTENSION)
                .chain(VIDEOS)
                .chain([ophanim_core::plan::EXTENSION])
                .collect();
            let dialog = rfd::FileDialog::new().add_filter(kind, &kinds);
            dialog.pick_files().map_or(Done::Cancelled, Done::Import)
        });
    }

    /// Asks for a picture or a video to show in place of this one. `kind` names them.
    pub fn replace(&mut self, ctx: &egui::Context, kind: String, id: ObjectId) {
        self.run(ctx, move || {
            let kinds: Vec<_> = PICTURES.into_iter().chain(VIDEOS).collect();
            let dialog = rfd::FileDialog::new().add_filter(kind, &kinds);
            let path = dialog.pick_file();
            path.map_or(Done::Cancelled, |path| Done::Replace(path, id))
        });
    }

    /// Reads the file at `path`, to tell whether what's on the canvas is what's in it.
    pub fn compare(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.run(ctx, move || {
            let document = match file::open(&path) {
                Err(OpenError::Read(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                    Ok(Document::default())
                }
                read => read,
            };
            Done::Compared(path, document)
        });
    }

    /// Saves to `path`, or asks where.
    pub fn save(
        &mut self,
        ctx: &egui::Context,
        document: Document,
        path: Option<PathBuf>,
        kind: String,
        name: String,
    ) {
        if self.is_busy() {
            return;
        }
        self.run(ctx, move || {
            let ask = || {
                dialog(&kind)
                    .set_file_name(format!("{name}.{EXTENSION}"))
                    .save_file()
            };
            let Some(path) = path.or_else(ask) else {
                return Done::Cancelled;
            };
            match file::save(&document, &path) {
                Ok(()) => Done::Saved(path, document),
                Err(e) => Done::SaveFailed(path, e),
            }
        });
        self.is_saving = true;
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
        self.is_saving = false;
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
