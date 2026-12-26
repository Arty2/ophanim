//! Calibrating the size of a projection: drag the corners of a rectangle until it's one,
//! measure it with a tape, and type what it says. And the check card, to see if it worked.

use egui::{Align2, Button, Context, Event, FontId, Key, Order, PointerButton, Pos2};
use egui::{Rect, Stroke, TextEdit, Ui, vec2};
use ophanim_core::calibrate::{Calibration, Measured, square_corners, squaring};
use ophanim_core::geom::{Bounds, Pt, pt};
use ophanim_core::view::View;

use crate::app::App;
use crate::canvas::Map;
use crate::dialog::{self, Buttons};
use crate::panels::Panel;
use crate::screen::{fill, unfill};
use crate::theme;

/// How near a corner is taken, points.
const REACH: f32 = 40.0;
const HANDLE: f32 = 12.0;
/// The rectangle's own lines, to see where it bends: as many each way.
const CELLS: usize = 8;
const TEXT: f32 = 16.0;

/// The rulers tried for the check card, millimetres: the longest that fits.
const RULERS: [f64; 6] = [1000.0, 500.0, 200.0, 100.0, 50.0, 20.0];
/// A sheet of A4 on the check card, millimetres: there's paper where there's no tape. Lying, as
/// it's held up more easily.
const A4: [f64; 2] = [297.0, 210.0];
/// The part of the canvas a ruler may take.
const RULER_PART: f64 = 0.85;

/// How far the sheet is from the square, of its length.
const SHEET_APART: f64 = 0.3;
/// Left free for the text at the card's top, pixels.
const CARD_TOP: f64 = 64.0;

/// The calibration screen.
#[derive(Debug)]
pub struct Calibrating {
    corners: [Pt; 4],
    /// The corner in hand, and from the pointer to it.
    dragged: Option<(usize, egui::Vec2)>,
    /// The corner the arrow keys move.
    chosen: usize,
    /// Width, height, and both diagonals.
    texts: [String; 4],
    /// What an earlier calibration said, and how that was written: its text is rounded.
    known: Option<([String; 4], Measured)>,
    /// The window filled the display before.
    was_full: bool,
}

pub fn start(app: &mut App, ctx: &Context) {
    app.board.cancel();
    app.panel = None;
    app.card = false;
    // A projector is calibrated as it's used: all of it.
    let was_full = fill(ctx);
    let unit = app.board.unit;
    let known = app.settings.calibration(
        app.screen.key(),
        app.screen.resolution(),
        app.screen.canvas(),
    );
    let corners = known.map_or_else(square_corners, |c| c.corners);
    // What was measured counts only for the canvas it was measured on, and that may only now
    // become full screen: better typed again than wrong.
    let measured = known.filter(|c| was_full && c.is_for(app.screen.canvas()));
    let known = measured.map(|c| {
        let m = c.measured;
        let [a, b] = m
            .diagonals
            .map_or_else(Default::default, |d| d.map(|v| unit.text(v)));
        ([unit.text(m.width), unit.text(m.height), a, b], m)
    });
    let texts = known.as_ref().map(|(texts, _)| texts.clone());
    app.screen.set_plain(true);
    app.calibrating = Some(Calibrating {
        corners,
        dragged: None,
        chosen: 0,
        texts: texts.unwrap_or_default(),
        known,
        was_full,
    });
}

pub fn close(app: &mut App, ctx: &Context) {
    if let Some(c) = app.calibrating.take() {
        unfill(ctx, c.was_full);
    }
    app.screen.set_plain(false);
}

fn place(window: Rect, part: Pt) -> Pos2 {
    window.min + vec2(part.x as f32, part.y as f32) * window.size()
}

impl Calibrating {
    /// What was typed; `None` until it's a width and a height that make sense.
    fn result(&self, app: &App) -> Option<Calibration> {
        let [width, height, a, b] = [0, 1, 2, 3].map(|i| {
            let same = self.known.as_ref().filter(|(t, _)| t[i] == self.texts[i]);
            let was = same.and_then(|(_, m)| match i {
                0 => Some(m.width),
                1 => Some(m.height),
                _ => m.diagonals.map(|d| d[i - 2]),
            });
            was.or_else(|| app.board.unit.parse(&self.texts[i]))
        });
        let made = Calibration {
            display: app.screen.key().to_owned(),
            resolution: app.screen.resolution(),
            canvas: app.screen.canvas(),
            corners: self.corners,
            measured: Measured {
                width: width?,
                height: height?,
                diagonals: a.zip(b).map(|(a, b)| [a, b]),
            },
        };
        made.is_valid().then_some(made)
    }

