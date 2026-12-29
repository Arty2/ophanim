//! What stands in for a title bar, which there is none of: the logo and version at the top
//! left, by which the window is moved; the drawing's name in the middle; its buttons at the
//! top right; and its edges, which resize it. None of it shows in full screen.

use egui::text::LayoutJob;
use egui::{Align2, Area, Color32, Context, CursorIcon, Event, FontId, Id, PointerButton, Pos2};
use egui::{Rect, ResizeDirection, Response, Sense, Stroke, TextFormat, Ui, Vec2};
use egui::{ViewportCommand, vec2};

use crate::app::{App, Command};
use crate::icons::Icon;
use crate::panels::Panel;
use crate::screen::is_full_screen;
use crate::theme;
use crate::updater::Offer;
use crate::{notes, playing};

/// From the window's edges, points: past where they resize it.
pub const MARGIN: f32 = 12.0;
/// The height of the top row.
pub const ROW: f32 = 28.0;
/// The window is resized from this close to its edges, and to its corners.
const EDGE: f32 = 6.0;
const CORNER: f32 = 14.0;
const LOGO: f32 = 20.0;
const WORDMARK: f32 = 15.0;
/// Between the wordmark's letters, as a part of their size (as in Seraphim).
const SPACED: f32 = 0.16;
const SMALL: f32 = 12.0;
pub const ICON: f32 = 18.0;
/// The radius of the dot that says something is to be done.
const DOT: f32 = 3.5;
/// The drawing's name, and the longest one shown, in points and as a part of the window.
const NAME_TEXT: f32 = 14.0;
const NAME: f32 = 480.0;
const NAME_PART: f32 = 0.25;

/// The part of the window's edge that `at` is on.
fn edge(at: Pos2, window: Rect) -> Option<ResizeDirection> {
    use ResizeDirection as D;
    if !window.contains(at) {
        return None;
    }
    let near = |reach: f32| {
        [
            at.x - window.min.x < reach,
            window.max.x - at.x < reach,
            at.y - window.min.y < reach,
            window.max.y - at.y < reach,
        ]
    };
    match near(CORNER) {
        [true, _, true, _] => return Some(D::NorthWest),
        [_, true, true, _] => return Some(D::NorthEast),
        [true, _, _, true] => return Some(D::SouthWest),
        [_, true, _, true] => return Some(D::SouthEast),
        _ => {}
    }
    match near(EDGE) {
        [true, ..] => Some(D::West),
        [_, true, ..] => Some(D::East),
        [_, _, true, _] => Some(D::North),
        [.., true] => Some(D::South),
        _ => None,
    }
}

pub fn is_maximized(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

/// Resizes the window from its edges; gives whether they have the pointer, which then isn't
/// the canvas's.
pub fn input(app: &App, ui: &Ui, window: Rect) -> bool {
    let ctx = ui.ctx();
    if is_full_screen(ctx) || is_maximized(ctx) || app.board.is_dragging() || app.panning {
        return false;
    }
    let pressed = ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } => edge(*pos, window),
            _ => None,
        })
    });
    if let Some(direction) = pressed {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        return true;
    }
    let over = ctx.pointer_hover_pos().and_then(|p| edge(p, window));
    if let Some(direction) = over {
        use ResizeDirection as D;
        ctx.set_cursor_icon(match direction {
            D::North | D::South => CursorIcon::ResizeVertical,
            D::East | D::West => CursorIcon::ResizeHorizontal,
            D::NorthWest | D::SouthEast => CursorIcon::ResizeNwSe,
            D::NorthEast | D::SouthWest => CursorIcon::ResizeNeSw,
        });
    }
    over.is_some()
}

