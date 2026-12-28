//! Pictures: reading the files dropped on the canvas, and drawing them at the size they're
//! seen.
//!
//! The work is done by a helper process (`helper.rs`), with limited memory and time, and
//! waited for on a thread: no picture holds up the drawing or takes the app down.

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use ophanim_core::drawing::ObjectId;
use ophanim_core::form::{self, Form};
use ophanim_core::geom::{Bounds, Pt, pt};
use ophanim_core::part::{self, Part};
use ophanim_core::picture::{self, MAX_BYTES, PictureId};
use ophanim_core::plan;
use ophanim_win::helper::Limits;

pub use crate::helper::Refused;
use crate::helper::{self, About, Answer, LARGEST, Task};
use crate::video::{self, Player};

const SMALLEST: u32 = 64;
/// The memory a helper may take: a picture of a hundred megapixels, twice over.
const HELPER_MEMORY: usize = 1536 << 20;
/// How long one may take before it's given up.
const PATIENCE: Duration = Duration::from_secs(20);
/// For an exported PNG, which is much larger than what's shown.
const EXPORT_PATIENCE: Duration = Duration::from_secs(180);
/// The most a helper may answer, bytes; an exported PNG may be larger.
const MAX_ANSWER: u64 = MAX_BYTES as u64 * 2;
const MAX_PNG: u64 = 1 << 30;
/// How many moving pictures move at once: each takes up to a hundred megabytes.
const MOVING: usize = 4;
/// How many videos play at once; the others wait on their stills.
const VIDEOS: usize = 3;
/// How many are worked on at once.
const AT_ONCE: usize = 2;
/// A picture not seen for this long is let go of.
const KEEP: Duration = Duration::from_secs(10);

/// How many very large pictures have the part in sight drawn sharply: each takes up to 64 MB.
const PIECES: usize = 4;
/// The view stands still for this long before such a part is drawn.
const SETTLED: Duration = Duration::from_millis(150);

/// A picture ready to be placed.
#[derive(Debug)]
pub struct Read {
    pub data: Arc<[u8]>,
    pub about: About,
    /// The file of the video it stands for.
    pub video: Option<String>,
    /// What it is instead, if it's a 3D file.
    pub form: Option<Arc<Form>>,
}

/// The helper at work, for the one who waits to end it.
pub type Helper = Arc<Mutex<Running>>;

#[derive(Default)]
pub struct Running {
    child: Option<Child>,
    /// No longer wanted, should it only start now.
    pub is_over: bool,
}

/// Something worked on by a thread, with a helper.
struct Job<T> {
    result: Receiver<T>,
    since: Instant,
    patience: Duration,
    helper: Helper,
}

/// Given up, or done: the helper needn't go on.
impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        end(&self.helper);
    }
}

