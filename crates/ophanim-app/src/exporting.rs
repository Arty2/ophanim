//! Exporting: an SVG in millimetres, or a PNG, which is that same SVG drawn.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::wgpu;
use egui::{Context, Ui};
use image::ImageEncoder as _;
use ophanim_core::drawing::Drawing;
use ophanim_core::export::{self, Behind, Bodies, Part};
use ophanim_core::file::write_atomic;
use ophanim_core::geom::Pt;
use ophanim_core::solid::Shader;

use crate::app::App;
use crate::dialog::{self, Buttons};
use crate::graphics::{self, Sight};
use crate::panels::Press;
use crate::pictures::{PngJob, png};
use crate::theme;
use crate::{canvas, lit};

/// The widths a PNG can have, pixels.
const WIDTHS: [u32; 4] = [2000, 4000, 8000, 16000];

/// What to have behind the lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ground {
    /// The drawing's background, if it has one.
    Picture,
    Black,
    Nothing,
}

/// What's chosen in the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Choice {
    is_png: bool,
    ground: Ground,
    is_inverted: bool,
    width: u32,
}

/// The drawing on its way into a file.
enum Work {
    /// The dialog is open.
    Asking(Receiver<Option<PathBuf>>, Text, Choice),
    /// A file was chosen, and the SVG is still being made.
    Lighting(Text, PathBuf, Choice),
    Drawing(PngJob, PathBuf),
    Writing(Receiver<std::io::Result<()>>),
}

/// The SVG, once it's there: a picture of what's lit takes a moment. `None` if it failed.
type Text = Receiver<Option<String>>;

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
                ground: Ground::Picture,
                is_inverted: false,
                width: WIDTHS[1],
            },
            work: None,
            end: None,
        }
    }
}

pub fn panel(app: &mut App, ui: &mut Ui) -> Buttons<Press> {
    let t = |id| app.i18n.t(id);
    let c = &mut app.exporting.choice;
    dialog::choice(ui, t("export-format"), |ui| {
        dialog::pick(ui, &mut c.is_png, false, "SVG");
        dialog::pick(ui, &mut c.is_png, true, "PNG");
    });
    dialog::choice(ui, t("background"), |ui| {
        if app.board.background.is_some() {
            dialog::pick(ui, &mut c.ground, Ground::Picture, t("export-picture"));
        } else if c.ground == Ground::Picture {
            c.ground = Ground::Black;
        }
        let black = if c.is_inverted {
            "export-white"
        } else {
            "export-black"
        };
        dialog::pick(ui, &mut c.ground, Ground::Black, t(black));
        dialog::pick(ui, &mut c.ground, Ground::Nothing, t("export-clear"));
    });
    dialog::choice(ui, t("export-colors"), |ui| {
        dialog::pick(ui, &mut c.is_inverted, false, t("export-as-drawn"));
        dialog::pick(ui, &mut c.is_inverted, true, t("export-inverted"));
    });
    if c.is_png {
        dialog::choice(ui, t("export-width"), |ui| {
            for width in WIDTHS {
                dialog::pick(ui, &mut c.width, width, width.to_string());
            }
        });
    }
    let is_empty = app.board.drawing().objects().is_empty();
    let is_free = app.exporting.work.is_none() && !is_empty;
    let said = match (&app.exporting.work, app.exporting.end) {
        (Some(_), _) => Some(("exporting", theme::TEXT2)),
        (None, Some("exported")) => Some(("exported", theme::ACCENT)),
        (None, Some(id)) => Some((id, theme::WARNING)),
        (None, None) if is_empty => Some(("export-empty", theme::TEXT2)),
        (None, None) => None,
    };
    if let Some((id, color)) = said {
        ui.colored_label(color, t(id));
    }
    Buttons::new(t("close"), Press::Close).main(t("export-to"), Press::Export, is_free)
}

impl Exporting {
    /// Whether it's dark on white.
    pub fn is_inverted(&self) -> bool {
        self.choice.is_inverted
    }

    pub fn invert(&mut self) {
        self.choice.is_inverted = !self.choice.is_inverted;
    }

    /// Whether there's nothing behind it.
    pub fn is_clear(&self) -> bool {
        self.choice.ground == Ground::Nothing
    }

    /// Has nothing behind it, or again what there usually is.
    pub fn clear(&mut self) {
        self.choice.ground = if self.is_clear() {
            Ground::Picture
        } else {
            Ground::Nothing
        };
    }

    /// Whether a file was chosen and isn't complete yet.
    pub fn is_writing(&self) -> bool {
        matches!(
            self.work,
            Some(Work::Lighting(..) | Work::Drawing(..) | Work::Writing(_))
        )
    }
}

