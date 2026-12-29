//! The fire on the canvas: what it burns, how that looks, and the extinguisher that the pointer
//! is meanwhile. How it burns is worked out in [`ophanim_core::fire`].

use egui::{
    Color32, ColorImage, Context, CursorIcon, Painter, Pos2, Rect, Stroke, TextureHandle,
    TextureOptions, Vec2, pos2, vec2,
};
use ophanim_core::drawing::{Drawing, Object, ObjectId, Shape, Style, Use};
use ophanim_core::events::{Event, Kind};
use ophanim_core::fire::{Around, Burned, EXTINGUISHER, Fire, Jet, NOZZLE, Pictures, Thing};
use ophanim_core::geom::{Pt, pt};
use ophanim_core::model::Kind as Model;
use ophanim_core::pen;
use ophanim_core::play::can_walk;
use ophanim_core::symbol::Symbol;

use crate::app::App;
use crate::canvas::{self, Map, THINNEST};
use crate::icons::guard_transparent;
use crate::theme;

/// A burning line is drawn in pieces this long, points: each has its own color.
const PIECE: f32 = 8.0;
/// The extinguisher is as high as a real one, but at least so many points, to be seen at a small
/// scale.
const LEAST: f32 = 40.0;
/// Where its nozzle's mouth is, of its 32 units: it's drawn after Carbon's pictogram, turned to
/// the left.
const MOUTH: Vec2 = vec2(5.0, 3.0);

pub struct Burning {
    fire: Fire,
    /// Which event it is.
    seed: u64,
    /// The flames, and the light around them.
    textures: [Option<TextureHandle>; 2],
}

impl Burning {
    pub fn burned(&self, id: ObjectId) -> Option<Burned<'_>> {
        self.fire.burned(id)
    }

    /// Paints the flames, over what burns.
    pub fn show(&mut self, painter: &Painter, canvas: Rect) {
        let (cells, pictures) = (self.fire.cells(), self.fire.pictures());
        paint_gas(
            painter,
            canvas,
            &mut self.textures,
            cells,
            pictures,
            ["flames", "glow"],
        );
        let at = |p: Pt| canvas.min + vec2(p.x as f32, p.y as f32);
        for spark in self.fire.sparks() {
            let color = theme::EMBER.gamma_multiply(spark.light as f32);
            painter.line_segment([at(spark.from), at(spark.at)], Stroke::new(1.5, color));
        }
    }
}

/// The pictures of some gas over the canvas, the glow under what glows.
fn paint_gas(
    painter: &Painter,
    canvas: Rect,
    textures: &mut [Option<TextureHandle>; 2],
    cells: [f64; 2],
    pictures: Pictures,
    names: [&str; 2],
) {
    let ctx = painter.ctx();
    for (i, (size, pixels)) in pictures.into_iter().enumerate().rev() {
        let color = |[r, g, b, a]: [u8; 4]| Color32::from_rgba_premultiplied(r, g, b, a);
        let mut image = ColorImage::new(size, pixels.into_iter().map(color).collect());
        guard_transparent(&mut image);
        match &mut textures[i] {
            Some(texture) => texture.set(image, TextureOptions::LINEAR),
            empty => *empty = Some(ctx.load_texture(names[i], image, TextureOptions::LINEAR)),
        }
        let Some(texture) = &textures[i] else {
            continue;
        };
        let far = vec2(size[0] as f32, size[1] as f32) * cells[i] as f32;
        let all = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        let place = Rect::from_min_size(canvas.min, far);
        painter.image(texture.id(), place, all, Color32::WHITE);
    }
}

/// The gas under rockets that are off.
pub struct Exhaust {
    jet: Jet,
    textures: [Option<TextureHandle>; 2],
}