pub fn end(helper: &Helper) {
    let mut helper = helper.lock().unwrap_or_else(PoisonError::into_inner);
    helper.is_over = true;
    if let Some(mut child) = helper.child.take() {
        // It may be gone already.
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl<T: Send + 'static> Job<T> {
    fn start(
        ctx: &Context,
        patience: Duration,
        work: impl FnOnce(&Helper) -> T + Send + 'static,
    ) -> std::io::Result<Self> {
        let (tx, result) = channel();
        let ctx = ctx.clone();
        let helper = Helper::default();
        let its = Arc::clone(&helper);
        std::thread::Builder::new()
            .name("picture".to_owned())
            .spawn(move || {
                // Fails if it was given up meanwhile.
                let _ = tx.send(work(&its));
                ctx.request_repaint();
            })?;
        Ok(Self {
            result,
            since: Instant::now(),
            patience,
            helper,
        })
    }

    /// What came of it, once it's there; an error once it won't come.
    fn poll(&self, ctx: &Context) -> Option<Result<T, Refused>> {
        match self.result.try_recv() {
            Ok(result) => Some(Ok(result)),
            Err(TryRecvError::Disconnected) => Some(Err(Refused::Unreadable)),
            Err(TryRecvError::Empty) => {
                let left = self.patience.saturating_sub(self.since.elapsed());
                if left.is_zero() {
                    return Some(Err(Refused::TooSlow));
                }
                ctx.request_repaint_after(left);
                None
            }
        }
    }
}

/// What's shown of a picture, by whether it's inverted.
type Key = (PictureId, bool);

struct Shown {
    texture: Option<TextureHandle>,
    /// The size it was asked for at.
    level: u32,
    /// It has more frames than the one shown.
    moves: bool,
    seen: Instant,
}

/// The part of a very large picture that's in sight, drawn sharply.
struct Piece {
    key: Key,
    /// What's drawn, and nothing if it couldn't be.
    drawn: Option<(Part, Option<TextureHandle>)>,
    /// What's needed, and since when.
    wanted: (Part, Instant),
    seen: Instant,
}

/// A moving picture's frames, and the one shown.
struct Film {
    frames: Vec<(Arc<ColorImage>, Duration)>,
    long: Duration,
    texture: TextureHandle,
    shown: usize,
    level: u32,
    seen: Instant,
}

/// A picture as drawn, and whether there are more frames.
type Still = (ColorImage, bool);
/// Its frames and how long each shows.
type Frames = Vec<(Arc<ColorImage>, Duration)>;

impl Film {
    /// The frame for `time`, the same for all copies of a picture.
    fn play(&mut self, ctx: &Context) -> TextureHandle {
        self.seen = Instant::now();
        let time = ctx.input(|i| i.time).max(0.0) % self.long.as_secs_f64();
        let mut end = Duration::ZERO;
        let time = Duration::from_secs_f64(time);
        for (i, (image, shows)) in self.frames.iter().enumerate() {
            end += *shows;
            if time < end {
                if i != self.shown {
                    self.shown = i;
                    self.texture.set(Arc::clone(image), TextureOptions::LINEAR);
                }
                break;
            }
        }
        ctx.request_repaint_after(end.saturating_sub(time));
        self.texture.clone()
    }
}

/// The files being read, and the pictures on the canvas.
#[derive(Default)]
pub struct Pictures {
    waiting: Vec<PathBuf>,
    reading: Option<(PathBuf, Job<Result<Read, Refused>>)>,
    drawing: HashMap<Key, (u32, Job<Option<Still>>)>,
    shown: HashMap<Key, Shown>,
    /// The one moving picture being read, those that move, and those that couldn't be read:
    /// at what level, and when they were last seen.
    filming: Option<(Key, u32, Job<Option<Frames>>)>,
    films: HashMap<Key, Film>,
    failed: HashMap<Key, (u32, Instant)>,
    /// The parts in sight of very large ones, by the object, and the one being drawn.
    pieces: HashMap<ObjectId, Piece>,
    cutting: Option<(ObjectId, Key, Part, Job<Option<ColorImage>>)>,
    videos: HashMap<Key, Player>,
}

impl Pictures {
    /// Reads these files, one after the other.
    pub fn read(&mut self, files: impl IntoIterator<Item = PathBuf>) {
        self.waiting.extend(files);
    }

    /// Whether a picture that was shown already has several frames.
    pub fn moves(&self, id: PictureId) -> bool {
        self.shown.iter().any(|(key, s)| key.0 == id && s.moves)
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some() || !self.waiting.is_empty()
    }

    /// The next file that's done.
    pub fn poll(&mut self, ctx: &Context) -> Option<(PathBuf, Result<Read, Refused>)> {
        if self.reading.is_none() && !self.waiting.is_empty() {
            let path = self.waiting.remove(0);
            let file = path.clone();
            match Job::start(ctx, PATIENCE, move |helper| read(&file, helper)) {
                Ok(job) => self.reading = Some((path, job)),
                Err(_) => return Some((path, Err(Refused::Unreadable))),
            }
        }
        let done = self.reading.as_ref()?.1.poll(ctx)?;
        let (path, _) = self.reading.take()?;
        ctx.request_repaint();
        Some((path, done.unwrap_or_else(Err)))
    }

    /// A picture's width by its height, if it's shown now.
    pub fn aspect(&self, key: Key) -> Option<f64> {
        let [w, h] = self.shown.get(&key)?.texture.as_ref()?.size();
        (w > 0 && h > 0).then(|| w as f64 / h as f64)
    }

    /// The picture, for a longest side of `px` pixels: as last drawn until it's ready at
    /// that size, and `None` while it never was. A `moving` one is shown as it is now.
    pub fn texture(
        &mut self,
        ctx: &Context,
        (id, inverted): Key,
        data: &Arc<[u8]>,
        px: f64,
        moving: bool,
    ) -> Option<TextureHandle> {
        let key = (id, inverted);
        let level = (px.min(f64::from(LARGEST)) as u32)
            .next_power_of_two()
            .clamp(SMALLEST, LARGEST);
        self.collect(ctx);
        let is_enough = self.shown.get_mut(&key).is_some_and(|s| {
            s.seen = Instant::now();
            // Not made smaller at once: zooming goes back and forth.
            s.level >= level && s.level <= level.saturating_mul(4)
        });
        if !is_enough && !self.drawing.contains_key(&key) && self.drawing.len() < AT_ONCE {
            let data = Arc::clone(data);
            if let Ok(job) = Job::start(ctx, PATIENCE, move |h| draw(&data, level, inverted, h)) {
                self.drawing.insert(key, (level, job));
            }
        }
        let shown = self.shown.get(&key)?;
        if moving && shown.moves {
            let texture = self.film(ctx, key, data, level);
            if texture.is_some() {
                return texture;
            }
        }
        self.shown.get(&key)?.texture.clone()
    }

    /// Takes over the pictures that are ready, also those no one asks for any more: they'd keep
    /// others from being drawn.
    fn collect(&mut self, ctx: &Context) {
        let jobs = self.drawing.iter();
        let ready: Vec<_> = jobs
            .filter_map(|(key, (level, job))| Some((*key, *level, job.poll(ctx)?)))
            .collect();
        for (key, level, result) in ready {
            self.drawing.remove(&key);
            let image = result.ok().flatten();
            if image.is_none() {
                tracing::warn!("a picture couldn't be drawn");
            }
            let moves = image.as_ref().is_some_and(|(_, moves)| *moves);
            let name = format!("picture {}", key.0);
            let texture = image.map(|(i, _)| ctx.load_texture(name, i, TextureOptions::LINEAR));
            let was = self.shown.remove(&key).and_then(|s| s.texture);
            let shown = Shown {
                texture: texture.or(was),
                level,
                moves,
                seen: Instant::now(),
            };
            self.shown.insert(key, shown);
        }
    }

    /// How large a picture is there now, along its longest side.
    pub fn level(&self, key: Key) -> f64 {
        self.shown.get(&key).map_or(0.0, |s| f64::from(s.level))
    }

    /// The part of an object's picture that's in `sight`, sharper than [`Self::texture`] can be,
    /// and its place in the picture. For one that's `whole` pixels large in all, which is more
    /// than that; `None` until it's ready, and for one that isn't drawn of lines.
    pub fn part(
        &mut self,
        ctx: &Context,
        of: ObjectId,
        key: Key,
        data: &Arc<[u8]>,
        (sight, whole): (Bounds, Pt),
    ) -> Option<(TextureHandle, Bounds)> {
        if whole.x.max(whole.y) <= f64::from(LARGEST) || image::guess_format(data).is_ok() {
            return None;
        }
        // Another object's too: that one may be out of sight by now.
        if let Some((its, its_key, part, job)) = &self.cutting
            && let Some(result) = job.poll(ctx)
        {
            let (its, key, part) = (*its, *its_key, *part);
            self.cutting = None;
            let image = result.ok().flatten();
            let name = format!("part of {}", key.0);
            let texture = image.map(|i| ctx.load_texture(name, i, TextureOptions::LINEAR));
            if let Some(piece) = self.pieces.get_mut(&its).filter(|p| p.key == key) {
                piece.drawn = Some((part, texture));
            }
        }
        let now = Instant::now();
        let wanted = part::wanted(sight, whole, LARGEST);
        if self.pieces.get(&of).is_none_or(|p| p.key != key) {
            if !self.pieces.contains_key(&of) && self.pieces.len() >= PIECES {
                return None;
            }
            let piece = Piece {
                key,
                drawn: None,
                wanted: (wanted, now),
                seen: now,
            };
            self.pieces.insert(of, piece);
        }
        let piece = self.pieces.get_mut(&of)?;
        piece.seen = now;
        if piece.wanted.0 != wanted {
            piece.wanted = (wanted, now);
        }
        let serves = |(part, _): &(Part, _)| part.serves(sight, whole, LARGEST);
        if !piece.drawn.as_ref().is_some_and(serves) && self.cutting.is_none() {
            let left = SETTLED.saturating_sub(piece.wanted.1.elapsed());
            if left.is_zero() {
                let data = Arc::clone(data);
                let work = move |h: &Helper| cut(&data, wanted, key.1, h);
                let job = Job::start(ctx, PATIENCE, work);
                self.cutting = job.ok().map(|job| (of, key, wanted, job));
            } else {
                ctx.request_repaint_after(left);
            }
        }
        let (part, texture) = piece.drawn.as_ref()?;
        let texture = texture.as_ref().filter(|_| part.suits(whole))?;
        Some((texture.clone(), part.at))
    }

    /// A video's frame for now, for a longest side of `px` pixels. `None` before the first and if
    /// it can't be played, as when its file is gone: its still is shown then.
    pub fn video(
        &mut self,
        ctx: &Context,
        key: Key,
        path: &str,
        px: f64,
        moves: bool,
    ) -> Option<TextureHandle> {
        let level = (px.min(f64::from(video::LARGEST)) as u32)
            .next_power_of_two()
            .clamp(SMALLEST, video::LARGEST);
        // One that's paused and never played stays on its still. One that's now shown larger is
        // started again only if that's much: it begins at its start then.
        let is_enough = match self.videos.get(&key) {
            Some(player) => player.level >= level / 2,
            None => !moves || self.videos.len() >= VIDEOS,
        };
        if !is_enough {
            match Player::start(ctx, path.to_owned(), level, key.1) {
                Ok(player) => drop(self.videos.insert(key, player)),
                Err(e) => tracing::warn!("starting a video: {e}"),
            }
        }
        self.videos.get_mut(&key)?.show(ctx, moves)
    }

    /// A moving picture's frame for now, once it's read.
    fn film(
        &mut self,
        ctx: &Context,
        key: Key,
        data: &Arc<[u8]>,
        level: u32,
    ) -> Option<TextureHandle> {
        if let Some((of, level, job)) = &self.filming
            && let Some(result) = job.poll(ctx)
        {
            // Another one's too: that one may be out of sight by now.
            let (key, level) = (*of, *level);
            self.filming = None;
            let film = result.ok().flatten().and_then(|frames| {
                let (first, _) = frames.first()?;
                let name = format!("moving picture {}", key.0);
                let texture = ctx.load_texture(name, Arc::clone(first), TextureOptions::LINEAR);
                Some(Film {
                    long: frames.iter().map(|(_, shows)| *shows).sum(),
                    frames,
                    texture,
                    shown: 0,
                    level,
                    seen: Instant::now(),
                })
            });
            if film.is_none() {
                tracing::warn!("a moving picture stays still: its frames can't be read");
            }
            match film {
                Some(film) => drop(self.films.insert(key, film)),
                None => drop(self.failed.insert(key, (level, Instant::now()))),
            }
        }
        // Read once and failed, which it would again as long as it shows.
        let has_failed = self.failed.get_mut(&key).is_some_and(|(at, seen)| {
            *seen = Instant::now();
            *at <= level
        });
        let is_enough = has_failed
            || match self.films.get(&key) {
                Some(film) => film.level >= level,
                None => self.films.len() >= MOVING,
            };
        if !is_enough && self.filming.is_none() {
            let (data, inverted) = (Arc::clone(data), key.1);
            let job = Job::start(ctx, PATIENCE, move |h| film(&data, level, inverted, h));
            self.filming = job.ok().map(|job| (key, level, job));
        }
        self.films.get_mut(&key).map(|f| f.play(ctx))
    }

    /// Lets go of what's no longer seen.
    pub fn tidy(&mut self) {
        self.shown.retain(|_, s| s.seen.elapsed() < KEEP);
        self.drawing
            .retain(|_, (_, job)| job.since.elapsed() < PATIENCE + KEEP);
        self.films.retain(|_, f| f.seen.elapsed() < KEEP);
        self.videos.retain(|_, v| v.seen.elapsed() < KEEP);
        self.failed.retain(|_, (_, seen)| seen.elapsed() < KEEP);
        self.pieces.retain(|_, p| p.seen.elapsed() < KEEP);
        self.cutting
            .take_if(|(.., job)| job.since.elapsed() >= PATIENCE + KEEP);
        self.filming
            .take_if(|(_, _, job)| job.since.elapsed() >= PATIENCE + KEEP);
    }
}

/// Whether a file is one of Ophanim's drawings. Any other is read as a picture.
pub fn is_drawing(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ophanim_core::file::EXTENSION))
}

