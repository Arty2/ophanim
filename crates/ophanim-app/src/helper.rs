//! The helper: Ophanim's own exe, started again to read or draw one picture.
//!
//! Pictures come from anywhere, and a small file can ask for endless work or memory. Here
//! that takes down only the helper, which `pictures.rs` gives limited memory and time.
//! It gets the picture on its standard input and answers on its output, and does nothing
//! else.

use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use egui::{Color32, ColorImage};
use hayro_svg::hayro_interpret::InterpreterSettings;
use hayro_svg::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro_svg::{RenderCache, SvgRenderSettings, convert};
use image::RgbaImage;
use image::{AnimationDecoder, DynamicImage, ImageDecoder as _, ImageFormat, ImageReader};
use ophanim_core::cutout;
use ophanim_core::form::{Form, Wrong};
use ophanim_core::plan;
use resvg::{tiny_skia, usvg};
use serde::{Deserialize, Serialize};

use crate::icons::guard_transparent;
use crate::video;

/// The first argument that makes Ophanim the helper.
pub const ARGUMENT: &str = "--picture-helper";
/// The longest side a picture is kept and drawn at, pixels: more than the widest
/// projection shows.
pub const LARGEST: u32 = 4096;
/// The most memory reading one may take: a hundred megapixels.
const MAX_MEMORY: u64 = 512 << 20;
/// The largest SVG file, and the most elements it may come to with everything it repeats: a dense
/// plan has some hundred thousand lines.
const MAX_SVG: usize = 64 << 20;
const MAX_ELEMENTS: u64 = 1_000_000;
/// SVGs nest, and reading them does too.
const STACK: usize = 64 << 20;
/// How far into a PDF its first words may be: some have others' before them.
const PDF_START: usize = 1024;
/// How a page's SVG starts a group that's clipped, and ends one.
const GROUP: &str = "    <g";
const CLIPPED: &str = "    <g clip-path=\"";
const CLOSED: &str = "    </g>\n";
/// How it says that something mixes with what's behind it, that it's a line, and how wide.
const MIXES: &str = "mix-blend-mode";
const STROKED: &str = " stroke=\"";
const WIDTH: &str = " stroke-width=\"";
/// The thinnest line of a page, points: about the thinnest pen.
const HAIRLINE: f64 = 0.25;
const JPEG_QUALITY: u8 = 92;
/// The most memory a moving picture's frames take once they're drawn; larger ones are made
/// smaller.
const MAX_FILM: usize = 96 << 20;
/// The most frames of one, and how long reading them may take: the rest is left out.
const MAX_FRAMES: usize = 1000;
const FILM_PATIENCE: Duration = Duration::from_secs(10);
/// A frame shows at least this long, milliseconds. Files that say less mean "soon", and
/// browsers show those this long too.
const SOONEST: u32 = 20;
const SOON: u32 = 100;
/// The largest exported PNG, pixels. An inverted picture over all of it needs that three
/// times over while it's drawn, which must fit in the helper's memory beside the picture.
const MAX_EXPORT: f64 = 64e6;
/// Millimetres in a CSS pixel, which SVG's lengths are in.
const MM_PER_CSS_PX: f64 = 25.4 / 96.0;

/// The size the darkness of a picture is judged at, pixels.
const JUDGED_AT: u32 = 128;
/// A picture is inverted if at least this part of it is clear, and the rest darker than
/// this, of 1: black lines on nothing, which a projector can't show.
const CLEAR: f64 = 0.05;
const DARK: f64 = 0.3;

/// What to do with the picture.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Task {
    /// Check it, and make it smaller if it's very large.
    Read,
    /// Draw it with a longest side of `level` pixels.
    Draw { level: u32, inverted: bool },
    /// Draw a part of it, as parts of all of it from its top left, with so many pixels.
    Part {
        from: [f64; 2],
        to: [f64; 2],
        size: [u32; 2],
        inverted: bool,
    },
    /// Make its background clear.
    CutOut,
    /// Read a 3D file of the kind with this extension.
    Form { kind: String },
    /// Count the pages of a PDF.
    Pages,
    /// Make an SVG of a page of a PDF, counted from nothing.
    Page { page: usize },
    /// Draw every frame of a moving one.
    Frames { level: u32, inverted: bool },
    /// Make the still that stands for a video. It gets the file's path, not its bytes: they may
    /// be gigabytes.
    Still,
    /// Give the frames of one, no longer than `level` pixels, until it's ended.
    Video { level: u32 },
    /// Make a PNG this wide of an SVG that Ophanim exports.
    Png { width: u32 },
}

/// Why a picture wasn't placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refused {
    Unreadable,
    /// Not a picture, or not of a kind that's known.
    Unknown,
    TooLarge,
    TooSlow,
    /// A video on another computer.
    Elsewhere,
    /// A 3D file with nothing in it that can be read.
    NoForm,
    /// A PDF that asks for a password.
    Locked,
    /// It has no plain background to remove.
    Busy,
    /// Its background can't be removed: it moves, or it's an SVG.
    NotStill,
}

