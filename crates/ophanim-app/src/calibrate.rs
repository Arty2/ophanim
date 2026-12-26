//! Calibrating the size of a projection: drag the corners of a grid until it's square, then
//! make a bar as long as it says, by a tape. And the check card, to see if it worked.

use egui::{
    Align2, Button, Color32, Context, Event, FontId, Key, Modifiers, Order, PointerButton, Pos2,
};
use egui::{Rect, RichText, Stroke, Ui, vec2};
use ophanim_core::calibrate::{Calibration, Measured, Warp, square_corners, squaring};
use ophanim_core::geom::{Bounds, Pt, pt};
use ophanim_core::view::View;

use crate::app::App;
use crate::canvas::Map;
use crate::dialog::{self, Buttons};
use crate::panels::{Panel, unit_name};
use crate::screen::{fill, unfill};
use crate::theme;

/// How near a corner is taken, points.
const REACH: f32 = 40.0;
const HANDLE: f32 = 12.0;
/// The grid's own lines, to see where it bends: as many each way.
const CELLS: usize = 8;
const TEXT: f32 = 16.0;

/// The bars and rulers, millimetres: the longest that fits.
const RULERS: [f64; 6] = [1000.0, 500.0, 200.0, 100.0, 50.0, 20.0];
/// A sheet of A4 on the check card, millimetres: there's paper where there's no tape. Lying, as
/// it's held up more easily.
const A4: [f64; 2] = [297.0, 210.0];
/// The part of the canvas a ruler may take.
const RULER_PART: f64 = 0.85;
/// Where the bars are, as parts of the canvas: the level one down, the upright one across.
const BARS: (f64, f64) = (0.86, 0.12);
/// How far up the upright one stands, so low that it's measured from the floor.
const FOOT: f64 = 0.07;
/// The shortest a bar is made, pixels.
const SHORTEST: f64 = 20.0;
/// How much faster it goes with Shift.
const FASTER: f64 = 10.0;

/// How far the sheet is from the square, of its length.
const SHEET_APART: f64 = 0.3;
/// Left free for the text at the card's top, pixels.
const CARD_TOP: f64 = 64.0;

/// The calibration screen.
#[derive(Debug)]
pub struct Calibrating {
    corners: [Pt; 4],
    /// What's in hand, and from the pointer to it.
    held: Option<(Held, egui::Vec2)>,
    /// The corner the arrow keys move; without one they make the bar longer or shorter.
    chosen: Option<usize>,
    /// Millimetres in a pixel across.
    mm: f64,
    /// How many times as much it is down: not every projector's pixels are square.
    down: f64,
    /// The upright bar is the one that's made longer or shorter.
    is_upright: bool,
    /// The window filled the display before.
    was_full: bool,
}

#[derive(Debug, Clone, Copy)]
enum Held {
    Corner(usize),
    /// An end of a bar: whether it's the upright one, and how long that is, millimetres. It
    /// stays that long until it's let go.
    Bar(bool, f64),
}