/// Whether it's a plan, by its name.
pub fn is_plan(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(plan::EXTENSION))
}

/// Starts a helper on `task` with `data`. Its limits hold as long as they're kept.
pub fn spawn(task: Task, data: &[u8], helper: &Helper) -> std::io::Result<(Limits, ChildStdout)> {
    let start = || -> std::io::Result<_> {
        let mut running = helper.lock().unwrap_or_else(PoisonError::into_inner);
        if running.is_over {
            return Err(std::io::Error::other("given up"));
        }
        let mut child = Command::new(std::env::current_exe()?)
            .arg(helper::ARGUMENT)
            .arg(serde_json::to_string(&task)?)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        // Before it gets the picture, so that nothing is read without limits.
        let limits = ophanim_win::helper::limit(&child, HELPER_MEMORY);
        let pipes = child.stdin.take().zip(child.stdout.take());
        running.child = Some(child);
        Ok((
            limits?,
            pipes.ok_or_else(|| std::io::Error::other("no pipes"))?,
        ))
    };
    let (limits, (mut stdin, stdout)) = start()?;
    stdin.write_all(data)?;
    Ok((limits, stdout))
}

/// Has a helper do `task` with `data`: its answer, and the bytes that came with it.
fn ask(task: Task, data: &[u8], most: u64, helper: &Helper) -> std::io::Result<(Answer, Vec<u8>)> {
    let answer = spawn(task, data, helper).and_then(|(_limits, stdout)| {
        let mut stdout = BufReader::new(stdout.take(most));
        let mut line = Vec::new();
        stdout.read_until(b'\n', &mut line)?;
        let answer = serde_json::from_slice(&line)?;
        let mut rest = Vec::new();
        stdout.read_to_end(&mut rest)?;
        if stdout.get_ref().limit() == 0 {
            return Err(std::io::Error::other("the answer is too long"));
        }
        Ok((answer, rest))
    });
    end(helper);
    answer
}