/// What's known of a picture that was read.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct About {
    /// Its width and height, pixels: its proportions.
    pub size: [f64; 2],
    /// The size it says it is, millimetres.
    pub real: Option<[f64; 2]>,
    pub inverted: bool,
}

/// The first line of the answer. What it speaks of follows.
#[derive(Debug, Serialize, Deserialize)]
pub enum Answer {
    Refused(Refused),
    /// The picture's bytes, if they aren't the ones that were given.
    Read(About),
    /// What a 3D file has in it, as a drawing keeps it.
    Form,
    /// How many pages there are.
    Pages(usize),
    /// The page's SVG.
    Page(About),
    /// The pixels: red, green, blue and alpha, premultiplied.
    Drawn {
        size: [usize; 2],
        moves: bool,
    },
    /// Every frame's pixels, one after the other, and how long each shows, milliseconds.
    Frames {
        size: [usize; 2],
        delays: Vec<u32>,
    },
    /// Each frame's pixels, after when it's due.
    Video {
        size: [usize; 2],
    },
    /// The PNG's bytes.
    Png,
}

/// Does the task, and nothing else. `main` calls it instead of starting the app.
pub fn run(task: Option<&str>) -> anyhow::Result<()> {
    ophanim_win::helper::fail_quietly();
    let task: Task = serde_json::from_str(task.unwrap_or_default())?;
    let mut data = Vec::new();
    std::io::stdin().lock().read_to_end(&mut data)?;
    // A panic is only a picture that can't be read: the app hears of it by no answer.
    std::panic::set_hook(Box::new(|_| {}));
    if let Task::Video { level } = task {
        // It ends with an error once nobody reads it any more.
        return video::stream(&data, level, &mut std::io::stdout().lock());
    }
    let work = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || answer(task, data))?;
    let Ok((answer, data)) = work.join() else {
        anyhow::bail!("the picture can't be read");
    };
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, &answer)?;
    out.write_all(b"\n")?;
    out.write_all(&data)?;
    out.flush()?;
    Ok(())
}

fn answer(task: Task, data: Vec<u8>) -> (Answer, Vec<u8>) {
    let refused = |why| (Answer::Refused(why), Vec::new());
    match task {
        Task::Read => match read(&data) {
            Ok(Read { about, data }) => (Answer::Read(about), data.unwrap_or_default()),
            Err(why) => refused(why),
        },
        Task::Draw { level, inverted } => match draw(&data, level.clamp(1, LARGEST), inverted) {
            Some(image) => {
                let size = image.size;
                let moves = moves(&data);
                (Answer::Drawn { size, moves }, bytes([image]))
            }
            None => refused(Refused::Unreadable),
        },
        Task::Part {
            from,
            to,
            size,
            inverted,
        } => match draw_part(&data, (from, to), size, inverted) {
            Some(image) => {
                let size = image.size;
                (Answer::Drawn { size, moves: false }, bytes([image]))
            }
            None => refused(Refused::Unreadable),
        },
        Task::CutOut => match cut_out(&data) {
            Ok((about, png)) => (Answer::Read(about), png),
            Err(why) => refused(why),
        },
        Task::Form { kind } => match Form::read(&data, &kind) {
            Ok(form) => (Answer::Form, form.to_bytes()),
            Err(Wrong::TooLarge) => refused(Refused::TooLarge),
            Err(Wrong::Unreadable | Wrong::Empty) => refused(Refused::NoForm),
        },
        Task::Pages => match open_pdf(data) {
            Ok(pdf) => (Answer::Pages(pdf.pages().len()), Vec::new()),
            Err(why) => refused(why),
        },
        Task::Page { page } => match read_page(data, page) {
            Ok((about, svg)) => (Answer::Page(about), svg),
            Err(why) => refused(why),
        },
        Task::Frames { level, inverted } => {
            match frames(&data, level.clamp(1, LARGEST), inverted, MAX_FILM) {
                Some((images, delays)) => {
                    let size = images[0].size;
                    (Answer::Frames { size, delays }, bytes(images))
                }
                None => refused(Refused::Unreadable),
            }
        }
        Task::Still => match video::still(&data) {
            Ok((about, still)) => (Answer::Read(about), still),
            Err(why) => refused(why),
        },
        Task::Video { .. } => refused(Refused::Unreadable),
        Task::Png { width } => match export(&data, width) {
            Ok(png) => (Answer::Png, png),
            Err(why) => refused(why),
        },
    }
}

fn bytes(images: impl IntoIterator<Item = ColorImage>) -> Vec<u8> {
    let mut bytes = Vec::new();
    for image in images {
        bytes.extend(image.pixels.iter().flat_map(Color32::to_array));
    }
    bytes
}

#[derive(Debug)]
struct Read {
    about: About,
    /// It, made smaller.
    data: Option<Vec<u8>>,
}

fn read(data: &[u8]) -> Result<Read, Refused> {
    if image::guess_format(data).is_ok() {
        read_bitmap(data)
    } else {
        read_svg(data)
    }
}

