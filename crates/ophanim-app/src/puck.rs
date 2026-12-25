//! The puck: a round button that's parked anywhere on the wall, and opens into a dial of
//! tools and colors.

use egui::{Align2, Color32, Context, CursorIcon, Event, FontId, Id, LayerId, Order, Painter};
use egui::{PointerButton, Pos2, Rect, Shape, Stroke, Ui, Vec2, vec2};
use ophanim_core::board::Tool;
use ophanim_core::dial::{self, COLORS, COLORS_FROM, EDGE, HUB, Page, SECTORS, Spot};
use ophanim_core::drawing::Rgb;
use ophanim_core::geom::pt;
use ophanim_core::symbol::Symbol;

use crate::app::{App, Command, is_full_screen};
use crate::icons::Icon;
use crate::theme;

/// The window's height the puck is drawn at its own size in, points. It grows with taller
/// ones, which are seen from farther.
const NORMAL_HEIGHT: f32 = 800.0;
const LARGEST: f32 = 2.0;
/// Scrolling that makes one step of line width, points, for touchpads. A wheel's notch is
/// always one step.
const WIDTH_SCROLL: f32 = 40.0;
/// Movement under this is a click, points: hands shake.
const CLICK: f32 = 6.0;

// Sizes from here on are in the dial's units, like the core's.
const PUCK: f32 = 30.0;
/// How far outside the puck a press still takes it.
const REACH: f32 = 6.0;
/// Where icons sit, from the center.
const ICONS_AT: f64 = 76.0;
const ICON: f32 = 28.0;
/// The outline around what's on.
const ON: f32 = 21.0;
const COLOR_WIDTH: f64 = 24.0;
/// How much the color pointed at grows outwards.
const GROW: f64 = 10.0;

pub struct Puck {
    /// Its center, as parts of the window's width and height, so it stays put when the
    /// window's size changes.
    at: Vec2,
    /// The dial's page, while it's open.
    open: Option<Page>,
    grab: Option<Grab>,
    scrolled: f32,
}

/// A press on the puck: a click if it stays there.
struct Grab {
    from: Pos2,
    /// From the pointer to the puck's center.
    offset: Vec2,
    moved: bool,
}

impl Default for Puck {
    fn default() -> Self {
        Self {
            at: vec2(0.94, 0.2),
            open: None,
            grab: None,
            scrolled: 0.0,
        }
    }
}

impl Puck {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The puck's center, or the open dial's, all of it inside the window.
    fn center(&self, window: Rect) -> Pos2 {
        let size = if self.is_open() {
            (EDGE + GROW) as f32
        } else {
            PUCK
        };
        let room = Vec2::splat(size * scale(window) + 4.0).min(window.size() / 2.0);
        let inside = window.shrink2(room);
        (window.min + self.at * window.size()).clamp(inside.min, inside.max)
    }

    fn is_at(&self, p: Pos2, window: Rect) -> bool {
        p.distance(self.center(window)) <= (PUCK + REACH) * scale(window)
    }
}

/// Does what's asked of the puck this frame; gives whether it has the pointer, which then
/// isn't the canvas's.
pub fn input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    let had = app.puck.is_open() || app.puck.grab.is_some();
    let events = ui.input(|i| i.events.clone());
    for e in events {
        match e {
            Event::PointerButton {
                pos,
                button,
                pressed: true,
                ..
            } => {
                if app.puck.is_open() {
                    if button == PointerButton::Primary {
                        take(app, ui.ctx(), window, pos);
                    } else {
                        close(app);
                    }
                } else if button == PointerButton::Primary
                    && app.puck.is_at(pos, window)
                    && !app.board.is_dragging()
                    && !app.board.is_panning()
                {
                    app.puck.grab = Some(Grab {
                        from: pos,
                        offset: app.puck.center(window) - pos,
                        moved: false,
                    });
                }
            }
            Event::PointerButton {
                button: PointerButton::Primary,
                pressed: false,
                ..
            } if app.puck.grab.take().is_some_and(|g| !g.moved) => {
                app.puck.open = Some(Page::Tools);
            }
            Event::PointerMoved(pos) => {
                if let Some(grab) = &mut app.puck.grab {
                    grab.moved |= grab.from.distance(pos) > CLICK;
                    if grab.moved {
                        app.puck.at = (pos + grab.offset - window.min) / window.size();
                        // Where it was kept inside the window, not where the pointer went.
                        app.puck.at = (app.puck.center(window) - window.min) / window.size();
                    }
                }
            }
            Event::MouseWheel { unit, delta, .. } if app.puck.is_open() => {
                let steps = match unit {
                    egui::MouseWheelUnit::Point => delta.y / WIDTH_SCROLL,
                    _ => delta.y,
                };
                scroll(app, steps);
            }
            _ => {}
        }
    }
    had || app.puck.is_open() || app.puck.grab.is_some()
}

