//! A drawing as an SVG file, in millimetres, with its pictures inside.

use std::collections::HashMap;
use std::fmt::Write as _;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;

use crate::dash::Dash;
use crate::drawing::{Drawing, FADED, Object, ObjectId, Rgb, Shape, Style};
use crate::file::{Background, Fit};
use crate::geom::{Bounds, Pt, pt};
use crate::hand::Hand;
use crate::heads::{self, Heads};
use crate::notes::{self, Written};
use crate::paint::Dot;
use crate::pen::{self, Look};
use crate::picture::Pictures;
use crate::scene::{self, Covered, Seen};
use crate::size;
use crate::solid::{self, Drawn};
use crate::topology::{self, Net, STRONG, Topology};
use crate::units::Unit;

/// Room left around the drawing, of its longer side.
const MARGIN: f64 = 0.02;
/// The part of a line of text that's below what it stands on, as in most fonts, and the part
/// that's the font's own size.
const BELOW: f64 = 0.22;
const FONT: f64 = 0.84;
/// The height of a measurement's number, of its length, and at most, millimetres.
const NUMBER: f64 = 0.08;
const NUMBER_MOST: f64 = 120.0;
/// The height of a size beside what it's of, of the drawing's longer side, how far away it is,
/// of that height, and its color: as on the canvas.
const SIZE: f64 = 0.014;
const AWAY: f64 = 0.4;
const SIZE_COLOR: Rgb = Rgb([0xa8, 0xa8, 0xa8]);
/// How thick a screen's test pattern is, of its frame.
pub const PATTERN: f64 = 0.4;

/// What an export shows: all of the drawing with a little room around it. `None` if it's
/// empty.
pub fn area(drawing: &Drawing, unit: Unit) -> Option<Bounds> {
    let around = |o: &Object| {
        let b = o.shape.drawn();
        let half = o.style.width / 2.0 + heads::reach(o.style);
        Bounds {
            min: b.min - pt(half, half),
            max: b.max + pt(half, half),
        }
    };
    let all = drawing.objects().iter().map(|o| around(o));
    let numbers = drawing
        .objects()
        .iter()
        .filter_map(|o| number(&o.shape, unit));
    let all = all.chain(numbers.map(|(_, at)| at));
    let all = all.reduce(Bounds::union)?;
    let room = (all.width().max(all.height()) * MARGIN).max(1.0);
    Some(Bounds {
        min: all.min - pt(room, room),
        max: all.max + pt(room, room),
    })
}

/// Writes the sizes of `drawing` into it as text, as Dimensions does on the canvas. They're those
/// of `real`, the same drawing without perspective. Measurements have their own number.
pub fn write_sizes(drawing: &mut Drawing, real: &Drawing, unit: Unit) {
    let all = drawing.objects().iter().map(|o| o.shape.drawn());
    let Some(all) = all.reduce(Bounds::union) else {
        return;
    };
    let high = all.width().max(all.height()) * SIZE;
    let written = drawing.objects().iter().filter_map(|o| {
        let is = &real.get(o.id).filter(|_| real.is_within_reach(o.id))?.shape;
        if !size::is_told(is) || matches!(is, Shape::Measure { .. }) {
            return None;
        }
        let text = size::of(is, unit)?;
        let size = pt(high * 0.5 * text.chars().count() as f64, high);
        let from = beside(&o.shape, size, o.style.width / 2.0 + high * AWAY);
        Some(Shape::Text {
            text,
            a: from,
            b: from + size,
            turn: 0.0,
        })
    });
    let written: Vec<_> = written.collect();
    let style = Style {
        color: SIZE_COLOR,
        width: 1.0,
        dash: Dash::Solid,
        heads: Heads::None,
    };
    for text in written {
        drawing.add(style, text);
    }
}

/// The top left of a text this large that's `away` from a shape: next to a line's middle, above
/// it or at its right, or else under the bottom left corner.
fn beside(shape: &Shape, size: Pt, away: f64) -> Pt {
    let Shape::Line { a, b } = shape else {
        let around = shape.bounds();
        return pt(around.min.x, around.max.y + away);
    };
    let along = *b - *a;
    let long = along.len().max(1e-9);
    let mut out = pt(along.y, -along.x) * (1.0 / long);
    // Up, and to the right where it's upright.
    if out.y > 1e-6 || (out.y.abs() <= 1e-6 && out.x < 0.0) {
        out = out * -1.0;
    }
    let reach = (out.x.abs() * size.x + out.y.abs() * size.y) / 2.0 + away;
    a.lerp(*b, 0.5) + out * reach - size * 0.5
}

