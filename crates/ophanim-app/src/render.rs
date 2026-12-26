//! Draws an SVG, or a part of it. What's drawn is resvg's, but resvg gives everything that's
//! clipped a layer of its own as large as all of it, up to 25 times the picture drawn. A plan is
//! clipped all over: a small part of a large one would take gigabytes. Here, a layer is never
//! larger than the picture, and there's none where the clip changes nothing.

use resvg::tiny_skia::{
    BlendMode, FillRule, IntRect, Mask, MaskType, Paint, PathBuilder, PathSegment, Pixmap,
    PixmapMut, PixmapPaint, Rect, Transform,
};
use resvg::usvg::filter::{ColorInterpolation, ColorMatrixKind, Filter, Kind};
use resvg::usvg::{self, ClipPath, Group, ImageKind, Node, Path};

/// Room around what's clipped for its soft edges, pixels.
const SOFT: f32 = 2.0;

/// The colors an export gives an inverted picture, which `core/export.rs` writes.
#[rustfmt::skip]
const INVERSION: [f32; 20] = [
    -1.0, 0.0, 0.0, 0.0, 1.0,
    0.0, -1.0, 0.0, 0.0, 1.0,
    0.0, 0.0, -1.0, 0.0, 1.0,
    0.0, 0.0, 0.0, 1.0, 0.0,
];

/// Draws all of an SVG onto `canvas`, moved and scaled.
pub fn render(tree: &usvg::Tree, by: Transform, canvas: &mut PixmapMut<'_>) {
    group(tree.root(), by, canvas);
}

fn group(group: &Group, by: Transform, canvas: &mut PixmapMut<'_>) {
    for node in group.children() {
        self::node(node, by, canvas);
    }
}

fn node(node: &Node, by: Transform, canvas: &mut PixmapMut<'_>) {
    match node {
        Node::Group(g) if g.filters().iter().all(|f| is_inversion(f)) => {
            // `None` is a layer with nothing in sight.
            let _ = layer(g, by, canvas);
        }
        Node::Path(path) if is_plain(path) => plain(path, by, canvas),
        Node::Image(image) => match image.kind() {
            ImageKind::SVG(tree) if image.is_visible() => {
                // The same.
                let _ = picture(tree, by, canvas);
            }
            _ => others(node, by, canvas),
        },
        _ => others(node, by, canvas),
    }
}

/// An SVG in another: what's beyond its sides doesn't show, and it mixes with nothing else.
fn picture(tree: &usvg::Tree, by: Transform, canvas: &mut PixmapMut<'_>) -> Option<()> {
    let sides = Rect::from_xywh(0.0, 0.0, tree.size().width(), tree.size().height())?;
    let sight = in_sight(sides.transform(by)?, canvas)?;
    let mut pixels = Pixmap::new(sight.width(), sight.height())?;
    let inside = by.post_translate(-sight.x() as f32, -sight.y() as f32);
    render(tree, inside, &mut pixels.as_mut());
    let mut mask = Mask::new(sight.width(), sight.height())?;
    let sides = PathBuilder::from_rect(sides);
    mask.fill_path(&sides, FillRule::Winding, true, inside);
    pixels.apply_mask(&mask);
    let (at, paint) = ((sight.x(), sight.y()), PixmapPaint::default());
    canvas.draw_pixmap(
        at.0,
        at.1,
        pixels.as_ref(),
        &paint,
        Transform::identity(),
        None,
    );
    Some(())
}

/// The pixels that something takes of those there are.
fn in_sight(all: Rect, canvas: &PixmapMut<'_>) -> Option<IntRect> {
    let sight = Rect::from_xywh(0.0, 0.0, canvas.width() as f32, canvas.height() as f32)?;
    all.outset(SOFT, SOFT)?.intersect(&sight)?.round_out()
}

/// What only resvg can draw.
fn others(node: &Node, by: Transform, canvas: &mut PixmapMut<'_>) {
    // It moves what it draws to the top left.
    if let Some(all) = node.abs_layer_bounding_box() {
        let by = by.pre_translate(all.x(), all.y());
        let _ = resvg::render_node(node, by, canvas);
    }
}