/// Lets the rockets' gas go on for `dt` seconds, with `tails` in the drawing, and paints it.
pub fn exhaust(
    exhaust: &mut Option<Exhaust>,
    painter: &Painter,
    (map, canvas): (&Map, Rect),
    tails: &[[Pt; 2]],
    dt: f64,
) {
    if exhaust.is_none() && tails.is_empty() {
        return;
    }
    let size = pt(canvas.width().into(), canvas.height().into());
    let place = |p: Pt| {
        let at = map.pos(p) - canvas.min;
        pt(at.x.into(), at.y.into())
    };
    let tails: Vec<_> = tails.iter().map(|t| t.map(place)).collect();
    let e = exhaust.get_or_insert_with(|| Exhaust {
        jet: Jet::new(size),
        textures: [None, None],
    });
    if dt > 0.0 {
        e.jet.advance(dt, size, &tails);
    }
    let (cells, pictures) = (e.jet.cells(), e.jet.pictures());
    paint_gas(
        painter,
        canvas,
        &mut e.textures,
        cells,
        pictures,
        ["jet", "jet-glow"],
    );
    if e.jet.is_over() {
        *exhaust = None;
    } else {
        painter.ctx().request_repaint();
    }
}

/// Whether there's a fire to put out.
pub fn is_on(app: &App) -> bool {
    app.burning.as_ref().is_some_and(|b| b.fire.is_burning())
}

/// How much is still to be seen of something that's only shown as a whole.
pub fn seen(burning: Option<&Burning>, id: ObjectId) -> f32 {
    let burned = burning.and_then(|b| b.burned(id));
    burned.map_or(1.0, |b| b.whole().part as f32)
}

/// People, animals and what's only a measure don't burn.
fn can_burn(o: &Object, is_plan: bool) -> bool {
    let lives = match &o.shape {
        Shape::Symbol { symbol, .. } => matches!(symbol, Symbol::Person | Symbol::Sitting),
        // From above an animal has nothing that's done with it.
        Shape::Model(model) => {
            model.kind().is_someone() || matches!(model.kind(), Model::Cat | Model::Dog)
        }
        Shape::Figure { .. } | Shape::Measure { .. } => true,
        _ => false,
    };
    let is_animal = o
        .traits
        .role
        .is_some_and(|r| matches!(r.what, Use::Walk | Use::Stroke));
    // A figure of lines is something from the catalog, unless someone walks as one.
    let is_thing = matches!(o.shape, Shape::Figure { .. }) && !can_walk(o, is_plan);
    !is_animal && (is_thing || !lives)
}

/// Whether anything in sight can burn.
pub fn has_fuel(app: &App, ctx: &Context) -> bool {
    let sight = canvas::sight(app, ctx);
    let mut objects = app.shown_drawing().objects().iter();
    objects.any(|o| can_burn(o, app.board.is_plan()) && sight.meets(&o.shape.bounds(), 0.0))
}

/// The canvas as a fire finds it.
pub struct Now<'a> {
    pub drawing: &'a Drawing,
    /// As it was before it plays: who walks is only lines then.
    pub before: &'a Drawing,
    pub is_plan: bool,
    pub canvas: Rect,
    pub map: &'a Map,
    pub around: Around,
    /// Seconds since the last time.
    pub dt: f64,
}

impl Now<'_> {
    fn can_burn(&self, o: &Object) -> bool {
        let before = self.before.get(o.id);
        before.is_some_and(|o| can_burn(o, self.is_plan))
    }
}

