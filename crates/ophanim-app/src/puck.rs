//! The puck: a round button that's parked anywhere on the wall, and opens into a dial of
//! tools, colors and sizes. Holding the drag button still brings it to the pointer.

use std::time::{Duration, Instant};

use egui::{Align2, Color32, Context, CursorIcon, Event, FontId, Id, LayerId, Order, Painter};
use egui::{PointerButton, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use ophanim_core::board::{PenMode, Tool};
use ophanim_core::dash::Dash;
use ophanim_core::dial::{self, COLORS, COLORS_TO, EDGE, HUB, Page, SECTORS, Spot};
use ophanim_core::drawing::Rgb;
use ophanim_core::geom::{Pt, pt};
use ophanim_core::hand::Hand;
use ophanim_core::size;
use ophanim_core::symbol::Symbol;

use crate::app::{App, Command};
use crate::canvas::{self, open_line};
use crate::icons::Icon;
use crate::menu;
use crate::panels::Panel;
use crate::screen::is_full_screen;
use crate::sizes::{Editing, What};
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
/// Holding the drag button this long, nearly still, opens the puck at the pointer.
const HOLD: Duration = Duration::from_millis(500);
/// How far it may move meanwhile, points: a remote shakes more than a mouse.
const HOLD_STILL: f32 = 12.0;

// Sizes from here on are in the dial's units, like the core's.
const PUCK: f32 = 30.0;
/// How far outside the puck a press still takes it.
const REACH: f32 = 6.0;
/// Where icons sit, from the center.
const ICONS_AT: f64 = 109.0;
const ICON: f32 = 28.0;
/// The outline around what's on.
const ON: f32 = 21.0;
/// The colors' inner and outer edge.
const COLOR_BAND: [f64; 2] = [HUB + 5.0, COLORS_TO - 5.0];
/// How much the color pointed at grows outwards.
const GROW: f64 = 5.0;
/// The middle's upper part has the object's size, the rest the line's width.
const SIZE_AT: f32 = -14.0;
const WIDTH_AT: f32 = 20.0;
const TEXT: f32 = 14.0;

pub struct Puck {
    /// Its center, as parts of the window's width and height, so it stays put when the
    /// window's size changes. `None` until it's moved: it's under the map.
    at: Option<Vec2>,
    /// What's above its place while nobody has moved it: the map's lower edge, points.
    pub below: f32,
    /// The dial's page, while it's open.
    open: Option<Page>,
    grab: Option<Grab>,
    hold: Option<Hold>,
    scrolled: f32,
}

/// A press on the puck: a click if it stays there.
struct Grab {
    from: Pos2,
    /// From the pointer to the puck's center.
    offset: Vec2,
    moved: bool,
}

/// The drag button held down.
struct Hold {
    from: Pos2,
    since: Instant,
    /// It moved too far, or did its work already.
    over: bool,
}

/// How far across the window it's parked at first, of its width, and how far below the map,
/// in the dial's units.
const PARKED: f32 = 0.94;
const BELOW: f32 = 24.0;
/// Where that was before the map was as large as it is.
const PARKED_ONCE: Vec2 = vec2(0.94, 0.3);

impl Default for Puck {
    fn default() -> Self {
        Self {
            at: None,
            below: 0.0,
            open: None,
            grab: None,
            hold: None,
            scrolled: 0.0,
        }
    }
}

impl Puck {
    /// Parked where it was left.
    pub fn parked(at: Option<[f32; 2]>) -> Self {
        Self {
            at: at.map(Vec2::from).filter(|at| *at != PARKED_ONCE),
            ..Self::default()
        }
    }

    /// Where it was left, if it was moved.
    pub fn place(&self) -> Option<[f32; 2]> {
        self.at.map(Into::into)
    }

    /// Whether it's closed and not being dragged.
    pub fn is_idle(&self) -> bool {
        !self.is_open() && self.grab.is_none()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The puck's center, or the open dial's, all of it inside the window.
    fn center(&self, window: Rect) -> Pos2 {
        let size = if self.is_open() { EDGE as f32 } else { PUCK };
        let room = Vec2::splat(size * scale(window) + 4.0).min(window.size() / 2.0);
        let inside = window.shrink2(room);
        let parked = || {
            let down = self.below + (PUCK + BELOW) * scale(window);
            pos2(window.left() + PARKED * window.width(), down)
        };
        let at = self
            .at
            .map_or_else(parked, |at| window.min + at * window.size());
        at.clamp(inside.min, inside.max)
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
                        app.puck.at = Some((pos + grab.offset - window.min) / window.size());
                        // Where it was kept inside the window, not where the pointer went.
                        app.puck.at = Some((app.puck.center(window) - window.min) / window.size());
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

/// Brings the puck to the pointer and opens it, once the drag button was held still; on an
/// object, opens its menu instead. Call it after the canvas, which starts the drag.
pub fn hold(app: &mut App, ctx: &Context, window: Rect) {
    let (true, Some(at)) = (app.board.is_drag_held(), app.pointer) else {
        app.puck.hold = None;
        return;
    };
    let hold = app.puck.hold.get_or_insert_with(|| Hold {
        from: at,
        since: Instant::now(),
        over: false,
    });
    hold.over |= hold.from.distance(at) > HOLD_STILL || app.board.held_turn().is_some();
    if hold.over {
        return;
    }
    let left = HOLD.saturating_sub(hold.since.elapsed());
    if left.is_zero() {
        app.controls = true;
        let is_on = app.board.point_out()
            || canvas::pointer(app, ctx).is_some_and(|p| app.board.select_locked(p));
        if is_on {
            menu::open(app);
        } else {
            open_at_pointer(app, window);
        }
    } else {
        ctx.request_repaint_after(left);
    }
}

/// Opens the dial where the pointer is, or closes it.
pub fn toggle(app: &mut App, window: Rect) {
    if app.puck.is_open() {
        close(app);
    } else if !app.board.is_dragging() && !app.board.is_panning() {
        app.controls = true;
        menu::close(app);
        open_at_pointer(app, window);
    }
}

fn open_at_pointer(app: &mut App, window: Rect) {
    if let Some(at) = app.pointer {
        app.puck.at = Some((at - window.min) / window.size());
    }
    app.puck.open = Some(Page::Tools);
}

/// Closes the dial.
pub fn close(app: &mut App) {
    app.board.end_restyle();
    app.puck.open = None;
}

/// How large the puck's units are, points.
pub fn scale(window: Rect) -> f32 {
    (window.height() / NORMAL_HEIGHT).clamp(1.0, LARGEST)
}

fn hot(app: &App, window: Rect, pointer: Pos2) -> Option<Spot> {
    let v = (pointer - app.puck.center(window)) / scale(window);
    dial::spot(app.puck.open?, pt(v.x.into(), v.y.into()))
}

/// Does what was clicked, and closes the dial if there's nothing more to pick.
fn take(app: &mut App, ctx: &Context, window: Rect, pointer: Pos2) {
    let on = pointer - app.puck.center(window);
    if app.puck.open != Some(Page::Hues) && on.length() < HUB as f32 * scale(window) {
        edit_hub(app, window, on);
        return;
    }
    let (Some(page), Some(spot)) = (app.puck.open, hot(app, window, pointer)) else {
        close(app);
        return;
    };
    match spot {
        Spot::Sector(i) => match &sectors(page, false, app.board.mode)[i].does {
            Does::Turn(page) => app.puck.open = Some(*page),
            // Taken in hand, it's to draw with; another mode is often not the last one.
            Does::Run(Command::NextMode) if app.board.tool() != Tool::Pen => {
                close(app);
                app.run(ctx, Command::NextMode);
            }
            Does::Run(command) => {
                // These are often wanted several times over.
                if !matches!(
                    command,
                    Command::Undo
                        | Command::Redo
                        | Command::Sizes
                        | Command::Squares
                        | Command::NextMode
                        | Command::NextDash
                        | Command::NextHand
                        | Command::Units
                        | Command::Areas
                        | Command::Plan
                        | Command::TurnView
                ) {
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

/// Starts typing what was clicked in the middle.
fn edit_hub(app: &mut App, window: Rect, on: Vec2) {
    let size = app
        .board
        .sized()
        .and_then(|o| Some((o.id, size::of(&o.shape, app.board.unit)?)));
    let scale = scale(window);
    let center = app.puck.center(window);
    let at =
        |y: f32| Rect::from_center_size(center + vec2(0.0, y * scale), vec2(80.0, 22.0) * scale);
    app.editing = Some(match size {
        Some((id, text)) if on.y < 0.0 => {
            Editing::new(What::Size(id), text, Some(at(SIZE_AT)), TEXT * scale)
        }
        _ => {
            let width = app.board.style.width.to_string();
            Editing::new(What::Width, width, Some(at(WIDTH_AT)), TEXT * scale)
        }
    });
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
/// right.
fn sectors(page: Page, full: bool, mode: PenMode) -> [Sector; SECTORS] {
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
            run(mode_icon(mode), "tool-pen", Command::NextMode),
            tool(Icon::SquareOutline, "tool-rect", Tool::Rect),
            tool(Icon::TextCreation, "tool-text", Tool::Text),
            run(Icon::Redo, "redo", Command::Redo),
            tool(Icon::Person, "tool-person", Tool::Symbol(Symbol::Person)),
            tool(Icon::Sitting, "tool-sitting", Tool::Symbol(Symbol::Sitting)),
            turn(Icon::More, "more", Page::More),
            tool(Icon::Lasso, "tool-lasso", Tool::Lasso),
            run(Icon::DiagonalLineDashed, "line-style", Command::NextDash),
            run(Icon::Undo, "undo", Command::Undo),
            tool(Icon::Erase, "tool-eraser", Tool::Eraser),
            tool(Icon::Cursor1, "tool-select", Tool::Select),
        ],
        Page::More => [
            run(Icon::Save, "save", Command::Save),
            run(Icon::Folder, "open", Command::Open(None)),
            run(Icon::Document, "new", Command::New),
            run(full_icon, "full-screen", Command::FullScreen),
            run(Icon::Catalog, "tray", Command::Panel(Panel::Tray)),
            tool(Icon::RulerAlt, "tool-measure", Tool::Measure),
            turn(Icon::ArrowLeft, "back", Page::Tools),
            run(Icon::Resourceful, "play", Command::Play),
            run(Icon::Export, "export", Command::Panel(Panel::Export)),
            turn(Icon::Settings, "show", Page::Show),
            run(Icon::Terminal, "words", Command::Words),
            run(Icon::Layers, "add-version", Command::AddVersion),
        ],
        Page::Show => [
            run(Icon::Ruler, "sizes", Command::Sizes),
            run(Icon::Area, "areas", Command::Areas),
            run(Icon::Number1, "units", Command::Units),
            run(Icon::Grid, "grid", Command::Grid),
            run(Icon::CenterCircle, "snap", Command::Snap),
            run(Icon::Target, "squares", Command::Squares),
            turn(Icon::ArrowLeft, "back", Page::More),
            run(Icon::Settings, "settings", Command::Panel(Panel::Settings)),
            run(Icon::Floorplan, "plan", Command::Plan),
            run(Icon::RotateClockwise, "turn-view", Command::TurnView),
            run(Icon::Activity, "hand-drawn", Command::NextHand),
            run(Icon::GameWireless, "remote", Command::Panel(Panel::Remote)),
        ],
    }
}

fn mode_icon(mode: PenMode) -> Icon {
    match mode {
        PenMode::Freehand => Icon::Draw,
        PenMode::Shapes => Icon::Shapes,
        PenMode::Spray => Icon::SprayPaint,
    }
}

fn mode_name(mode: PenMode) -> &'static str {
    match mode {
        PenMode::Freehand => "mode-freehand",
        PenMode::Shapes => "mode-shapes",
        PenMode::Spray => "mode-spray",
    }
}

/// The icon of the tool in hand.
fn tool_icon(tool: Tool, mode: PenMode) -> Option<Icon> {
    // The line is only on a key: the pen draws them too, with shapes on.
    match tool {
        Tool::Pen => return Some(mode_icon(mode)),
        Tool::Line => return Some(Icon::DiagonalLineSolid),
        Tool::Measure => return Some(Icon::RulerAlt),
        Tool::Known(_) => return Some(Icon::Target),
        Tool::Stamp => return Some(Icon::Catalog),
        _ => {}
    }
    sectors(Page::Tools, false, mode)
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
    on.painter
        .circle_filled(on.center, on.len(EDGE + 6.0), theme::VEIL);
    if page == Page::Hues {
        hues(&on, hot);
        return;
    }
    icons(app, ui, &on, page, hot);
    if page == Page::Tools {
        colors(app, &on, hot);
    }
    hub(app, ui, &on, page, hot, pointer);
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
        .circle(on.center, PUCK * on.scale, theme::VEIL, line);
    if let Some(icon) = tool_icon(app.board.tool(), app.board.mode) {
        let at = Rect::from_center_size(on.center, Vec2::splat(ICON * on.scale));
        icon.paint(&on.painter, at, theme::DIAL);
    }
}

/// The rounding of the corners of what lights up a button, in the dial's units.
const WEDGE_CORNER: f64 = 8.0;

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

    /// A [`Self::band`] with corners rounded by `r`: a smaller one, gone around with a
    /// round pen.
    fn rounded_band(&self, [a, b]: [f64; 2], from: f64, to: f64, r: f64, color: Color32) {
        let (inner, outer) = (from + r, to - r);
        // How much of a turn the pen's center keeps from the sides.
        let inset = |far: f64| (r / far).asin() / std::f64::consts::TAU;
        let (near, wide) = (inset(inner), inset(outer));
        self.band([a + near, b - near], inner, outer, color);
        self.band([a + near, b - near], from, inner + r, color);
        self.band([a + wide, b - wide], outer - r, to, color);
        let pen = Stroke::new(self.len(2.0 * r), color);
        for [p, q] in [
            [self.at(a + near, inner), self.at(a + wide, outer)],
            [self.at(b - near, inner), self.at(b - wide, outer)],
        ] {
            self.painter.line_segment([p, q], pen);
            self.painter.circle_filled(p, self.len(r), color);
            self.painter.circle_filled(q, self.len(r), color);
        }
    }
}

fn icons(app: &App, ui: &Ui, on: &Drawn, page: Page, hot: Option<Spot>) {
    for (i, s) in sectors(page, is_full_screen(ui.ctx()), app.board.mode)
        .iter()
        .enumerate()
    {
        let turn = |part: f64| (i as f64 - 0.5 + part) / SECTORS as f64;
        let is_hot = hot == Some(Spot::Sector(i));
        let (is_on, enabled) = match &s.does {
            Does::Run(command) => app.state(command),
            Does::Turn(_) => (false, true),
        };
        if is_hot {
            on.rounded_band(
                [turn(0.03), turn(0.97)],
                COLORS_TO + 2.0,
                EDGE - 2.0,
                WEDGE_CORNER,
                theme::DIAL,
            );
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
        let [from, to] = COLOR_BAND;
        let is_hot = hot == Some(Spot::Color(i));
        let to = to + if is_hot { GROW } else { 0.0 };
        match colors.get(i) {
            Some(color) => on.band(turns, from, to, theme::color(*color)),
            None => rainbow(on, turns, from, to),
        }
        if colors.get(i) == Some(&now) && !is_hot {
            on.band(turns, COLORS_TO - 2.5, COLORS_TO - 0.5, theme::DIAL);
        }
    }
}

fn hues(on: &Drawn, hot: Option<Spot>) {
    let (from, to) = (HUB + 16.0, EDGE - 4.0);
    rainbow(on, [0.0, 1.0], from, to);
    if let Some(Spot::Hue(degrees)) = hot {
        let at = on.at(degrees / 360.0, f64::midpoint(from, to));
        let color = theme::color(dial::hue(degrees));
        let line = Stroke::new(4.0 * on.scale, theme::CANVAS);
        on.painter.circle(at, 16.0 * on.scale, color, line);
        on.painter.circle_filled(on.center, on.len(HUB), color);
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

/// The middle names what's pointed at, or else has the object's size and the line's width,
/// which can be clicked and typed over.
fn hub(app: &App, ui: &Ui, on: &Drawn, page: Page, hot: Option<Spot>, pointer: Option<Pos2>) {
    let font = FontId::proportional(TEXT * on.scale);
    let write = |y: f32, text: &str, color| {
        let at = on.center + vec2(0.0, y * on.scale);
        on.painter
            .text(at, Align2::CENTER_CENTER, text, font.clone(), color);
    };
    match hot {
        Some(Spot::Sector(i)) => {
            let sector = &sectors(page, is_full_screen(ui.ctx()), app.board.mode)[i];
            let text = sector.text;
            if matches!(sector.does, Does::Run(Command::NextDash)) {
                write(
                    SIZE_AT,
                    &app.i18n.t(dash_name(app.board.dash())),
                    theme::DIAL,
                );
                sample(app, ui, on);
                write(WIDTH_AT, &app.i18n.t(text), theme::TEXT2);
                return;
            }
            // What it is now, where that isn't on or off.
            let now = match sector.does {
                Does::Run(Command::NextMode) => Some(app.i18n.t(mode_name(app.board.mode))),
                Does::Run(Command::NextHand) => Some(app.i18n.t(hand_name(app.board.hand()))),
                Does::Run(Command::Units) => Some(app.board.unit.text(1000.0)),
                _ => None,
            };
            if let Some(now) = now {
                write(SIZE_AT, &now, theme::DIAL);
                write(WIDTH_AT, &app.i18n.t(text), theme::TEXT2);
                return;
            }
            write(0.0, &app.i18n.t(text), theme::DIAL);
            return;
        }
        Some(Spot::Color(i)) if i == COLORS - 1 => {
            write(0.0, &app.i18n.t("color"), theme::DIAL);
            return;
        }
        _ => {}
    }
    let inside = pointer
        .map(|p| p - on.center)
        .filter(|v| v.length() < on.len(HUB) && app.editing.is_none());
    if inside.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
    }
    let size = app
        .board
        .sized()
        .and_then(|o| size::of(&o.shape, app.board.unit));
    let on_size = size.is_some() && inside.is_some_and(|v| v.y < 0.0);
    let shade = |hot: bool| if hot { theme::DIAL } else { theme::TEXT2 };
    if let Some(size) = &size
        && !app.is_editing_size()
    {
        write(SIZE_AT, size, shade(on_size));
    }
    if !app.is_editing_width() {
        let width = format!("{} mm", app.board.style.width);
        write(WIDTH_AT, &width, shade(inside.is_some() && !on_size));
    }
    sample(app, ui, on);
}

fn hand_name(hand: Hand) -> &'static str {
    match hand {
        Hand::Clean => "hand-clean",
        Hand::Wobbly => "hand-wobbly",
        Hand::Jittery => "hand-jittery",
    }
}

fn dash_name(dash: Dash) -> &'static str {
    match dash {
        Dash::Solid => "solid",
        Dash::Dashed => "dashed",
        Dash::Dotted => "dotted",
        Dash::DashDot => "dash-dot",
    }
}

/// A piece of the line as it'll be drawn, across the middle.
fn sample(app: &App, ui: &Ui, on: &Drawn) {
    // To scale, as far as it fits.
    let wide = app.board.style.width * app.view.px_per_mm();
    let wide = (wide as f32 / ui.pixels_per_point()).clamp(1.0, 10.0 * on.scale);
    let half = 18.0 * on.scale;
    let dash = app.board.dash();
    if !dash.is_solid() {
        // Thin enough for the whole pattern to show.
        let wide = wide.min(1.5 * on.scale);
        let ends = [pt(f64::from(-half), 0.0), pt(f64::from(half), 0.0)];
        let stroke = Stroke::new(wide, theme::color(app.board.style.color));
        for part in dash.parts(&ends, f64::from(1.5 * on.scale)) {
            let at = |p: &Pt| on.center + vec2(p.x as f32, 3.0 * on.scale);
            open_line(&on.painter, part.iter().map(at).collect(), stroke);
        }
        return;
    }
    let color = theme::color(app.board.style.color);
    on.painter.hline(
        on.center.x - half..=on.center.x + half,
        on.center.y + 3.0 * on.scale,
        Stroke::new(wide, color),
    );
}