fn layer(g: &Group, by: Transform, canvas: &mut PixmapMut<'_>) -> Option<()> {
    let by = by.pre_concat(g.transform());
    if !g.should_isolate() {
        group(g, by, canvas);
        return Some(());
    }
    let all = g.layer_bounding_box().transform(by)?;
    let sight = in_sight(all.to_rect(), canvas)?;
    let is_only_clipped = g.opacity() == usvg::Opacity::ONE
        && g.blend_mode() == usvg::BlendMode::Normal
        && !g.isolate()
        && g.mask().is_none()
        && g.filters().is_empty();
    let has_no_edge = || clips(g).all(|clip| shows_all(clip, by, sight.to_rect()));
    if is_only_clipped && has_no_edge() && !mixes(g) {
        group(g, by, canvas);
        return Some(());
    }
    let mut pixels = Pixmap::new(sight.width(), sight.height())?;
    let inside = by.post_translate(-sight.x() as f32, -sight.y() as f32);
    group(g, inside, &mut pixels.as_mut());
    for _ in g.filters() {
        invert(&mut pixels);
    }
    for clip in clips(g) {
        pixels.apply_mask(&cut_out(clip, inside, sight.width(), sight.height())?);
    }
    for mask in std::iter::successors(g.mask(), |mask| mask.mask()) {
        pixels.apply_mask(&shown_by(mask, inside, sight.width(), sight.height())?);
    }
    let paint = PixmapPaint {
        opacity: g.opacity().get(),
        blend_mode: blend_mode(g.blend_mode()),
        ..PixmapPaint::default()
    };
    let (x, y) = (sight.x(), sight.y());
    canvas.draw_pixmap(x, y, pixels.as_ref(), &paint, Transform::identity(), None);
    Some(())
}

/// Whether something in it changes with what's behind it: only its own layer, if it has one.
fn mixes(group: &Group) -> bool {
    group.children().iter().any(|node| match node {
        Node::Group(g) => g.blend_mode() != usvg::BlendMode::Normal || mixes(g),
        _ => false,
    })
}

/// Whether a filter is the one that an export inverts pictures with, and resvg isn't needed.
fn is_inversion(filter: &Filter) -> bool {
    let [only] = filter.primitives() else {
        return false;
    };
    let Kind::ColorMatrix(matrix) = only.kind() else {
        return false;
    };
    let ColorMatrixKind::Matrix(matrix) = matrix.kind() else {
        return false;
    };
    only.color_interpolation() == ColorInterpolation::SRGB && matrix[..] == INVERSION
}

fn invert(pixels: &mut Pixmap) {
    for pixel in pixels.data_mut().chunks_exact_mut(4) {
        // Premultiplied: full light is as much as is seen.
        for i in 0..3 {
            pixel[i] = pixel[3].saturating_sub(pixel[i]);
        }
    }
}

/// How much a mask shows.
fn shown_by(mask: &usvg::Mask, by: Transform, w: u32, h: u32) -> Option<Mask> {
    let mut pixels = Pixmap::new(w, h)?;
    group(mask.root(), by, &mut pixels.as_mut());
    let mut around = Mask::new(w, h)?;
    let area = PathBuilder::from_rect(mask.rect().to_rect());
    around.fill_path(&area, FillRule::Winding, true, by);
    pixels.apply_mask(&around);
    let kind = match mask.kind() {
        usvg::MaskType::Luminance => MaskType::Luminance,
        usvg::MaskType::Alpha => MaskType::Alpha,
    };
    Some(Mask::from_pixmap(pixels.as_ref(), kind))
}

/// What clips a group: its clip, that clip's own, and so on.
fn clips(group: &Group) -> impl Iterator<Item = &ClipPath> {
    std::iter::successors(group.clip_path(), |clip| clip.clip_path())
}

