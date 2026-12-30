//! Carbon icons, rasterised by egui_extras at the size and DPI they're drawn at, and
//! tinted at draw time.

use std::collections::HashMap;

use egui::emath::Rot2;
use egui::{Color32, ColorImage, Context, Id, Mesh, Painter, Pos2, Rect};
use egui::{TextureHandle, TextureOptions, Vec2};

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

impl Icon {
    /// Paints the icon to fill `rect`, tinted `color`.
    ///
    /// Rasterised at exactly the drawn size in physical pixels, on whole pixels: drawing
    /// the SVG at its own 32 px size and scaling it down to 16–20 px blurs every edge.
    /// Each size is drawn once and kept.
    pub fn paint(self, painter: &Painter, rect: Rect, color: Color32) {
        use egui::emath::GuiRounding as _;
        let ctx = painter.ctx();
        let rect = rect.round_to_pixels(ctx.pixels_per_point());
        let px = [pixels(ctx, rect.width()), pixels(ctx, rect.height())];
        if let Some(tex) = self.texture(ctx, px) {
            painter.image(tex.id(), rect, WHOLE, color);
        }
    }

    /// Paints an outline around where [`Self::paint_turned`] would put the icon, to clear
    /// what's behind it.
    pub fn paint_outline(self, painter: &Painter, at: Pos2, size: f32, turn: f32, color: Color32) {
        let size = size * (1.0 + 2.0 * OUTLINE_ROOM / SIDE);
        self.paint_mesh(painter, at, (size, turn), color, Drawing::Outline);
    }

    /// How far it goes from its middle, of its side, for a circle to fit closely around it.
    pub fn reach(self, ctx: &Context) -> f32 {
        /// Enough to tell to a hundredth.
        const FINE: u32 = 128;
        let id = Id::unique("icon reaches");
        let known = |d: &mut egui::util::IdTypeMap| {
            let known = d.get_temp_mut_or_default::<HashMap<Self, f32>>(id);
            known.get(&self).copied()
        };
        if let Some(reach) = ctx.data_mut(known) {
            return reach;
        }
        let reach = self
            .drawn([FINE; 2], Drawing::Icon)
            .map_or(0.5, |img| farthest(&img));
        ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<HashMap<Self, f32>>(id)
                .insert(self, reach);
        });
        reach
    }

    /// The same in the middle of `at`, so large, turned clockwise by `turn` radians.
    pub fn paint_turned(self, painter: &Painter, at: Pos2, size: f32, turn: f32, color: Color32) {
        self.paint_mesh(painter, at, (size, turn), color, Drawing::Icon);
    }

    fn paint_mesh(
        self,
        painter: &Painter,
        at: Pos2,
        (size, turn): (f32, f32),
        color: Color32,
        drawing: Drawing,
    ) {
        let px = pixels(painter.ctx(), size);
        let Some(tex) = self.texture_of(painter.ctx(), [px; 2], drawing) else {
            return;
        };
        let mut mesh = Mesh::with_texture(tex.id());
        let rect = Rect::from_center_size(at, Vec2::splat(size));
        mesh.add_rect_with_uv(rect, WHOLE, color);
        mesh.rotate(Rot2::from_angle(turn), at);
        painter.add(mesh);
    }

    /// The icon drawn white at `px`, from the cache or drawn now.
    pub fn texture(self, ctx: &Context, px: [u32; 2]) -> Option<TextureHandle> {
        self.texture_of(ctx, px, Drawing::Icon)
    }

    fn texture_of(self, ctx: &Context, px: [u32; 2], drawing: Drawing) -> Option<TextureHandle> {
        let id = Id::unique("icon textures");
        let key = (self, px, drawing);
        // Looked up in place: `get_temp` would clone the whole cache.
        let cached = ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<IconCache>(id)
                .0
                .get(&key)
                .cloned()
        });
        if let Some(t) = cached {
            return Some(t);
        }
        let mut img = self.drawn(px, drawing)?;
        guard_transparent(&mut img);
        let tex = ctx.load_texture(
            format!("icon {} {}x{} {drawing:?}", self.name(), px[0], px[1]),
            img,
            TextureOptions::LINEAR,
        );
        ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<IconCache>(id)
                .0
                .insert(key, tex.clone());
        });
        Some(tex)
    }

    fn drawn(self, px: [u32; 2], drawing: Drawing) -> Option<ColorImage> {
        let svg = match drawing {
            Drawing::Icon => self.svg().to_owned(),
            Drawing::Outline => outline(self.svg()),
        };
        egui_extras::image::load_svg_bytes_with_size(
            svg.as_bytes(),
            egui::SizeHint::Size {
                width: px[0],
                height: px[1],
                maintain_aspect_ratio: true,
            },
            &resvg::usvg::Options::default(),
        )
        .ok()
    }
}

