//! Keeps what's on the canvas, a moment after each change, on a thread of its own: it's
//! there again after closing, a crash or an update.

use std::io;
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use egui::Context;
use ophanim_core::session::Session;

/// The least time between two writes.
const EVERY: Duration = Duration::from_secs(2);
/// After one failed.
const AFTER_FAILING: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub struct Keeper {
    /// `None` where another copy of Ophanim keeps the session.
    file: Option<PathBuf>,
    /// What was written last, or is being written.
    kept: Option<Session>,
    job: Option<JoinHandle<io::Result<()>>>,
    not_before: Instant,
}

impl Keeper {
    pub fn new(file: Option<PathBuf>, kept: Option<Session>) -> Self {
        Self {
            file,
            kept,
            job: None,
            not_before: Instant::now(),
        }
    }

    pub fn is_on(&self) -> bool {
        self.file.is_some()
    }

    /// Writes `now` if it's something new, once it may.
    pub fn poll(&mut self, ctx: &Context, now: Session) {
        let Some(file) = &self.file else {
            return;
        };
        if let Some(job) = self.job.take_if(|j| j.is_finished())
            && let Some(e) = failure(job)
        {
            tracing::warn!("keeping the session: {e}");
            self.kept = None;
            self.not_before = Instant::now() + AFTER_FAILING;
        }
        if self.job.is_some() || self.kept.as_ref() == Some(&now) {
            return;
        }
        let left = self.not_before.saturating_duration_since(Instant::now());
        if !left.is_zero() {
            ctx.request_repaint_after(left);
            return;
        }
        self.not_before = Instant::now() + EVERY;
        self.kept = Some(now.clone());
        let (file, ctx) = (file.clone(), ctx.clone());
        self.job = Some(std::thread::spawn(move || {
            let written = now.save(&file);
            ctx.request_repaint();
            written
        }));
    }

    /// Writes `now` before going on; `false` if it isn't kept.
    pub fn finish(&mut self, now: Session) -> bool {
        let Some(file) = &self.file else {
            return false;
        };
        let failed = self.job.take().and_then(failure).is_some();
        if !failed && self.kept.as_ref() == Some(&now) {
            return true;
        }
        match now.save(file) {
            Ok(()) => {
                self.kept = Some(now);
                true
            }
            Err(e) => {
                tracing::warn!("keeping the session: {e}");
                self.kept = None;
                false
            }
        }
    }
}

impl Keeper {
    /// Forgets what was kept: the next start has nothing to put back.
    pub fn drop_it(&mut self) {
        let Some(file) = &self.file else {
            return;
        };
        // What's still being written would be there again.
        if let Some(e) = self.job.take().and_then(failure) {
            tracing::warn!("keeping the session: {e}");
        }
        self.kept = None;
        if let Err(e) = std::fs::remove_file(file)
            && e.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!("dropping the session: {e}");
        }
    }
}

fn failure(job: JoinHandle<io::Result<()>>) -> Option<io::Error> {
    job.join()
        .unwrap_or_else(|_| Err(io::Error::other("the thread panicked")))
        .err()
}