/// What's behind an exported drawing.
#[derive(Debug, Clone, Copy)]
pub enum Behind {
    Nothing,
    Black,
    /// A picture on black, and the picture's width by its height.
    Picture(Background, f64),
}

/// What has a body, as it's drawn, and a picture of all bodies over all of the export: a PNG.
#[derive(Debug, Clone, Copy)]
pub struct Bodies<'a> {
    pub drawn: &'a HashMap<ObjectId, Drawn>,
    pub picture: &'a [u8],
}

/// What of the drawing is exported.
#[derive(Debug, Clone, Copy)]
pub struct Part {
    pub area: Bounds,
    /// With the floor's line, where that's in it: seen from above there's none.
    pub has_floor: bool,
    /// With the edges and corners that things in the room are made of.
    pub has_topology: bool,
    /// With their hidden lines.
    pub has_hidden: bool,
    /// Who draws its lines.
    pub hand: Hand,
    /// Dark on white, to print.
    pub is_inverted: bool,
}

impl From<Bounds> for Part {
    fn from(area: Bounds) -> Self {
        Self {
            area,
            has_floor: false,
            has_topology: false,
            has_hidden: false,
            hand: Hand::Clean,
            is_inverted: false,
        }
    }
}

/// The floor's line, as the canvas has it, and how thick it is, of the export's longer side.
pub const FLOOR: Rgb = Rgb([0x44, 0x44, 0x44]);
const FLOOR_THICK: f64 = 0.0008;

/// The drawing as an SVG's text, with something behind it.
pub fn svg(
    drawing: &Drawing,
    pictures: &Pictures,
    part: impl Into<Part>,
    behind: Behind,
    unit: Unit,
) -> String {
    svg_with(drawing, pictures, part, behind, unit, None)
}

