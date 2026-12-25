//! Pictures: reading the files dropped on the canvas, and drawing them at the size they're
//! seen.
//!
//! All of it runs on threads of its own, with a limit on everything a file can make large
//! and on the time it takes, so that no picture holds up the drawing.

use std::collections::HashMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};
use image::{DynamicImage, ImageDecoder as _, ImageReader, RgbaImage};
use ophanim_core::geom::{Pt, pt};
use ophanim_core::picture::{MAX_BYTES, PictureId};
use resvg::{tiny_skia, usvg};

use crate::icons::guard_transparent;

/// The longest side a picture is kept and drawn at, pixels: more than the widest
/// projection shows.
const LARGEST: u32 = 4096;
const SMALLEST: u32 = 64;
/// The most memory reading one may take: a hundred megapixels.
const MAX_MEMORY: u64 = 512 << 20;
/// The largest SVG file, and the most elements it may come to with everything it repeats.
const MAX_SVG: usize = 16 << 20;
const MAX_ELEMENTS: u64 = 300_000;
/// How long one may take before it's given up.
const PATIENCE: Duration = Duration::from_secs(20);
/// SVGs nest, and reading them does too.
const STACK: usize = 64 << 20;
/// How many are worked on at once.
const AT_ONCE: usize = 2;
/// A picture not seen for this long is let go of.
const KEEP: Duration = Duration::from_secs(10);
const JPEG_QUALITY: u8 = 92;
/// Millimetres in a CSS pixel, which SVG's lengths are in.
const MM_PER_CSS_PX: f64 = 25.4 / 96.0;

/// The size the darkness of a picture is judged at, pixels.
const JUDGED_AT: u32 = 128;
/// A picture is inverted if at least this part of it is clear, and the rest darker than
/// this, of 1: black lines on nothing, which a projector can't show.
const CLEAR: f64 = 0.05;
const DARK: f64 = 0.3;

/// Why a picture wasn't placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Unreadable,
    /// Not a picture, or not of a kind that's known.
    Unknown,
    TooLarge,
    TooSlow,
}

/// A picture ready to be placed.
#[derive(Debug)]
pub struct Read {
    pub data: Arc<[u8]>,
    /// Its proportions, pixels.
    pub size: Pt,
    /// The size it says it is, millimetres.
    pub real: Option<Pt>,
    pub inverted: bool,
}

/// Something worked on by a thread.
struct Job<T> {
    result: Receiver<T>,
    since: Instant,
}