/// Lets it burn on, as long as its event does.
pub fn advance(burning: &mut Option<Burning>, events: &mut [Event], now: &Now<'_>) {
    let event = events.iter_mut().find(|e| e.kind == Kind::Fire);
    let size = pt(now.canvas.width().into(), now.canvas.height().into());
    if let Some(e) = &event
        && !e.is_fading()
        && burning.as_ref().is_none_or(|b| b.seed != e.seed)
    {
        let sight = now.map.sight(now.canvas);
        let objects = now.drawing.objects().iter();
        let fuel: Vec<_> = objects
            .filter(|o| now.can_burn(o) && sight.meets(&o.shape.bounds(), 0.0))
            .collect();
        *burning = fuel
            .get(e.seed as usize % fuel.len().max(1))
            .map(|o| Burning {
                fire: Fire::new(size, o.id, e.seed, e.strength),
                seed: e.seed,
                textures: [None, None],
            });
    }
    let Some(b) = burning else {
        // There's nothing to burn.
        event.into_iter().for_each(Event::stop);
        return;
    };
    if now.dt <= 0.0 {
        // Frozen: it stays as it is.
        return;
    }
    let reach = b.fire.reach();
    let place = |p: Pt| {
        let at = now.map.pos(p) - now.canvas.min;
        pt(at.x.into(), at.y.into())
    };
    let mut things = Vec::new();
    for o in now.drawing.objects() {
        if !now.can_burn(o) {
            continue;
        }
        let around = now
            .map
            .rect(o.shape.bounds())
            .translate(-now.canvas.min.to_vec2());
        let is_near = reach.iter().any(|r| {
            let r = Rect::from_min_max(
                pos2(r.min.x as f32, r.min.y as f32),
                pos2(r.max.x as f32, r.max.y as f32),
            );
            r.intersects(around)
        });
        if !is_near && !b.fire.knows(o.id) {
            continue;
        }
        let mut lines = o.shape.lines();
        for p in lines.iter_mut().flatten() {
            *p = place(*p);
        }
        let is_full = matches!(
            o.shape,
            Shape::Picture { .. } | Shape::Text { .. } | Shape::Screen { .. } | Shape::Note { .. }
        );
        things.push(Thing {
            id: o.id,
            lines,
            is_full,
        });
    }
    let around = Around {
        stops: event.as_ref().is_none_or(|e| e.is_fading()),
        ..now.around
    };
    b.fire.advance(now.dt, size, &things, &around);
    if !b.fire.is_burning() {
        event.into_iter().for_each(Event::stop);
    }
    if b.fire.is_over() {
        *burning = None;
    }
}

/// An object that burns: every piece of its lines as it's left by the fire.
pub fn object(
    painter: &Painter,
    (map, canvas): (&Map, Rect),
    (shape, style): (&Shape, Style),
    color: Color32,
    look: pen::Look,
    burned: Burned<'_>,
) {
    let width = map.length(style.width).max(THINNEST);
    let unit = style.width.max(f64::from(THINNEST / map.length(1.0)));
    for line in pen::pieces(shape, style, unit, look) {
        let mut points: Vec<Pos2> = line.points.iter().map(|p| map.pos(*p)).collect();
        if line.is_closed {
            points.extend(points.first().copied());
        }
        let width = (width * line.weight as f32).max(THINNEST);
        // Pieces that look the same are one line: where two meet, one that's seen through would
        // be darker.
        let mut run: Vec<Pos2> = Vec::new();
        let mut was = Color32::TRANSPARENT;
        let end = |run: &mut Vec<Pos2>, shade: Color32| {
            let run = std::mem::take(run);
            if run.len() > 1 && shade != Color32::TRANSPARENT {
                painter.line(run, Stroke::new(width, shade));
            }
        };
        for ends in points.windows(2) {
            let [from, to] = [ends[0], ends[1]];
            let many = (from.distance(to) / PIECE).ceil().clamp(1.0, 2000.0) as u32;
            for i in 0..many {
                let at = |i: u32| from.lerp(to, i as f32 / many as f32);
                let (a, b) = (at(i), at(i + 1));
                let middle = a.lerp(b, 0.5) - canvas.min;
                let left = burned.at(pt(middle.x.into(), middle.y.into()));
                let (part, glows) = (left.part as f32, left.glows as f32);
                let shade = if part <= 0.0 && glows <= 0.0 {
                    Color32::TRANSPARENT
                } else {
                    color
                        .gamma_multiply(part)
                        .lerp_to_gamma(theme::EMBER, glows)
                };
                if shade != was || run.is_empty() {
                    end(&mut run, was);
                    run.push(a);
                    was = shade;
                }
                run.push(b);
            }
        }
        end(&mut run, was);
    }
}