fn unreadable(e: std::io::Error) -> Refused {
    tracing::warn!("reading a picture: {e}");
    Refused::Unreadable
}

/// All of a file that isn't too large.
fn whole(file: std::fs::File) -> Result<Vec<u8>, Refused> {
    if file.metadata().map_err(unreadable)?.len() > MAX_BYTES as u64 {
        return Err(Refused::TooLarge);
    }
    let mut data = Vec::new();
    // It may be growing.
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .map_err(unreadable)?;
    if data.len() > MAX_BYTES {
        return Err(Refused::TooLarge);
    }
    Ok(data)
}

/// A page of a PDF, as an SVG.
pub struct Page {
    pub svg: Arc<[u8]>,
    pub id: PictureId,
    /// The size of the paper, millimetres.
    pub paper: Pt,
    /// Light paper is shown dark, and its lines light.
    pub inverted: bool,
}

/// A PDF, and how many pages it has.
pub struct Sheets {
    pub pdf: Arc<[u8]>,
    pub count: usize,
}

/// A PDF, or a page of one, being read.
pub struct Reading<T>(Job<Result<T, Refused>>);

impl<T: Send + 'static> Reading<T> {
    /// What was read, once it's there.
    pub fn poll(&self, ctx: &Context) -> Option<Result<T, Refused>> {
        Some(self.0.poll(ctx)?.unwrap_or_else(Err))
    }
}