pub fn start(app: &mut App, ctx: &Context) {
    let mut drawing = canvas::seen(app, ctx);
    if app.board.sizes {
        export::write_sizes(&mut drawing, app.board.drawing(), app.board.unit);
    }
    let Some(area) = export::area(&drawing, app.board.unit) else {
        return;
    };
    let part = Part {
        area,
        has_floor: app.board.view().is_level(),
        has_topology: app.settings.topology,
        has_hidden: app.settings.hidden_lines,
        hand: app.board.hand,
        is_inverted: app.exporting.is_inverted(),
    };
    let choice = app.exporting.choice;
    let behind = match (choice.ground, app.board.background) {
        (Ground::Nothing, _) => Behind::Nothing,
        // One that can't be shown isn't exported either.
        (Ground::Picture, Some(b)) => match app.pictures.aspect((b.picture, b.inverted)) {
            Some(aspect) => Behind::Picture(b, aspect),
            None => Behind::Black,
        },
        _ => Behind::Black,
    };
    let made = if choice.is_png && app.board.shader != Shader::Line {
        with_bodies(app, ctx, &drawing, (part, behind), choice.width)
    } else {
        None
    };
    let made = made.unwrap_or_else(|| {
        let svg = export::svg(&drawing, app.board.pictures(), part, behind, app.board.unit);
        let (tx, rx) = channel();
        // The other end is right here.
        let _ = tx.send(Some(svg));
        rx
    });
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
    app.exporting.work = Some(Work::Asking(rx, made, choice));
}

/// The SVG with a picture of all that's lit. `None` where nothing can be lit.
fn with_bodies(
    app: &App,
    ctx: &Context,
    drawing: &Drawing,
    (part, behind): (Part, Behind),
    width: u32,
) -> Option<Text> {
    /// The most pixels that are lit: each takes some 24 bytes on the graphics card.
    const MOST: f64 = 16e6;
    let render = app.lit.render()?;
    let area = part.area;
    let (drawn, lit) = app.lit.whole();
    if drawn.is_empty() {
        return None;
    }
    let most = f64::from(render.device.limits().max_texture_dimension_2d);
    let (w, h) = (area.width(), area.height());
    let k = (f64::from(width) / w)
        .min(most / w.max(h))
        .min((MOST / (w * h)).sqrt());
    let to = |p: Pt| (p - area.min) * k;
    let (there, back) = lit::sight(to, None, Pt::default());
    let sight = Sight {
        there,
        back,
        size: [w, h].map(|v| ((v * k).round() as u32).max(1)),
        is_clay: app.board.shader == Shader::Clay,
    };
    let pixels = graphics::picture(render, &lit, sight);
    let (device, ctx) = (render.device.clone(), ctx.clone());
    let (drawing, pictures) = (drawing.clone(), app.board.pictures().clone());
    let unit = app.board.unit;
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let make = || {
            device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
            let picture = as_png(pixels.recv().ok()??, sight.size)?;
            let bodies = Bodies {
                drawn: &drawn,
                picture: &picture,
            };
            let bodies = Some(bodies);
            Some(export::svg_with(
                &drawing, &pictures, part, behind, unit, bodies,
            ))
        };
        // Fails only if nobody waits any more.
        let _ = tx.send(make());
        ctx.request_repaint();
    });
    Some(rx)
}

/// Pixels whose colors are weakened by how clear they are, as a PNG.
fn as_png(mut pixels: Vec<u8>, [wide, high]: [u32; 2]) -> Option<Vec<u8>> {
    for p in pixels.chunks_exact_mut(4) {
        let a = u32::from(p[3]);
        if a > 0 && a < 255 {
            for v in &mut p[..3] {
                *v = (u32::from(*v) * 255 / a).min(255) as u8;
            }
        }
    }
    let mut png = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut png);
    let made = encoder.write_image(&pixels, wide, high, image::ExtendedColorType::Rgba8);
    made.inspect_err(|why| tracing::warn!("exporting: {why}"))
        .ok()?;
    Some(png)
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

/// Goes on with the SVG if it's there.
fn lighted(
    ctx: &Context,
    e: &mut Exporting,
    text: Text,
    path: PathBuf,
    choice: Choice,
) -> Option<Work> {
    let svg = match text.try_recv() {
        Err(TryRecvError::Empty) => return Some(Work::Lighting(text, path, choice)),
        Ok(Some(svg)) => svg,
        Ok(None) | Err(TryRecvError::Disconnected) => {
            e.end = Some("export-failed-png");
            return None;
        }
    };
    if !choice.is_png {
        return Some(write(ctx, path, svg.into_bytes()));
    }
    match png(ctx, svg, choice.width) {
        Ok(job) => Some(Work::Drawing(job, path)),
        Err(why) => {
            tracing::warn!("exporting: {why}");
            e.end = Some("export-failed-png");
            None
        }
    }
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
            Ok(Some(path)) => lighted(ctx, e, svg, path, choice),
            // Closed without a choice.
            Ok(None) | Err(TryRecvError::Disconnected) => None,
        },
        Work::Lighting(svg, path, choice) => lighted(ctx, e, svg, path, choice),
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
    let end = e.end.filter(|id| e.work.is_none() && *id != "exported");
    if let Some(id) = end {
        app.failed_writing(id);
    }
}