pub fn start(app: &mut App, ctx: &Context) {
    app.board.cancel();
    app.panel = None;
    app.card = false;
    // A projector is calibrated as it's used: all of it.
    let was_full = fill(ctx);
    let known = app.settings.calibration(
        app.screen.key(),
        app.screen.resolution(),
        app.screen.canvas(),
    );
    let mm = known.map_or_else(
        || Pt::default() + pt(1.0, 1.0) * app.screen.mm_per_px(),
        Calibration::mm_per_px,
    );
    app.calibrating = Some(Calibrating {
        corners: known.map_or_else(square_corners, |c| c.corners),
        held: None,
        chosen: None,
        mm: mm.x,
        down: mm.y / mm.x,
        is_upright: false,
        was_full,
    });
    app.screen.set_plain(true);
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

/// The two bars, each its length in millimetres and its ends on the window.
struct Bars {
    level: (f64, [Pos2; 2]),
    upright: (f64, [Pos2; 2]),
}

impl Calibrating {
    /// What it comes to; `None` if it makes no sense.
    fn result(&self, app: &App) -> Option<Calibration> {
        let canvas = app.screen.canvas();
        let made = Calibration {
            display: app.screen.key().to_owned(),
            resolution: app.screen.resolution(),
            canvas,
            corners: self.corners,
            measured: Measured::of(canvas, pt(self.mm, self.mm * self.down)),
        };
        made.is_valid().then_some(made)
    }

    fn move_corner(&mut self, i: usize, to: Pt, window: Rect) {
        let was = self.corners[i];
        self.corners[i] = pt(to.x.clamp(0.0, 1.0), to.y.clamp(0.0, 1.0));
        // Only where the four still make a rectangle's picture.
        if squaring(self.corners, size(window)).is_none() {
            self.corners[i] = was;
        }
    }

    /// How the grid is drawn, points of the window up from its left bottom.
    fn warp(&self, window: Rect) -> Option<Warp> {
        let even = Warp::stretch(1.0 / self.down);
        Some(even.then(&squaring(self.corners, size(window))?))
    }

    /// Points in a millimetre of the level bar.
    fn per_mm(&self, ppp: f64) -> f64 {
        1.0 / (self.mm * ppp)
    }

    fn bars(&self, window: Rect, ppp: f64) -> Option<Bars> {
        let warp = self.warp(window)?;
        let (all, k) = (size(window), self.per_mm(ppp));
        let on = |p: Pt| {
            let p = warp.apply(p);
            window.left_bottom() + vec2(p.x as f32, p.y as f32)
        };
        // Before the warp down is this much longer or shorter.
        let high = all.y * self.down;
        let fits = |room: f64| {
            let long = RULERS.iter().find(|long| **long * k <= room * RULER_PART);
            *long.unwrap_or(&RULERS[5])
        };
        let held = |is_upright| match self.held {
            Some((Held::Bar(it, long), _)) if it == is_upright => Some(long),
            _ => None,
        };
        let across = held(false).unwrap_or_else(|| fits(all.x));
        let y = -high * (1.0 - BARS.0);
        let half = across * k / 2.0;
        let up = held(true).unwrap_or_else(|| fits(high).min(across));
        let (x, foot) = (all.x * BARS.1, -high * FOOT);
        let middle = all.x / 2.0;
        Some(Bars {
            level: (across, [on(pt(middle - half, y)), on(pt(middle + half, y))]),
            upright: (up, [on(pt(x, foot)), on(pt(x, foot - up * k))]),
        })
    }

    /// Makes the chosen bar this many pixels longer.
    fn lengthen(&mut self, px: f64, window: Rect, ppp: f64) {
        let Some(bars) = self.bars(window, ppp) else {
            return;
        };
        if self.is_upright {
            self.set_length(bars.upright.0, bars.upright.0 / (self.mm * self.down) + px);
        } else {
            self.set_length(bars.level.0, bars.level.0 / self.mm + px);
        }
    }

    /// Has the chosen bar, of `long` millimetres, be this many pixels long. The level one takes
    /// the upright one along, as pixels are nearly square.
    fn set_length(&mut self, long: f64, px: f64) {
        let mm = long / px.max(SHORTEST);
        if self.is_upright {
            self.down = (mm / self.mm).clamp(ALIKE.0, ALIKE.1);
        } else {
            self.mm = mm.clamp(PIXEL.0, PIXEL.1);
        }
    }

    fn drag_bar(&mut self, to: Pos2, window: Rect, ppp: f64) {
        let Some((warp, bars)) = self.warp(window).zip(self.bars(window, ppp)) else {
            return;
        };
        let to = to - window.left_bottom();
        let at = warp.undo(pt(to.x.into(), to.y.into()));
        let all = size(window);
        if self.is_upright {
            // Its foot stays where it is.
            let long = -at.y / self.down - all.y * FOOT;
            self.set_length(bars.upright.0, long * ppp);
        } else {
            let half = (at.x - all.x / 2.0).abs();
            self.set_length(bars.level.0, 2.0 * half * ppp);
        }
    }
}

/// How much taller than wide a pixel may be.
const ALIKE: (f64, f64) = (0.6, 1.6);
/// The finest and coarsest pixels, millimetres.
const PIXEL: (f64, f64) = (0.02, 50.0);

fn size(window: Rect) -> Pt {
    pt(f64::from(window.width()), f64::from(window.height()))
}

/// Shows it, with all of the window its own.
pub fn show(app: &mut App, ui: &Ui, window: Rect) {
    let Some(mut c) = app.calibrating.take() else {
        return;
    };
    let ctx = ui.ctx().clone();
    let ppp = f64::from(ctx.pixels_per_point());
    // The buttons have their own clicks.
    let is_over_box = ctx.pointer_latest_pos().is_some_and(|p| {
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
            } if !is_over_box => {
                let corners = c.corners.map(|at| place(window, at));
                let corners = corners.into_iter().enumerate();
                let corners = corners.map(|(i, at)| (Held::Corner(i), at));
                let bars = c.bars(window, ppp);
                let ends = bars.iter().flat_map(|b| {
                    let level = b.level.1.map(|at| (Held::Bar(false, b.level.0), at));
                    let upright = b.upright.1.map(|at| (Held::Bar(true, b.upright.0), at));
                    level.into_iter().chain(upright)
                });
                let near = |(_, at): &(Held, Pos2)| at.distance(pos);
                let nearest = corners
                    .chain(ends)
                    .min_by(|a, b| near(a).total_cmp(&near(b)));
                let nearest = nearest.filter(|it| near(it) <= REACH);
                c.held = nearest.map(|(held, at)| (held, at - pos));
                match nearest {
                    Some((Held::Corner(i), _)) => c.chosen = Some(i),
                    Some((Held::Bar(is_upright, _), at)) => {
                        (c.chosen, c.is_upright) = (None, is_upright);
                        // The foot of the upright bar is chosen, but stays where it is.
                        if is_upright && bars.is_some_and(|b| b.upright.1[0] == at) {
                            c.held = None;
                        }
                    }
                    None => {}
                }
            }
            Event::PointerButton {
                button: PointerButton::Primary,
                pressed: false,
                ..
            } => c.held = None,
            Event::PointerMoved(pos) => match c.held {
                Some((Held::Corner(i), by)) => {
                    let part = (pos + by - window.min) / window.size();
                    c.move_corner(i, pt(part.x.into(), part.y.into()), window);
                }
                Some((Held::Bar(..), by)) => c.drag_bar(pos + by, window, ppp),
                None => {}
            },
            _ => {}
        }
    }
    keys(app, &ctx, &mut c, window);
    let painter = ui.painter_at(window);
    painter.rect_filled(window, 0.0, theme::CANVAS);
    grid(&painter, window, &c);
    if let Some(bars) = c.bars(window, ppp) {
        for ((long, ends), is_upright) in [(bars.level, false), (bars.upright, true)] {
            let is_chosen = c.chosen.is_none() && c.is_upright == is_upright;
            let color = if is_chosen {
                theme::ACCENT
            } else {
                theme::DIAL
            };
            bar(&painter, ends, &length(app, long), color);
        }
    }
    let done = buttons(app, &ctx, &mut c, window);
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

/// − and + make the bar shorter and longer, and so do the arrow keys until a corner is chosen.
fn keys(app: &App, ctx: &Context, c: &mut Calibrating, window: Rect) {
    let ppp = f64::from(ctx.pixels_per_point());
    let [w, h] = app.screen.canvas().map(f64::from);
    let is_fast = ctx.input(|i| i.modifiers.shift);
    for (key, by, longer) in [
        (Key::ArrowLeft, pt(-1.0, 0.0), 0.0),
        (Key::ArrowRight, pt(1.0, 0.0), 0.0),
        (Key::ArrowUp, pt(0.0, -1.0), 1.0),
        (Key::ArrowDown, pt(0.0, 1.0), -1.0),
        (Key::Plus, Pt::default(), 1.0),
        (Key::Equals, Pt::default(), 1.0),
        (Key::Minus, Pt::default(), -1.0),
    ] {
        let times = ctx.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, key));
        if times == 0 {
            continue;
        }
        // A pixel at a time. On many keyboards + takes Shift by itself.
        let is_arrow = by != Pt::default();
        let times = times as f64 * if is_fast && is_arrow { FASTER } else { 1.0 };
        match c.chosen.filter(|_| is_arrow) {
            Some(i) => {
                let by = pt(by.x / w, by.y / h) * times;
                c.move_corner(i, c.corners[i] + by, window);
            }
            None => c.lengthen(longer * times, window, ppp),
        }
    }
}