/// Closes the dial.
pub fn close(app: &mut App) {
    app.board.end_restyle();
    app.puck.open = None;
}

fn scale(window: Rect) -> f32 {
    (window.height() / NORMAL_HEIGHT).clamp(1.0, LARGEST)
}

fn hot(app: &App, window: Rect, pointer: Pos2) -> Option<Spot> {
    let v = (pointer - app.puck.center(window)) / scale(window);
    dial::spot(app.puck.open?, pt(v.x.into(), v.y.into()))
}

/// Does what was clicked, and closes the dial if there's nothing more to pick.
fn take(app: &mut App, ctx: &Context, window: Rect, pointer: Pos2) {
    let (Some(page), Some(spot)) = (app.puck.open, hot(app, window, pointer)) else {
        close(app);
        return;
    };
    match spot {
        Spot::Sector(i) => match &sectors(page, false)[i].does {
            Does::Turn(page) => app.puck.open = Some(*page),
            Does::Run(command) => {
                // These are often wanted several times over.
                if !matches!(command, Command::Undo | Command::Redo) {
                    close(app);
                }
                app.run(ctx, command.clone());
            }
        },
        Spot::Color(i) => match app.palette.colors().get(i) {
            Some(color) => paint_with(app, *color),
            None => app.puck.open = Some(Page::Hues),
        },
        Spot::Hue(degrees) => paint_with(app, dial::hue(degrees)),
    }
}

fn paint_with(app: &mut App, color: Rgb) {
    app.board.end_restyle();
    app.board.restyle(|s| s.color = color);
    app.palette.used(color);
    close(app);
}

/// Changes the line width by whole steps, for new objects and the selection.
pub fn widen(app: &mut App, thicker: bool) {
    let width = dial::step_width(app.board.style.width, thicker);
    app.board.restyle(|s| s.width = width);
}

fn scroll(app: &mut App, steps: f32) {
    app.puck.scrolled += steps;
    let whole = app.puck.scrolled.trunc();
    app.puck.scrolled -= whole;
    for _ in 0..whole.abs().min(20.0) as u32 {
        widen(app, whole > 0.0);
    }
}

enum Does {
    Run(Command),
    Turn(Page),
}

struct Sector {
    icon: Icon,
    text: &'static str,
    does: Does,
}

/// What's around the dial, clockwise from the top. Undo and redo are straight left and
/// right, as on the remote.
fn sectors(page: Page, full: bool) -> [Sector; SECTORS] {
    let run = |icon, text, command| Sector {
        icon,
        text,
        does: Does::Run(command),
    };
    let tool = |icon, text, tool| run(icon, text, Command::Tool(tool));
    let turn = |icon, text, page| Sector {
        icon,
        text,
        does: Does::Turn(page),
    };
    let full_icon = if full { Icon::Minimize } else { Icon::Maximize };
    match page {
        Page::Tools | Page::Hues => [
            tool(Icon::HorizontalLineSolid, "tool-line", Tool::Line),
            tool(Icon::SquareOutline, "tool-rect", Tool::Rect),
            run(Icon::Redo, "redo", Command::Redo),
            tool(Icon::Person, "tool-person", Tool::Symbol(Symbol::Person)),
            tool(Icon::Desk, "tool-desk", Tool::Symbol(Symbol::Desk)),
            turn(Icon::OverflowMenuHorizontal, "more", Page::More),
            tool(Icon::Erase, "tool-eraser", Tool::Eraser),
            run(Icon::Undo, "undo", Command::Undo),
            tool(Icon::Cursor1, "tool-select", Tool::Select),
            tool(Icon::Pen, "tool-pen", Tool::Pen),
        ],
        Page::More => [
            run(Icon::Save, "save", Command::Save),
            run(Icon::Folder, "open", Command::Open(None)),
            run(Icon::Document, "new", Command::New),
            run(full_icon, "full-screen", Command::FullScreen),
            run(Icon::ZoomReset, "reset-view", Command::ResetView),
            turn(Icon::ArrowLeft, "back", Page::Tools),
            run(Icon::CenterCircle, "snap", Command::Snap),
            run(Icon::Grid, "grid", Command::Grid),
            run(Icon::TrashCan, "delete", Command::Delete),
            run(Icon::Copy, "duplicate", Command::Duplicate),
        ],
    }
}