impl<T: Send + 'static> Job<T> {
    fn start(ctx: &Context, work: impl FnOnce() -> T + Send + 'static) -> std::io::Result<Self> {
        let (tx, result) = channel();
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("picture".to_owned())
            .stack_size(STACK)
            .spawn(move || {
                // Fails if it was given up meanwhile.
                let _ = tx.send(work());
                ctx.request_repaint();
            })?;
        Ok(Self {
            result,
            since: Instant::now(),
        })
    }

    /// What came of it, once it's there; an error once it won't come.
    fn poll(&self, ctx: &Context) -> Option<Result<T, Refused>> {
        match self.result.try_recv() {
            Ok(result) => Some(Ok(result)),
            Err(TryRecvError::Disconnected) => Some(Err(Refused::Unreadable)),
            Err(TryRecvError::Empty) => {
                let left = PATIENCE.saturating_sub(self.since.elapsed());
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
    seen: Instant,
}

/// The files being read, and the pictures on the canvas.
#[derive(Default)]
pub struct Pictures {
    waiting: Vec<PathBuf>,
    reading: Option<(PathBuf, Job<Result<Read, Refused>>)>,
    drawing: HashMap<Key, (u32, Job<Option<ColorImage>>)>,
    shown: HashMap<Key, Shown>,
}

impl Pictures {
    /// Reads these files, one after the other.
    pub fn read(&mut self, files: impl IntoIterator<Item = PathBuf>) {
        self.waiting.extend(files);
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some() || !self.waiting.is_empty()
    }

    /// The next file that's done.
    pub fn poll(&mut self, ctx: &Context) -> Option<(PathBuf, Result<Read, Refused>)> {
        if self.reading.is_none() && !self.waiting.is_empty() {
            let path = self.waiting.remove(0);
            let file = path.clone();
            match Job::start(ctx, move || read(&file)) {
                Ok(job) => self.reading = Some((path, job)),
                Err(_) => return Some((path, Err(Refused::Unreadable))),
            }
        }
        let done = self.reading.as_ref()?.1.poll(ctx)?;
        let (path, _) = self.reading.take()?;
        ctx.request_repaint();
        Some((path, done.unwrap_or_else(Err)))
    }

    /// The picture, for a longest side of `px` pixels: as last drawn until it's ready at
    /// that size, and `None` while it never was.
    pub fn texture(
        &mut self,
        ctx: &Context,
        (id, inverted): Key,
        data: &Arc<[u8]>,
        px: f64,
    ) -> Option<TextureHandle> {
        let key = (id, inverted);
        let level = (px.min(f64::from(LARGEST)) as u32)
            .next_power_of_two()
            .clamp(SMALLEST, LARGEST);
        if let Some(result) = self.drawing.get(&key).and_then(|(_, job)| job.poll(ctx)) {
            let level = self.drawing.remove(&key).map_or(level, |(level, _)| level);
            let image = result.ok().flatten();
            if image.is_none() {
                tracing::warn!("a picture couldn't be drawn");
            }
            let options = TextureOptions::LINEAR;
            let texture = image.map(|i| ctx.load_texture(format!("picture {id}"), i, options));
            let was = self.shown.remove(&key).and_then(|s| s.texture);
            let shown = Shown {
                texture: texture.or(was),
                level,
                seen: Instant::now(),
            };
            self.shown.insert(key, shown);
        }
        let is_enough = self.shown.get_mut(&key).is_some_and(|s| {
            s.seen = Instant::now();
            // Not made smaller at once: zooming goes back and forth.
            s.level >= level && s.level <= level.saturating_mul(4)
        });
        if !is_enough && !self.drawing.contains_key(&key) && self.drawing.len() < AT_ONCE {
            let data = Arc::clone(data);
            if let Ok(job) = Job::start(ctx, move || draw(&data, level, inverted)) {
                self.drawing.insert(key, (level, job));
            }
        }
        self.shown.get(&key)?.texture.clone()
    }

    /// Lets go of what's no longer seen.
    pub fn tidy(&mut self) {
        self.shown.retain(|_, s| s.seen.elapsed() < KEEP);
        self.drawing
            .retain(|_, (_, job)| job.since.elapsed() < PATIENCE + KEEP);
    }
}

/// Whether a file dropped on the canvas is to be read as a picture.
pub fn is_drawing(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ophanim_core::file::EXTENSION))
}

fn read(path: &Path) -> Result<Read, Refused> {
    let unreadable = |e: std::io::Error| {
        tracing::warn!("reading a picture: {e}");
        Refused::Unreadable
    };
    let file = std::fs::File::open(path).map_err(unreadable)?;
    let about = file.metadata().map_err(unreadable)?;
    if !about.is_file() {
        return Err(Refused::Unknown);
    }
    if about.len() > MAX_BYTES as u64 {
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
    if image::guess_format(&data).is_ok() {
        read_bitmap(data)
    } else {
        read_svg(data)
    }
}

fn read_bitmap(data: Vec<u8>) -> Result<Read, Refused> {
    let full = decode(&data)?;
    let size = pt(f64::from(full.width()), f64::from(full.height()));
    let has_alpha = full.color().has_alpha();
    let (data, image) = if full.width().max(full.height()) > LARGEST {
        let small = shrunk(full, LARGEST);
        let mut out = std::io::Cursor::new(Vec::new());
        let written = if has_alpha {
            small.write_to(&mut out, image::ImageFormat::Png)
        } else {
            let jpeg = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY);
            small.to_rgb8().write_with_encoder(jpeg)
        };
        written.map_err(|e| {
            tracing::warn!("making a picture smaller: {e}");
            Refused::Unreadable
        })?;
        (out.into_inner(), small)
    } else {
        (data, full)
    };
    let inverted = has_alpha && is_dark(&premultiplied(&shrunk(image, JUDGED_AT).to_rgba8()));
    Ok(Read {
        data: data.into(),
        size,
        real: None,
        inverted,
    })
}

