//! The updater: asks GitHub whether there's a newer release, downloads it when asked to,
//! then puts it in place and starts it.
//!
//! The new copy confirms that it's up, and this one quits; if it doesn't come up, its files
//! are taken out again and this copy carries on.

use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use egui::Context;
use ophanim_core::update::install::{self, APP_EXE};
use ophanim_core::update::{self, BuildKind, Fetch, Refusal, Release};

/// The first look for a newer release, after starting: not while the window opens.
const FIRST_LOOK: Duration = Duration::from_secs(5);
/// How long the new copy has to come up before the update is undone.
const HANDOVER_WAIT: Duration = Duration::from_secs(60);
const HANDOVER_LOOK: Duration = Duration::from_millis(250);

/// What a check found: the newest release, if there's any.
type Found = Result<Option<Release>, String>;

#[derive(Debug, Default)]
enum State {
    #[default]
    Idle,
    /// Asking GitHub, whether to say so when there's nothing newer, and the newer release
    /// already known, for when there's no answer.
    Checking(Receiver<Found>, bool, Option<Release>),
    Newer(Release),
    Downloading {
        job: Receiver<Downloading>,
        release: Release,
        done: u64,
        total: u64,
    },
    /// Checked, and unpacked beside this copy.
    Ready(Release),
    /// The new copy is starting.
    HandingOver {
        child: Child,
        since: Instant,
    },
}

#[derive(Debug)]
enum Downloading {
    /// Bytes so far, and of how many (0 while unknown).
    Progress(u64, u64),
    Done(Result<String, Refusal>),
}