/// The grid to square up, bent as its corners say.
fn grid(painter: &egui::Painter, window: Rect, c: &Calibrating) {
    let size = size(window);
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
    }
    for (i, corner) in c.corners.iter().enumerate() {
        let color = if c.chosen == Some(i) {
            theme::ACCENT
        } else {
            theme::DIAL
        };
        let at = place(window, *corner);
        painter.circle(at, HANDLE, theme::VEIL, Stroke::new(2.0, color));
        painter.circle_filled(at, 1.5, color);
    }
}

/// A length with its unit.
fn length(app: &App, mm: f64) -> String {
    app.board.unit.text(mm) + &unit_name(app.board.unit, &app.i18n)
}

/// A bar to measure from end to end, with how long it should be.
fn bar(painter: &egui::Painter, [a, b]: [Pos2; 2], text: &str, color: Color32) {
    let line = Stroke::new(3.0, color);
    let along = (b - a).normalized();
    let across = along.rot90() * HANDLE;
    painter.line_segment([a, b], line);
    for end in [a, b] {
        painter.line_segment([end - across, end + across], line);
    }
    let font = FontId::proportional(TEXT * 1.5);
    let text = painter.layout_no_wrap(text.to_owned(), font, theme::TEXT);
    let place = Rect::from_center_size(a + (b - a) / 2.0, text.size());
    painter.rect_filled(place.expand2(vec2(10.0, 2.0)), 0.0, theme::CANVAS);
    painter.galley(place.min, text, theme::TEXT);
}