/// Reads a bitmap within the limits, the right way up: photographs say how the camera was
/// held.
fn decode(data: &[u8]) -> Result<DynamicImage, Refused> {
    use image::ImageError;
    let refused = |e: ImageError| {
        tracing::warn!("reading a picture: {e}");
        match e {
            ImageError::Limits(_) => Refused::TooLarge,
            ImageError::Unsupported(_) => Refused::Unknown,
            _ => Refused::Unreadable,
        }
    };
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_MEMORY);
    let mut reader = ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .map_err(|e| refused(e.into()))?;
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(refused)?;
    // Not every kind keeps to the limit by itself.
    if decoder.total_bytes() > MAX_MEMORY {
        return Err(Refused::TooLarge);
    }
    let orientation = decoder.orientation().map_err(refused)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(refused)?;
    image.apply_orientation(orientation);
    Ok(image)
}

/// No longer than `most` on its longest side.
fn shrunk(image: DynamicImage, most: u32) -> DynamicImage {
    if image.width().max(image.height()) <= most {
        return image;
    }
    image.thumbnail(most, most)
}

fn premultiplied(image: &RgbaImage) -> ColorImage {
    let size = [image.width() as usize, image.height() as usize];
    ColorImage::from_rgba_unmultiplied(size, image.as_raw())
}

/// Whether it's dark lines or shapes with nothing around them.
fn is_dark(image: &ColorImage) -> bool {
    let (mut clear, mut light, mut seen) = (0.0, 0.0, 0.0);
    for p in &image.pixels {
        let alpha = f64::from(p.a()) / 255.0;
        clear += 1.0 - alpha;
        seen += alpha;
        // The brightest color counts, for pure red or blue to be light too. Premultiplied, so
        // each pixel counts by how much of it is seen.
        light += f64::from(p.r().max(p.g()).max(p.b())) / 255.0;
    }
    let all = image.pixels.len() as f64;
    seen > 0.0 && clear >= all * CLEAR && light / seen < DARK
}

fn read_svg(data: Vec<u8>) -> Result<Read, Refused> {
    let tree = parse_svg(&data)?;
    let size = pt(
        f64::from(tree.size().width()),
        f64::from(tree.size().height()),
    );
    let real = has_real_size(&data).then(|| size * MM_PER_CSS_PX);
    let inverted = draw_svg(&tree, JUDGED_AT).is_some_and(|i| is_dark(&i));
    Ok(Read {
        data: data.into(),
        size,
        real,
        inverted,
    })
}

fn parse_svg(data: &[u8]) -> Result<usvg::Tree, Refused> {
    if data.len() > MAX_SVG {
        return Err(Refused::TooLarge);
    }
    let text = std::str::from_utf8(data).map_err(|_why| Refused::Unknown)?;
    let options = usvg::roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let document = usvg::roxmltree::Document::parse_with_options(text, options)
        .map_err(|_why| Refused::Unknown)?;
    if document.root_element().tag_name().name() != "svg" {
        return Err(Refused::Unknown);
    }
    if elements(&document) > MAX_ELEMENTS {
        return Err(Refused::TooLarge);
    }
    usvg::Tree::from_xmltree(&document, &svg_options()).map_err(|e| {
        tracing::warn!("reading an SVG: {e}");
        Refused::Unreadable
    })
}