/// What's offered at the top of the window.
#[derive(Debug, PartialEq)]
pub enum Offer<'a> {
    None,
    Newer(&'a str),
    /// How much of it is there, of 1.
    Downloading(f32),
    Ready(&'a str),
}

/// What the app has to do or say.
#[derive(Debug, PartialEq, Eq)]
pub enum News {
    /// The text id of what to say.
    Say(&'static str),
    /// The new copy is up: quit.
    HandedOver,
    /// It didn't come up: carry on here. The text id of what to say.
    TakenBack(&'static str),
}

#[derive(Debug)]
pub struct Updates {
    /// Whether pre-releases count; `None` for a build that isn't a release, which never looks.
    prereleases: Option<bool>,
    /// Whether they count, where the person has picked it.
    picked: Option<bool>,
    /// The folder of the running app.
    folder: Option<PathBuf>,
    state: State,
    /// When to look by itself.
    look_at: Option<Instant>,
    /// Whether that look was asked for, so that its answer is said.
    is_asked: bool,
    /// The last check's answer, for Debug.
    last: String,
    /// The version before the last update, if it can be gone back to.
    pub previous: Option<String>,
}

impl Updates {
    /// `look`: whether to look for a newer release once by itself; `picked`: whether
    /// pre-releases count, where the person has said.
    pub fn new(look: bool, picked: Option<bool>) -> Self {
        let prereleases = BuildKind::current().looks_for_prereleases();
        let exe = std::env::current_exe().ok();
        // Under another name it's not the copy an update would replace.
        let folder = exe
            .filter(|e| {
                e.file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case(APP_EXE))
            })
            .and_then(|e| e.parent().map(Path::to_owned));
        let mut updates = Self {
            prereleases,
            picked,
            folder,
            state: State::Idle,
            look_at: None,
            is_asked: false,
            last: "not checked".to_owned(),
            previous: None,
        };
        updates.look_by_itself(look);
        updates
    }

    /// Whether this build is one that can be updated.
    pub fn is_release(&self) -> bool {
        self.prereleases.is_some()
    }

    /// Whether pre-releases are offered too.
    pub fn takes_pre_releases(&self) -> bool {
        self.picked.or(self.prereleases).unwrap_or(false)
    }

    /// Takes pre-releases too, or releases only, from the next check on. What was found under
    /// the other is no longer offered.
    pub fn pick_channel(&mut self, picked: Option<bool>) {
        if self.picked == picked {
            return;
        }
        self.picked = picked;
        match self.state {
            State::Newer(_) => self.state = State::Idle,
            State::Checking(_, aloud, _) => {
                self.is_asked = aloud;
                // That one's answer is for the other: asked again.
                self.state = State::Idle;
                self.look_at = Some(Instant::now());
            }
            _ => {}
        }
    }

    /// Turns the check at start on or off, from now on.
    pub fn look_by_itself(&mut self, on: bool) {
        self.look_at = (on && self.is_release()).then(|| Instant::now() + FIRST_LOOK);
    }

    /// The new copy, once it's up: the update stands, and the copy that made it quits.
    pub fn confirm(&mut self) {
        let Some(folder) = self.folder.as_ref().filter(|_| self.is_release()) else {
            return;
        };
        match install::confirm(folder, &update::current()) {
            Ok(Some(tag)) => tracing::info!("updated to {tag}"),
            Ok(None) => {}
            Err(e) => tracing::warn!("confirming the update: {e}"),
        }
        self.previous = install::previous_version(folder);
    }

    pub fn offer(&self) -> Offer<'_> {
        match &self.state {
            State::Newer(release) => Offer::Newer(&release.tag),
            State::Ready(release) => Offer::Ready(&release.tag),
            State::Downloading { done, total, .. } => {
                Offer::Downloading(*done as f32 / (*total).max(1) as f32)
            }
            State::Idle | State::Checking(..) | State::HandingOver { .. } => Offer::None,
        }
    }

    pub fn is_ready(&self) -> bool {
        matches!(self.state, State::Ready(_))
    }

    /// One line for Debug.
    pub fn describe(&self) -> String {
        match &self.state {
            State::Idle => self.last.clone(),
            State::Checking(..) => "checking".to_owned(),
            State::Newer(r) => format!("{} is newer", r.tag),
            State::Downloading { release, .. } => format!("downloading {}", release.tag),
            State::Ready(r) => format!("{} is downloaded", r.tag),
            State::HandingOver { .. } => "starting the new version".to_owned(),
        }
    }

    /// Asks GitHub now, and says what came of it.
    pub fn check(&mut self, ctx: &Context) -> Option<News> {
        if !self.is_release() {
            return Some(News::Say("update-not-a-release"));
        }
        match &mut self.state {
            State::Idle | State::Newer(_) => self.ask(ctx, true),
            // The one at the start is under way: its answer is wanted now.
            State::Checking(_, aloud, _) => *aloud = true,
            _ => {}
        }
        None
    }

    fn ask(&mut self, ctx: &Context, aloud: bool) {
        self.look_at = None;
        let aloud = std::mem::take(&mut self.is_asked) || aloud;
        if !self.is_release() {
            return;
        }
        let prereleases = self.takes_pre_releases();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let path = Fetch::Releases(update::releases_path(update::REPO));
            let found = ophanim_win::http::fetch(&path, &|_, _| ())
                .map(|json| update::parse_releases(&String::from_utf8_lossy(&json), prereleases));
            let _ = tx.send(found);
            ctx.request_repaint();
        });
        let known = match std::mem::take(&mut self.state) {
            State::Newer(release) => Some(release),
            _ => None,
        };
        self.state = State::Checking(rx, aloud, known);
    }

    /// Downloads the newer release, checks it and unpacks it beside this copy.
    pub fn download(&mut self, ctx: &Context) -> Option<News> {
        let State::Newer(release) = &self.state else {
            return None;
        };
        let release = release.clone();
        let Some(folder) = self.folder.clone().filter(|f| install::writable(f)) else {
            return Some(News::Say("update-refused-folder"));
        };
        let (tx, job) = channel();
        let ctx = ctx.clone();
        let wanted = release.clone();
        std::thread::spawn(move || {
            let report = |report| {
                let _ = tx.send(report);
                ctx.request_repaint();
            };
            let progress = |done, total| report(Downloading::Progress(done, total));
            let staged = update::download(&folder, &wanted, |f| {
                // The rest is small, and would set the progress back.
                let is_zip = matches!(f, Fetch::Zip(_));
                ophanim_win::http::fetch(&f, if is_zip { &progress } else { &|_, _| () })
            });
            report(Downloading::Done(staged));
        });
        self.state = State::Downloading {
            job,
            release,
            done: 0,
            total: 0,
        };
        None
    }

    /// Puts the downloaded release in place and starts it; `open` is a file for it to open.
    ///
    /// # Errors
    /// It couldn't be: this copy is as it was. The text id of what to say.
    pub fn install(&mut self, ctx: &Context, open: Option<&Path>) -> Result<(), &'static str> {
        let (State::Ready(_), Some(folder)) = (&self.state, self.folder.clone()) else {
            return Err("update-swap-failed");
        };
        self.state = State::Idle;
        if let Err(e) = install::swap(&folder, &update::current()) {
            tracing::warn!("putting the update in place: {e}");
            return Err("update-swap-failed");
        }
        match start(&folder, open) {
            Ok(child) => {
                let since = Instant::now();
                self.state = State::HandingOver { child, since };
                ctx.request_repaint_after(HANDOVER_LOOK);
                Ok(())
            }
            Err(e) => {
                tracing::warn!("starting the new version: {e}");
                Err(match install::undo(&folder) {
                    Ok(_) => "update-did-not-start",
                    Err(_) => "update-undo-failed",
                })
            }
        }
    }

    /// Puts the version before the last update back and starts it.
    ///
    /// # Errors
    /// It couldn't be. The text id of what to say.
    pub fn go_back(&mut self, open: Option<&Path>) -> Result<(), &'static str> {
        let folder = self.folder.clone().ok_or("update-go-back-failed")?;
        let was = install::rollback(&folder).map_err(|e| {
            tracing::warn!("going back a version: {e}");
            "update-go-back-failed"
        })?;
        self.previous = None;
        self.state = State::Idle;
        start(&folder, open).map(drop).map_err(|e| {
            tracing::warn!("starting {was}: {e}");
            "update-go-back-restart"
        })
    }

    pub fn poll(&mut self, ctx: &Context) -> Option<News> {
        if let Some(at) = self.look_at {
            let left = at.saturating_duration_since(Instant::now());
            if left.is_zero() {
                self.look_at = None;
                // Not in the middle of an update.
                if matches!(self.state, State::Idle | State::Newer(_)) {
                    self.ask(ctx, false);
                }
            } else {
                ctx.request_repaint_after(left);
            }
        }
        match std::mem::take(&mut self.state) {
            State::Checking(answer, aloud, known) => match answer.try_recv() {
                Err(TryRecvError::Empty) => {
                    self.state = State::Checking(answer, aloud, known);
                    None
                }
                Err(TryRecvError::Disconnected) => {
                    self.found(Err("no answer".to_owned()), aloud, known)
                }
                Ok(found) => self.found(found, aloud, known),
            },
            State::Downloading {
                job,
                release,
                mut done,
                mut total,
            } => {
                loop {
                    match job.try_recv() {
                        Ok(Downloading::Progress(d, t)) => (done, total) = (d, t),
                        Ok(Downloading::Done(Ok(_))) => {
                            self.state = State::Ready(release);
                            return None;
                        }
                        Ok(Downloading::Done(Err(why))) => {
                            tracing::warn!("the update was refused: {why}");
                            self.state = State::Newer(release);
                            return Some(News::Say(refusal(&why)));
                        }
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            self.state = State::Newer(release);
                            return Some(News::Say("update-refused-network"));
                        }
                    }
                }
                self.state = State::Downloading {
                    job,
                    release,
                    done,
                    total,
                };
                None
            }
            State::HandingOver { child, since } => self.watch(ctx, child, since),
            other => {
                self.state = other;
                None
            }
        }
    }

    fn found(&mut self, found: Found, aloud: bool, known: Option<Release>) -> Option<News> {
        let current = update::current();
        let (last, say) = match found {
            Err(e) => {
                // Without a connection, as on many a building site, that's no news.
                tracing::info!("checking for updates: {e}");
                if let Some(release) = known {
                    self.state = State::Newer(release);
                }
                (format!("failed: {e}"), "update-check-failed")
            }
            Ok(Some(release)) if update::is_newer(&release.tag, &current) => {
                self.state = State::Newer(release);
                return None;
            }
            Ok(_) => ("up to date".to_owned(), "up-to-date"),
        };
        self.last = last;
        aloud.then_some(News::Say(say))
    }

    /// While the new copy starts: it's up once it confirms. If it ends or takes too long, its
    /// files are taken out again.
    fn watch(&mut self, ctx: &Context, mut child: Child, since: Instant) -> Option<News> {
        let folder = self.folder.clone()?;
        let ended = child.try_wait().ok().flatten().is_some();
        let is_late = since.elapsed() >= HANDOVER_WAIT;
        if install::swap_waiting(&folder) && !ended && !is_late {
            self.state = State::HandingOver { child, since };
            ctx.request_repaint_after(HANDOVER_LOOK);
            return None;
        }
        // Too late: taken back before the new copy is stopped, so that it can't confirm in
        // between; then it's gone before its files move.
        if !ended && is_late && matches!(install::claim(&folder), Ok(true)) {
            let _ = child.kill();
            let _ = child.wait();
        }
        Some(match install::undo(&folder) {
            // It confirmed first.
            Ok(false) => News::HandedOver,
            Ok(true) => News::TakenBack("update-did-not-start"),
            Err(e) => {
                tracing::error!("undoing the update: {e}");
                News::TakenBack("update-undo-failed")
            }
        })
    }
}

fn start(folder: &Path, open: Option<&Path>) -> std::io::Result<Child> {
    std::process::Command::new(folder.join(APP_EXE))
        .args(open)
        .spawn()
}

/// The text id of why a download was refused.
fn refusal(why: &Refusal) -> &'static str {
    use ophanim_core::update::attest::Refused;
    use ophanim_core::update::unzip::ZipError;
    match why {
        Refusal::NoZip => "update-refused-no-zip",
        Refusal::Network(_) | Refusal::Zip(ZipError::Truncated) => "update-refused-network",
        Refusal::Attestation(Refused::Missing) => "update-refused-unproven",
        Refusal::Hash | Refusal::Attestation(_) | Refusal::Zip(_) => "update-refused-changed",
        Refusal::Install(_) => "update-refused-folder",
    }
}
