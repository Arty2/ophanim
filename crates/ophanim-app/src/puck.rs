//! The puck: a round button that's parked anywhere on the wall, and opens into a dial of
//! tools, colors and everything else. Holding the drag button still brings it to the pointer.

use std::time::{Duration, Instant};

use egui::epaint::TextShape;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align2, Color32, Context, CursorIcon, Event, FontId, Galley, Id, LayerId, Order, Painter,
};
use egui::{PointerButton, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use ophanim_core::board::{PenMode, Tool};
use ophanim_core::dash::Dash;
use ophanim_core::dial::{self, Dial, Fans, ICONS, Spot, TILT, Wedge};
use ophanim_core::drawing::Rgb;
use ophanim_core::geom::{Pt, pt};
use ophanim_core::hand::Hand;
use ophanim_core::solid::Shader;
use ophanim_core::symbol::Symbol;

use crate::app::{App, Command};
use crate::canvas::{self, open_line};
use crate::icons::Icon;
use crate::menu;
use crate::panels::Panel;
use crate::screen::is_full_screen;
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
pub const HOLD: Duration = Duration::from_millis(500);
/// How far it may move meanwhile, points: a remote shakes more than a mouse.
pub const HOLD_STILL: f32 = 12.0;

// Sizes from here on are in the dial's units, like the core's.
const PUCK: f32 = 30.0;
/// How far outside the puck a press still takes it.
const REACH: f32 = 6.0;
/// The icon of the tool in hand, on the puck.
const HELD: f32 = 28.0;
/// The room the open dial keeps around its center, with the names outside its fans.
const ROOM: Vec2 = vec2(236.0, 246.0);
const ICON: f32 = dial::ICON as f32;
/// The ring around what's on: as thick as the icons' own lines.
const RING: f32 = ICON / 16.0;
/// Names, and how far outside the dial their middle is.
const NAME: f32 = 18.0;
const NAME_OFF: f64 = 14.0;
/// Between a name and what it is now.
const NAME_GAP: f32 = 7.0;
/// The dark edge that keeps a name apart from the drawing behind it.
const HALO: f32 = 2.5;
/// Words along a circle, and the space around each.
const WORD: f32 = 17.0;
const WORD_SPACE: f64 = 22.0;
/// The line under the word that's chosen: how far from the word, and how thick.
const UNDER: f64 = 13.0;
const UNDER_HOT: f64 = 10.0;
const UNDER_LINE: f64 = 2.1;
/// What's behind the word that's pointed at.
const WORD_BAND: f64 = 26.0;
/// How thick the colors' band is, and the line at least and at most: up to the last tool.
const COLORS: f64 = 10.0;
const LINE_LEAST: f64 = 4.5;
const LINE_MOST: f64 = 16.0;
/// How much what isn't meant now is dimmed.
const DIM: f32 = 0.5;
const DIM_WORD: f32 = 0.6;

pub struct Puck {
    /// Its center, as parts of the window's width and height, so it stays put when the
    /// window's size changes. `None` until it's moved: it's under the map.
    at: Option<Vec2>,
    /// What's above its place while nobody has moved it: the map's lower edge, points.
    pub below: f32,
    /// How much of the window's left side the annotations cover, points.
    pub covered: f32,
    /// How much larger than usual the settings have it: 0.5 is half as large again.
    pub grown: f32,
    /// The dial, while it's open.
    open: Option<Dial>,
    /// What's held down on it.
    held: Option<Held>,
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

/// A press on the dial that counts when it's let go.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    /// Dragging along the line widens it from this direction on; otherwise it's a click.
    Line { from: f64, moved: bool },
    /// The colors: the one it's let go on.
    Colors,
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
            covered: 0.0,
            grown: 0.0,
            open: None,
            held: None,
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

    /// How large its units are now, points. The open dial is smaller where it wouldn't fit.
    fn scale(&self, window: Rect) -> f32 {
        let fits = window.size() / 2.0 / ROOM;
        if self.is_open() {
            self.unit(window).min(fits.min_elem())
        } else {
            self.unit(window)
        }
    }

    /// How large its units and the menu's are in this window, as set, points.
    pub fn unit(&self, window: Rect) -> f32 {
        scale(window) * (1.0 + self.grown)
    }

    /// The puck's center, or the open dial's, all of it inside the window.
    fn center(&self, window: Rect) -> Pos2 {
        let size = if self.is_open() {
            ROOM
        } else {
            Vec2::splat(PUCK)
        };
        let room = (size * self.scale(window) + Vec2::splat(4.0)).min(window.size() / 2.0);
        let mut inside = window.shrink2(room);
        // Clear of the annotations.
        inside.min.x = (inside.min.x + self.covered).min(inside.max.x);
        let parked = || {
            let down = self.below + (PUCK + BELOW) * self.unit(window);
            pos2(window.left() + PARKED * window.width(), down)
        };
        let at = self
            .at
            .map_or_else(parked, |at| window.min + at * window.size());
        at.clamp(inside.min, inside.max)
    }

    fn is_at(&self, p: Pos2, window: Rect) -> bool {
        p.distance(self.center(window)) <= (PUCK + REACH) * self.unit(window)
    }
}

/// Does what's asked of the puck this frame; gives whether it has the pointer, which then
/// isn't the canvas's.
pub fn input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    let had = app.puck.is_open() || app.puck.grab.is_some();
    let events = ui.input(|i| i.events.clone());
    // A finger can't point first: its first tap on an icon only opens what fans out of it.
    let is_touch = events.iter().any(|e| matches!(e, Event::Touch { .. }));
    let was_fan = app.puck.open.and_then(|d| d.fan);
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
                        point(app, ui.ctx(), window, pos);
                        let is_first =
                            is_touch && app.puck.open.is_some_and(|d| d.has_opened_since(was_fan));
                        press(app, ui.ctx(), window, pos, is_first);
                    } else {
                        close(app);
                    }
                } else if button == PointerButton::Primary
                    && app.puck.is_at(pos, window)
                    && !app.board.is_dragging()
                    && !app.panning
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
            } => {
                if app.puck.grab.take().is_some_and(|g| !g.moved) {
                    app.puck.open = Some(Dial::default());
                }
                let_go(app);
            }
            Event::PointerMoved(pos) => {
                if let Some(grab) = &mut app.puck.grab {
                    grab.moved |= grab.from.distance(pos) > CLICK;
                    if grab.moved {
                        app.puck.at = Some((pos + grab.offset - window.min) / window.size());
                        // Where it was kept inside the window, not where the pointer went.
                        app.puck.at = Some((app.puck.center(window) - window.min) / window.size());
                    }
                } else if app.puck.is_open() {
                    point(app, ui.ctx(), window, pos);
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

/// Which way `at` is from the middle of the dial, and how far, points.
fn from_center(app: &App, window: Rect, at: Pos2) -> Pt {
    let v = at - app.puck.center(window);
    pt(v.x.into(), v.y.into())
}

/// Points at what's there on the open dial, or drags what's held along.
fn point(app: &mut App, ctx: &Context, window: Rect, at: Pos2) {
    let v = from_center(app, window, at);
    if let Some(Held::Line { from, .. }) = app.puck.held {
        let (steps, next) = dial::widened(from, dial::turn_of(v));
        if steps != 0 {
            app.puck.held = Some(Held::Line {
                from: next,
                moved: true,
            });
            for _ in 0..steps.abs() {
                widen(app, steps > 0);
            }
        }
        return;
    }
    let (fans, scale) = (fans(app, ctx), app.puck.scale(window));
    if let Some(dial) = &mut app.puck.open {
        dial.point(&fans, v, scale.into());
    }
}

/// Lets go of the line or the colors, which count then.
fn let_go(app: &mut App) {
    match app.puck.held.take() {
        Some(Held::Line { moved: true, .. }) => app.board.end_restyle(),
        Some(Held::Line { moved: false, .. }) => app.board.next_dash(),
        Some(Held::Colors) => {
            if let Some(Spot::Color(turn)) = app.puck.open.and_then(|d| d.hot) {
                paint_with(app, dial::color_at(turn));
            }
        }
        None => {}
    }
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

/// A click of the middle button: the menu of what's there, or else the dial.
pub fn middle_click(app: &mut App, ctx: &Context, window: Rect, at: Pos2) {
    if app.puck.is_open() || app.menu.is_some() || app.playing.is_some() {
        return;
    }
    app.pointer = Some(at);
    app.controls = true;
    if canvas::pointer(app, ctx).is_some_and(|p| app.board.select_at(p)) {
        menu::open(app);
    } else {
        open_at_pointer(app, window);
    }
}

/// Opens the dial where the pointer is, or closes it.
pub fn toggle(app: &mut App, window: Rect) {
    if app.puck.is_open() {
        close(app);
    } else if !app.board.is_dragging() && !app.panning {
        app.controls = true;
        menu::close(app);
        open_at_pointer(app, window);
    }
}

fn open_at_pointer(app: &mut App, window: Rect) {
    if let Some(at) = app.pointer {
        app.puck.at = Some((at - window.min) / window.size());
    }
    app.puck.open = Some(Dial::default());
}

/// Closes the dial.
pub fn close(app: &mut App) {
    app.board.end_restyle();
    app.puck.open = None;
    app.puck.held = None;
}

/// How large the puck's units are by the window's height, points.
fn scale(window: Rect) -> f32 {
    (window.height() / NORMAL_HEIGHT).clamp(1.0, LARGEST)
}

/// Does what was pressed, and closes the dial if there's nothing more to pick. The first tap
/// of a finger on an icon with a fan only opens that.
fn press(app: &mut App, ctx: &Context, window: Rect, at: Pos2, is_first: bool) {
    let Some(dial) = app.puck.open else {
        return;
    };
    let Some(spot) = dial.hot else {
        close(app);
        return;
    };
    let items = items(app, is_full_screen(ctx));
    let does = match spot {
        Spot::Icon(_) if is_first => return,
        Spot::Icon(i) => items[i].does.clone(),
        Spot::Choice(i) => choice(&items, dial, i).map_or(Does::Open, |c| c.does.clone()),
        Spot::Word(i) => opened_words(&items, dial)
            .and_then(|w| w.all().get(i).map(|w| Does::Run(w.command.clone())))
            .unwrap_or(Does::Open),
        Spot::Line => {
            app.puck.held = Some(Held::Line {
                from: dial::turn_of(from_center(app, window, at)),
                moved: false,
            });
            return;
        }
        Spot::Color(_) => {
            app.puck.held = Some(Held::Colors);
            return;
        }
        Spot::Tool => Does::Run(Command::SwapTool),
        Spot::Other => {
            // It stays open, to swap them back.
            swap_colors(app);
            return;
        }
    };
    let Does::Run(command) = does else {
        // What it opens is open already.
        return;
    };
    if !app.state(&command).1 {
        return;
    }
    if !stays(&command) {
        close(app);
    }
    app.run(ctx, command);
}

/// Whether the dial stays open after this: it's wanted several times over, or is switched on
/// and off, which shows on the dial.
fn stays(command: &Command) -> bool {
    matches!(
        command,
        Command::Undo
            | Command::Redo
            | Command::Sizes
            | Command::Areas
            | Command::Squares
            | Command::Forces
            | Command::Grid
            | Command::SnapGrid
            | Command::SnapObjects
            | Command::Perspective
            | Command::Shader(_)
            | Command::Hand(_)
            | Command::NextVersion
            | Command::PreviousVersion
    )
}

fn paint_with(app: &mut App, color: Rgb) {
    app.palette.take(app.board.style.color, color);
    app.board.end_restyle();
    app.board.restyle(|s| s.color = color);
    close(app);
}

fn swap_colors(app: &mut App) {
    let now = app.board.style.color;
    let other = app.palette.other(now);
    app.palette.take(now, other);
    app.board.end_restyle();
    app.board.restyle(|s| s.color = other);
    app.board.end_restyle();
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

#[derive(Clone)]
enum Does {
    Run(Command),
    /// Only opens what fans out of it, or its words.
    Open,
}

/// Something to pick on the dial.
struct Item {
    icon: Icon,
    text: &'static str,
    does: Does,
    /// What fans out of it, clockwise.
    fan: Vec<Item>,
    words: Option<Words>,
}

impl Item {
    fn new(icon: Icon, text: &'static str, does: Does) -> Self {
        Self {
            icon,
            text,
            does,
            fan: Vec::new(),
            words: None,
        }
    }

    fn with(self, fan: Vec<Self>) -> Self {
        Self { fan, ..self }
    }
}

/// Choices that are words, along a circle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Words {
    Render,
    Lines,
}

struct Word {
    text: &'static str,
    command: Command,
}

impl Words {
    /// Clockwise: at the bottom of the dial, where they are, they're read from the last.
    fn all(self) -> [Word; 3] {
        match self {
            Self::Render => [Shader::Clay, Shader::Cell, Shader::Line].map(|shader| Word {
                text: shader_name(shader),
                command: Command::Shader(shader),
            }),
            Self::Lines => [Hand::Jittery, Hand::Wobbly, Hand::Clean].map(|hand| Word {
                text: hand_name(hand),
                command: Command::Hand(hand),
            }),
        }
    }
}

/// What's around the dial, clockwise from the top.
fn items(app: &App, is_full: bool) -> [Item; ICONS] {
    let run = |icon, text, command| Item::new(icon, text, Does::Run(command));
    let tool = |icon, text, tool| run(icon, text, Command::Tool(tool));
    let open = |icon, text| Item::new(icon, text, Does::Open);
    let panel = |icon, text, panel| run(icon, text, Command::Panel(panel));
    let words = |icon, text, words| Item {
        words: Some(words),
        ..open(icon, text)
    };
    let mode = |mode| run(mode_icon(mode), mode_name(mode), Command::Mode(mode));
    let full = if is_full {
        Icon::Minimize
    } else {
        Icon::Maximize
    };
    let mut render = words(Icon::IbmDataProductExchange, "shader", Words::Render);
    if !app.lit.is_able() {
        // There's only one way then: it's there, but can't be used.
        render = run(Icon::IbmDataProductExchange, "shader", Command::NextShader);
    }
    [
        tool(Icon::Cursor1, "tool-select", Tool::Select).with(vec![
            tool(Icon::Lasso, "tool-lasso", Tool::Lasso),
            run(Icon::Select01, "select-all", Command::SelectAll),
        ]),
        tool(Icon::SquareOutline, "tool-rect", Tool::Rect).with(vec![
            tool(Icon::CircleOutline, "tool-circle", Tool::Circle),
            tool(Icon::HexagonOutline, "tool-hexagon", Tool::Hexagon),
            tool(Icon::TriangleOutline, "tool-triangle", Tool::Triangle),
        ]),
        tool(Icon::TextCreation, "tool-text", Tool::Text).with(vec![
            tool(Icon::Software3D, "tool-text-3d", Tool::Text3d),
            tool(Icon::Stickies, "tool-annotate", Tool::Annotate),
        ]),
        run(Icon::Terminal, "words", Command::Words).with(vec![
            run(full, "full-screen", Command::FullScreen),
            run(Icon::Debug, "debug", Command::Debug),
            panel(Icon::Help, "shortcuts", Panel::Keys),
            run(Icon::Calibrate, "calibrate", Command::Calibrate),
            panel(Icon::Settings, "settings", Panel::Settings),
        ]),
        panel(Icon::Person, "tray", Panel::Tray),
        tool(Icon::RulerAlt, "tool-measure", Tool::Measure).with(vec![
            run(Icon::DocumentBlank, "paper", Command::Paper),
            run(Icon::YAxis, "l-square", Command::Square),
            run(Icon::Area, "areas", Command::Areas),
            run(Icon::Ruler, "sizes", Command::Sizes),
        ]),
        open(Icon::View, "show").with(vec![
            run(Icon::ZAxis, "perspective", Command::Perspective),
            render,
            words(Icon::Activity, "hand-drawn", Words::Lines),
            run(Icon::HintonPlot, "grid", Command::Grid),
            run(Icon::Grid, "squares", Command::Squares),
            run(Icon::Target, "snap-grid", Command::SnapGrid),
            run(Icon::CenterCircle, "snap-objects", Command::SnapObjects),
            run(Icon::WindStream, "forces", Command::Forces),
        ]),
        run(Icon::Running, "play", Command::Play),
        open(Icon::Layers, "versions").with(vec![
            run(Icon::Clean, "clear", Command::Clear),
            run(Icon::SubVolume, "new", Command::AddVersion),
            run(Icon::NextOutline, "next", Command::NextVersion),
            run(Icon::PreviousOutline, "previous", Command::PreviousVersion),
        ]),
        open(Icon::Catalog, "file").with(vec![
            run(Icon::Document, "new", Command::New),
            run(Icon::Folder, "open", Command::Open(None)),
            panel(Icon::Export, "export", Panel::Export),
            run(Icon::Save, "save", Command::Save),
            run(Icon::SaveModel, "save-as", Command::SaveAs),
        ]),
        tool(Icon::Erase, "tool-eraser", Tool::Eraser).with(vec![
            run(Icon::Undo, "undo", Command::Undo),
            run(Icon::Redo, "redo", Command::Redo),
            tool(Icon::Delete, "tool-erase-whole", Tool::EraseAll),
        ]),
        tool(mode_icon(app.board.mode), "tool-pen", Tool::Pen).with(vec![
            mode(PenMode::Freehand),
            mode(PenMode::Shapes),
            mode(PenMode::Spray),
        ]),
    ]
}

fn choice(items: &[Item; ICONS], dial: Dial, i: usize) -> Option<&Item> {
    items[dial.fan?].fan.get(i)
}

/// The words that are open.
fn opened_words(items: &[Item; ICONS], dial: Dial) -> Option<Words> {
    choice(items, dial, dial.words?)?.words
}

/// How much opens out of each icon, for the core to tell what's pointed at.
fn fans(app: &App, ctx: &Context) -> Fans {
    let wide = |word: &Word| {
        let text = app.i18n.t(word.text);
        let font = FontId::proportional(WORD);
        let width = ctx.fonts_mut(|f| f.layout_no_wrap(text, font, theme::DIAL).size().x);
        f64::from(width) + WORD_SPACE
    };
    let words = |item: &Item| match item.words {
        Some(words) => words.all().iter().map(wide).collect(),
        None => Vec::new(),
    };
    items(app, false).map(|item| item.fan.iter().map(words).collect())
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

fn hand_name(hand: Hand) -> &'static str {
    match hand {
        Hand::Clean => "hand-clean",
        Hand::Wobbly => "hand-wobbly",
        Hand::Jittery => "hand-jittery",
    }
}

fn shader_name(shader: Shader) -> &'static str {
    match shader {
        Shader::Line => "shader-line",
        Shader::Cell => "shader-cell",
        Shader::Clay => "shader-clay",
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

/// A tool's icon and name.
fn tool_look(tool: Tool, mode: PenMode) -> (Icon, &'static str) {
    match tool {
        Tool::Select => (Icon::Cursor1, "tool-select"),
        Tool::Lasso => (Icon::Lasso, "tool-lasso"),
        Tool::Pen => (mode_icon(mode), "tool-pen"),
        // Only on a key: the pen draws them too, with shapes on.
        Tool::Line => (Icon::DiagonalLineSolid, "tool-line"),
        Tool::Rect => (Icon::SquareOutline, "tool-rect"),
        Tool::Circle => (Icon::CircleOutline, "tool-circle"),
        Tool::Hexagon => (Icon::HexagonOutline, "tool-hexagon"),
        Tool::Triangle => (Icon::TriangleOutline, "tool-triangle"),
        Tool::Symbol(Symbol::Person) => (Icon::Person, "tool-person"),
        Tool::Symbol(Symbol::Sitting) => (Icon::Sitting, "tool-sitting"),
        Tool::Eraser => (Icon::Erase, "tool-eraser"),
        Tool::EraseAll => (Icon::Delete, "tool-erase-whole"),
        Tool::Text => (Icon::TextCreation, "tool-text"),
        Tool::Text3d => (Icon::Software3D, "tool-text-3d"),
        Tool::Annotate => (Icon::Stickies, "tool-annotate"),
        Tool::Measure => (Icon::RulerAlt, "tool-measure"),
        Tool::Known(_) => (Icon::Target, "type-known"),
        Tool::Stamp => (Icon::Person, "tray"),
    }
}

/// What something is now, to go after its name.
fn value(app: &App, item: &Item) -> Option<String> {
    let id = match (&item.does, item.words) {
        (_, Some(Words::Render)) => shader_name(app.board.shader),
        (_, Some(Words::Lines)) => hand_name(app.board.hand()),
        (Does::Run(command), None) => match command {
            Command::Tool(Tool::Pen) => mode_name(app.board.mode),
            Command::Paper
            | Command::Square
            | Command::Areas
            | Command::Sizes
            | Command::Perspective
            | Command::Grid
            | Command::Squares
            | Command::Forces
            | Command::SnapGrid
            | Command::SnapObjects
            | Command::FullScreen => {
                if app.state(command).0 {
                    "on"
                } else {
                    "off"
                }
            }
            _ => return None,
        },
        (Does::Open, None) => return None,
    };
    Some(app.i18n.t(id))
}

pub fn show(app: &App, ui: &Ui, window: Rect) {
    let pointer = ui.ctx().pointer_latest_pos();
    let on = Drawn {
        painter: ui
            .ctx()
            .layer_painter(LayerId::new(Order::Middle, Id::unique("puck"))),
        center: app.puck.center(window),
        scale: app.puck.scale(window),
    };
    let Some(dial) = app.puck.open else {
        closed(app, on, pointer.is_some_and(|p| app.puck.is_at(p, window)));
        return;
    };
    ui.ctx().set_cursor_icon(CursorIcon::Default);
    let items = items(app, is_full_screen(ui.ctx()));
    let fans = fans(app, ui.ctx());
    on.painter
        .circle_filled(on.center, on.len(dial::EDGES[0]), theme::DIAL_VEIL);
    for Wedge { turns, far } in dial.wedges(&fans) {
        let (middle, thick) = (far[0].midpoint(far[1]), far[1] - far[0]);
        on.band(turns[0], turns[1], middle, thick, theme::DIAL_VEIL);
    }
    icons(app, &on, &items, dial);
    if let (Some(fan), Some(of), Some(words)) = (dial.fan, dial.words, opened_words(&items, dial)) {
        let widths = &fans[fan][of];
        let places = dial::words(fan, items[fan].fan.len(), of, widths);
        for (i, (word, place)) in words.all().iter().zip(places).enumerate() {
            let is_on = app.state(&word.command).0;
            let text = app.i18n.t(word.text);
            on.word(&text, place, dial.hot == Some(Spot::Word(i)), is_on);
        }
    }
    middle(app, &on, dial);
    name(app, &on, &items, dial);
}

/// The puck itself: the tool in hand, in a circle of the color in use.
fn closed(app: &App, mut on: Drawn, pointed_at: bool) {
    let busy = app.board.is_dragging() || app.panning;
    if busy {
        // Out of the way of what's being drawn.
        on.painter.multiply_opacity(0.3);
    } else if pointed_at {
        on.painter.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let line = Stroke::new(2.0 * on.scale, theme::color(app.board.style.color));
    on.painter
        .circle(on.center, PUCK * on.scale, theme::VEIL, line);
    let (icon, _) = tool_look(app.board.tool(), app.board.mode);
    let at = Rect::from_center_size(on.center, Vec2::splat(HELD * on.scale));
    icon.paint(&on.painter, at, theme::DIAL);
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

    /// The place that way, so far from the center.
    fn at(&self, turn: f64, far: f64) -> Pos2 {
        let p = dial::place(turn, far);
        self.center + vec2(self.len(p.x), self.len(p.y))
    }

    /// The points along a circle from one direction to another, clockwise.
    fn arc(&self, from: f64, to: f64, far: f64) -> Vec<Pos2> {
        /// Between two of them at most, degrees.
        const STEP: f64 = 2.0;
        let n = ((to - from) / STEP).ceil().max(1.0) as usize;
        let turn = |i| from + (to - from) * i as f64 / n as f64;
        (0..=n).map(|i| self.at(turn(i), far)).collect()
    }

    fn band(&self, from: f64, to: f64, far: f64, thick: f64, color: Color32) {
        let stroke = Stroke::new(self.len(thick), color);
        self.painter
            .add(Shape::line(self.arc(from, to, far), stroke));
    }

    /// An icon that way: in a ring if it's on, and black on white if it's pointed at.
    fn icon(&self, icon: Icon, (turn, far): (f64, f64), look: Look) {
        let at = self.at(turn, far);
        let color = match look {
            Look { is_hot: true, .. } => theme::CANVAS,
            Look {
                is_enabled: false, ..
            } => theme::OFF,
            Look { is_dim: true, .. } => theme::DIAL.gamma_multiply(DIM),
            _ => theme::DIAL,
        };
        let ring = self.len(dial::RINGED);
        if look.is_hot {
            let radius = ring + RING * self.scale / 2.0;
            self.painter.circle_filled(at, radius, theme::DIAL);
        } else if look.is_on {
            let line = Stroke::new(RING * self.scale, color);
            self.painter.circle_stroke(at, ring, line);
        }
        // Square to its corners, which would touch the ring.
        let part = if icon == Icon::HintonPlot { 0.8 } else { 1.0 };
        let side = Vec2::splat(ICON * part * self.scale);
        icon.paint(&self.painter, Rect::from_center_size(at, side), color);
    }

    /// Letters along a circle, so far from the center and with their middle that way. They're
    /// upright at the top, and at the bottom too. In `one` color, or else each in its own.
    fn letters(&self, text: &Galley, (middle, far): (f64, f64), by: Vec2, one: Option<Color32>) {
        let is_low = middle.to_radians().cos() < -1e-6;
        let (way, upright) = if is_low { (-1.0, 180.0) } else { (1.0, 0.0) };
        // Of the letter that's next, in the whole text.
        let mut byte = 0;
        for glyph in text.rows.iter().flat_map(|r| &r.glyphs) {
            // Each stands on the circle by itself.
            let off = glyph.pos.x + glyph.advance_width / 2.0 - text.size().x / 2.0;
            let turn = middle + way * f64::from(off / self.len(far)).to_degrees();
            let sections = &text.job.sections;
            let Some(section) = sections.iter().find(|s| s.byte_range.end.0 > byte) else {
                continue;
            };
            let format = &section.format;
            byte += glyph.chr.len_utf8();
            let color = one.unwrap_or(format.color);
            let letter =
                self.painter
                    .layout_no_wrap(glyph.chr.to_string(), format.font_id.clone(), color);
            let corner = self.at(turn, far) + by - letter.size() / 2.0;
            let angle = (turn - upright).to_radians() as f32;
            let letter = TextShape::new(corner, letter, color);
            self.painter
                .add(letter.with_angle_and_anchor(angle, Align2::CENTER_CENTER));
        }
    }

    /// A word along the circle of words, at the bottom of the dial.
    fn word(&self, text: &str, (middle, wide): (f64, f64), is_hot: bool, is_on: bool) {
        // Short of the next word's, at both ends.
        let half = wide / 2.0 - 3.0;
        if is_hot {
            let half = half - 2.0;
            let (a, b) = (middle - half, middle + half);
            self.band(a, b, dial::WORDS, WORD_BAND, theme::DIAL);
            for end in [a, b] {
                let radius = self.len(WORD_BAND / 2.0);
                let at = self.at(end, dial::WORDS);
                self.painter.circle_filled(at, radius, theme::DIAL);
            }
        }
        let color = if is_hot {
            theme::CANVAS
        } else if is_on {
            theme::DIAL
        } else {
            theme::DIAL.gamma_multiply(DIM_WORD)
        };
        let font = FontId::proportional(WORD * self.scale);
        let whole = self.painter.layout_no_wrap(text.to_owned(), font, color);
        self.letters(&whole, (middle, dial::WORDS), Vec2::ZERO, None);
        if is_on {
            let (under, color) = if is_hot {
                (UNDER_HOT, theme::CANVAS)
            } else {
                (UNDER, theme::DIAL)
            };
            let far = dial::WORDS + under;
            self.band(middle - half, middle + half, far, UNDER_LINE, color);
        }
    }
}

#[derive(Clone, Copy)]
struct Look {
    is_hot: bool,
    is_on: bool,
    is_enabled: bool,
    is_dim: bool,
}

fn icons(app: &App, on: &Drawn, items: &[Item; ICONS], dial: Dial) {
    let state = |item: &Item| match &item.does {
        Does::Run(command) => app.state(command),
        Does::Open => (false, true),
    };
    let is_ring = matches!(dial.hot, Some(Spot::Icon(_)));
    for (i, item) in items.iter().enumerate() {
        let is_hot = dial.hot == Some(Spot::Icon(i));
        let (is_on, is_enabled) = state(item);
        // The tool in hand that fans out of it stands in for it.
        let is_tool = |c: &&Item| matches!(c.does, Does::Run(Command::Tool(_))) && state(c).0;
        let held = item.fan.iter().find(is_tool);
        let icon = held.filter(|_| !is_hot).map_or(item.icon, |c| c.icon);
        let look = Look {
            is_hot,
            is_on: is_on || held.is_some(),
            is_enabled,
            is_dim: (is_ring || dial.fan.is_some()) && dial.fan != Some(i),
        };
        on.icon(icon, (dial::icon_turn(i), dial::RING), look);
    }
    let Some(fan) = dial.fan else {
        return;
    };
    let count = items[fan].fan.len();
    for (i, item) in items[fan].fan.iter().enumerate() {
        let (is_on, is_enabled) = state(item);
        let look = Look {
            is_hot: dial.hot == Some(Spot::Choice(i)) && is_enabled,
            is_on,
            is_enabled,
            is_dim: dial.hot.is_some() && !is_ring && dial.words != Some(i),
        };
        on.icon(
            item.icon,
            (dial::choice_turn(fan, count, i), dial::FAN),
            look,
        );
    }
}

/// The last tool over the other color, and around them every color and the line, which has the
/// one in use.
fn middle(app: &App, on: &Drawn, dial: Dial) {
    let style = app.board.style;
    let picked = match dial.hot {
        Some(Spot::Color(turn)) => Some((turn, theme::color(dial::color_at(turn)))),
        _ => None,
    };
    let now = picked.map_or(theme::color(style.color), |p| p.1);
    line(on, app.board.dash(), style.width, now);

    // In short pieces, each a little over the next so that nothing shows between them.
    const PIECES: usize = 60;
    const OVER: f64 = 0.6;
    let (first, last) = (180.0 + dial::HALF_COLORS, 180.0 - dial::HALF_COLORS);
    let long = (first - last) / PIECES as f64;
    let color = |turn: f64| theme::color(dial::color_at(turn));
    for i in 0..PIECES {
        let from = first - long * i as f64;
        let to = from - long;
        let over = if i + 1 < PIECES { OVER } else { 0.0 };
        let turns = (to - over + TILT, from + TILT);
        on.band(
            turns.0,
            turns.1,
            dial::BAND,
            COLORS,
            color(from.midpoint(to)),
        );
    }
    for end in [first, last] {
        let at = on.at(end + TILT, dial::BAND);
        on.painter
            .circle_filled(at, on.len(COLORS / 2.0), color(end));
    }

    let other = theme::color(app.palette.other(style.color));
    let radius = on.len(dial::DISC);
    let below = on.at(180.0 + TILT, dial::DISC_AT);
    on.painter.circle_filled(below, radius, other);
    let above = on.at(TILT, dial::DISC_AT);
    let gap = on.len(3.0);
    on.painter.circle_filled(above, radius + gap, theme::CANVAS);
    let (icon, _) = tool_look(app.board.last_tool(), app.board.mode);
    let look = Look {
        is_hot: dial.hot == Some(Spot::Tool),
        is_on: false,
        is_enabled: true,
        is_dim: false,
    };
    on.icon(icon, (TILT, dial::DISC_AT), look);
    if let Some((turn, color)) = picked {
        let edge = Stroke::new(on.len(2.5), theme::CANVAS);
        let at = on.at(turn + TILT, dial::BAND);
        on.painter.circle(at, on.len(9.0), color, edge);
    }
}

/// The line as it'll be drawn, around the upper half of the middle.
fn line(on: &Drawn, dash: Dash, width: f64, color: Color32) {
    // Not to scale, which would be a hair or all of the dial, but each width is thicker.
    let thick = (LINE_LEAST + width * 0.4).min(LINE_MOST);
    // Shorter dashes than a thick line's own, for some of them to fit, and longer than a thin
    // one's, to tell them apart.
    let unit = (thick * 0.5).max(2.4);
    let half = dial::HALF_LINE;
    let points: Vec<Pt> = on
        .arc(TILT - half, TILT + half, dial::BAND)
        .iter()
        .map(|p| pt(p.x.into(), p.y.into()))
        .collect();
    let stroke = Stroke::new(on.len(thick), color);
    for part in dash.parts(&points, f64::from(on.scale) * unit) {
        let part = part.iter().map(|p| pos2(p.x as f32, p.y as f32)).collect();
        open_line(&on.painter, part, stroke);
    }
}

/// Names what's pointed at, along the outside of the dial, with what it is now in gray.
fn name(app: &App, on: &Drawn, items: &[Item; ICONS], dial: Dial) {
    let t = |id| app.i18n.t(id);
    let Some(hot) = dial.hot else {
        return;
    };
    let rgb = |Rgb([r, g, b]): Rgb| format!("RGB {r} {g} {b}");
    let (name, now, turn) = match hot {
        Spot::Icon(i) => (t(items[i].text), value(app, &items[i]), dial::icon_turn(i)),
        Spot::Choice(i) => {
            let (Some(fan), Some(item)) = (dial.fan, choice(items, dial, i)) else {
                return;
            };
            // The words show it themselves.
            let now = value(app, item).filter(|_| dial.words.is_none());
            let turn = dial::choice_turn(fan, items[fan].fan.len(), i);
            (t(item.text), now, turn)
        }
        Spot::Word(_) => return,
        Spot::Line => {
            let width = format!("{} mm", app.board.style.width);
            (t(dash_name(app.board.dash())), Some(width), 0.0)
        }
        Spot::Color(turn) => (t("color"), Some(rgb(dial::color_at(turn))), 180.0),
        Spot::Tool => {
            let (_, last) = tool_look(app.board.last_tool(), app.board.mode);
            (t("last-tool"), Some(t(last)), 0.0)
        }
        Spot::Other => {
            let other = app.palette.other(app.board.style.color);
            (t("color-other"), Some(rgb(other)), 180.0)
        }
    };
    let font = FontId::proportional(NAME * on.scale);
    let format = |color| TextFormat::simple(font.clone(), color);
    let mut job = LayoutJob::default();
    job.append(&name, 0.0, format(theme::DIAL));
    if let Some(now) = now {
        job.append(&now, NAME_GAP * on.scale, format(theme::TEXT2));
    }
    let text = on.painter.layout_job(job);
    let at = (turn, dial.edge() + NAME_OFF);
    for i in 0..8 {
        let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let by = vec2(sin, cos) * HALO * on.scale;
        on.letters(&text, at, by, Some(theme::CANVAS));
    }
    on.letters(&text, at, Vec2::ZERO, None);
}