/// How many elements an SVG comes to once all that it repeats is drawn: a small file can
/// ask for billions.
fn elements(document: &usvg::roxmltree::Document<'_>) -> u64 {
    use usvg::roxmltree::Node;
    let mut named: HashMap<&str, Node<'_, '_>> = HashMap::new();
    for node in document.descendants() {
        if let Some(id) = node.attribute("id") {
            named.entry(id).or_insert(node);
        }
    }
    /// The names an attribute points to: `#name` or `url(#name)`.
    fn target(value: &str) -> Option<&str> {
        let name = value.split_once('#')?.1;
        Some(name.split([')', '"', '\'', ' ']).next().unwrap_or(name))
    }
    fn count<'a>(
        node: Node<'a, 'a>,
        named: &HashMap<&str, Node<'a, 'a>>,
        known: &mut HashMap<usvg::roxmltree::NodeId, u64>,
    ) -> u64 {
        if let Some(n) = known.get(&node.id()) {
            return *n;
        }
        // Should it lead back here, which SVG doesn't allow.
        known.insert(node.id(), 0);
        let mut sum = 1u64;
        for a in node.attributes() {
            for part in a.value().split(';') {
                if let Some(to) = target(part).and_then(|name| named.get(name)) {
                    sum = sum.saturating_add(count(*to, named, known));
                }
            }
        }
        for child in node.children().filter(Node::is_element) {
            sum = sum.saturating_add(count(child, named, known));
        }
        known.insert(node.id(), sum);
        sum
    }
    count(document.root_element(), &named, &mut HashMap::new())
}

/// Whether an SVG's size is in a unit of the real world, rather than pixels.
fn has_real_size(data: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(data) else {
        return false;
    };
    let options = usvg::roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let Ok(document) = usvg::roxmltree::Document::parse_with_options(text, options) else {
        return false;
    };
    let is_real = |name: &str| {
        let length = document.root_element().attribute(name).unwrap_or_default();
        ["mm", "cm", "in"]
            .iter()
            .any(|u| length.trim().ends_with(u))
    };
    is_real("width") && is_real("height")
}

/// Nothing outside the SVG itself is read, but the fonts Windows has.
fn svg_options() -> usvg::Options<'static> {
    static FONTS: LazyLock<Arc<usvg::fontdb::Database>> = LazyLock::new(|| {
        let mut fonts = usvg::fontdb::Database::new();
        fonts.load_system_fonts();
        Arc::new(fonts)
    });
    usvg::Options {
        fontdb: Arc::clone(&FONTS),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, data, _| {
                use usvg::ImageKind;
                let format = image::guess_format(&data).ok()?;
                let size = ImageReader::with_format(std::io::Cursor::new(&**data), format)
                    .into_dimensions()
                    .ok()?;
                if u64::from(size.0) * u64::from(size.1) * 4 > MAX_MEMORY {
                    return None;
                }
                match format {
                    image::ImageFormat::Png => Some(ImageKind::PNG(data)),
                    image::ImageFormat::Jpeg => Some(ImageKind::JPEG(data)),
                    image::ImageFormat::Gif => Some(ImageKind::GIF(data)),
                    image::ImageFormat::WebP => Some(ImageKind::WEBP(data)),
                    _ => None,
                }
            }),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    }
}

/// The SVG with a longest side of `level` pixels.
fn draw_svg(tree: &usvg::Tree, level: u32) -> Option<ColorImage> {
    let (w, h) = (tree.size().width(), tree.size().height());
    let scale = level as f32 / w.max(h);
    let side = |s: f32| (s * scale).round().clamp(1.0, LARGEST as f32) as u32;
    let (width, height) = (side(w), side(h));
    let mut pixels = tiny_skia::Pixmap::new(width, height)?;
    let scale = tiny_skia::Transform::from_scale(width as f32 / w, height as f32 / h);
    resvg::render(tree, scale, &mut pixels.as_mut());
    let size = [width as usize, height as usize];
    Some(ColorImage::from_rgba_premultiplied(size, pixels.data()))
}