/// As [`svg`], but what has a body is seen in a picture, for a PNG.
pub fn svg_with(
    drawing: &Drawing,
    pictures: &Pictures,
    part: impl Into<Part>,
    behind: Behind,
    unit: Unit,
    bodies: Option<Bodies<'_>>,
) -> String {
    let Part {
        area,
        has_floor,
        has_topology,
        has_hidden,
        hand,
        is_inverted: is_on_white,
    } = part.into();
    let none = HashMap::new();
    let drawn = bodies.map_or(&none, |b| b.drawn);
    let dark;
    let (drawing, behind) = if is_on_white {
        dark = inverted(drawing, drawn);
        (&dark, on_white(behind))
    } else {
        (drawing, behind)
    };
    let ground = if is_on_white { "#fff" } else { "#000" };
    let (w, h) = (area.width(), area.height());
    let mut out = String::with_capacity(4096);
    // Writing to a String can't fail.
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" \
         width=\"{w:.2}mm\" height=\"{h:.2}mm\" viewBox=\"{:.2} {:.2} {w:.2} {h:.2}\">",
        area.min.x, area.min.y,
    );
    let is_inverted =
        |o: &std::sync::Arc<Object>| matches!(o.shape, Shape::Picture { inverted: true, .. });
    let is_behind_inverted = matches!(behind, Behind::Picture(b, _) if b.inverted);
    if is_behind_inverted || drawing.objects().iter().any(is_inverted) {
        out.push_str(
            "<filter id=\"inverted\" color-interpolation-filters=\"sRGB\" x=\"0\" y=\"0\" \
             width=\"1\" height=\"1\"><feColorMatrix values=\"-1 0 0 0 1 0 -1 0 0 1 0 0 -1 0 1 \
             0 0 0 1 0\"/></filter>\n",
        );
    }
    if !matches!(behind, Behind::Nothing) {
        let _ = writeln!(
            out,
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{ground}\"/>",
            area.min.x, area.min.y,
        );
    }
    if let Behind::Picture(b, aspect) = behind {
        background(&mut out, b, aspect, pictures, area);
    }
    if has_floor && (area.min.y..=area.max.y).contains(&0.0) {
        let color = if is_on_white { FLOOR.inverted() } else { FLOOR };
        let _ = writeln!(
            out,
            "<line x1=\"{:.2}\" y1=\"0\" x2=\"{:.2}\" y2=\"0\" stroke=\"{}\" \
             stroke-width=\"{:.2}\"/>",
            area.min.x,
            area.max.x,
            hex(color),
            (w.max(h) * FLOOR_THICK).max(0.1),
        );
    }
    let objects = drawing.objects().iter();
    let seen = objects.map(|o| {
        let is_ghost = has_hidden && o.shape.model().is_some();
        match drawn.get(&o.id) {
            Some(body) => body.seen(o, is_ghost),
            None => {
                let seen = Seen::of(o);
                let is_ghost = seen.is_ghost || is_ghost;
                Seen { is_ghost, ..seen }
            }
        }
    });
    let mut seen: Vec<_> = seen.collect();
    solid::add_beside(&mut seen, drawn);
    let mut made = Topology::default();
    let nets: HashMap<_, _> = drawing
        .objects()
        .iter()
        .filter(|_| has_topology)
        .filter_map(|o| Some((o.id, made.net(o)?)))
        .collect();
    topology::add_nets(&mut seen, &nets);
    let covered = scene::cover(&seen);
    for i in solid::in_order(drawing.objects(), drawn) {
        let Some(o) = i.and_then(|i| drawing.objects().get(i)) else {
            let data = B64.encode(bodies.map_or(&[][..], |b| b.picture));
            let _ = writeln!(
                out,
                "<image x=\"{:.2}\" y=\"{:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" \
                 preserveAspectRatio=\"none\" xlink:href=\"data:image/png;base64,{data}\"/>",
                area.min.x, area.min.y,
            );
            continue;
        };
        if o.traits.faded {
            let _ = writeln!(out, "<g opacity=\"{FADED}\">");
        }
        if let Some(body) = drawn.get(&o.id) {
            let color = body.ink;
            let left = covered.get(&o.id);
            let shown = left.map_or(&body.lines, |c| &c.shown);
            let look = Look { hand, seed: 0 };
            let _ = writeln!(out, "<g opacity=\"{}\">", body.strength);
            lines(&mut out, shown, body.style(o.style), color, look);
            out.push_str("</g>\n");
            if let Some(behind) = left.and_then(|c| c.hidden.as_ref()) {
                hidden(&mut out, behind, o, color);
            }
            if let Some(shape) = &body.beside {
                let shown = covered.get(&solid::beside(o.id));
                let shown = shown.map_or(shape, |c| &c.shown);
                lines(
                    &mut out,
                    shown,
                    o.style,
                    o.style.color,
                    Look::of(hand, o, 0),
                );
            }
        } else {
            object(&mut out, o, covered.get(&o.id), pictures, (unit, hand));
        }
        let color = drawn.get(&o.id).map_or(o.style.color, |body| body.ink);
        if let Some(behind) = made.hidden(o).filter(|_| has_hidden) {
            hidden(&mut out, &behind, o, color);
        }
        if let Some(net) = nets.get(&o.id) {
            edges(
                &mut out,
                net,
                covered.get(&topology::net_of(o.id)),
                o,
                color,
            );
        }
        paint(&mut out, o, covered.get(&o.id));
        if o.traits.faded {
            out.push_str("</g>\n");
        }
    }
    out.push_str("</svg>\n");
    out
}

/// A drawing in dark lines, for white paper. Pictures are as they came: one that was inverted to
/// show on black, as a plan is, isn't any more. Nor is what has a body changed, but for what's
/// beside it.
fn inverted(drawing: &Drawing, bodies: &HashMap<ObjectId, Drawn>) -> Drawing {
    let mut dark = drawing.clone();
    for o in drawing.objects() {
        let color = o.style.color.inverted();
        dark.set_style(o.id, Style { color, ..o.style });
        if let Some(paint) = o.paint.as_ref().filter(|_| !bodies.contains_key(&o.id)) {
            dark.set_paint(o.id, Some(paint.recolored(Rgb::inverted)));
        }
        let mut shape = o.shape.clone();
        if let Shape::Picture {
            inverted: is_inverted @ true,
            ..
        } = &mut shape
        {
            *is_inverted = false;
            dark.set_shape(o.id, shape);
        }
    }
    dark
}

