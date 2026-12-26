//! Videos on the canvas: each is read by a helper process, frame by frame, on a thread that
//! hands over the one that's due. They go round and round, without sound.

use std::io::{BufRead as _, BufReader, Read as _, Write};
use std::process::ChildStdout;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::{DynamicImage, RgbaImage};
use ophanim_win::video::Video;

use crate::helper::{About, Answer, Refused, Task};
use crate::pictures::{Helper, end, is_size, spawn};

/// The longest side of a video's frames, pixels, and of the still that stands for it.
pub const LARGEST: u32 = 1920;
/// A frame shows this long where that's all there is to go by.
const USUAL: Duration = Duration::from_millis(40);
/// The still isn't one of the first frames that are black, but no later than this many.
const LOOKS: usize = 60;
/// How bright a frame must be on average to be told from black, of 255.
const SEEN: u64 = 16;
/// A frame that's later than this is left out, and one that's later still moves all that follow.
const LATE: Duration = Duration::from_millis(60);
const TOO_LATE: Duration = Duration::from_millis(500);
/// How often one that's paused looks whether it goes on.
const PAUSE: Duration = Duration::from_millis(30);

/// In the helper: the still that stands for the video in the file named by `path`.
pub fn still(path: &[u8]) -> Result<(About, Vec<u8>), Refused> {
    let path = std::str::from_utf8(path).map_err(|_why| Refused::Unreadable)?;
    let mut video = Video::open(path.as_ref(), LARGEST).map_err(|_why| Refused::Unreadable)?;
    let [w, h] = video.size();
    let mut best = None;
    for _ in 0..LOOKS {
        let Ok(Some((_, pixels))) = video.read() else {
            break;
        };
        let light = pixels
            .iter()
            .step_by(97)
            .map(|v| u64::from(*v))
            .sum::<u64>();
        // A quarter of it is alpha, which says nothing.
        let light = light / (pixels.len() as u64 / 97).max(1);
        best = Some(pixels);
        if light > 64 + SEEN {
            break;
        }
    }
    let image = best.and_then(|pixels| RgbaImage::from_raw(w, h, pixels));
    let image = DynamicImage::from(image.ok_or(Refused::Unreadable)?).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(&image)
        .map_err(|_why| Refused::Unreadable)?;
    let about = About {
        size: [f64::from(w), f64::from(h)],
        real: None,
        inverted: false,
    };
    Ok((about, out))
}

/// In the helper: writes the frames of the video, over and over, for as long as someone reads
/// them. Before each is when it's due, in microseconds.
pub fn stream(path: &[u8], level: u32, out: &mut impl Write) -> anyhow::Result<()> {
    let path = std::str::from_utf8(path)?;
    let mut video = Video::open(path.as_ref(), level.clamp(1, LARGEST))?;
    let size = video.size().map(|v| v as usize);
    serde_json::to_writer(&mut *out, &Answer::Video { size })?;
    out.write_all(b"\n")?;
    let mut before = Duration::ZERO;
    loop {
        let mut last = Duration::ZERO;
        let mut long = USUAL;
        let mut count = 0;
        while let Some((time, pixels)) = video.read()? {
            long = time.saturating_sub(last).clamp(USUAL / 8, USUAL * 5);
            last = time;
            count += 1;
            out.write_all(&((before + time).as_micros() as u64).to_le_bytes())?;
            out.write_all(&pixels)?;
            out.flush()?;
        }
        anyhow::ensure!(count > 0, "no frames");
        before += last + long;
        video.rewind()?;
    }
}

/// What the thread and the canvas share.
#[derive(Default)]
struct Shared {
    frame: Mutex<Option<ColorImage>>,
    is_paused: AtomicBool,
    has_failed: AtomicBool,
}

/// A video that's shown.
pub struct Player {
    shared: Arc<Shared>,
    helper: Helper,
    texture: Option<TextureHandle>,
    pub level: u32,
    pub seen: Instant,
    /// When a copy of it was last seen that isn't paused.
    moved: Option<Instant>,
}

