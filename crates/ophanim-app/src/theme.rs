//! Colors, sizes and egui's style. Change them here, nowhere else.
//!
//! The canvas is pure black, which a projector shows as no light at all, so controls
//! are white on black.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};
use ophanim_core::drawing::Rgb;

pub const CANVAS: Color32 = Color32::BLACK;
/// Behind the puck: the drawing shows through, dimmed by half.
pub const VEIL: Color32 = Color32::from_black_alpha(128);
pub const GRID_DOT: Color32 = Color32::from_rgb(0x50, 0x50, 0x50);
/// Boxes and menus are black too: their edges set them apart.
pub const PANEL: Color32 = Color32::BLACK;
pub const HOVER: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x2c);
pub const LINE: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
/// The sign on a video that waits, points.
pub const PLAY_SIGN: f32 = 48.0;
pub const TEXT: Color32 = Color32::from_rgb(0xe4, 0xe4, 0xe4);
pub const TEXT2: Color32 = Color32::from_rgb(0xa8, 0xa8, 0xa8);
/// The edges of boxes and buttons.
pub const EDGE: Color32 = Color32::from_rgb(0x8d, 0x8d, 0x8d);
/// Selection, guides, what's switched on, and the button that Enter presses (Carbon Teal 30).
pub const ACCENT: Color32 = Color32::from_rgb(0x3d, 0xdb, 0xd9);
/// What makes things move, among the forces: the opposite of the accent (Carbon Red 50).
pub const OPPOSITE: Color32 = Color32::from_rgb(0xfa, 0x4d, 0x56);
/// The dark lines on what has a body, a little lighter than nothing at all.
pub const OUTLINE: Rgb = ophanim_core::export::OUTLINE;
/// What to write on a note, and what's chosen of its text: on its yellow.
pub const NOTE_HINT: Color32 = Color32::from_rgb(0x5e, 0x4a, 0x05);
pub const NOTE_CHOSEN: Color32 = Color32::from_rgb(0xff, 0xf0, 0xb3);
/// Not calibrated, or something's wrong (Carbon Orange 40): apart from the accent.
pub const WARNING: Color32 = Color32::from_rgb(0xff, 0x83, 0x2b);

/// The laser pointer.
pub const LASER: Color32 = Color32::from_rgb(0xff, 0x2d, 0x2d);

/// What glows in a fire.
pub const EMBER: Color32 = Color32::from_rgb(0xff, 0x8a, 0x2e);

/// The puck's and dial's icons and text.
pub const DIAL: Color32 = Color32::WHITE;
/// What isn't meant now on the dial, and that if it's switched on. Opaque, or what's behind
/// would show through.
pub const DIM: Color32 = Color32::from_rgb(0x7a, 0x7a, 0x7a);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x23, 0x80, 0x7f);
/// What can't be used now, on the dial.
pub const OFF: Color32 = Color32::from_rgb(0x55, 0x55, 0x55);
pub const RADIUS: u8 = 6;
/// Between a panel's edge and what's in it.
pub const PAD: egui::Margin = egui::Margin::same(16);

/// The font of what's written in letters that are all as wide.
const MONOSPACED: &str = "IBM Plex Mono";

/// The font of the wordmark.
pub fn light() -> FontFamily {
    FontFamily::Name("light".into())
}

/// The font of all that's written on the canvas: every letter as wide as the others.
pub fn written(size: f32) -> egui::FontId {
    egui::FontId::monospace(size)
}

pub fn color(Rgb([r, g, b]): Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn apply(ctx: &egui::Context) {
    // Windows' own UI font; egui's built-in one stands in where it's missing.
    let mut fonts = FontDefinitions::default();
    let usual = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts.families.insert(light(), usual);
    fonts.font_data.insert(
        MONOSPACED.to_owned(),
        FontData::from_static(ophanim_core::letters::WRITTEN).into(),
    );
    let monospace = fonts.families.entry(FontFamily::Monospace).or_default();
    // What it lacks is taken from egui's own.
    monospace.insert(0, MONOSPACED.to_owned());
    // It has the arrows that egui's own font lacks.
    for family in [FontFamily::Proportional, light()] {
        let fallbacks = fonts.families.entry(family).or_default();
        fallbacks.push(MONOSPACED.to_owned());
    }
    for (family, file) in [
        (FontFamily::Proportional, "segoeui.ttf"),
        (light(), "segoeuisl.ttf"),
    ] {
        let path = std::path::Path::new(r"C:\Windows\Fonts").join(file);
        let (Ok(bytes), Some(list)) = (std::fs::read(path), fonts.families.get_mut(&family)) else {
            continue;
        };
        list.insert(0, file.to_owned());
        fonts
            .font_data
            .insert(file.to_owned(), FontData::from_owned(bytes).into());
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
        let mut v = Visuals::dark();
        v.override_text_color = Some(TEXT);
        v.panel_fill = CANVAS;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, EDGE);
        v.extreme_bg_color = CANVAS;
        v.text_cursor.stroke.color = ACCENT;
        v.selection.bg_fill = ACCENT.gamma_multiply(0.3);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(RADIUS);
        }
        v.widgets.inactive.weak_bg_fill = CANVAS;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, EDGE);
        v.widgets.hovered.weak_bg_fill = HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, DIAL);
        v.widgets.active.weak_bg_fill = HOVER;
        v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
        style.visuals = v;
        style.interaction.selectable_labels = false;
        style.interaction.tooltip_delay = 0.4;
        style.spacing.button_padding = egui::vec2(12.0, 8.0);
    });
}