/// The icon of the tool in hand.
fn tool_icon(tool: Tool) -> Option<Icon> {
    sectors(Page::Tools, false)
        .into_iter()
        .find(|s| matches!(s.does, Does::Run(Command::Tool(t)) if t == tool))
        .map(|s| s.icon)
}

pub fn show(app: &App, ui: &Ui, window: Rect) {
    let pointer = ui.ctx().pointer_latest_pos();
    let on = Drawn {
        painter: ui
            .ctx()
            .layer_painter(LayerId::new(Order::Middle, Id::unique("puck"))),
        center: app.puck.center(window),
        scale: scale(window),
    };
    let Some(page) = app.puck.open else {
        closed(app, on, pointer.is_some_and(|p| app.puck.is_at(p, window)));
        return;
    };
    ui.ctx().set_cursor_icon(CursorIcon::Default);
    let hot = pointer.and_then(|p| hot(app, window, p));
    // Black, which a projector shows as nothing, only to keep the drawing from showing
    // through.
    on.painter
        .circle_filled(on.center, on.len(EDGE + 6.0), theme::CANVAS);
    if page == Page::Hues {
        hues(&on, hot);
    } else {
        icons(app, ui, &on, page, hot);
    }
    if page == Page::Tools {
        colors(app, &on, hot);
    }
    hub(app, ui, &on, page, hot);
}