/// Whether a clip leaves all of `sight` as it is: a rectangle around it.
fn shows_all(clip: &ClipPath, by: Transform, sight: Rect) -> bool {
    let by = by.pre_concat(clip.transform());
    let [Node::Path(path)] = clip.root().children() else {
        return false;
    };
    let is_level = by.kx == 0.0 && by.ky == 0.0;
    if !is_level || !path.is_visible() || !is_rectangle(path) {
        return false;
    }
    path.data().bounds().transform(by).is_some_and(|b| {
        let is_beside = b.left() <= sight.left() && b.right() >= sight.right();
        is_beside && b.top() <= sight.top() && b.bottom() >= sight.bottom()
    })
}

/// Whether a path is one level rectangle: from corner to corner along its sides.
fn is_rectangle(path: &Path) -> bool {
    let b = path.data().bounds();
    let mut corners = Vec::new();
    for segment in path.data().segments() {
        match segment {
            PathSegment::MoveTo(p) if corners.is_empty() => corners.push(p),
            PathSegment::LineTo(p) => corners.push(p),
            PathSegment::Close => {}
            _ => return false,
        }
    }
    // Some close it with a line of its own.
    if corners.len() == 5 && corners[4] == corners[0] {
        corners.pop();
    }
    let is_corner =
        |x: f32, y: f32| (x == b.left() || x == b.right()) && (y == b.top() || y == b.bottom());
    corners.len() == 4
        && corners.iter().all(|p| is_corner(p.x, p.y))
        && (0..4).all(|i| {
            let (p, q) = (corners[i], corners[(i + 1) % 4]);
            (p.x == q.x) != (p.y == q.y)
        })
}

/// What a clip leaves.
fn cut_out(clip: &ClipPath, by: Transform, w: u32, h: u32) -> Option<Mask> {
    let mut mask = Mask::new(w, h)?;
    cut(clip.root(), by.pre_concat(clip.transform()), &mut mask)?;
    Some(mask)
}

fn cut(shapes: &Group, by: Transform, mask: &mut Mask) -> Option<()> {
    for shape in shapes.children() {
        match shape {
            Node::Path(path) if path.is_visible() => {
                let rule = path
                    .fill()
                    .map_or(FillRule::Winding, |f| fill_rule(f.rule()));
                let soft = path.rendering_mode().use_shape_antialiasing();
                mask.fill_path(path.data(), rule, soft, by);
            }
            Node::Group(g) => {
                let by = by.pre_concat(g.transform());
                if g.clip_path().is_none() {
                    cut(g, by, mask)?;
                    continue;
                }
                let (w, h) = (mask.width(), mask.height());
                let mut its = Mask::new(w, h)?;
                cut(g, by, &mut its)?;
                for clip in clips(g) {
                    let other = cut_out(clip, by, w, h)?;
                    let both = its.data_mut().iter_mut().zip(other.data());
                    both.for_each(|(a, b)| *a = (u16::from(*a) * u16::from(*b) / 255) as u8);
                }
                let both = mask.data_mut().iter_mut().zip(its.data());
                both.for_each(|(a, b)| *a = (*a).max(*b));
            }
            Node::Text(text) => cut(text.flattened(), by, mask)?,
            _ => {}
        }
    }
    Some(())
}

/// Whether it has colors only, as nearly everything in a plan. Drawn here, as resvg can't draw
/// a level or upright line alone.
fn is_plain(path: &Path) -> bool {
    let is_color = |paint: &usvg::Paint| matches!(paint, usvg::Paint::Color(_));
    path.fill().is_none_or(|f| is_color(f.paint()))
        && path.stroke().is_none_or(|s| is_color(s.paint()))
}