    fn move_corner(&mut self, i: usize, to: Pt, window: Rect) {
        let was = self.corners[i];
        self.corners[i] = pt(to.x.clamp(0.0, 1.0), to.y.clamp(0.0, 1.0));
        let size = pt(f64::from(window.width()), f64::from(window.height()));
        // Only where the four still make a rectangle's picture.
        if squaring(self.corners, size).is_none() {
            self.corners[i] = was;
        }
    }
}

/// Shows it, with all of the window its own.
pub fn show(app: &mut App, ui: &Ui, window: Rect) {
    let Some(mut c) = app.calibrating.take() else {
        return;
    };
    let ctx = ui.ctx().clone();
    // The fields have their own clicks.
    let is_over_fields = ctx.pointer_latest_pos().is_some_and(|p| {
        ctx.layer_id_at(p)
            .is_some_and(|layer| layer.order == Order::Foreground)
    });
    for e in ui.input(|i| i.events.clone()) {
        match e {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } if !is_over_fields => {
                let near = |i: &usize| place(window, c.corners[*i]).distance(pos);
                let nearest = (0..4).min_by(|a, b| near(a).total_cmp(&near(b)));
                if let Some(i) = nearest.filter(|i| near(i) <= REACH) {
                    c.dragged = Some((i, place(window, c.corners[i]) - pos));
                    c.chosen = i;
                }
            }
            Event::PointerButton {
                button: PointerButton::Primary,
                pressed: false,
                ..
            } => c.dragged = None,
            Event::PointerMoved(pos) => {
                if let Some((i, by)) = c.dragged {
                    let part = (pos + by - window.min) / window.size();
                    c.move_corner(i, pt(part.x.into(), part.y.into()), window);
                }
            }
            _ => {}
        }
    }
    if !ctx.egui_wants_keyboard_input() {
        // A pixel at a time.
        let step = pt(
            1.0 / f64::from(app.screen.canvas()[0]),
            1.0 / f64::from(app.screen.canvas()[1]),
        );
        for (key, by) in [
            (Key::ArrowLeft, pt(-step.x, 0.0)),
            (Key::ArrowRight, pt(step.x, 0.0)),
            (Key::ArrowUp, pt(0.0, -step.y)),
            (Key::ArrowDown, pt(0.0, step.y)),
        ] {
            let times = ctx.input_mut(|i| i.count_and_consume_key(egui::Modifiers::NONE, key));
            for _ in 0..times {
                c.move_corner(c.chosen, c.corners[c.chosen] + by, window);
            }
        }
    }
    let painter = ui.painter_at(window);
    painter.rect_filled(window, 0.0, theme::CANVAS);
    rectangle(&painter, window, &c);
    let done = fields(app, &ctx, &mut c);
    app.calibrating = Some(c);
    match done {
        None => {}
        Some(Done::Cancel) => close(app, &ctx),
        Some(Done::Save(calibration)) => {
            app.settings.set_calibration(calibration);
            app.save_settings();
            app.screen.set_plain(false);
            app.screen.follow(&ctx, window, &app.settings);
            app.view = app.fresh_view();
            // Straight to the proof.
            app.card = true;
            app.calibrating = None;
        }
        Some(Done::Forget) => {
            let key = app.screen.key().to_owned();
            app.settings.forget_calibration(&key);
            app.save_settings();
            close(app, &ctx);
            app.screen.follow(&ctx, window, &app.settings);
            app.view = app.fresh_view();
        }
        Some(Done::Remote) => {
            close(app, &ctx);
            app.panel = Some(Panel::Remote);
        }
    }
}