pub fn show(app: &mut App, ctx: &Context) {
    let mut asked = Vec::new();
    // Beside the annotations, which run the window's full height.
    let covered = notes::covers(app, ctx, app.window);
    Area::new(Id::unique("brand"))
        .anchor(Align2::LEFT_TOP, [MARGIN + covered, MARGIN])
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.horizontal(|ui| {
                ui.set_height(ROW);
                ui.spacing_mut().item_spacing.x = 10.0;
                brand(ui, &mut asked);
                update(app, ui, &mut asked);
            });
            ui.horizontal(|ui| {
                ui.set_height(ROW);
                // The first icon starts where the logo does.
                ui.add_space((ICON - ROW) / 2.0);
                ui.spacing_mut().item_spacing.x = 2.0;
                toolbar(app, ui, &mut asked);
            });
        });
    Area::new(Id::unique("name"))
        .anchor(Align2::CENTER_TOP, [covered / 2.0, MARGIN])
        .show(ctx, |ui| {
            let unsaved = if app.board.is_unsaved() { "• " } else { "" };
            let name = format!("{unsaved}{}", app.name());
            let mut job =
                LayoutJob::simple_singleline(name, FontId::proportional(NAME_TEXT), theme::TEXT);
            // Clear of both sides in a small window.
            let width = (ctx.content_rect().width() * NAME_PART).min(NAME);
            job.wrap = egui::text::TextWrapping::truncate_at_width(width);
            let text = ui.painter().layout_job(job);
            let size = vec2(text.size().x, ROW);
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
            let at = rect.left_center() - vec2(0.0, text.size().y / 2.0);
            ui.painter().galley(at, text, theme::TEXT);
            // The window is also moved by the file's name.
            moves(ui.ctx(), &resp, &mut asked);
        });
    Area::new(Id::unique("window buttons"))
        .anchor(Align2::RIGHT_TOP, [-MARGIN, MARGIN])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (size, resize) = if is_maximized(ctx) {
                    (Icon::Copy, "restore")
                } else {
                    (Icon::SquareOutline, "maximize")
                };
                for (icon, tip, command) in [
                    (Icon::Subtract, "minimize", Command::Minimize),
                    (size, resize, Command::Maximize),
                    (Icon::Maximize, "full-screen", Command::FullScreen),
                    (Icon::Close, "close", Command::Quit),
                ] {
                    if button(ui, icon, theme::TEXT2, &app.i18n.t(tip)).clicked() {
                        asked.push(command);
                    }
                }
            });
        });
    for command in asked {
        app.run(ctx, command);
    }
}

/// The icons under the logo and the wordmark.
fn toolbar(app: &App, ui: &mut Ui, asked: &mut Vec<Command>) {
    let (list, hides) = if app.notes.is_open {
        (Icon::LeftPanelClose, "notes-hide")
    } else {
        (Icon::LeftPanelOpen, "notes-show")
    };
    let has_crashed = app.last_run.crashed();
    let settings_tip = if has_crashed {
        "debug-after-crash"
    } else {
        "settings"
    };
    let is_calibrated = app.screen.is_calibrated();
    let calibrate = if is_calibrated {
        "calibrate"
    } else {
        "not-calibrated"
    };
    let settings = Command::Panel(Panel::Settings);
    let monitors = Command::Panel(Panel::Monitors);
    for (icon, color, tip, command) in [
        (list, theme::TEXT2, hides, Command::Notes),
        (Icon::Settings, theme::TEXT2, settings_tip, settings),
        (Icon::Calibrate, theme::TEXT2, calibrate, Command::Calibrate),
        (Icon::Screen, theme::TEXT2, "monitors", monitors),
        (
            Icon::Help,
            theme::TEXT2,
            "shortcuts",
            Command::Panel(Panel::Keys),
        ),
    ] {
        let resp = button(ui, icon, color, &app.i18n.t(tip));
        if resp.clicked() {
            asked.push(command);
        }
        let has_dot = match icon {
            Icon::Calibrate => !is_calibrated,
            Icon::Settings => has_crashed,
            _ => false,
        };
        if has_dot {
            let corner = resp.rect.center() + vec2(ICON, -ICON) / 2.0;
            ui.painter().circle_filled(corner, DOT, theme::WARNING);
        }
    }
}

/// ◎, so wide: `assets/icon/ophanim.svg`, 32 wide, two circles.
pub fn logo(painter: &egui::Painter, at: Pos2, wide: f32) {
    let unit = wide / 32.0;
    for radius in [12.8, 6.2] {
        painter.circle_stroke(at, radius * unit, Stroke::new(2.2 * unit, theme::TEXT));
    }
}