fn draw(data: &[u8], level: u32, inverted: bool) -> Option<ColorImage> {
    let mut image = if image::guess_format(data).is_ok() {
        premultiplied(&shrunk(decode(data).ok()?, level).to_rgba8())
    } else {
        draw_svg(&parse_svg(data).ok()?, level)?
    };
    if inverted {
        for p in &mut image.pixels {
            let [r, g, b, a] = p.to_array();
            // Premultiplied: full light is as much as is seen.
            let flip = |c: u8| a.saturating_sub(c);
            *p = Color32::from_rgba_premultiplied(flip(r), flip(g), flip(b), a);
        }
    }
    guard_transparent(&mut image);
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svg(inside: &str) -> Vec<u8> {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="900mm" height="2100mm" viewBox="0 0 90 210">{inside}</svg>"#
        )
        .into_bytes()
    }

    #[test]
    fn black_lines_are_shown_light_at_their_real_size() {
        let door = svg(r#"<rect x="5" y="5" width="80" height="200" fill="none" stroke="black"/>"#);
        let read = read_svg(door).unwrap();
        assert!(read.inverted);
        let real = read.real.unwrap();
        assert!(real.dist(pt(900.0, 2100.0)) < 0.1, "{real:?}");
        let image = draw(&read.data, 210, true).unwrap();
        assert_eq!(image.size, [90, 210]);
        assert!(image.pixels.iter().any(|p| p.r() > 100));
    }

    #[test]
    fn clear_parts_of_a_png_and_a_gif_stay_clear() {
        let mut picture = RgbaImage::new(8, 4);
        picture.put_pixel(1, 1, image::Rgba([250, 0, 0, 255]));
        for format in [image::ImageFormat::Png, image::ImageFormat::Gif] {
            let mut data = std::io::Cursor::new(Vec::new());
            picture.write_to(&mut data, format).unwrap();
            let read = read_bitmap(data.into_inner()).unwrap();
            assert!(!read.inverted);
            let image = draw(&read.data, 64, false).unwrap();
            assert_eq!(image.size, [8, 4]);
            assert!(image.pixels[0].a() <= 1, "{format:?}");
            assert!(image.pixels[9].a() == 255 && image.pixels[9].r() > 200);
        }
    }

    #[test]
    fn a_large_picture_is_made_smaller() {
        let mut data = std::io::Cursor::new(Vec::new());
        let long = DynamicImage::new_rgb8(LARGEST * 2, 10);
        long.write_to(&mut data, image::ImageFormat::Png).unwrap();
        let read = read_bitmap(data.into_inner()).unwrap();
        assert_eq!(read.size, pt(f64::from(LARGEST * 2), 10.0));
        assert_eq!(decode(&read.data).unwrap().width(), LARGEST);
    }

    #[test]
    fn a_picture_that_claims_to_be_huge_is_refused() {
        // A PNG's first bytes, saying 60,000 pixels each way.
        let mut data = std::io::Cursor::new(Vec::new());
        DynamicImage::new_rgb8(1, 1)
            .write_to(&mut data, image::ImageFormat::Png)
            .unwrap();
        let mut data = data.into_inner();
        for at in [16, 20] {
            data[at..at + 4].copy_from_slice(&60_000u32.to_be_bytes());
        }
        let crc = crc32fast::hash(&data[12..29]).to_be_bytes();
        data[29..33].copy_from_slice(&crc);
        assert_eq!(read_bitmap(data).unwrap_err(), Refused::TooLarge);
    }

    #[test]
    fn an_svg_that_repeats_itself_without_end_is_refused() {
        let mut inside = r#"<g id="a0"><rect width="1" height="1"/></g>"#.to_owned();
        for i in 1..12 {
            let ten = format!(r##"<use href="#a{}"/>"##, i - 1).repeat(10);
            inside += &format!(r#"<g id="a{i}">{ten}</g>"#);
        }
        assert_eq!(read_svg(svg(&inside)).unwrap_err(), Refused::TooLarge);
        // Leading back to itself is no reason to hang.
        let round = svg(r##"<g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g>"##);
        let _ = read_svg(round);
        for other in [&b"hello"[..], b"<html/>", b"\xff\xfe"] {
            assert_eq!(read_svg(other.to_vec()).unwrap_err(), Refused::Unknown);
        }
    }

    #[test]
    fn an_svg_reads_no_other_file() {
        let folder = std::env::temp_dir().join(format!("ophanim-svg-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let other = folder.join("other.png");
        let red = RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]));
        red.save(&other).unwrap();
        let inside = format!(
            r#"<image width="90" height="210" href="{}"/>"#,
            other.display()
        );
        let image = draw(&svg(&inside), 64, false).unwrap();
        assert!(image.pixels.iter().all(|p| p.a() <= 1));
        let _ = std::fs::remove_dir_all(folder);
    }
}