/// What's behind a drawing in dark lines.
fn on_white(behind: Behind) -> Behind {
    match behind {
        Behind::Picture(b, aspect) => Behind::Picture(
            Background {
                inverted: false,
                ..b
            },
            aspect,
        ),
        other => other,
    }
}

/// The picture behind all of it, over the whole export as it's over the projection.
fn background(out: &mut String, b: Background, aspect: f64, pictures: &Pictures, area: Bounds) {
    let Some(data) = pictures.get(b.picture) else {
        return;
    };
    let is_sound = aspect.is_finite() && aspect > 0.0;
    let aspect = if is_sound { aspect } else { 1.0 };
    let filter = if b.inverted {
        " filter=\"url(#inverted)\""
    } else {
        ""
    };
    let (w, h) = (area.width(), area.height());
    let c = area.center();
    let (wide, high) = match b.fit {
        Fit::Stretch => (w, h),
        Fit::Fit => (w.min(h * aspect), h.min(w / aspect)),
        Fit::Cover => (w.max(h * aspect), h.max(w / aspect)),
        Fit::Tile => (b.tile_mm, b.tile_mm / aspect),
    };
    let data = format!("data:{};base64,{}", kind(data), B64.encode(data));
    let image = |x: f64, y: f64| {
        format!(
            "<image x=\"{x:.2}\" y=\"{y:.2}\" width=\"{wide:.2}\" height=\"{high:.2}\" \
             preserveAspectRatio=\"none\" opacity=\"{:.3}\"{filter} xlink:href=\"{data}\"/>",
            b.brightness,
        )
    };
    // Writing to a String can't fail.
    if b.fit == Fit::Tile {
        // One tile's middle is in the middle, and the others are around it.
        let _ = writeln!(
            out,
            "<pattern id=\"tile\" patternUnits=\"userSpaceOnUse\" x=\"{:.2}\" y=\"{:.2}\" \
             width=\"{wide:.2}\" height=\"{high:.2}\">{}</pattern>\n\
             <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"url(#tile)\"/>",
            c.x - wide / 2.0,
            c.y - high / 2.0,
            image(0.0, 0.0),
            area.min.x,
            area.min.y,
        );
        return;
    }
    let _ = writeln!(out, "{}", image(c.x - wide / 2.0, c.y - high / 2.0));
}

/// The hidden lines of a thing, in some color.
fn hidden(out: &mut String, shape: &Shape, o: &Object, color: Rgb) {
    // Writing to a String can't fail.
    let _ = writeln!(out, "<g opacity=\"{STRONG}\">");
    lines(out, shape, scene::ghost(o.style), color, Look::default());
    out.push_str("</g>\n");
}

/// The edges and corners a thing is made of, in some color.
fn edges(out: &mut String, net: &Net, covered: Option<&Covered>, o: &Object, color: Rgb) {
    let shown = covered.map_or(&net.edges, |c| &c.shown);
    // Writing to a String can't fail.
    let _ = writeln!(out, "<g opacity=\"{STRONG}\">");
    lines(out, shown, topology::edge(o.style), color, Look::default());
    out.push_str("</g>\n<path d=\"");
    let corners = net.corners.iter();
    for p in corners.filter(|p| covered.is_none_or(|c| !c.hides(**p))) {
        let _ = write!(out, "M{:.2} {:.2}h0", p.x, p.y);
    }
    let _ = writeln!(
        out,
        "\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\"/>",
        hex(color),
        net.dot(o.style.width, 0.0) * 2.0,
    );
}

/// Only the lines of a shape, in some color.
fn lines(out: &mut String, shape: &Shape, style: Style, color: Rgb, look: Look) {
    // Writing to a String can't fail.
    let _ = writeln!(
        out,
        "<g fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" \
         stroke-linejoin=\"round\">",
        hex(color),
        style.width,
    );
    for line in pen::pieces(shape, style, style.width, look) {
        path(out, &line.points, line.is_closed, line.weight * style.width);
    }
    out.push_str("</g>\n");
}

fn object(
    out: &mut String,
    o: &Object,
    covered: Option<&Covered>,
    pictures: &Pictures,
    (unit, hand): (Unit, Hand),
) {
    let color = hex(o.style.color);
    match &o.shape {
        Shape::Picture {
            picture,
            mirrored,
            inverted,
            turn,
            ..
        } => {
            let b = o.shape.frame();
            let Some(data) = pictures.get(*picture) else {
                return;
            };
            let c = b.center();
            let flip = if *mirrored { -1 } else { 1 };
            let filter = if *inverted {
                " filter=\"url(#inverted)\""
            } else {
                ""
            };
            // Both names: Inkscape before 1.0 only knows the older one.
            let data = format!("data:{};base64,{}", kind(data), B64.encode(data));
            let _ = writeln!(
                out,
                "<image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" \
                 preserveAspectRatio=\"none\" transform=\"translate({:.2} {:.2}) \
                 rotate({turn:.3}) scale({flip} 1)\"{filter} xlink:href=\"{data}\"/>",
                b.min.x - c.x,
                b.min.y - c.y,
                b.width(),
                b.height(),
                c.x,
                c.y,
            );
            return;
        }
        Shape::Text { text, turn, .. } => {
            write_text(out, text, o.shape.frame(), *turn, &color);
            return;
        }
        Shape::Note { text, .. } => {
            note(out, text, o.shape.frame());
            return;
        }
        _ => {}
    }
    let seen = covered.map_or(&o.shape, |c| &c.shown);
    let lines = pen::pieces(seen, o.style, o.style.width, Look::of(hand, o, 0));
    let _ = writeln!(
        out,
        "<g fill=\"none\" stroke=\"{color}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" \
         stroke-linejoin=\"round\">",
        o.style.width,
    );
    for line in lines {
        path(
            out,
            &line.points,
            line.is_closed,
            line.weight * o.style.width,
        );
    }
    if let Some(heads) = covered.and_then(|c| heads::seen(&o.shape, &c.shown, o.style)) {
        for head in heads.lines() {
            path(out, &head, false, o.style.width);
        }
    }
    if let Some(hidden) = covered.and_then(|c| c.hidden.as_ref()) {
        let ghost = scene::ghost(o.style);
        for line in pen::pieces(hidden, ghost, ghost.width, Look::default()) {
            path(out, &line.points, line.is_closed, line.weight * ghost.width);
        }
    }
    if let Shape::Screen { .. } = o.shape {
        for line in o.shape.pattern() {
            path(out, &line, false, PATTERN * o.style.width);
        }
    }
    out.push_str("</g>\n");
    if let Some((text, at)) = number(&o.shape, unit) {
        write_text(out, &text, at, 0.0, &color);
    }
}

fn note(out: &mut String, text: &str, b: Bounds) {
    let _ = writeln!(
        out,
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
        b.min.x,
        b.min.y,
        b.width(),
        b.height(),
        hex(notes::PAPER),
    );
    let ink = hex(notes::INK);
    for (line, at) in Written::of(text).places(b.width()) {
        write_text(
            out,
            line,
            Bounds::of(b.min + at.min, b.min + at.max),
            0.0,
            &ink,
        );
    }
}

/// The paint on an object: all dots of a color and size that follow each other are one path.
fn paint(out: &mut String, o: &Object, covered: Option<&Covered>) {
    let Some(paint) = &o.paint else {
        return;
    };
    let mut dots = paint.dots(&o.shape);
    dots.retain(|dot| covered.is_none_or(|c| !c.hides(dot.at)));
    // Those of one color lie side by side, in whatever order.
    for same in dots.chunk_by_mut(|a, b| a.color == b.color) {
        same.sort_by(|a, b| a.radius.total_cmp(&b.radius));
        for same in same.chunk_by(|a, b| a.radius == b.radius) {
            let Some(Dot { radius, color, .. }) = same.first() else {
                continue;
            };
            out.push_str("<path d=\"");
            for Dot { at, .. } in same {
                let _ = write!(out, "M{:.2} {:.2}h0", at.x, at.y);
            }
            let _ = writeln!(
                out,
                "\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\"/>",
                hex(*color),
                radius * 2.0,
            );
        }
    }
}

/// A measurement's number, and where it's written: above the middle of its line.
fn number(shape: &Shape, unit: Unit) -> Option<(String, Bounds)> {
    let Shape::Measure { a, b } = shape else {
        return None;
    };
    let text = size::of(shape, unit)?;
    let high = (a.dist(*b) * NUMBER).min(NUMBER_MOST);
    // About as wide as digits are.
    let wide = high * 0.5 * text.chars().count() as f64;
    let at = a.lerp(*b, 0.5) - pt(wide / 2.0, high * 1.5);
    Some((text, Bounds::of(at, at + pt(wide, high))))
}

fn path(out: &mut String, points: &[Pt], is_closed: bool, width: f64) {
    out.push_str("<path d=\"M");
    for p in points {
        let _ = write!(out, " {:.2} {:.2}", p.x, p.y);
    }
    // A dot: a line to where it is, which its round ends show.
    if let [only] = points {
        let _ = write!(out, " {:.2} {:.2}", only.x, only.y);
    }
    if is_closed {
        out.push_str(" Z");
    }
    let _ = writeln!(out, "\" stroke-width=\"{width:.2}\"/>");
}

fn write_text(out: &mut String, text: &str, b: Bounds, turn: f64, color: &str) {
    let c = b.center();
    let _ = writeln!(
        out,
        "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"monospace\" font-size=\"{:.2}\" \
         textLength=\"{:.2}\" lengthAdjust=\"spacingAndGlyphs\" fill=\"{color}\" \
         transform=\"rotate({turn:.3} {:.2} {:.2})\">{}</text>",
        b.min.x,
        b.max.y - b.height() * BELOW,
        b.height() * FONT,
        b.width(),
        c.x,
        c.y,
        escaped(text),
    );
}

fn hex(Rgb([r, g, b]): Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Text as XML allows it: control characters are left out, as no XML may have them.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => out.push(c),
        }
    }
    out
}