/// The rectangle to square up, with its grid, bent as its corners say.
fn rectangle(painter: &egui::Painter, window: Rect, c: &Calibrating) {
    let size = pt(f64::from(window.width()), f64::from(window.height()));
    if let Some(warp) = squaring(c.corners, size) {
        let [from, _, to, _] = square_corners();
        let at = |u: f64, v: f64| {
            let part = pt(from.x + (to.x - from.x) * u, from.y + (to.y - from.y) * v);
            let p = warp.apply(pt(part.x * size.x, (part.y - 1.0) * size.y));
            window.left_bottom() + vec2(p.x as f32, p.y as f32)
        };
        for i in 0..=CELLS {
            let part = i as f64 / CELLS as f64;
            let line = if i == 0 || i == CELLS {
                Stroke::new(2.0, theme::DIAL)
            } else {
                Stroke::new(1.0, theme::LINE)
            };
            painter.line_segment([at(part, 0.0), at(part, 1.0)], line);
            painter.line_segment([at(0.0, part), at(1.0, part)], line);
        }
        let thin = Stroke::new(1.0, theme::LINE);
        painter.line_segment([at(0.0, 0.0), at(1.0, 1.0)], thin);
        painter.line_segment([at(0.0, 1.0), at(1.0, 0.0)], thin);
    }
    for (i, corner) in c.corners.iter().enumerate() {
        let color = if i == c.chosen {
            theme::ACCENT
        } else {
            theme::DIAL
        };
        let at = place(window, *corner);
        painter.circle(at, HANDLE, theme::VEIL, Stroke::new(2.0, color));
        painter.circle_filled(at, 1.5, color);
    }
}

enum Done {
    Save(Calibration),
    /// Back to what's shown without any calibration.
    Forget,
    /// On to the remote, which is calibrated too.
    Remote,
    Cancel,
}

fn fields(app: &App, ctx: &Context, c: &mut Calibrating) -> Option<Done> {
    let t = |id| app.i18n.t(id);
    let mut done = None;
    let answer = dialog::show(ctx, "calibrate", &t("calibrate"), dialog::MEDIUM, |ui| {
        let optional = t("calibrate-optional");
        for (names, i, hint) in [
            (["calibrate-width", "calibrate-height"], 0, ""),
            (["calibrate-falling", "calibrate-rising"], 2, &*optional),
        ] {
            dialog::halves(ui, |left, right| {
                for (side, (ui, name)) in [left, right].into_iter().zip(names).enumerate() {
                    ui.colored_label(theme::TEXT2, t(name));
                    let field = TextEdit::singleline(&mut c.texts[i + side])
                        .desired_width(f32::INFINITY)
                        .hint_text(hint)
                        .font(FontId::proportional(TEXT));
                    ui.add(field);
                }
            });
            ui.add_space(4.0);
        }
        dialog::halves(ui, |left, right| {
            let press = |ui: &mut Ui, id, is_on| {
                let button = Button::new(t(id)).min_size(vec2(ui.available_width(), 0.0));
                let press = |ui: &mut Ui| ui.add_enabled(is_on, button).clicked();
                ui.vertical_centered(press).inner
            };
            if press(left, "calibrate-reset", true) {
                c.corners = square_corners();
            }
            if press(right, "calibrate-remove", app.screen.is_calibrated()) {
                done = Some(Done::Forget);
            }
        });
        let made = c.result(app);
        dialog::tip(ui, 4, |ui| {
            ui.label(t("calibrate-corners"));
            ui.label(t("calibrate-measure"));
            said(app, ui, c, made.as_ref());
        });
        let is_made = made.is_some();
        Buttons::new(t("close"), Some(Done::Cancel))
            .apart(t("remote"), Some(Done::Remote))
            .main(t("save"), made.map(Done::Save), is_made)
            .then(t("cancel"), Some(Done::Cancel))
    });
    done.or(answer.flatten())
}

