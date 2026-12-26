//! Draws an SVG, or a part of it. What's drawn is resvg's, but resvg gives everything that's
//! clipped a layer of its own as large as all of it, up to 25 times the picture drawn. A plan is
//! clipped all over: a small part of a large one would take gigabytes. Here, a layer is never
//! larger than the picture, and there's none where the clip changes nothing.

use resvg::tiny_skia::{
    BlendMode, FillRule, IntRect, Mask, Paint, PathSegment, Pixmap, PixmapMut, PixmapPaint, Rect,
    Transform,
};
use resvg::usvg::{self, ClipPath, Group, ImageKind, Node, Path};

/// Room around what's clipped for its soft edges, pixels.
const SOFT: f32 = 2.0;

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
        Node::Group(g) if g.mask().is_none() && g.filters().is_empty() => {
            // `None` is a layer with nothing in sight.
            let _ = layer(g, by, canvas);
        }
        Node::Path(path) if is_plain(path) => plain(path, by, canvas),
        Node::Image(image) => match image.kind() {
            ImageKind::SVG(tree) if image.is_visible() => render(tree, by, canvas),
            _ => others(node, by, canvas),
        },
        _ => others(node, by, canvas),
    }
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
    let sight = Rect::from_xywh(0.0, 0.0, canvas.width() as f32, canvas.height() as f32)?;
    let sight = all.to_rect().outset(SOFT, SOFT)?.intersect(&sight)?;
    let sight: IntRect = sight.round_out()?;
    let is_only_clipped = g.opacity() == usvg::Opacity::ONE
        && g.blend_mode() == usvg::BlendMode::Normal
        && !g.isolate();
    if is_only_clipped && clips(g).all(|clip| shows_all(clip, by, sight.to_rect())) {
        group(g, by, canvas);
        return Some(());
    }
    let mut pixels = Pixmap::new(sight.width(), sight.height())?;
    let inside = by.post_translate(-sight.x() as f32, -sight.y() as f32);
    group(g, inside, &mut pixels.as_mut());
    for clip in clips(g) {
        pixels.apply_mask(&cut_out(clip, inside, sight.width(), sight.height())?);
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
            <mask id="m"><rect width="70" height="70" fill="gray"/></mask></defs>"#;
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
                let both = ours.data().iter().zip(theirs.data());
                // Round edges come out a little different where they're cut elsewhere.
                let other = both.filter(|(a, b)| a.abs_diff(**b) > 2).count();
                assert!(other < 130, "{other} {scale} {inside}");
            }
        }
    }
}