/// How an icon is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Drawing {
    Icon,
    /// With a wide line around all of it.
    Outline,
}

/// Carbon's icons' side, in their own units.
const SIDE: f32 = 32.0;
/// How far an outline goes out of the icon's square, and how wide its line is, half of it
/// outside the icon.
const OUTLINE_ROOM: f32 = 6.0;
const OUTLINE: f32 = 11.0;

const WHOLE: Rect = Rect {
    min: egui::Pos2::ZERO,
    max: egui::pos2(1.0, 1.0),
};

/// So many points, in whole pixels.
pub fn pixels(ctx: &Context, points: f32) -> u32 {
    (points * ctx.pixels_per_point()).round().max(1.0) as u32
}

/// An icon's SVG with a line around everything in it, and room for that.
fn outline(svg: &str) -> String {
    let side = SIDE + 2.0 * OUTLINE_ROOM;
    let with =
        format!("<svg stroke=\"#ffffff\" stroke-width=\"{OUTLINE}\" stroke-linejoin=\"round\" ");
    let room = format!("viewBox=\"-{OUTLINE_ROOM} -{OUTLINE_ROOM} {side} {side}\"");
    // A few of Carbon's say themselves that they have no line.
    svg.replace("stroke-width=\"0\"", "")
        .replacen("<svg ", &with, 1)
        .replacen("viewBox=\"0 0 32 32\"", &room, 1)
}

/// The farthest that anything in it is from its middle, of its width.
fn farthest(img: &ColorImage) -> f32 {
    let [wide, high] = img.size;
    let middle = egui::vec2(wide as f32, high as f32) / 2.0;
    let drawn = img.pixels.iter().enumerate().filter(|(_, p)| p.a() > 127);
    let far = drawn.map(|(i, _)| {
        let at = egui::vec2((i % wide) as f32 + 0.5, (i / wide) as f32 + 0.5);
        (at - middle).length()
    });
    far.fold(0.0, f32::max) / wide as f32
}

/// Drawn icons by icon, size in pixels, and how.
#[derive(Clone, Default)]
struct IconCache(HashMap<(Icon, [u32; 2], Drawing), TextureHandle>);

/// The texel fully transparent ones become (black, alpha 1 of 255: invisible).
const GUARD_TEXEL: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 1);

/// Makes every fully transparent texel almost so, before the image is uploaded.
///
/// Intel Iris Xe's DirectX 12 driver corrupts 4 × 4 blocks of a new texture whose texels
/// are all exactly (0, 0, 0, 0) when it's filled in one upload, as egui's are (it shows
/// as red or garbage blocks inside icons; gfx-rs/wgpu#10651, #3552). A texel of alpha
/// 1/255 can't be told from clear on screen, and no block is all zeros any more.
pub fn guard_transparent(img: &mut ColorImage) {
    for p in &mut img.pixels {
        if *p == Color32::TRANSPARENT {
            *p = GUARD_TEXEL;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_is_around_all_of_its_icon() {
        // The square says itself that it has no line.
        for icon in [Icon::Cursor1, Icon::SquareOutline, Icon::Erase] {
            // The same scale: 4 pixels to a unit.
            let inner = icon.drawn([128; 2], Drawing::Icon).unwrap();
            let outer = icon.drawn([176; 2], Drawing::Outline).unwrap();
            for y in 0..128 {
                for x in 0..128 {
                    if inner.pixels[y * 128 + x].a() > 127 {
                        for (dx, dy) in [(0, 0), (12, 0), (0, 12), (24, 12), (12, 24)] {
                            let at = (y + 12 + dy) * 176 + x + 12 + dx;
                            assert!(outer.pixels[at].a() > 127, "{icon:?} {x} {y}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn an_icon_reaches_as_far_as_what_is_drawn_of_it() {
        let ctx = Context::default();
        // A square from 4 to 28 of 32, with rounded corners, and a circle of 14.
        let square = Icon::SquareOutline.reach(&ctx) * SIDE;
        assert!((16.0..17.0).contains(&square), "{square}");
        let circle = Icon::CircleOutline.reach(&ctx) * SIDE;
        assert!((circle - 14.0).abs() < 0.3, "{circle}");
    }

    #[test]
    fn no_texel_is_left_all_zero() {
        let mut img = ColorImage::new([4, 4], vec![Color32::TRANSPARENT; 16]);
        img.pixels[5] = Color32::WHITE;
        guard_transparent(&mut img);
        assert!(img.pixels.iter().all(|p| *p != Color32::TRANSPARENT));
        assert_eq!(img.pixels[5], Color32::WHITE);
    }
}