/// What kind of picture it is, by how it begins.
fn kind(data: &[u8]) -> &'static str {
    match data {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, ..] => "image/jpeg",
        [b'G', b'I', b'F', ..] => "image/gif",
        [b'B', b'M', ..] => "image/bmp",
        [b'R', b'I', b'F', b'F', ..] => "image/webp",
        _ => "image/svg+xml",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Traits;

    const STYLE: Style = Style {
        color: Rgb([1, 2, 255]),
        width: 5.0,
        dash: crate::dash::Dash::Solid,
        heads: crate::heads::Heads::None,
    };

    #[test]
    fn an_export_is_in_millimetres_and_holds_everything() {
        let mut d = Drawing::default();
        assert!(area(&d, Unit::Mm).is_none());
        let mut pictures = Pictures::default();
        let picture = pictures.add(b"\x89PNG".as_slice().into());
        d.add(
            STYLE,
            Shape::Rect {
                a: pt(0.0, -2100.0),
                b: pt(900.0, 0.0),
                turn: 0.0,
            },
        );
        d.add(
            STYLE,
            Shape::Picture {
                picture,
                a: pt(0.0, 0.0),
                b: pt(1.0, 1.0),
                turn: 30.0,
                mirrored: true,
                inverted: true,
            },
        );
        d.add_with(
            STYLE,
            Shape::Text {
                text: "a < b & \u{1}c".to_owned(),
                a: pt(0.0, 0.0),
                b: pt(300.0, 100.0),
                turn: 0.0,
            },
            Traits {
                faded: true,
                ..Traits::default()
            },
        );
        let at = area(&d, Unit::Mm).unwrap();
        let text = svg(&d, &pictures, at, Behind::Black, Unit::Mm);
        assert!(text.contains(&format!("width=\"{:.2}mm\"", at.width())));
        assert!(text.contains("#0102ff"));
        assert!(text.contains("data:image/png;base64,"));
        assert!(text.contains("url(#inverted)"));
        assert!(text.contains("a &lt; b &amp; c"));
        assert_eq!(text.matches("<g").count(), text.matches("</g>").count());
        assert!(!svg(&d, &pictures, at, Behind::Nothing, Unit::Mm).contains("#000"));
        let on = |fit| {
            let background = Background {
                picture,
                inverted: false,
                fit,
                brightness: 0.5,
                tile_mm: 300.0,
            };
            let behind = Behind::Picture(background, 2.0);
            svg(&d, &pictures, at, behind, Unit::Mm)
        };
        assert!(on(Fit::Stretch).contains(&format!("height=\"{:.2}\" pres", at.height())));
        assert!(on(Fit::Fit).contains(&format!("height=\"{:.2}\" pres", at.width() / 2.0)));
        assert!(on(Fit::Cover).contains(&format!("width=\"{:.2}\" h", at.height() * 2.0)));
        assert!(on(Fit::Tile).contains("width=\"300.00\" height=\"150.00\"><image"));
    }

    #[test]
    fn an_inverted_export_is_dark_on_white_and_keeps_hues() {
        assert_eq!(Rgb::WHITE.inverted(), Rgb([0; 3]));
        assert_eq!(Rgb([0; 3]).inverted(), Rgb::WHITE);
        let red = Rgb([0xfa, 0x4d, 0x56]);
        let Rgb([r, g, b]) = red.inverted();
        assert!(r > 150 && g < 40 && b < 40, "still red, and darker");
        assert_eq!(red.inverted().inverted(), red);
        let mut d = Drawing::default();
        let mut pictures = Pictures::default();
        let picture = pictures.add(b"\x89PNG".as_slice().into());
        let (a, b) = (pt(0.0, -900.0), pt(900.0, 100.0));
        let white = Style {
            color: Rgb::WHITE,
            ..STYLE
        };
        d.add(white, Shape::Rect { a, b, turn: 0.0 });
        d.add(
            STYLE,
            Shape::Picture {
                picture,
                a,
                b,
                turn: 0.0,
                mirrored: false,
                inverted: true,
            },
        );
        let part = Part {
            has_floor: true,
            is_inverted: true,
            ..area(&d, Unit::Mm).unwrap().into()
        };
        let of = |behind| svg(&d, &pictures, part, behind, Unit::Mm);
        let text = of(Behind::Black);
        assert!(text.contains("fill=\"#fff\"") && !text.contains("fill=\"#000\""));
        assert!(text.contains("stroke=\"#000000\"") && !text.contains("#ffffff"));
        assert!(text.contains("stroke=\"#bbbbbb\""), "the floor");
        assert!(!text.contains("filter"), "a picture is as it came");
        assert!(!of(Behind::Nothing).contains("#fff"));
    }

    #[test]
    fn sizes_are_written_beside_what_they_are_of() {
        let mut real = Drawing::default();
        let line = |a, b| Shape::Line { a, b };
        real.add(STYLE, line(pt(0.0, 0.0), pt(2400.0, 0.0)));
        real.add(STYLE, line(pt(3000.0, 0.0), pt(3000.0, -1000.0)));
        real.add(STYLE, line(pt(5000.0, 0.0), pt(4000.0, -1000.0)));
        let (a, b) = (pt(0.0, -2100.0), pt(900.0, -100.0));
        real.add(STYLE, Shape::Rect { a, b, turn: 0.0 });
        let (a, b) = (pt(0.0, -3000.0), pt(700.0, -3000.0));
        real.add(STYLE, Shape::Measure { a, b });
        for kind in [crate::model::Kind::Person, crate::model::Kind::Cat] {
            let view = crate::mesh::View::Front;
            let model = crate::model::Model::new(kind, view, pt(1500.0, 0.0), 0);
            real.add(STYLE, Shape::Model(model));
        }
        // Seen from farther away, it's still as large.
        let mut seen = real.clone();
        let ids: Vec<_> = real.objects().iter().map(|o| o.id).collect();
        for id in &ids {
            let small = seen.get(*id).unwrap().shape.map(|p| p * 0.5);
            seen.set_shape(*id, small);
        }
        write_sizes(&mut seen, &real, Unit::Mm);
        let texts: Vec<_> = seen
            .objects()
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Text { text, .. } => Some((text.as_str(), o.shape.frame())),
                _ => None,
            })
            .collect();
        let written: Vec<_> = texts.iter().map(|(text, _)| *text).collect();
        assert_eq!(written, ["2400", "1000", "1414", "900 × 2000"]);
        for (i, (text, at)) in texts.iter().enumerate() {
            let shape = &seen.get(ids[i]).unwrap().shape;
            for p in at.corners() {
                assert!(shape.distance(p) > STYLE.width / 2.0, "{text}");
            }
        }
        assert!(texts[0].1.max.y < 0.0, "above a level line");
        assert!(texts[1].1.min.x > 1500.0, "at the right of an upright one");
        let all = area(&seen, Unit::Mm).unwrap();
        assert!(texts.iter().all(|(_, at)| all.union(*at) == all));
        // Nothing to write on is no trouble.
        let mut none = Drawing::default();
        write_sizes(&mut none, &Drawing::default(), Unit::Mm);
        assert!(none.objects().is_empty());
    }

    #[test]
    fn the_floor_is_exported_where_it_is_in_sight() {
        let d = Drawing::default();
        let floors = |top, bottom, has_floor| {
            let area = Bounds::of(pt(0.0, top), pt(1000.0, bottom));
            let part = Part {
                has_floor,
                ..area.into()
            };
            let text = svg(&d, &Pictures::default(), part, Behind::Nothing, Unit::Mm);
            text.matches("<line").count()
        };
        assert_eq!(floors(-900.0, 20.0, true), 1);
        assert_eq!(floors(-900.0, 20.0, false), 0);
        assert_eq!(floors(-900.0, -100.0, true), 0);
    }

    #[test]
    fn edges_and_hidden_lines_are_exported_if_they_are_shown() {
        let mut d = Drawing::default();
        let kind = crate::model::Kind::Table;
        let view = crate::mesh::View::Isometric;
        let model = crate::model::Model::new(kind, view, Pt::default(), 0);
        let style = Style {
            color: Rgb::WHITE,
            width: 5.0,
            dash: crate::dash::Dash::Solid,
            heads: crate::heads::Heads::None,
        };
        d.add(style, Shape::Model(model));
        let paths = |has_topology, has_hidden| {
            let part = Part {
                has_topology,
                has_hidden,
                ..area(&d, Unit::Mm).unwrap().into()
            };
            let text = svg(&d, &Pictures::default(), part, Behind::Nothing, Unit::Mm);
            text.matches("<path").count()
        };
        assert!(paths(false, true) > paths(false, false));
        assert!(paths(true, false) > paths(false, false));
    }

    #[test]
    fn what_has_a_body_is_in_the_picture_and_not_drawn_again() {
        let model = |x| {
            let at = pt(x, 0.0);
            let view = crate::mesh::View::Front;
            Shape::Model(crate::model::Model::new(
                crate::model::Kind::Ball,
                view,
                at,
                0,
            ))
        };
        let mut d = Drawing::default();
        let style = Style {
            color: Rgb([255, 0, 0]),
            width: 5.0,
            dash: crate::dash::Dash::Solid,
            heads: crate::heads::Heads::None,
        };
        let lit = d.add(style, model(0.0));
        d.add(style, model(3000.0));
        let body = Drawn {
            lines: Shape::Figure { lines: Vec::new() },
            ink: Rgb([0; 3]),
            strength: 0.5,
            wide: 1.0,
            beside: None,
            pieces: Vec::new(),
        };
        let drawn = HashMap::from([(lit, body)]);
        let bodies = Bodies {
            drawn: &drawn,
            picture: b"png",
        };
        let area = area(&d, Unit::Mm).unwrap();
        let pictures = Pictures::default();
        let with = svg_with(&d, &pictures, area, Behind::Black, Unit::Mm, Some(bodies));
        assert_eq!(with.matches("<image").count(), 1);
        let paths = |text: &str| text.matches("<path").count();
        let lines = svg(&d, &pictures, area, Behind::Black, Unit::Mm);
        assert_eq!(paths(&lines), 2 * paths(&with));
        assert!(!lines.contains("<image"));
    }

    #[test]
    fn a_note_is_exported_with_its_text_in_lines() {
        let mut d = Drawing::default();
        let shape = Shape::Note {
            text: "Refrigerators go here".to_owned(),
            at: pt(100.0, -100.0),
            on: None,
            side: Default::default(),
        };
        d.add(STYLE, shape);
        let at = area(&d, Unit::Mm).unwrap();
        assert!(at.width() >= notes::SIDE);
        let text = svg(&d, &Pictures::default(), at, Behind::Nothing, Unit::Mm);
        assert!(text.contains("<rect x=\"62.00\" y=\"-138.00\" width=\"76.00\""));
        assert!(text.contains(">Refrigerators</text>") && text.contains(">go here</text>"));
        assert!(text.contains("#f1c21b"));
    }
}