fn read_bitmap(data: &[u8]) -> Result<Read, Refused> {
    let full = decode(data)?;
    let size = [f64::from(full.width()), f64::from(full.height())];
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
        written.map_err(|_why| Refused::Unreadable)?;
        (Some(out.into_inner()), small)
    } else {
        (None, full)
    };
    let inverted = has_alpha && is_dark(&premultiplied(&shrunk(image, JUDGED_AT).to_rgba8()));
    let about = About {
        size,
        real: None,
        inverted,
    };
    Ok(Read { about, data })
}

/// A PNG of a picture without its background.
fn cut_out(data: &[u8]) -> Result<(About, Vec<u8>), Refused> {
    if image::guess_format(data).is_err() || moves(data) {
        return Err(Refused::NotStill);
    }
    let mut image = shrunk(decode(data)?, LARGEST).to_rgba8();
    let wide = image.width() as usize;
    let (pixels, _) = image.as_chunks_mut::<4>();
    if !cutout::cut_out(pixels, wide) {
        return Err(Refused::Busy);
    }
    let about = About {
        size: [f64::from(image.width()), f64::from(image.height())],
        real: None,
        inverted: false,
    };
    let image = DynamicImage::ImageRgba8(image);
    let mut out = std::io::Cursor::new(Vec::new());
    let written = image.write_to(&mut out, ImageFormat::Png);
    written.map_err(|_why| Refused::Unreadable)?;
    // Black lines were on white, and can't be seen on nothing.
    let inverted = is_dark(&premultiplied(&shrunk(image, JUDGED_AT).to_rgba8()));
    Ok((About { inverted, ..about }, out.into_inner()))
}

