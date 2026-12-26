//! Colors, sizes and egui's style. Change them here, nowhere else.
//!
//! The canvas is pure black, which a projector shows as no light at all, so controls
//! are white on black.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};
use ophanim_core::drawing::Rgb;

pub const CANVAS: Color32 = Color32::BLACK;
/// Behind the puck and its dial: the drawing shows through, dimmed by half.
pub const VEIL: Color32 = Color32::from_black_alpha(128);
pub const GRID_DOT: Color32 = Color32::from_rgb(0x50, 0x50, 0x50);
pub const PANEL: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);
pub const HOVER: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
pub const LINE: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
pub const TEXT: Color32 = Color32::from_rgb(0xe4, 0xe4, 0xe4);
pub const TEXT2: Color32 = Color32::from_rgb(0xa8, 0xa8, 0xa8);
/// Selection, guides and what's switched on (Carbon Cyan 40, as in Seraphim).
pub const ACCENT: Color32 = Color32::from_rgb(0x33, 0xb1, 0xff);
/// The button that Enter presses.
pub const MAIN: Color32 = Color32::from_rgb(0x0b, 0x5a, 0x8a);
/// Not calibrated, unsaved (Carbon Yellow 30).
pub const WARNING: Color32 = Color32::from_rgb(0xf1, 0xc2, 0x1b);

/// The laser pointer.
pub const LASER: Color32 = Color32::from_rgb(0xff, 0x2d, 0x2d);

/// The puck's and dial's icons and text.
pub const DIAL: Color32 = Color32::WHITE;
/// What can't be used now, on the dial.
pub const OFF: Color32 = Color32::from_rgb(0x55, 0x55, 0x55);
pub const RADIUS: u8 = 6;
/// Between a panel's edge and what's in it.
pub const PAD: egui::Margin = egui::Margin::same(16);

/// The font of the wordmark.
pub fn light() -> FontFamily {
    FontFamily::Name("light".into())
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
        v.window_stroke = Stroke::new(1.0, LINE);
        v.selection.bg_fill = ACCENT.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(RADIUS);
        }
        v.widgets.hovered.weak_bg_fill = HOVER;
        style.visuals = v;
        style.interaction.selectable_labels = false;
        style.interaction.tooltip_delay = 0.4;
        style.spacing.button_padding = egui::vec2(12.0, 8.0);
    });
}
