//! The tsunami and the tornado on the canvas: what they take along, and how that looks.

use egui::{Color32, ColorImage, Painter, Pos2, Rect, Stroke, TextureHandle, TextureOptions, pos2};
use ophanim_core::drawing::{Drawing, ObjectId};
use ophanim_core::events::{Event, Kind};
use ophanim_core::geom::{Bounds, Pt, pt};
use ophanim_core::sweep::{Sweep, Swept};

use crate::canvas::Map;
use crate::icons::guard_transparent;
use crate::theme;

pub struct Sweeping {
    sweep: Sweep,
    kind: Kind,
    /// Which event it is.
    seed: u64,
    texture: Option<TextureHandle>,
}

/// Lets it go on, as long as its event does.
pub fn advance(
    sweeping: &mut Option<Sweeping>,
    events: &mut [Event],
    drawing: &Drawing,
    (map, canvas): (&Map, Rect),
    dt: f64,
) {
    let is_one = |e: &&mut Event| matches!(e.kind, Kind::Tsunami | Kind::Tornado);
    // The one that was asked for last.
    let event = events.iter_mut().rev().find(is_one);
    let high = canvas.height().max(1.0);
    let size = pt(canvas.width().into(), high.into());
    if let Some(e) = &event
        && !e.is_fading()
        && sweeping
            .as_ref()
            .is_none_or(|s| (s.seed, s.kind) != (e.seed, e.kind))
    {
        let ground = (map.pos(Pt::default()).y - canvas.min.y) / high;
        let sweep = Sweep::new(e.kind, size, ground.into(), e.seed, e.strength);
        *sweeping = sweep.map(|sweep| Sweeping {
            sweep,
            kind: e.kind,
            seed: e.seed,
            texture: None,
        });
    }
    let Some(s) = sweeping else {
        return;
    };
    if event.as_ref().is_none_or(|e| e.is_fading()) {
        s.sweep.stop();
    }
    let part = |p: Pos2| {
        let p = (p - canvas.min) / high;
        pt(p.x.into(), p.y.into())
    };
    let objects = drawing.objects().iter();
    let things: Vec<_> = objects
        .map(|o| {
            let around = map.rect(o.shape.bounds());
            (o.id, Bounds::of(part(around.min), part(around.max)))
        })
        .collect();
    s.sweep.advance(dt, &things);
    if !s.sweep.is_on()
        && let Some(e) = event
    {
        e.stop();
    }
    if s.sweep.is_over() {
        *sweeping = None;
    }
}

/// The drawing with everything where it was swept to. How much of each is still seen:
/// [`seen`].
pub fn moved(sweeping: &Sweeping, drawing: &Drawing, (map, canvas): (&Map, Rect)) -> Drawing {
    let mut moved = drawing.clone();
    let mut gone = Vec::new();
    moved.repose(|o| {
        let Swept { by, turn, .. } = sweeping.sweep.swept(o.id)?;
        let middle = o.shape.bounds().center();
        let high = f64::from(canvas.height());
        let from = map.pos(middle);
        let to = from + egui::vec2((by.x * high) as f32, (by.y * high) as f32);
        let by = map.world(to) - middle;
        let shape = o.shape.turned(turn, middle).map(|p| p + by);
        let paint = o.painted(|p| p.turned(turn, middle) + by);
        gone.push((o.id, turn, middle, by));
        Some((shape, o.traits, paint))
    });
    for (id, turn, middle, by) in gone {
        moved.lead_notes(drawing, id, |p| p.turned(turn, middle) + by);
    }
    moved
}

pub fn seen(sweeping: Option<&Sweeping>, id: ObjectId) -> f64 {
    let swept = sweeping.and_then(|s| s.sweep.swept(id));
    swept.map_or(1.0, |s| s.seen)
}

impl Sweeping {
    /// Paints the water or the whirling dust.
    pub fn show(&mut self, painter: &Painter, canvas: Rect) {
        if !self.sweep.is_on() {
            return;
        }
        let (size, pixels) = self.sweep.picture();
        let color = |[r, g, b, a]: [u8; 4]| Color32::from_rgba_premultiplied(r, g, b, a);
        let mut image = ColorImage::new(size, pixels.into_iter().map(color).collect());
        guard_transparent(&mut image);
        match &mut self.texture {
            Some(texture) => texture.set(image, TextureOptions::LINEAR),
            empty => {
                let ctx = painter.ctx();
                *empty = Some(ctx.load_texture("sweep", image, TextureOptions::LINEAR));
            }
        }
        if let Some(texture) = &self.texture {
            let all = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            painter.image(texture.id(), canvas, all, Color32::WHITE);
        }
        let high = f64::from(canvas.height());
        let at = |p: Pt| canvas.min + egui::vec2((p.x * high) as f32, (p.y * high) as f32);
        let wide = (canvas.height() / 500.0).max(1.0);
        for bit in self.sweep.bits() {
            let light = 0.7 * bit.light.clamp(0.0, 1.0) as f32;
            let line = Stroke::new(wide, theme::TEXT.gamma_multiply(light));
            painter.line_segment([at(bit.from), at(bit.at)], line);
        }
    }
}