/// How high the extinguisher is drawn, points.
fn tall(map: &Map) -> f32 {
    map.length(EXTINGUISHER).max(LEAST)
}

/// Where its nozzle is from where it aims, points.
pub fn nozzle(map: &Map) -> Pt {
    NOZZLE * (f64::from(tall(map)) / EXTINGUISHER)
}

/// The pointer while something burns: what it aims at, and the extinguisher right at it, in
/// lines as wide as the pen's.
pub fn extinguisher(painter: &Painter, at: Pos2, map: &Map, wide: f32) {
    painter.ctx().set_cursor_icon(CursorIcon::None);
    painter.circle_stroke(at, 5.0, Stroke::new(1.5, theme::DIAL));
    let by = nozzle(map);
    let nozzle = at + vec2(by.x as f32, by.y as f32);
    let unit = tall(map) / 32.0;
    let stroke = Stroke::new(wide, theme::DIAL);
    let place = |(x, y): (f32, f32)| nozzle + (vec2(x, y) - MOUTH) * unit;
    // The bottle, with its round shoulders.
    let mut bottle = vec![(21.0, 31.0), (11.0, 31.0)];
    bottle.extend((0..=16).map(|i| {
        let (sin, cos) = (i as f32 / 16.0 * std::f32::consts::PI).sin_cos();
        (16.0 - 5.0 * cos, 14.0 - 5.0 * sin)
    }));
    let closed: [&[(f32, f32)]; 4] = [
        &bottle,
        &[(14.0, 9.2), (14.0, 5.0), (18.0, 5.0), (18.0, 9.2)],
        &[(15.0, 5.0), (15.0, 1.0), (17.0, 1.0), (17.0, 5.0)],
        // The nozzle.
        &[(11.0, 2.0), (5.0, 1.0), (5.0, 5.0), (11.0, 4.0)],
    ];
    for line in closed {
        let points = line.iter().map(|p| place(*p)).collect();
        painter.add(egui::Shape::closed_line(points, stroke));
    }
    let open: [&[(f32, f32)]; 4] = [
        &[(11.0, 16.0), (21.0, 16.0)],
        &[(11.0, 24.0), (21.0, 24.0)],
        &[(11.0, 3.0), (15.0, 3.0)],
        &[(17.0, 3.0), (21.0, 3.0), (27.0, 9.0)],
    ];
    for line in open {
        let points = line.iter().map(|p| place(*p)).collect();
        painter.add(egui::Shape::line(points, stroke));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ophanim_core::catalog::THINGS;
    use ophanim_core::dash::Dash;
    use ophanim_core::drawing::Rgb;

    #[test]
    fn what_lives_does_not_burn_except_trees() {
        let style = Style {
            color: Rgb::WHITE,
            width: 5.0,
            dash: Dash::Solid,
            heads: ophanim_core::heads::Heads::None,
        };
        for thing in THINGS {
            let is = |words: &[&str]| thing.words.iter().any(|w| words.contains(w));
            let mut d = Drawing::default();
            for (shape, traits) in thing.placed(pt(0.0, 0.0), None) {
                d.add_with(style, shape, traits);
            }
            for is_plan in [false, true] {
                let burns = d.objects().iter().any(|o| can_burn(o, is_plan));
                if is(&["person", "man", "woman", "cat", "dog"]) {
                    assert!(!burns, "{} {is_plan}", thing.id);
                }
                if is(&["tree", "chair", "table"]) {
                    assert!(burns, "{} {is_plan}", thing.id);
                }
            }
        }
    }

    #[test]
    fn a_note_burns() {
        let mut d = Drawing::default();
        let shape = Shape::Note {
            text: String::new(),
            at: Pt::default(),
            on: None,
            side: Default::default(),
        };
        let id = d.add(ophanim_core::board::Board::default().style, shape);
        assert!(d.get(id).is_some_and(|o| can_burn(o, false)));
    }
}