/// Reads a PDF, but none of its pages: one that can't be read says nothing of the others.
pub fn sheets(ctx: &Context, path: PathBuf) -> std::io::Result<Reading<Sheets>> {
    let work = move |helper: &Helper| {
        let pdf = whole(std::fs::File::open(path).map_err(unreadable)?)?;
        match ask(Task::Pages, &pdf, MAX_ANSWER, helper).map_err(unreadable)? {
            (Answer::Pages(count), _) if count > 0 => Ok(Sheets {
                pdf: pdf.into(),
                count,
            }),
            (Answer::Refused(why), _) => Err(why),
            _ => Err(Refused::Unreadable),
        }
    };
    Job::start(ctx, PATIENCE, work).map(Reading)
}

/// Reads a page of a PDF, counted from nothing.
pub fn page(ctx: &Context, pdf: Arc<[u8]>, page: usize) -> std::io::Result<Reading<Page>> {
    let work = move |helper: &Helper| {
        let answer = ask(Task::Page { page }, &pdf, MAX_ANSWER, helper);
        let (about, svg) = match answer.map_err(unreadable)? {
            (Answer::Page(about), svg) => (about, svg),
            (Answer::Refused(why), _) => return Err(why),
            _ => return Err(Refused::Unreadable),
        };
        // The helper reads what others made: what it says is checked again.
        let paper = about.real.and_then(|[w, h]| plan::real(pt(w, h), 1.0));
        let paper = paper.ok_or(Refused::Unreadable)?;
        if svg.len() > MAX_BYTES {
            return Err(Refused::TooLarge);
        }
        Ok(Page {
            id: PictureId::of(&svg),
            svg: svg.into(),
            paper,
            inverted: about.inverted,
        })
    };
    Job::start(ctx, PATIENCE, work).map(Reading)
}