/// How lengths are written, or what the ones typed come to.
fn said(app: &App, ui: &mut Ui, c: &Calibrating, made: Option<&Calibration>) {
    let unit = app.board.unit;
    let Some(made) = made else {
        let is_typed = c.texts[..2].iter().all(|t| !t.trim().is_empty());
        if is_typed {
            ui.colored_label(theme::WARNING, app.i18n.t("calibrate-no-sense"));
        } else {
            let args = [("metre", unit.text(1000.0).into())];
            ui.colored_label(theme::TEXT2, app.i18n.t_args("calibrate-units", &args));
        }
        return;
    };
    let mm = made.mm_per_px();
    let args = [
        ("across", format!("{:.2}", mm.x).into()),
        ("down", format!("{:.2}", mm.y).into()),
    ];
    ui.colored_label(theme::TEXT2, app.i18n.t_args("calibrate-pixel", &args));
    if let Some(skew) = made.measured.skew() {
        let args = [("off", unit.text(skew).into())];
        ui.colored_label(theme::ACCENT, app.i18n.t_args("calibrate-skew", &args));
    }
}

/// The check card: a ruler and a square at their real size, whatever the view shows.
pub fn card(app: &App, ui: &Ui, window: Rect, map: &Map) {
    if !app.card {
        return;
    }
    let painter = ui.painter_at(window);
    painter.rect_filled(window, 0.0, theme::CANVAS);
    let mm = app.screen.mm_per_px();
    let [w, h] = app.screen.canvas().map(|px| f64::from(px) * mm);
    let fits = |long: &&f64| **long <= w * RULER_PART;
    let long = RULERS.iter().find(fits).unwrap_or(&RULERS[5]);
    let side = RULERS.iter().find(|s| **s <= h * 0.5 && **s < *long);
    // The middle of the canvas is the middle of the card.
    let mut view = View::new(mm);
    let middle = map.with_view(view).screen(window.center());
    view.origin = Pt::default() - view.to_world(middle);
    let map = map.with_view(view);
    let line = Stroke::new(2.0, theme::DIAL);
    let write = |at: Pt, align, text: String, color| {
        painter.text(map.pos(at), align, text, FontId::proportional(TEXT), color);
    };
    let left = -long / 2.0;
    let y = h * 0.32;
    let tick = (long / 40.0).max(mm * 8.0);
    painter.line_segment([map.pos(pt(left, y)), map.pos(pt(-left, y))], line);
    for i in 0..=100u32 {
        // Lines closer than some pixels run together.
        if i % 10 != 0 && (long / 100.0) / mm < 5.0 {
            continue;
        }
        let x = left + long * f64::from(i) / 100.0;
        let up = match i {
            _ if i % 10 == 0 => tick * 2.0,
            _ if i % 5 == 0 => tick * 1.4,
            _ => tick,
        };
        painter.line_segment([map.pos(pt(x, y)), map.pos(pt(x, y - up))], line);
    }
    let unit = app.board.unit;
    let below = pt(0.0, y + tick * 0.6);
    write(below, Align2::CENTER_TOP, unit.text(*long), theme::TEXT);
    let up = -h * 0.12;
    let frame = |at: Pt, [w, h]: [f64; 2]| {
        let corners = Bounds::of(at, at + pt(w, h)).corners();
        let corners = corners.map(|p| map.pos(p));
        painter.add(egui::Shape::closed_line(corners.to_vec(), line));
    };
    let half = side.map_or(0.0, |side| side / 2.0);
    let sheet = pt(half + A4[0] * SHEET_APART, up + half - A4[1]);
    if sheet.x + A4[0] <= w / 2.0 && sheet.y >= -h / 2.0 + mm * CARD_TOP {
        frame(sheet, A4);
        let middle = sheet + pt(A4[0], A4[1]) * 0.5;
        write(middle, Align2::CENTER_CENTER, "A4".to_owned(), theme::TEXT);
    }
    if let Some(side) = side {
        frame(pt(-half, up - half), [*side, *side]);
        let text = format!("{0} × {0}", unit.text(*side));
        write(pt(0.0, up), Align2::CENTER_CENTER, text, theme::TEXT);
    }
    let (id, color) = if app.screen.is_calibrated() {
        ("card", theme::TEXT2)
    } else {
        ("not-calibrated", theme::WARNING)
    };
    let at = window.center_top() + vec2(0.0, 24.0);
    painter.text(
        at,
        Align2::CENTER_TOP,
        app.i18n.t(id),
        FontId::proportional(TEXT),
        color,
    );
}