/// The puck itself: the tool in hand, in a circle of the color in use.
fn closed(app: &App, mut on: Drawn, pointed_at: bool) {
    let busy = app.board.is_dragging() || app.board.is_panning();
    if busy {
        // Out of the way of what's being drawn.
        on.painter.multiply_opacity(0.3);
    } else if pointed_at {
        on.painter.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let line = Stroke::new(2.0 * on.scale, theme::color(app.board.style.color));
    on.painter
        .circle(on.center, PUCK * on.scale, theme::CANVAS, line);
    if let Some(icon) = tool_icon(app.board.tool()) {
        let at = Rect::from_center_size(on.center, Vec2::splat(ICON * on.scale));
        icon.paint(&on.painter, at, theme::DIAL);
    }
}

/// Paints in the dial's units and angles.
struct Drawn {
    painter: Painter,
    center: Pos2,
    scale: f32,
}

impl Drawn {
    fn len(&self, units: f64) -> f32 {
        units as f32 * self.scale
    }

    /// At a part of a full turn, clockwise from the top.
    fn at(&self, turn: f64, from_center: f64) -> Pos2 {
        let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
        self.center + vec2(sin as f32, -cos as f32) * self.len(from_center)
    }

    /// A band along the circle, between two parts of a turn and two distances. Drawn as a
    /// thick line, whose edges egui smooths.
    fn band(&self, turns: [f64; 2], from: f64, to: f64, color: Color32) {
        const STEP: f64 = 1.0 / 180.0;
        let [a, b] = turns;
        let n = ((b - a) / STEP).ceil().max(2.0) as usize;
        let points = (0..=n)
            .map(|i| self.at(a + (b - a) * i as f64 / n as f64, f64::midpoint(from, to)))
            .collect();
        let stroke = Stroke::new(self.len(to - from), color);
        self.painter.add(Shape::line(points, stroke));
    }
}

fn icons(app: &App, ui: &Ui, on: &Drawn, page: Page, hot: Option<Spot>) {
    for (i, s) in sectors(page, is_full_screen(ui.ctx())).iter().enumerate() {
        let turn = |part: f64| (i as f64 + part) / SECTORS as f64;
        let is_hot = hot == Some(Spot::Sector(i));
        let (is_on, enabled) = match &s.does {
            Does::Run(command) => app.state(command),
            Does::Turn(_) => (false, true),
        };
        if is_hot {
            let to = COLORS_FROM - 4.0;
            on.band([turn(0.03), turn(0.97)], HUB + 4.0, to, theme::DIAL);
        }
        let color = match (is_hot, enabled) {
            (true, _) => theme::CANVAS,
            (_, true) => theme::DIAL,
            _ => theme::OFF,
        };
        let at = on.at(turn(0.5), ICONS_AT);
        if is_on {
            let line = Stroke::new(1.5 * on.scale, color);
            on.painter.circle_stroke(at, ON * on.scale, line);
        }
        let side = if is_on { ICON - 4.0 } else { ICON } * on.scale;
        s.icon.paint(
            &on.painter,
            Rect::from_center_size(at, Vec2::splat(side)),
            color,
        );
    }
}

fn colors(app: &App, on: &Drawn, hot: Option<Spot>) {
    let colors = app.palette.colors();
    let now = app.board.style.color;
    for i in 0..COLORS {
        // The same gap at each end.
        let turns = [i as f64 + 0.03, i as f64 + 0.97].map(|t| t / COLORS as f64);
        let from = EDGE - COLOR_WIDTH - 6.0;
        let is_hot = hot == Some(Spot::Color(i));
        let to = EDGE - 6.0 + if is_hot { GROW } else { 0.0 };
        match colors.get(i) {
            Some(color) => on.band(turns, from, to, theme::color(*color)),
            None => rainbow(on, turns, from, to),
        }
        if colors.get(i) == Some(&now) && !is_hot {
            on.band(turns, EDGE - 2.0, EDGE, theme::DIAL);
        }
    }
}

fn hues(on: &Drawn, hot: Option<Spot>) {
    let (from, to) = (HUB + 20.0, EDGE - 6.0);
    rainbow(on, [0.0, 1.0], from, to);
    if let Some(Spot::Hue(degrees)) = hot {
        let at = on.at(degrees / 360.0, f64::midpoint(from, to));
        let color = theme::color(dial::hue(degrees));
        let line = Stroke::new(4.0 * on.scale, theme::CANVAS);
        on.painter.circle(at, 16.0 * on.scale, color, line);
    }
}

/// Every hue once, over a part of a turn.
fn rainbow(on: &Drawn, [a, b]: [f64; 2], from: f64, to: f64) {
    const HUES: usize = 90;
    let mut mesh = egui::Mesh::default();
    for i in 0..=HUES {
        let part = i as f64 / HUES as f64;
        let turn = a + (b - a) * part;
        let color = theme::color(dial::hue(part * 360.0));
        mesh.colored_vertex(on.at(turn, from), color);
        mesh.colored_vertex(on.at(turn, to), color);
        if i > 0 {
            let v = 2 * i as u32;
            mesh.add_triangle(v - 2, v - 1, v);
            mesh.add_triangle(v - 1, v, v + 1);
        }
    }
    on.painter.add(mesh);
}

/// The middle says what's pointed at, or else the line width.
fn hub(app: &App, ui: &Ui, on: &Drawn, page: Page, hot: Option<Spot>) {
    let text = match hot {
        Some(Spot::Sector(i)) => app.i18n.t(sectors(page, is_full_screen(ui.ctx()))[i].text),
        Some(Spot::Hue(degrees)) => {
            let color = theme::color(dial::hue(degrees));
            on.painter.circle_filled(on.center, on.len(HUB), color);
            return;
        }
        Some(Spot::Color(i)) if i == COLORS - 1 => app.i18n.t("color"),
        Some(Spot::Color(_)) => return,
        None => {
            let color = theme::color(app.board.style.color);
            // To scale, as far as it fits.
            let wide = app.board.style.width * app.view.px_per_mm();
            let wide = (wide as f32 / ui.pixels_per_point()).clamp(1.0, 14.0 * on.scale);
            let y = on.center.y + 14.0 * on.scale;
            let x = on.center.x - 18.0 * on.scale..=on.center.x + 18.0 * on.scale;
            on.painter.hline(x, y, Stroke::new(wide, color));
            let width = format!("{} mm", app.board.style.width);
            let at = on.center - vec2(0.0, 6.0 * on.scale);
            let font = FontId::proportional(13.0 * on.scale);
            on.painter
                .text(at, Align2::CENTER_CENTER, width, font, theme::DIAL);
            return;
        }
    };
    let font = FontId::proportional(13.0 * on.scale);
    on.painter
        .text(on.center, Align2::CENTER_CENTER, text, font, theme::DIAL);
}