/// A picture without its background, as a PNG, and whether its dark parts are to be shown light.
pub fn cut_out(ctx: &Context, data: Arc<[u8]>) -> std::io::Result<Reading<(Arc<[u8]>, bool)>> {
    let work = move |helper: &Helper| {
        let answer = ask(Task::CutOut, &data, MAX_ANSWER, helper);
        match answer.map_err(unreadable)? {
            (Answer::Read(_), png) if png.len() > MAX_BYTES => Err(Refused::TooLarge),
            (Answer::Read(about), png) if !png.is_empty() => Ok((png.into(), about.inverted)),
            (Answer::Refused(why), _) => Err(why),
            _ => Err(Refused::Unreadable),
        }
    };
    Job::start(ctx, PATIENCE, work).map(Reading)
}

fn read(path: &Path, helper: &Helper) -> Result<Read, Refused> {
    let file = std::fs::File::open(path).map_err(unreadable)?;
    let about = file.metadata().map_err(unreadable)?;
    if !about.is_file() {
        return Err(Refused::Unknown);
    }
    let kind = path.extension().and_then(|e| e.to_str());
    let kind = kind.unwrap_or_default().to_ascii_lowercase();
    if picture::VIDEOS.contains(&kind.as_str()) {
        let name = path.to_str().filter(|p| picture::is_video(p));
        let name = name.ok_or(Refused::Elsewhere)?;
        let answer = ask(Task::Still, name.as_bytes(), MAX_ANSWER, helper);
        return match answer.map_err(unreadable)? {
            (Answer::Read(about), still) if !still.is_empty() => Ok(Read {
                data: still.into(),
                about,
                video: Some(name.to_owned()),
                form: None,
            }),
            (Answer::Refused(why), _) => Err(why),
            _ => Err(Refused::Unreadable),
        };
    }
    let data = whole(file)?;
    if form::KINDS.contains(&kind.as_str()) {
        let answer = ask(Task::Form { kind }, &data, MAX_ANSWER, helper);
        return match answer.map_err(unreadable)? {
            (Answer::Form, bytes) => Ok(Read {
                form: Some(Arc::new(Form::from_bytes(&bytes).ok_or(Refused::NoForm)?)),
                data: bytes.into(),
                about: About {
                    size: [1.0; 2],
                    real: None,
                    inverted: false,
                },
                video: None,
            }),
            (Answer::Refused(why), _) => Err(why),
            _ => Err(Refused::Unreadable),
        };
    }
    match ask(Task::Read, &data, MAX_ANSWER, helper).map_err(unreadable)? {
        (Answer::Refused(why), _) => Err(why),
        (Answer::Read(_), smaller) if smaller.len() > MAX_BYTES => Err(Refused::TooLarge),
        (Answer::Read(about), smaller) => Ok(Read {
            data: if smaller.is_empty() { data } else { smaller }.into(),
            about,
            video: None,
            form: None,
        }),
        _ => Err(Refused::Unreadable),
    }
}

