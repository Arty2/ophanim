//! Calibrating the size of a projection: drag the corners of a grid until it's square, then
//! make the arms of an L-shaped square as long as they say, by a tape.

use egui::{Button, Context, Event, Key, Modifiers, Order, PointerButton, Pos2};
use egui::{Rect, RichText, Stroke, Ui, vec2};
use ophanim_core::calibrate::{Calibration, Measured, Warp, square_corners, squaring};
use ophanim_core::geom::{Pt, pt};
use ophanim_core::square::Measure;

use crate::app::App;
use crate::dialog::{self, Buttons};
use crate::panels::{Panel, unit_name};
use crate::screen::{fill, unfill};
use crate::{real, theme};

/// How near a corner is taken, points.
const REACH: f32 = 40.0;
const HANDLE: f32 = 12.0;
/// The grid's own lines, to see where it bends: as many each way.
const CELLS: usize = 8;
const TEXT: f32 = 16.0;

/// The part of the canvas the square may take.
const PART: f64 = 0.85;
/// Where its corner is, as parts of the canvas from its left and from the bottom: so low that
/// it's measured from the floor.
const CORNER: Pt = pt(0.12, 0.07);
/// The shortest an arm is made, pixels.
const SHORTEST: f64 = 20.0;
/// How much faster it goes with Shift.
const FASTER: f64 = 10.0;

/// The calibration screen.
#[derive(Debug)]
pub struct Calibrating {
    corners: [Pt; 4],
    /// What's in hand, and from the pointer to it.
    held: Option<(Held, egui::Vec2)>,
    /// The corner the arrow keys move; without one they make the arm longer or shorter.
    chosen: Option<usize>,
    /// Millimetres in a pixel across.
    mm: f64,
    /// How many times as much it is down: not every projector's pixels are square.
    down: f64,
    /// The upright arm is the one that's made longer or shorter.
    is_upright: bool,
    measure: Measure,
    /// The window filled the display before.
    was_full: bool,
}

#[derive(Debug, Clone, Copy)]
enum Held {
    Corner(usize),
    /// The end of an arm: whether it's the upright one, and how long that one is, millimetres.
    /// The square stays as large until it's let go.
    Arm(bool, f64),
}

pub fn start(app: &mut App, ctx: &Context) {
    app.board.cancel();
    app.panel = None;
    app.real.show_all(false);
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
        measure: Measure::from(app.board.unit),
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

/// The square to measure, lying on its long arm.
struct Arms {
    /// How long the level one is, millimetres. The upright one is half of that.
    long: f64,
    /// Its corner, before it's warped, and points in a millimetre there.
    corner: Pt,
    scale: f64,
    warp: Warp,
    window: Rect,
}

impl Arms {
    /// Where a place of the square is in the window.
    fn on(&self, p: Pt) -> Pos2 {
        let p = self.warp.apply(self.corner + p * self.scale);
        self.window.left_bottom() + vec2(p.x as f32, p.y as f32)
    }

    fn length(&self, is_upright: bool) -> f64 {
        if is_upright {
            self.long / 2.0
        } else {
            self.long
        }
    }

    /// The ends that are dragged.
    fn ends(&self) -> [(Held, Pos2); 2] {
        [
            (
                Held::Arm(true, self.long),
                self.on(pt(0.0, -self.long / 2.0)),
            ),
            (Held::Arm(false, self.long), self.on(pt(self.long, 0.0))),
        ]
    }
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

    /// Points in a millimetre across.
    fn per_mm(&self, ppp: f64) -> f64 {
        1.0 / (self.mm * ppp)
    }

    fn arms(&self, window: Rect, ppp: f64) -> Option<Arms> {
        let warp = self.warp(window)?;
        let (all, scale) = (size(window), self.per_mm(ppp));
        // Before the warp down is this much longer or shorter.
        let high = all.y * self.down;
        let room = pt(all.x * (PART - CORNER.x), high * (PART - CORNER.y));
        let long = match self.held {
            Some((Held::Arm(_, long), _)) => long,
            _ => self.measure.longest(room * (1.0 / scale)),
        };
        Some(Arms {
            long,
            corner: pt(all.x * CORNER.x, -high * CORNER.y),
            scale,
            warp,
            window,
        })
    }

    /// Makes the chosen arm this many pixels longer.
    fn lengthen(&mut self, px: f64, window: Rect, ppp: f64) {
        let Some(arms) = self.arms(window, ppp) else {
            return;
        };
        let long = arms.length(self.is_upright);
        let down = if self.is_upright { self.down } else { 1.0 };
        self.set_length(long, long / (self.mm * down) + px);
    }

    /// Has the chosen arm, of `long` millimetres, be this many pixels long. The level one takes
    /// the upright one along, as pixels are nearly square.
    fn set_length(&mut self, long: f64, px: f64) {
        let mm = long / px.max(SHORTEST);
        if self.is_upright {
            self.down = (mm / self.mm).clamp(ALIKE.0, ALIKE.1);
        } else {
            self.mm = mm.clamp(PIXEL.0, PIXEL.1);
        }
    }

    fn drag_arm(&mut self, to: Pos2, window: Rect, ppp: f64) {
        let Some(arms) = self.arms(window, ppp) else {
            return;
        };
        let to = to - window.left_bottom();
        let at = arms.warp.undo(pt(to.x.into(), to.y.into()));
        // The corner stays where it is.
        let long = if self.is_upright {
            (arms.corner.y - at.y) / self.down
        } else {
            at.x - arms.corner.x
        };
        self.set_length(arms.length(self.is_upright), long * ppp);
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
                let ends = c.arms(window, ppp).map(|arms| arms.ends());
                let ends = ends.into_iter().flatten();
                let near = |(_, at): &(Held, Pos2)| at.distance(pos);
                let nearest = corners
                    .chain(ends)
                    .min_by(|a, b| near(a).total_cmp(&near(b)));
                let nearest = nearest.filter(|it| near(it) <= REACH);
                c.held = nearest.map(|(held, at)| (held, at - pos));
                match nearest {
                    Some((Held::Corner(i), _)) => c.chosen = Some(i),
                    Some((Held::Arm(is_upright, _), _)) => {
                        (c.chosen, c.is_upright) = (None, is_upright);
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
                Some((Held::Arm(..), by)) => c.drag_arm(pos + by, window, ppp),
                None => {}
            },
            _ => {}
        }
    }
    keys(app, &ctx, &mut c, window);
    let painter = ui.painter_at(window);
    painter.rect_filled(window, 0.0, theme::CANVAS);
    grid(&painter, window, &c);
    if let Some(arms) = c.arms(window, ppp) {
        let colors = [true, false].map(|is_upright| {
            if c.chosen.is_none() && c.is_upright == is_upright {
                theme::ACCENT
            } else {
                theme::DIAL
            }
        });
        real::draw(app, &painter, arms.long, |p| arms.on(p), colors);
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
            app.real.show_all(true);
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

/// − and + make the arm shorter and longer, and so do the arrow keys until a corner is chosen.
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
        let long = c
            .arms(window, ppp)
            .map_or(c.measure.arms()[0], |arms| arms.length(c.is_upright));
        let long = real::length(app, long);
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
        let unit = app.board.unit;
        let args = [
            ("width", unit.text(all.x).into()),
            (
                "height",
                (unit.text(all.y) + &unit_name(unit, &app.i18n)).into(),
            ),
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