enum Done {
    Save(Calibration),
    /// Back to what's shown without any calibration.
    Forget,
    /// On to the remote, which is calibrated too.
    Remote,
    Cancel,
}

fn buttons(app: &App, ctx: &Context, c: &mut Calibrating, window: Rect) -> Option<Done> {
    let t = |id| app.i18n.t(id);
    let ppp = f64::from(ctx.pixels_per_point());
    let mut done = None;
    let answer = dialog::show(ctx, "calibrate", &t("calibrate"), dialog::MEDIUM, |ui| {
        let long = c.bars(window, ppp).map_or(RULERS[0], |b| {
            let bar = if c.is_upright { b.upright } else { b.level };
            bar.0
        });
        let long = length(app, long);
        dialog::tip(ui, 4, |ui| {
            ui.label(t("calibrate-corners"));
            ui.label(app.i18n.t_args("calibrate-bar", &[("long", long.into())]));
            ui.label(t("calibrate-upright"));
        });
        ui.add_space(4.0);
        // Held down, it goes on.
        ui.horizontal(|ui| {
            let side = vec2(STEP_BUTTON, STEP_BUTTON * 0.7);
            let wide = ui.available_width() - 2.0 * (side.x + ui.spacing().item_spacing.x);
            let press = |ui: &mut Ui, sign: &str, by: f64, c: &mut Calibrating| {
                let button = Button::new(RichText::new(sign).size(TEXT * 1.5)).min_size(side);
                let button = ui.add(button);
                let since = ui.input(|i| i.pointer.press_start_time().map(|t| i.time - t));
                let is_long =
                    button.is_pointer_button_down_on() && since.is_some_and(|t| t > HOLDS);
                if button.is_pointer_button_down_on() {
                    ui.ctx().request_repaint();
                }
                if is_long || button.clicked() && since.is_none_or(|t| t <= HOLDS) {
                    c.chosen = None;
                    c.lengthen(by, window, ppp);
                }
            };
            press(ui, "−", -1.0, c);
            let mm = if c.is_upright { c.mm * c.down } else { c.mm };
            let args = [("size", format!("{mm:.3}").into())];
            let now = RichText::new(app.i18n.t_args("calibrate-pixel", &args)).size(TEXT * 1.2);
            ui.add_sized(vec2(wide, side.y), egui::Label::new(now));
            press(ui, "+", 1.0, c);
        });
        ui.add_space(4.0);
        let [w, h] = app.screen.canvas().map(f64::from);
        let all = pt(w * c.mm, h * c.mm * c.down);
        let args = [
            ("width", app.board.unit.text(all.x).into()),
            ("height", length(app, all.y).into()),
        ];
        ui.vertical_centered(|ui| {
            ui.colored_label(theme::TEXT2, app.i18n.t_args("calibrate-all", &args));
        });
        ui.add_space(8.0);
        dialog::halves(ui, |left, right| {
            let press = |ui: &mut Ui, id, is_on| {
                let button = Button::new(t(id)).min_size(vec2(ui.available_width(), 0.0));
                let press = |ui: &mut Ui| ui.add_enabled(is_on, button).clicked();
                ui.vertical_centered(press).inner
            };
            if press(left, "calibrate-reset", true) {
                (c.corners, c.down) = (square_corners(), 1.0);
                (c.chosen, c.is_upright) = (None, false);
            }
            if press(right, "calibrate-remove", app.screen.is_calibrated()) {
                done = Some(Done::Forget);
            }
        });
        let made = c.result(app);
        let is_made = made.is_some();
        Buttons::new(t("close"), Some(Done::Cancel))
            .apart(t("remote"), Some(Done::Remote))
            .main(t("save"), made.map(Done::Save), is_made)
            .then(t("cancel"), Some(Done::Cancel))
    });
    done.or(answer.flatten())
}

/// The − and + buttons' width, points.
const STEP_BUTTON: f32 = 56.0;
/// How long one is pressed before it goes on by itself, seconds.
const HOLDS: f64 = 0.4;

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