/// Reads a bitmap within the limits, the right way up: photographs say how the camera was
/// held.
fn decode(data: &[u8]) -> Result<DynamicImage, Refused> {
    use image::ImageError;
    let refused = |e: ImageError| match e {
        ImageError::Limits(_) => Refused::TooLarge,
        ImageError::Unsupported(_) => Refused::Unknown,
        _ => Refused::Unreadable,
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

/// Whether a picture's pixels are the way up it's shown.
fn is_upright(data: &[u8]) -> bool {
    let reader = ImageReader::new(std::io::Cursor::new(data)).with_guessed_format();
    let decoder = reader.ok().and_then(|r| r.into_decoder().ok());
    let turn = decoder.and_then(|mut d| d.orientation().ok());
    turn.is_none_or(|turn| turn == image::metadata::Orientation::NoTransforms)
}

/// No longer than `most` on its longest side.
fn shrunk(image: DynamicImage, most: u32) -> DynamicImage {
    if image.width().max(image.height()) <= most {
        return image;
    }
    image.thumbnail(most, most)
}

fn exactly(image: DynamicImage, (w, h): (u32, u32)) -> DynamicImage {
    if (image.width(), image.height()) == (w, h) {
        return image;
    }
    image.thumbnail_exact(w, h)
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

fn read_svg(data: &[u8]) -> Result<Read, Refused> {
    let tree = parse_svg(data)?;
    let size = [tree.size().width(), tree.size().height()].map(f64::from);
    let real = has_real_size(data).then(|| size.map(|side| side * MM_PER_CSS_PX));
    let inverted = draw_svg(&tree, JUDGED_AT).is_some_and(|i| is_dark(&i));
    let about = About {
        size,
        real,
        inverted,
    };
    Ok(Read { about, data: None })
}

fn open_pdf(data: Vec<u8>) -> Result<Pdf, Refused> {
    let start = &data[..data.len().min(PDF_START)];
    if !start.windows(4).any(|w| w == b"%PDF") {
        return Err(Refused::Unknown);
    }
    Pdf::new(data).map_err(|why| match why {
        LoadPdfError::Decryption(DecryptionError::PasswordProtected) => Refused::Locked,
        _ => Refused::Unreadable,
    })
}

/// A page as an SVG.
fn read_page(data: Vec<u8>, page: usize) -> Result<(About, Vec<u8>), Refused> {
    let pdf = open_pdf(data)?;
    let page = pdf.pages().get(page).ok_or(Refused::Unreadable)?;
    let (w, h) = page.render_dimensions();
    let unit = page.raw().get::<f32>(b"UserUnit").map_or(1.0, f64::from);
    let paper = plan::paper([w, h].map(f64::from), unit).ok_or(Refused::Unreadable)?;
    let svg = convert(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &SvgRenderSettings::default(),
    );
    let svg = tidied(&svg);
    let read = parse_svg_with(svg.as_bytes(), false)?;
    // Without a word, the page would seem to be empty.
    if read.has_left_out.load(Ordering::Relaxed) {
        return Err(Refused::TooLarge);
    }
    let tree = read.tree;
    let about = About {
        size: [tree.size().width(), tree.size().height()].map(f64::from),
        real: Some([paper.x, paper.y]),
        inverted: draw_svg(&tree, JUDGED_AT).is_some_and(|i| is_light(&i)),
    };
    Ok((about, svg.into_bytes()))
}

/// A page has a group for each line that's clipped. Those that follow one another with the same
/// clip become one here: a plan is a third as large then, and drawn far sooner. Its lines are
/// made wide enough to be seen.
fn tidied(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    // The last group at the top, whether it was just closed, where the one that joined it last
    // starts, and whether what's in it mixes with what's behind it, which it has to itself.
    let (mut group, mut closed, mut seam, mut mixes) = ("", false, None, false);
    for line in svg.split_inclusive('\n') {
        if line.starts_with(CLIPPED) && line == group && closed && !mixes {
            out.truncate(out.len() - CLOSED.len());
            seam = Some(out.len());
            closed = false;
            continue;
        }
        if line.starts_with(GROUP) {
            (group, seam, mixes) = (line, None, false);
        }
        if line.contains(MIXES) {
            mixes = true;
            if let Some(seam) = seam.take() {
                out.insert_str(seam, &format!("{CLOSED}{group}"));
            }
        }
        closed = line == CLOSED;
        match wide_enough(line) {
            Some(line) => out += &line,
            None => out += line,
        }
    }
    out
}

/// A line of a page's SVG, if what it draws has a thinner line than [`HAIRLINE`]. Nothing says
/// how wide a line of no width is in a PDF, but that it's seen; in an SVG it's not.
fn wide_enough(line: &str) -> Option<String> {
    let value = |name: &str, end: char| {
        let from = line.find(name)? + name.len();
        let long = line[from..].find(end)?;
        Some(&line[from..from + long])
    };
    let limit = line.find(STROKED)?;
    let width = value(WIDTH, '"');
    let numbers = |s: &str| -> Vec<f64> { s.split(' ').filter_map(|n| n.parse().ok()).collect() };
    let area = if let Some(matrix) = value(" transform=\"matrix(", ')') {
        let [a, b, c, d, ..] = numbers(matrix)[..] else {
            return None;
        };
        a * d - b * c
    } else if let Some(scale) = value(" transform=\"scale(", ')') {
        match numbers(scale)[..] {
            [x, y] => x * y,
            [both] => both * both,
            _ => return None,
        }
    } else {
        1.0
    };
    let scale = area.abs().sqrt();
    let wide = width.map_or(Some(1.0), |w| w.parse::<f64>().ok())?;
    let least = HAIRLINE / scale;
    if wide >= least || !least.is_finite() {
        return None;
    }
    let was = width.map_or_else(String::new, |w| format!("{WIDTH}{w}\""));
    let (before, after) = line.split_at(limit);
    let [before, after] =
        [before, after].map(|s| s.replacen(&was, "", usize::from(!was.is_empty())));
    Some(format!("{before}{WIDTH}{least}\"{after}"))
}

/// Whether a page is light once it's on white paper, as nearly all are.
fn is_light(image: &ColorImage) -> bool {
    let light = |p: &Color32| {
        let paper = 255 - u32::from(p.a());
        u32::from(p.r().max(p.g()).max(p.b())) + paper
    };
    let all: u32 = image.pixels.iter().map(light).sum();
    f64::from(all) > image.pixels.len() as f64 * 255.0 / 2.0
}

fn parse_svg(data: &[u8]) -> Result<usvg::Tree, Refused> {
    Ok(parse_svg_with(data, false)?.tree)
}

struct Svg {
    tree: usvg::Tree,
    /// Whether a picture in it was too large.
    has_left_out: Arc<AtomicBool>,
}

/// `is_export` for what Ophanim itself wrote: it may be large, as every picture is in it, and
/// SVGs may be in it too.
fn parse_svg_with(data: &[u8], is_export: bool) -> Result<Svg, Refused> {
    if data.len() > MAX_SVG && !is_export {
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
    if elements(&document) > MAX_ELEMENTS && !is_export {
        return Err(Refused::TooLarge);
    }
    let has_left_out = Arc::default();
    let options = svg_options(text, is_export, Arc::clone(&has_left_out));
    let tree = usvg::Tree::from_xmltree(&document, &options).map_err(|_why| Refused::Unreadable)?;
    Ok(Svg { tree, has_left_out })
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

/// Nothing outside the SVG itself is read, but the fonts Windows has, if it has text.
fn svg_options(text: &str, is_export: bool, left_out: Arc<AtomicBool>) -> usvg::Options<'static> {
    let mut fonts = usvg::fontdb::Database::new();
    if text.contains("text") {
        fonts.load_system_fonts();
    }
    usvg::Options {
        fontdb: Arc::new(fonts),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(move |_, data, _| {
                use usvg::ImageKind;
                let Ok(format) = image::guess_format(&data) else {
                    // One in another only where Ophanim put it there: never without end.
                    return is_export
                        .then(|| parse_svg(&data).ok())
                        .flatten()
                        .map(ImageKind::SVG);
                };
                let size = ImageReader::with_format(std::io::Cursor::new(&**data), format)
                    .into_dimensions()
                    .ok()?;
                if u64::from(size.0) * u64::from(size.1) * 4 > MAX_MEMORY {
                    left_out.store(true, Ordering::Relaxed);
                    return None;
                }
                let as_png = || {
                    let mut png = std::io::Cursor::new(Vec::new());
                    let read = decode(&data).ok()?;
                    read.write_to(&mut png, ImageFormat::Png).ok()?;
                    Some(ImageKind::PNG(Arc::new(png.into_inner())))
                };
                // resvg doesn't read which way up a photo is.
                if !is_upright(&data) {
                    return as_png();
                }
                match format {
                    image::ImageFormat::Png => Some(ImageKind::PNG(data)),
                    image::ImageFormat::Jpeg => Some(ImageKind::JPEG(data)),
                    image::ImageFormat::Gif => Some(ImageKind::GIF(data)),
                    image::ImageFormat::WebP => Some(ImageKind::WEBP(data)),
                    // resvg doesn't read these.
                    image::ImageFormat::Bmp => as_png(),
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
    crate::render::render(tree, scale, &mut pixels.as_mut());
    let size = [width as usize, height as usize];
    Some(ColorImage::from_rgba_premultiplied(size, pixels.data()))
}

/// So much of an SVG, with so many pixels.
fn draw_part(
    data: &[u8],
    (from, to): ([f64; 2], [f64; 2]),
    size: [u32; 2],
    inverted: bool,
) -> Option<ColorImage> {
    let is_part = |v: f64| (0.0..=1.0).contains(&v);
    let is_sound = from.iter().chain(&to).all(|v| is_part(*v))
        && from[0] < to[0]
        && from[1] < to[1]
        && size.iter().all(|s| (1..=LARGEST).contains(s));
    if !is_sound {
        return None;
    }
    let tree = parse_svg(data).ok()?;
    let mut pixels = tiny_skia::Pixmap::new(size[0], size[1])?;
    let all = [tree.size().width(), tree.size().height()].map(f64::from);
    let scale = |i: usize| f64::from(size[i]) / ((to[i] - from[i]) * all[i]);
    let start = |i: usize| -from[i] * all[i] * scale(i);
    let place = tiny_skia::Transform::from_row(
        scale(0) as f32,
        0.0,
        0.0,
        scale(1) as f32,
        start(0) as f32,
        start(1) as f32,
    );
    crate::render::render(&tree, place, &mut pixels.as_mut());
    let size = size.map(|s| s as usize);
    let mut image = ColorImage::from_rgba_premultiplied(size, pixels.data());
    finish(&mut image, inverted);
    Some(image)
}

fn draw(data: &[u8], level: u32, inverted: bool) -> Option<ColorImage> {
    let mut image = if image::guess_format(data).is_ok() {
        premultiplied(&shrunk(decode(data).ok()?, level).to_rgba8())
    } else {
        draw_svg(&parse_svg(data).ok()?, level)?
    };
    finish(&mut image, inverted);
    Some(image)
}

/// Makes it ready to show.
fn finish(image: &mut ColorImage, inverted: bool) {
    if inverted {
        for p in &mut image.pixels {
            let [r, g, b, a] = p.to_array();
            // Premultiplied: full light is as much as is seen.
            let flip = |c: u8| a.saturating_sub(c);
            *p = Color32::from_rgba_premultiplied(flip(r), flip(g), flip(b), a);
        }
    }
    guard_transparent(image);
}

/// Goes through the frames of a picture that may move; `None` if it's of a kind that never
/// does.
fn film(data: &[u8]) -> Option<image::Frames<'_>> {
    use image::codecs::{gif, png, webp};
    let source = std::io::Cursor::new(data);
    let limits = || {
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(MAX_MEMORY);
        limits
    };
    // Each frame has the size of all of it.
    let fits = |(w, h): (u32, u32)| u64::from(w) * u64::from(h) * 4 <= MAX_MEMORY / 2;
    match image::guess_format(data).ok()? {
        ImageFormat::Gif => {
            let mut d = gif::GifDecoder::new(source).ok()?;
            d.set_limits(limits()).ok()?;
            fits(d.dimensions()).then(|| d.into_frames())
        }
        ImageFormat::WebP => {
            let mut d = webp::WebPDecoder::new(source).ok()?;
            d.set_limits(limits()).ok()?;
            (d.has_animation() && fits(d.dimensions())).then(|| d.into_frames())
        }
        ImageFormat::Png => {
            let d = png::PngDecoder::with_limits(source, limits()).ok()?;
            if !d.is_apng().ok()? || !fits(d.dimensions()) {
                return None;
            }
            Some(d.apng().ok()?.into_frames())
        }
        _ => None,
    }
}

fn moves(data: &[u8]) -> bool {
    // A GIF doesn't say: it does if there's a second one.
    film(data).is_some_and(|f| f.take(2).filter(Result::is_ok).count() == 2)
}

/// Every frame, all as large as they can be within `most` bytes, and how long each
/// shows.
fn frames(
    data: &[u8],
    level: u32,
    inverted: bool,
    most: usize,
) -> Option<(Vec<ColorImage>, Vec<u32>)> {
    let since = Instant::now();
    // All frames are as large as each other.
    let mut size: Option<(u32, u32)> = None;
    let mut images: Vec<DynamicImage> = Vec::new();
    let mut delays = Vec::new();
    for frame in film(data)?.take(MAX_FRAMES) {
        // One that breaks off shows as far as it goes.
        let Ok(frame) = frame else {
            break;
        };
        let shows = Duration::from(frame.delay()).as_millis();
        let shows = u32::try_from(shows).unwrap_or(u32::MAX);
        delays.push(if shows < SOONEST { SOON } else { shows });
        let frame = DynamicImage::ImageRgba8(frame.into_buffer());
        let to = *size.get_or_insert_with(|| {
            let small = shrunk(frame.clone(), level);
            (small.width(), small.height())
        });
        images.push(exactly(frame, to));
        if images[0].as_bytes().len() * images.len() > most {
            let half = (to.0.div_ceil(2), to.1.div_ceil(2));
            size = Some(half);
            for image in &mut images {
                *image = exactly(std::mem::take(image), half);
            }
        }
        if since.elapsed() > FILM_PATIENCE {
            break;
        }
    }
    if images.is_empty() {
        return None;
    }
    let images = images.into_iter().map(|image| {
        let mut image = premultiplied(&image.into_rgba8());
        finish(&mut image, inverted);
        image
    });
    Some((images.collect(), delays))
}

/// A PNG of an SVG that Ophanim wrote, as wide as asked for or as fits.
fn export(svg: &[u8], width: u32) -> Result<Vec<u8>, Refused> {
    let tree = parse_svg_with(svg, true)?.tree;
    let (w, h) = (
        f64::from(tree.size().width()),
        f64::from(tree.size().height()),
    );
    let scale = (f64::from(width) / w).min((MAX_EXPORT / (w * h)).sqrt());
    let side = |s: f64| (s * scale).round().max(1.0) as u32;
    let (width, height) = (side(w), side(h));
    let mut pixels = tiny_skia::Pixmap::new(width, height).ok_or(Refused::TooLarge)?;
    let scale = tiny_skia::Transform::from_scale(
        (f64::from(width) / w) as f32,
        (f64::from(height) / h) as f32,
    );
    crate::render::render(&tree, scale, &mut pixels.as_mut());
    pixels.encode_png().map_err(|_why| Refused::Unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ophanim_core::geom::pt;

    fn svg(inside: &str) -> Vec<u8> {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="900mm" height="2100mm" viewBox="0 0 90 210">{inside}</svg>"#
        )
        .into_bytes()
    }

    #[test]
    fn black_lines_are_shown_light_at_their_real_size() {
        let door = svg(r#"<rect x="5" y="5" width="80" height="200" fill="none" stroke="black"/>"#);
        let read = read_svg(&door).unwrap();
        assert!(read.about.inverted);
        let [w, h] = read.about.real.unwrap();
        let real = pt(w, h);
        assert!(real.dist(pt(900.0, 2100.0)) < 0.1, "{real:?}");
        let image = draw(&door, 210, true).unwrap();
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
            let data = data.into_inner();
            assert!(!read(&data).unwrap().about.inverted);
            let image = draw(&data, 64, false).unwrap();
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
        let read = read_bitmap(&data.into_inner()).unwrap();
        assert_eq!(read.about.size, [f64::from(LARGEST * 2), 10.0]);
        assert_eq!(decode(&read.data.unwrap()).unwrap().width(), LARGEST);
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
        assert_eq!(read_bitmap(&data).unwrap_err(), Refused::TooLarge);
    }

    #[test]
    fn an_svg_that_repeats_itself_without_end_is_refused() {
        let mut inside = r#"<g id="a0"><rect width="1" height="1"/></g>"#.to_owned();
        for i in 1..12 {
            let ten = format!(r##"<use href="#a{}"/>"##, i - 1).repeat(10);
            inside += &format!(r#"<g id="a{i}">{ten}</g>"#);
        }
        assert_eq!(read_svg(&svg(&inside)).unwrap_err(), Refused::TooLarge);
        // Leading back to itself is no reason to hang.
        let round = svg(r##"<g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g>"##);
        let _ = read_svg(&round);
        for other in [&b"hello"[..], b"<html/>", b"\xff\xfe"] {
            assert_eq!(read_svg(other).unwrap_err(), Refused::Unknown);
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

    /// A PDF with a page for each content, A4 upright; `more` goes into every page.
    fn pdf(pages: &[&str], more: &str) -> Vec<u8> {
        let kids: String = (0..pages.len())
            .map(|i| format!("{} 0 R ", 3 + 2 * i))
            .collect();
        let mut objects = vec![
            "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
            format!("<</Type/Pages/Count {}/Kids[{kids}]>>", pages.len()),
        ];
        for (i, page) in pages.iter().enumerate() {
            objects.push(format!(
                "<</Type/Page/Parent 2 0 R/MediaBox[0 0 595.28 841.89]/Contents {} 0 R{more}>>",
                4 + 2 * i,
            ));
            let long = page.len();
            objects.push(format!("<</Length {long}>>stream\n{page}\nendstream"));
        }
        let mut out = "%PDF-1.4\n".to_owned();
        let mut starts = String::new();
        for (i, object) in objects.iter().enumerate() {
            starts += &format!("{:010} 00000 n \n", out.len());
            out += &format!("{} 0 obj\n{object}\nendobj\n", i + 1);
        }
        let (count, start) = (objects.len() + 1, out.len());
        out += &format!(
            "xref\n0 {count}\n0000000000 65535 f \n{starts}\
             trailer<</Size {count}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF",
        );
        out.into_bytes()
    }

    #[test]
    fn a_page_of_a_pdf_is_shown_white_on_black_and_knows_its_paper() {
        let lines = "2 w 100 100 m 400 100 l S";
        // Some programs paint the paper too.
        let painted = "1 g 0 0 595.28 841.89 re f 0 g 100 100 200 2 re f";
        let night = "0 g 0 0 595.28 841.89 re f 1 g 100 100 200 2 re f";
        let file = pdf(&[lines, painted, night], "");
        for (page, inverted) in [(0, true), (1, true), (2, false)] {
            let (about, svg) = read_page(file.clone(), page).unwrap();
            assert_eq!(about.inverted, inverted, "{page}");
            let [w, h] = about.real.unwrap();
            assert!(pt(w, h).dist(pt(210.0, 297.0)) < 0.1);
            assert!(draw(&svg, 64, inverted).is_some());
        }
        assert_eq!(open_pdf(file.clone()).unwrap().pages().len(), 3);
        assert_eq!(read_page(file, 3).unwrap_err(), Refused::Unreadable);
        let large = pdf(&[lines], "/UserUnit 10");
        let (about, _) = read_page(large, 0).unwrap();
        assert!((about.real.unwrap()[0] - 2100.0).abs() < 1.0);
    }

    #[test]
    fn what_is_no_pdf_is_refused() {
        for (bad, why) in [
            (&b"hello"[..], Refused::Unknown),
            (b"%PDF-1.4", Refused::Unreadable),
            (b"%PDF-1.4\ntrailer<</Root 1 0 R>>", Refused::Unreadable),
        ] {
            assert_eq!(read_page(bad.to_vec(), 0).unwrap_err(), why);
        }
    }

    #[test]
    fn lines_with_the_same_clip_are_drawn_together() {
        let lines = "100 100 m 400 100 l S 100 200 m 400 200 l S ".repeat(50);
        let clipped = format!("q 50 50 200 700 re W n {lines} Q {lines}");
        let (_, svg) = read_page(pdf(&[&clipped], ""), 0).unwrap();
        let text = String::from_utf8(svg.clone()).unwrap();
        assert_eq!(text.matches("<g clip-path").count(), 1);
        assert_eq!(text.matches("</g>").count(), 1);
        let others = format!("{CLIPPED}a\">\n{CLOSED}{GROUP} opacity=\".5\">\n{CLOSED}");
        let twice = others.repeat(2);
        assert_eq!(tidied(&twice), twice);
        // Far closer than the page, where a layer for each clip would take gigabytes.
        let part = draw_part(&svg, ([0.4, 0.75], [0.44, 0.77]), [2048, 1448], false);
        assert!(part.is_some_and(|p| p.pixels.iter().any(|p| p.a() > 0)));
    }

    #[test]
    fn the_thinnest_lines_of_a_page_are_seen() {
        for lines in [
            "0 w 100 300 m 400 300 l S",
            ".01 0 0 .01 0 0 cm 9 w 0 0 50000 9000 re S",
        ] {
            let (_, svg) = read_page(pdf(&[lines], ""), 0).unwrap();
            let image = draw(&svg, 842, false).unwrap();
            let most = image.pixels.iter().map(Color32::a).max();
            // Faint, at a quarter of a pixel, but there.
            assert!(most > Some(20), "{most:?} {lines}");
        }
        let line = "        <path d=\"M0,0\" stroke-width=\"2\" stroke=\"#000000\"/>\n";
        assert_eq!(wide_enough(line), None);
        // A page that's upside down, as many programs write them.
        let flipped = "2 0 0 -2 0 841.89 cm .13 w 0 0 m 200 0 l S .1 w 0 0 m 200 0 l S";
        let (_, svg) = read_page(pdf(&[flipped], ""), 0).unwrap();
        let text = String::from_utf8(svg).unwrap();
        assert!(
            text.contains("\"0.13\"") && text.contains("\"0.125\""),
            "{text}"
        );
    }

    #[test]
    fn what_mixes_keeps_its_own_group() {
        let clipped = |inside: &str| format!("{CLIPPED}a\">\n{inside}\n{CLOSED}");
        let [plain, mixed] = ["<path/>", "<path style=\"mix-blend-mode:multiply\"/>"];
        let all = [plain, plain, mixed, plain, plain].map(clipped).concat();
        let both = clipped("<path/>\n<path/>");
        assert_eq!(
            tidied(&all),
            [&both, &clipped(mixed), &both].map(|s| &**s).concat()
        );
    }

    #[test]
    fn a_part_shows_what_the_whole_has_there() {
        let half = svg(r#"<rect x="45" width="45" height="210" fill="red"/>"#);
        let part = |from, to| draw_part(&half, (from, to), [40, 20], false);
        let left = part([0.0, 0.2], [0.4, 0.4]).unwrap();
        assert_eq!(left.size, [40, 20]);
        assert!(left.pixels.iter().all(|p| p.a() <= 1));
        let right = part([0.6, 0.2], [1.0, 0.4]).unwrap();
        assert!(right.pixels.iter().all(|p| p.a() == 255));
        for (from, to) in [
            ([0.5, 0.0], [0.5, 1.0]),
            ([-0.1, 0.0], [0.5, 1.0]),
            ([f64::NAN, 0.0], [0.5, 1.0]),
        ] {
            assert!(part(from, to).is_none());
        }
        assert!(draw_part(&half, ([0.0; 2], [1.0; 2]), [LARGEST + 1, 1], false).is_none());
    }

    /// A GIF of so many frames, each of one grey.
    fn gif(count: u8, side: u32) -> Vec<u8> {
        let mut data = Vec::new();
        let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(&mut data, 30);
        for i in 0..count {
            let picture = RgbaImage::from_pixel(side, side, image::Rgba([i * 40, 0, 0, 255]));
            let shows = Duration::from_millis(if i == 0 { 0 } else { 200 });
            let delay = image::Delay::from_saturating_duration(shows);
            encoder
                .encode_frame(image::Frame::from_parts(picture, 0, 0, delay))
                .unwrap();
        }
        drop(encoder);
        data
    }

    #[test]
    fn a_moving_picture_gives_its_frames_and_a_still_one_none() {
        assert!(moves(&gif(3, 8)));
        assert!(!moves(&gif(1, 8)));
        let (images, delays) = frames(&gif(3, 8), 64, false, MAX_FILM).unwrap();
        assert_eq!(delays, [SOON, 200, 200]);
        assert!(images[2].pixels[0].r() > images[1].pixels[0].r());
        assert!(!moves(&svg("")));
    }

    #[test]
    fn a_film_is_made_smaller_to_fit() {
        let (images, _) = frames(&gif(6, 100), LARGEST, false, 100_000).unwrap();
        assert_eq!(images.len(), 6);
        let all: usize = images.iter().map(|i| i.pixels.len() * 4).sum();
        assert!(all <= 100_000 && images[0].size == images[5].size, "{all}");
    }

    #[test]
    fn an_export_is_drawn_with_the_svgs_in_it() {
        use ophanim_core::drawing::Drawing;
        let red = svg(r#"<rect width="90" height="210" fill="red"/>"#);
        let mut pictures = ophanim_core::picture::Pictures::default();
        let picture = pictures.add(red.into());
        let mut drawing = Drawing::default();
        let shape = ophanim_core::drawing::Shape::Picture {
            picture,
            a: pt(0.0, -2100.0),
            b: pt(900.0, 0.0),
            turn: 0.0,
            mirrored: false,
            inverted: false,
        };
        drawing.add(ophanim_core::board::Board::default().style, shape);
        let area = ophanim_core::export::area(&drawing, ophanim_core::units::Unit::Mm).unwrap();
        let unit = ophanim_core::units::Unit::default();
        let svg = ophanim_core::export::svg(
            &drawing,
            &pictures,
            area,
            ophanim_core::export::Behind::Black,
            unit,
        );
        let png = decode(&export(svg.as_bytes(), 300).unwrap()).unwrap();
        assert_eq!(png.width(), 300);
        let middle = png.to_rgba8().get_pixel(150, png.height() / 2).0;
        assert_eq!(middle, [255, 0, 0, 255]);
    }

    #[test]
    fn a_plain_background_is_removed_and_black_lines_are_shown_light() {
        let on_white = |color: [u8; 3]| {
            let inside = |x, y| (30..70).contains(&x) && (20..80).contains(&y);
            image::RgbImage::from_fn(100, 100, |x, y| {
                image::Rgb(if inside(x, y) { color } else { [255; 3] })
            })
        };
        let encoded = |image: image::RgbImage, format| {
            let mut data = std::io::Cursor::new(Vec::new());
            image.write_to(&mut data, format).unwrap();
            data.into_inner()
        };
        for (color, format, dark) in [
            ([220, 60, 40], ImageFormat::Jpeg, false),
            ([10, 10, 10], ImageFormat::Png, true),
        ] {
            let (about, png) = cut_out(&encoded(on_white(color), format)).unwrap();
            assert_eq!((about.size, about.inverted), ([100.0; 2], dark));
            let image = decode(&png).unwrap().to_rgba8();
            assert_eq!(image.get_pixel(5, 5).0[3], 0);
            assert_eq!(image.get_pixel(50, 50).0[3], 255);
        }
        let busy = image::RgbImage::from_fn(100, 100, |x, y| {
            image::Rgb([x * 53, y * 37, x * y * 11].map(|v| (v % 256) as u8))
        });
        let refused = |data: &[u8]| cut_out(data).unwrap_err();
        assert_eq!(refused(&encoded(busy, ImageFormat::Png)), Refused::Busy);
        assert_eq!(
            refused(b"<svg xmlns='http://www.w3.org/2000/svg'/>"),
            Refused::NotStill
        );
        assert_eq!(refused(b"GIF89a"), Refused::Unreadable);
    }
}