/// ◎, the wordmark and the version: together what the window is moved by.
fn brand(ui: &mut Ui, asked: &mut Vec<Command>) {
    let ctx = ui.ctx().clone();
    let format = |font: FontId, color: Color32| TextFormat {
        extra_letter_spacing: font.size * SPACED,
        font_id: font,
        color,
        ..Default::default()
    };
    let mut wordmark = LayoutJob::default();
    let font = FontId::new(WORDMARK, theme::light());
    wordmark.append("OPHANIM", 0.0, format(font, theme::TEXT));
    let wordmark = ui.painter().layout_job(wordmark);
    let version = ui.painter().layout_no_wrap(
        ophanim_core::update::current(),
        FontId::proportional(SMALL),
        theme::TEXT2,
    );

    let gap = ui.spacing().item_spacing.x;
    let texts = [wordmark, version];
    let width = LOGO + texts.iter().map(|t| gap + t.size().x).sum::<f32>();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ROW), Sense::click_and_drag());
    let painter = ui.painter();
    logo(painter, rect.left_center() + vec2(LOGO / 2.0, 0.0), LOGO);
    let mut left = rect.left() + LOGO + gap;
    for text in texts {
        let size = text.size();
        let at = egui::pos2(left, rect.center().y - size.y / 2.0);
        painter.galley(at, text, theme::TEXT);
        left += size.x + gap;
    }
    moves(&ctx, &resp, asked);
}

/// While it plays, in the place of the logo: a click has time stand still or go on, and two
/// end it.
pub fn timer(app: &mut App, ctx: &Context) {
    let Some(is_paused) = app.playing.as_ref().map(|p| p.is_paused()) else {
        return;
    };
    let covered = notes::covers(app, ctx, app.window);
    // Around the middle of the logo's circles.
    let left = MARGIN + covered + (LOGO - ROW) / 2.0;
    let (color, tip) = if is_paused {
        (theme::ACCENT, "play-goes-on")
    } else {
        (theme::TEXT, "play-pauses")
    };
    let tip = app.i18n.t(tip);
    let area = Area::new(Id::unique("timer")).fixed_pos([left, MARGIN]);
    let resp = area.show(ctx, |ui| button(ui, Icon::Timer, color, &tip));
    if resp.inner.double_clicked() {
        app.run(ctx, Command::Play);
    } else if resp.inner.clicked() {
        playing::pause(app);
    }
}

/// What the window is moved by, as by a title bar.
fn moves(ctx: &Context, resp: &Response, asked: &mut Vec<Command>) {
    if resp.double_clicked() {
        asked.push(Command::Maximize);
    } else if resp.drag_started_by(PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// A newer release, from its first mention to the restart into it.
fn update(app: &App, ui: &mut Ui, asked: &mut Vec<Command>) {
    let t = |id, tag: &str| app.i18n.t_args(id, &[("tag", tag.to_owned().into())]);
    let text = match app.updates.offer() {
        Offer::None => return,
        Offer::Newer(tag) => t("update-to", tag),
        Offer::Ready(tag) => t("restart-to-update", tag),
        Offer::Downloading(part) => {
            let percent = format!("{:.0}", part * 100.0);
            let args = [("percent", percent.into())];
            ui.colored_label(theme::TEXT2, app.i18n.t_args("downloading", &args));
            return;
        }
    };
    let text = egui::RichText::new(text).color(theme::ACCENT);
    if ui.add(egui::Button::new(text).small()).clicked() {
        asked.push(Command::Update);
    }
}

/// An icon in the accent color when it's pointed at.
fn button(ui: &mut Ui, icon: Icon, color: Color32, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(ROW), Sense::click());
    let lit = if resp.hovered() { theme::ACCENT } else { color };
    let place = Rect::from_center_size(rect.center(), Vec2::splat(ICON));
    icon.paint(ui.painter(), place, lit);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    resp.on_hover_text(tip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn edges_and_corners_resize_and_the_rest_doesnt() {
        use ResizeDirection as D;
        let window = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        for (at, direction) in [
            (pos2(1.0, 300.0), Some(D::West)),
            (pos2(799.0, 300.0), Some(D::East)),
            (pos2(400.0, 1.0), Some(D::North)),
            (pos2(400.0, 599.0), Some(D::South)),
            (pos2(10.0, 2.0), Some(D::NorthWest)),
            (pos2(790.0, 2.0), Some(D::NorthEast)),
            (pos2(2.0, 590.0), Some(D::SouthWest)),
            (pos2(790.0, 590.0), Some(D::SouthEast)),
            (pos2(400.0, 300.0), None),
            (pos2(-1.0, 300.0), None),
        ] {
            assert_eq!(edge(at, window), direction, "{at:?}");
        }
    }
}