fn plain(path: &Path, by: Transform, canvas: &mut PixmapMut<'_>) {
    if !path.is_visible() || !is_in_sight(path, by, canvas) {
        return;
    }
    let paint = |paint: &usvg::Paint, opacity: usvg::Opacity| {
        let mut plain = Paint {
            anti_alias: path.rendering_mode().use_shape_antialiasing(),
            ..Paint::default()
        };
        if let usvg::Paint::Color(c) = paint {
            plain.set_color_rgba8(c.red, c.green, c.blue, opacity.to_u8());
        }
        plain
    };
    let fill = |canvas: &mut PixmapMut<'_>| {
        let b = path.data().bounds();
        if let Some(f) = path.fill().filter(|_| b.width() > 0.0 && b.height() > 0.0) {
            let paint = paint(f.paint(), f.opacity());
            canvas.fill_path(path.data(), &paint, fill_rule(f.rule()), by, None);
        }
    };
    let stroke = |canvas: &mut PixmapMut<'_>| {
        if let Some(s) = path.stroke() {
            let paint = paint(s.paint(), s.opacity());
            canvas.stroke_path(path.data(), &paint, &s.to_tiny_skia(), by, None);
        }
    };
    if path.paint_order() == usvg::PaintOrder::FillAndStroke {
        fill(canvas);
        stroke(canvas);
    } else {
        stroke(canvas);
        fill(canvas);
    }
}

fn is_in_sight(path: &Path, by: Transform, canvas: &PixmapMut<'_>) -> bool {
    let Some(b) = path.stroke_bounding_box().transform(by) else {
        return true;
    };
    b.right() >= -SOFT
        && b.bottom() >= -SOFT
        && b.left() <= canvas.width() as f32 + SOFT
        && b.top() <= canvas.height() as f32 + SOFT
}

fn fill_rule(rule: usvg::FillRule) -> FillRule {
    match rule {
        usvg::FillRule::NonZero => FillRule::Winding,
        usvg::FillRule::EvenOdd => FillRule::EvenOdd,
    }
}

fn blend_mode(mode: usvg::BlendMode) -> BlendMode {
    match mode {
        usvg::BlendMode::Normal => BlendMode::SourceOver,
        usvg::BlendMode::Multiply => BlendMode::Multiply,
        usvg::BlendMode::Screen => BlendMode::Screen,
        usvg::BlendMode::Overlay => BlendMode::Overlay,
        usvg::BlendMode::Darken => BlendMode::Darken,
        usvg::BlendMode::Lighten => BlendMode::Lighten,
        usvg::BlendMode::ColorDodge => BlendMode::ColorDodge,
        usvg::BlendMode::ColorBurn => BlendMode::ColorBurn,
        usvg::BlendMode::HardLight => BlendMode::HardLight,
        usvg::BlendMode::SoftLight => BlendMode::SoftLight,
        usvg::BlendMode::Difference => BlendMode::Difference,
        usvg::BlendMode::Exclusion => BlendMode::Exclusion,
        usvg::BlendMode::Hue => BlendMode::Hue,
        usvg::BlendMode::Saturation => BlendMode::Saturation,
        usvg::BlendMode::Color => BlendMode::Color,
        usvg::BlendMode::Luminosity => BlendMode::Luminosity,
    }
}

#[cfg(test)]
mod tests {
    use resvg::tiny_skia::PremultipliedColorU8;

    use super::*;