impl Drop for Player {
    fn drop(&mut self) {
        // The thread then reads nothing more, and ends.
        self.shared.is_paused.store(false, Ordering::Relaxed);
        end(&self.helper);
    }
}

impl Player {
    pub fn start(ctx: &Context, path: String, level: u32, inverted: bool) -> std::io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let helper = Helper::default();
        let (ctx, its, helpers) = (ctx.clone(), Arc::clone(&shared), Arc::clone(&helper));
        let play = move || {
            if let Err(e) = play(&ctx, &path, level, inverted, &its, &helpers) {
                let is_over = helpers
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .is_over;
                if !is_over {
                    tracing::warn!("a video stays still: {e}");
                    its.has_failed.store(true, Ordering::Relaxed);
                    ctx.request_repaint();
                }
            }
            end(&helpers);
        };
        std::thread::Builder::new()
            .name("video".to_owned())
            .spawn(play)?;
        Ok(Self {
            shared,
            helper,
            texture: None,
            level,
            seen: Instant::now(),
            moved: None,
        })
    }

    /// Its frame for now; `None` before the first, and if it can't be played.
    pub fn show(&mut self, ctx: &Context, moves: bool) -> Option<TextureHandle> {
        self.seen = Instant::now();
        if moves {
            self.moved = Some(self.seen);
        }
        // Another copy of it may go on.
        let moves = moves || self.moved.is_some_and(|t| t.elapsed() < PAUSE * 10);
        self.shared.is_paused.store(!moves, Ordering::Relaxed);
        if self.shared.has_failed.load(Ordering::Relaxed) {
            return None;
        }
        let frame = self.shared.frame.lock();
        let frame = frame.unwrap_or_else(PoisonError::into_inner).take();
        if let Some(frame) = frame {
            match &mut self.texture {
                Some(texture) => texture.set(frame, TextureOptions::LINEAR),
                None => {
                    let texture = ctx.load_texture("video", frame, TextureOptions::LINEAR);
                    self.texture = Some(texture);
                }
            }
        }
        self.texture.clone()
    }
}

/// Reads the frames as they're due, until the helper is ended.
fn play(
    ctx: &Context,
    path: &str,
    level: u32,
    inverted: bool,
    shared: &Shared,
    helper: &Helper,
) -> anyhow::Result<()> {
    // The limits hold until this is left.
    let (_limits, out) = spawn(Task::Video { level }, path.as_bytes(), helper)?;
    let mut out: BufReader<ChildStdout> = BufReader::new(out);
    let mut line = Vec::new();
    out.by_ref().take(1000).read_until(b'\n', &mut line)?;
    let Answer::Video { size } = serde_json::from_slice(&line)? else {
        anyhow::bail!("not a video");
    };
    anyhow::ensure!(is_size(size), "a size that makes no sense");
    let mut start = Instant::now();
    let mut pixels = vec![0; size[0] * size[1] * 4];
    loop {
        let mut due = [0; 8];
        out.read_exact(&mut due)?;
        out.read_exact(&mut pixels)?;
        let due = Duration::from_micros(u64::from_le_bytes(due));
        let mut is_first = due.is_zero();
        while shared.is_paused.load(Ordering::Relaxed) && !is_first {
            std::thread::sleep(PAUSE);
            start += PAUSE;
            // Nothing is read meanwhile, so it must look itself whether it's still wanted.
            let running = helper.lock().unwrap_or_else(PoisonError::into_inner);
            if running.is_over {
                return Ok(());
            }
        }
        let at = start + due;
        let late = at.elapsed();
        if late > TOO_LATE {
            start += late;
            is_first = true;
        } else if late.is_zero() {
            std::thread::sleep(
                at.saturating_duration_since(Instant::now())
                    .min(TOO_LATE * 2),
            );
        }
        if late > LATE && !is_first {
            continue;
        }
        if inverted {
            for p in pixels.chunks_exact_mut(4) {
                p[..3].iter_mut().for_each(|v| *v = 255 - *v);
            }
        }
        let image = ColorImage::from_rgba_premultiplied(size, &pixels);
        *shared.frame.lock().unwrap_or_else(PoisonError::into_inner) = Some(image);
        ctx.request_repaint();
    }
}