fn draw(data: &[u8], level: u32, inverted: bool, helper: &Helper) -> Option<Still> {
    match ask(Task::Draw { level, inverted }, data, MAX_ANSWER, helper) {
        Ok((Answer::Drawn { size, moves }, pixels))
            if is_size(size) && pixels.len() == size[0] * size[1] * 4 =>
        {
            let image = ColorImage::from_rgba_premultiplied(size, &pixels);
            Some((image, moves))
        }
        Ok(_) => None,
        Err(e) => {
            tracing::warn!("drawing a picture: {e}");
            None
        }
    }
}

fn cut(data: &[u8], part: Part, inverted: bool, helper: &Helper) -> Option<ColorImage> {
    let task = Task::Part {
        from: [part.at.min.x, part.at.min.y],
        to: [part.at.max.x, part.at.max.y],
        size: part.size,
        inverted,
    };
    match ask(task, data, MAX_ANSWER, helper) {
        Ok((Answer::Drawn { size, .. }, pixels))
            if is_size(size) && pixels.len() == size[0] * size[1] * 4 =>
        {
            Some(ColorImage::from_rgba_premultiplied(size, &pixels))
        }
        Ok(_) => None,
        Err(e) => {
            tracing::warn!("drawing a part of a picture: {e}");
            None
        }
    }
}

pub fn is_size(size: [usize; 2]) -> bool {
    size.iter().all(|s| (1..=LARGEST as usize).contains(s))
}

fn film(data: &[u8], level: u32, inverted: bool, helper: &Helper) -> Option<Frames> {
    let task = Task::Frames { level, inverted };
    let (size, delays, pixels) = match ask(task, data, MAX_ANSWER, helper) {
        Ok((Answer::Frames { size, delays }, pixels)) => (size, delays, pixels),
        Ok(_) => return None,
        Err(e) => {
            tracing::warn!("reading a moving picture: {e}");
            return None;
        }
    };
    if !is_size(size) || delays.is_empty() || delays.contains(&0) {
        return None;
    }
    let one = size[0] * size[1] * 4;
    if pixels.len() != one * delays.len() {
        return None;
    }
    let frames = pixels.chunks_exact(one).zip(delays).map(|(pixels, shows)| {
        let image = ColorImage::from_rgba_premultiplied(size, pixels);
        (Arc::new(image), Duration::from_millis(shows.into()))
    });
    Some(frames.collect())
}

/// A PNG being made of an exported SVG.
pub struct PngJob(Job<Option<Vec<u8>>>);

impl PngJob {
    /// The PNG, once it's there; an error or nothing if it can't be.
    pub fn poll(&self, ctx: &Context) -> Option<Result<Option<Vec<u8>>, Refused>> {
        self.0.poll(ctx)
    }
}

/// Has a helper make a PNG this wide of an SVG that Ophanim wrote.
pub fn png(ctx: &Context, svg: String, width: u32) -> std::io::Result<PngJob> {
    let work =
        move |helper: &Helper| match ask(Task::Png { width }, svg.as_bytes(), MAX_PNG, helper) {
            Ok((Answer::Png, png)) => Some(png),
            Ok(_) => None,
            Err(e) => {
                tracing::warn!("making a PNG: {e}");
                None
            }
        };
    Job::start(ctx, EXPORT_PATIENCE, work).map(PngJob)
}