    #[test]
    fn it_draws_what_resvg_draws() {
        let defs = r#"<defs>
            <clipPath id="a"><rect x="10" y="10" width="60.5" height="50"/></clipPath>
            <clipPath id="b" clip-path="url(#a)"><circle cx="50" cy="50" r="30"/></clipPath>
            <clipPath id="c"><rect width="40" height="90" clip-path="url(#b)"/>
              <rect x="60" y="20" width="20" height="60"/></clipPath>
            <clipPath id="d"><path d="M0 0H100V100H0ZM20 20H80V80H20Z" clip-rule="evenodd"/>
            </clipPath>
            <clipPath id="e"/>
            <linearGradient id="g"><stop stop-color="red"/><stop offset="1"/></linearGradient>
            <mask id="m"><rect width="70" height="70" fill="gray"/></mask>
            <mask id="n" mask="url(#m)" style="mask-type:alpha"><circle cx="40" cy="50" r="30"/></mask>
            <filter id="i" color-interpolation-filters="sRGB" x="0" y="0" width="1" height="1">
              <feColorMatrix values="-1 0 0 0 1 0 -1 0 0 1 0 0 -1 0 1 0 0 0 1 0"/></filter></defs>"#;
        for inside in [
            r#"<path d="M0 50H100M50 0V100" stroke="red" stroke-width="3"/>"#,
            r#"<g clip-path="url(#a)"><path d="M0 20H100" stroke="red" stroke-width="3"/></g>"#,
            r#"<g clip-path="url(#a)"><rect x="20" y="20" width="9" height="9"/></g>"#,
            r#"<g clip-path="url(#b)"><rect width="100" height="100" fill="blue"/></g>"#,
            r#"<g clip-path="url(#c)"><rect width="100" height="100" fill="lime"/></g>"#,
            r#"<g clip-path="url(#d)"><rect width="100" height="100" fill="lime"/></g>"#,
            r#"<g clip-path="url(#e)"><rect width="100" height="100" fill="lime"/></g>"#,
            r#"<g clip-path="url(#a)" transform="rotate(20)"><rect width="90" height="90"/></g>"#,
            r#"<g opacity=".5"><circle cx="40" cy="40" r="30"/><circle cx="60" cy="40" r="30"/></g>"#,
            r#"<rect width="90" height="60" fill="lime"/>
               <circle cx="50" cy="50" r="30" fill="red" style="mix-blend-mode:multiply"/>"#,
            r#"<rect x="5" y="5" width="80" height="80" fill="url(#g)" stroke="blue"/>"#,
            r#"<rect width="100" height="100" fill="red" mask="url(#m)"/>"#,
            r#"<rect width="100" height="100" fill="red" mask="url(#n)"/>"#,
            r#"<rect width="80" height="80" fill="red" opacity=".4" filter="url(#i)"/>"#,
            r#"<rect width="100" height="100" fill="lime"/><g clip-path="url(#a)">
               <rect width="100" height="100" fill="red" style="mix-blend-mode:multiply"/></g>"#,
        ] {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">{defs}{inside}</svg>"#
            );
            let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap();
            for (scale, x, y) in [(1.3, 0.0, 0.0), (2.0, -37.5, -20.25), (6.0, -100.0, -90.0)] {
                let by = Transform::from_row(scale, 0.0, 0.0, scale, x, y);
                let [mut ours, mut theirs] = [(); 2].map(|()| Pixmap::new(130, 130).unwrap());
                render(&tree, by, &mut ours.as_mut());
                resvg::render(&tree, by, &mut theirs.as_mut());
                let both = ours.pixels().iter().zip(theirs.pixels());
                // Round edges come out a little different where they're cut elsewhere, and so
                // may a side of what's inverted.
                let parts = |p: &PremultipliedColorU8| [p.red(), p.green(), p.blue(), p.alpha()];
                let differs = |(a, b)| {
                    let mut both = parts(a).into_iter().zip(parts(b));
                    both.any(|(a, b)| a.abs_diff(b) > 2)
                };
                let other = both.filter(|(a, b)| differs((*a, *b))).count();
                assert!(other <= 130, "{other} {scale} {inside}");
            }
        }
    }

    #[test]
    fn an_svg_in_another_stays_in_its_sides_and_mixes_with_nothing() {
        let inner = r#"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">
            <rect x="-50" y="10" width="200" height="30" fill="red" style="mix-blend-mode:multiply"/>
            </svg>"#;
        let options = usvg::Options {
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_string: Box::new(move |_, _| {
                    let tree = usvg::Tree::from_str(inner, &usvg::Options::default()).ok()?;
                    Some(ImageKind::SVG(tree))
                }),
                ..usvg::ImageHrefResolver::default()
            },
            ..usvg::Options::default()
        };
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <rect width="100" height="100"/>
            <image x="25" y="25" width="50" height="50" href="inner"/></svg>"#;
        let tree = usvg::Tree::from_str(svg, &options).unwrap();
        let mut pixels = Pixmap::new(100, 100).unwrap();
        render(&tree, Transform::identity(), &mut pixels.as_mut());
        let red = |x, y| pixels.pixel(x, y).map(|p| p.red());
        assert_eq!(
            [red(50, 50), red(10, 50), red(90, 50)],
            [Some(255), Some(0), Some(0)]
        );
    }
}
