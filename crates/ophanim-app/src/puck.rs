//! The puck: a round button that's parked anywhere on the wall, and opens into a dial of
//! tools, colors and everything else. Holding the drag button still brings it to the pointer.

use std::time::{Duration, Instant};

use egui::epaint::TextShape;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align2, Color32, Context, CursorIcon, Event, FontId, Galley, Id, LayerId, Order, Painter,
};
use egui::{PointerButton, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use ophanim_core::board::{Family, PenMode, Tool};
use ophanim_core::dash::Dash;
use ophanim_core::dial::{self, Dial, Fan, Fans, ICONS, Spot, TILT};
use ophanim_core::drawing::Rgb;
use ophanim_core::geom::{Pt, pt};
use ophanim_core::settings::{UI_LEAST, UI_MOST};
use ophanim_core::symbol::Symbol;

use crate::app::{App, Command};
use crate::canvas::{self, open_line};
use crate::chrome::is_maximized;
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
/// The same for what sizes the dial, which follows the pointer closely.
const SIZE_CLICK: f32 = 3.0;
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
const ROOM: Vec2 = vec2(204.0, 204.0);
/// The lines behind the icons and the circles around them: as thick as the icons' own.
pub(crate) const LINE: f64 = dial::ICON / 16.0;
/// How far black goes around a line, to clear what's behind it.
const CLEAR: f64 = 6.0;
/// Black in the middle of an icon, of its side: hollow ones would show what's behind.
const BACKING: f32 = 0.3;
/// The least radius of a circle around an icon, and how far it is from the icon's farthest
/// point, both of the icon's side: a line's width between them.
const CIRCLE_LEAST: f32 = 17.0 / 32.0;
const CIRCLE_OFF: f32 = 3.0 / 32.0;
/// Names, and how far outside the dial their middle is.
pub(crate) const NAME: f32 = 18.0;
pub(crate) const NAME_OFF: f64 = 14.0;
/// Between a name and what it is now.
pub(crate) const NAME_GAP: f32 = 7.0;
/// The dark edge that keeps a name apart from the drawing behind it.
const HALO: f32 = 2.5;
/// How thick the colors' band is, and the line at least and at most: short of the last tool.
const COLORS: f64 = 10.0;
const LINE_LEAST: f64 = 4.5;
const LINE_MOST: f64 = 14.0;
/// How long the dial takes to open, how large it is at first, and how far it's turned then,
/// degrees.
const OPENS: Duration = Duration::from_millis(260);
const OPENS_FROM: f32 = 0.55;
const OPENS_TURNED: f64 = -40.0;

/// How far the dial or an object's menu is with opening or, the same backwards, closing.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Unfolding {
    since: Instant,
    closes: bool,
}

impl Unfolding {
    pub fn opens() -> Self {
        Self {
            since: Instant::now(),
            closes: false,
        }
    }

    /// Closes from how far it was opened.
    pub fn closed(self) -> Self {
        let left = OPENS.mul_f32(1.0 - self.way());
        let now = Instant::now();
        Self {
            since: now.checked_sub(left).unwrap_or(now),
            closes: true,
        }
    }

    /// From 0 to 1, at one pace.
    fn way(self) -> f32 {
        let part = (self.since.elapsed().as_secs_f32() / OPENS.as_secs_f32()).min(1.0);
        if self.closes { 1.0 - part } else { part }
    }

    /// How much of it there is: quickly at first, and softly into its place.
    pub fn part(self) -> f32 {
        1.0 - (1.0 - self.way()).powi(3)
    }
}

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
    /// How far it's open.
    unfolding: Option<Unfolding>,
    /// The dial that was closed, while it still goes.
    goes: Option<Dial>,
    /// What's held down on it.
    held: Option<Held>,
    grab: Option<Grab>,
    /// How fast it glides after it was thrown, points a second.
    glides: Vec2,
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
    /// Dragging away from the center makes the dial larger. How large it was, percent, where
    /// its center was, and how far from that the press was, points.
    Size {
        was: f64,
        center: Pos2,
        from: f32,
        moved: bool,
    },
}

/// The drag button held down.
struct Hold {
    from: Pos2,
    since: Instant,
    /// It moved too far, or did its work already.
    over: bool,
}

/// How fast it's let go to be thrown, points a second, how quickly that slows down, and how slow
/// is still.
const THROWN: f32 = 250.0;
const SLOWS: f32 = 3.2;
const STILL: f32 = 12.0;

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
            unfolding: None,
            goes: None,
            held: None,
            grab: None,
            glides: Vec2::ZERO,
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

    fn unfold(&mut self) {
        self.glides = Vec2::ZERO;
        self.open = Some(Dial::default());
        self.goes = None;
        self.unfolding = Some(Unfolding::opens());
    }

    fn fold(&mut self) {
        self.held = None;
        if let Some(dial) = self.open.take() {
            self.goes = Some(dial);
            self.unfolding = self.unfolding.map(Unfolding::closed);
        }
    }

    /// How large its units are now, points. The open dial is smaller where it wouldn't fit.
    fn scale(&self, window: Rect) -> f32 {
        if self.is_open() {
            self.open_unit(window)
        } else {
            self.unit(window)
        }
    }

    /// How large the units of the open dial are, points, and those of an object's menu: their
    /// icons are of one size. Smaller where the dial wouldn't fit.
    pub fn open_unit(&self, window: Rect) -> f32 {
        let fits = window.size() / 2.0 / ROOM;
        self.unit(window).min(fits.min_elem())
    }

    /// How large its units and the menu's are in this window, as set, points.
    pub fn unit(&self, window: Rect) -> f32 {
        scale(window) * (1.0 + self.grown)
    }

    /// The puck's center, or the open dial's, all of it inside the window.
    fn center(&self, window: Rect) -> Pos2 {
        self.center_of(window, self.is_open())
    }

    fn center_of(&self, window: Rect, is_open: bool) -> Pos2 {
        let size = if is_open {
            ROOM * self.open_unit(window)
        } else {
            Vec2::splat(PUCK) * self.unit(window)
        };
        let room = (size + Vec2::splat(4.0)).min(window.size() / 2.0);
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

    /// How large the open dial is, and the largest it can be in this window, percent.
    fn size(&self, window: Rect) -> [f64; 2] {
        let fits = (window.size() / 2.0 / ROOM).min_elem();
        [self.scale(window), fits].map(|s| f64::from(s / scale(window)) * 100.0)
    }

    /// Puts its center there, or as near as it's all inside the window.
    fn put(&mut self, at: Pos2, window: Rect) {
        self.at = Some((at - window.min) / window.size());
        // Where it was kept inside, not where the pointer went.
        self.at = Some((self.center(window) - window.min) / window.size());
    }

    /// Glides on for `dt` seconds, slower and slower, and stops at the window's edge. Whether
    /// it still does.
    fn glide(&mut self, window: Rect, dt: f32) -> bool {
        let to = self.center(window) + self.glides * dt;
        self.put(to, window);
        let off = self.center(window) - to;
        for axis in 0..2 {
            if off[axis].abs() > 0.01 {
                self.glides[axis] = 0.0;
            }
        }
        self.glides *= (-dt * SLOWS).exp();
        if self.glides.length() < STILL {
            self.glides = Vec2::ZERO;
        }
        self.glides != Vec2::ZERO
    }

    /// Whether the dial is open and `p` is out past its icons, on the drawing beside it.
    pub fn is_beside(&self, p: Pos2, window: Rect) -> bool {
        let out = (dial::RING + dial::ICON) as f32 * self.scale(window);
        self.open
            .is_some_and(|d| d.hot.is_none() && p.distance(self.center(window)) > out)
            && self.held.is_none()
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
                    app.puck.glides = Vec2::ZERO;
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
                match app.puck.grab.take() {
                    Some(grab) if !grab.moved => app.puck.unfold(),
                    Some(_) if !app.settings.calm => {
                        let speed = ui.input(|i| i.pointer.velocity());
                        if speed.length() > THROWN {
                            app.puck.glides = speed;
                        }
                    }
                    _ => {}
                }
                let_go(app, ui.ctx());
            }
            Event::PointerMoved(pos) => {
                if let Some(grab) = &mut app.puck.grab {
                    grab.moved |= grab.from.distance(pos) > CLICK;
                    if grab.moved {
                        let to = pos + grab.offset;
                        app.puck.put(to, window);
                    }
                } else if app.puck.is_open() {
                    move_to(app, ui.ctx(), window, pos);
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
    if app.puck.glides != Vec2::ZERO {
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        if app.puck.glide(window, dt) {
            ui.ctx().request_repaint();
        }
    }
    rest(app, ui.ctx());
    had || app.puck.is_open() || app.puck.grab.is_some()
}

/// Opens what the pointer rests on, and comes back when it will have.
fn rest(app: &mut App, ctx: &Context) {
    if !app.puck.is_open() {
        return;
    }
    let (fans, time) = (fans(&items(app, ctx)), ctx.input(|i| i.time));
    let left = app.puck.open.as_mut().and_then(|d| d.rest(&fans, time));
    if let Some(left) = left {
        ctx.request_repaint_after(Duration::from_secs_f64(left));
    }
}

/// Which way `at` is from the middle of the dial, and how far, points.
fn from_center(app: &App, window: Rect, at: Pos2) -> Pt {
    let v = at - app.puck.center(window);
    pt(v.x.into(), v.y.into())
}

/// Points at what's there on the open dial, whatever the way there.
fn point(app: &mut App, ctx: &Context, window: Rect, at: Pos2) {
    let v = from_center(app, window, at);
    let (fans, scale) = (fans(&items(app, ctx)), app.puck.scale(window));
    if let Some(dial) = &mut app.puck.open {
        dial.point(&fans, v, scale.into());
    }
}

/// Drags what's held along, or else points at what's on the pointer's way.
fn move_to(app: &mut App, ctx: &Context, window: Rect, at: Pos2) {
    let v = from_center(app, window, at);
    match app.puck.held {
        Some(Held::Line { from, .. }) => {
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
        }
        Some(Held::Size {
            was,
            center,
            from,
            moved,
        }) => {
            let far = center.distance(at);
            if !moved && (far - from).abs() <= SIZE_CLICK {
                return;
            }
            app.puck.held = Some(Held::Size {
                was,
                center,
                from,
                moved: true,
            });
            let [_, fits] = app.puck.size(window);
            let most = UI_MOST.min(fits.floor()).max(UI_LEAST);
            let size = dial::sized(was, from.into(), far.into());
            app.settings.ui_scale = size.clamp(UI_LEAST, most);
            ctx.request_repaint();
        }
        Some(Held::Colors) | None => {
            let (fans, scale) = (fans(&items(app, ctx)), app.puck.scale(window));
            let time = ctx.input(|i| i.time);
            if let Some(dial) = &mut app.puck.open {
                dial.follow(&fans, v, scale.into(), time);
            }
        }
    }
}

/// Lets go of what's held, which counts then.
fn let_go(app: &mut App, ctx: &Context) {
    match app.puck.held.take() {
        Some(Held::Line { moved: true, .. }) => app.board.end_restyle(),
        Some(Held::Line { moved: false, .. }) => app.board.next_dash(),
        Some(Held::Colors) => {
            if let Some(Spot::Color(i)) = app.puck.open.and_then(|d| d.hot) {
                paint_with(app, dial::color(i));
            }
        }
        Some(Held::Size { moved, .. }) => {
            if !moved && ctx.input(|i| i.pointer.button_double_clicked(PointerButton::Primary)) {
                app.settings.ui_scale = 100.0;
                ctx.request_repaint();
            }
            app.save_settings();
        }
        None => {}
    }
}

/// Brings the puck to the pointer and opens it, once the drag button was held still; on an
/// object, opens its menu instead, as the right button does. Call it after the canvas, which
/// starts the drag.
pub fn hold(app: &mut App, ctx: &Context, window: Rect) {
    // A drag of the view, also held still, opens nothing.
    let is_drag = app.board.is_drag_held() && !app.board.pans();
    let is_held = is_drag || app.board.is_select_held();
    let (true, Some(at)) = (is_held, app.pointer) else {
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
            menu::open_held(app);
        } else if is_drag {
            open_at_pointer(app, window);
        }
        // Without the size of what was held.
        ctx.request_repaint();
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
    app.puck.unfold();
}

/// Closes the dial.
pub fn close(app: &mut App) {
    app.board.end_restyle();
    app.puck.fold();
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
    let items = items(app, ctx);
    let does = match spot {
        Spot::Icon(_) if is_first => return,
        Spot::Icon(i) => items[i].does.clone(),
        Spot::Choice(i) => choice(&items, dial, i).map_or(Does::Open, |c| c.does.clone()),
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
        Spot::Size => {
            let center = app.puck.center(window);
            app.puck.held = Some(Held::Size {
                was: app.puck.size(window)[0],
                center,
                from: center.distance(at),
                moved: false,
            });
            return;
        }
        // There's none yet at first.
        Spot::Last if app.board.last_tool().is_none() => return,
        Spot::Last => Does::Run(Command::SwapTool),
        Spot::Picker => Does::Run(Command::PickColor),
        Spot::Now => return,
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
            | Command::Sectors
            | Command::Forces
            | Command::Map
            | Command::Sounds
            | Command::Grid
            | Command::SnapGrid
            | Command::SnapObjects
            | Command::Depth
            | Command::Topology
            | Command::HiddenLines
            | Command::NextVersion
            | Command::Onionskin
            | Command::PreviousVersion
            | Command::InvertExport
            | Command::ClearExport
    )
}

pub fn paint_with(app: &mut App, color: Rgb) {
    take_color(app, color);
    close(app);
}

/// Draws with a color that was picked, and gives it to what's selected.
pub fn take_color(app: &mut App, color: Rgb) {
    app.palette.take(app.board.style.color, color);
    app.board.end_restyle();
    app.board.restyle(|s| s.color = color);
    app.board.end_restyle();
}

fn swap_colors(app: &mut App) {
    let now = app.board.style.color;
    take_color(app, app.palette.other(now));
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
    /// Only opens what fans out of it.
    Open,
}

/// Something to pick on the dial.
struct Item {
    icon: Icon,
    text: &'static str,
    does: Does,
    /// It's on, for what only the window knows.
    is_on: bool,
    /// What fans out of it, clockwise, and which of that is straight out from it.
    fan: Vec<Item>,
    usual: Option<usize>,
}

impl Item {
    fn new(icon: Icon, text: &'static str, does: Does) -> Self {
        Self {
            icon,
            text,
            does,
            is_on: false,
            fan: Vec::new(),
            usual: None,
        }
    }

    fn with(self, fan: Vec<Self>) -> Self {
        Self { fan, ..self }
    }

    /// With these fanned out, of which the second is the usual one. The one used last
    /// stands on the ring itself.
    fn with_family(self, fan: Vec<Self>) -> Self {
        Self {
            usual: Some(1),
            ..self.with(fan)
        }
    }
}

/// What's around the dial, clockwise from the top.
fn items(app: &App, ctx: &Context) -> [Item; ICONS] {
    let run = |icon, text, command| Item::new(icon, text, Does::Run(command));
    let take = |tool| {
        let (icon, text) = tool_look(tool, app.board.mode);
        run(icon, text, Command::Tool(tool))
    };
    let open = |icon, text| Item::new(icon, text, Does::Open);
    let panel = |icon, text, panel| run(icon, text, Command::Panel(panel));
    let mode = |mode| run(mode_icon(mode), mode_name(mode), Command::Mode(mode));
    // It has the icon of its tool that was used last, and takes that.
    let family = |family, text, tools: &[Tool]| {
        let latest = Item {
            text,
            ..take(app.board.latest(family))
        };
        latest.with_family(tools.iter().copied().map(take).collect())
    };
    let is_full = is_full_screen(ctx);
    let full = Item {
        is_on: is_full,
        ..run(
            if is_full {
                Icon::Minimize
            } else {
                Icon::Maximize
            },
            "full-screen",
            Command::FullScreen,
        )
    };
    // As the window's own button.
    let (size, resize) = if is_maximized(ctx) {
        (Icon::Copy, "restore")
    } else {
        (Icon::SquareOutline, "maximize")
    };
    let sounds = if app.settings.sounds {
        Icon::VolumeUp
    } else {
        Icon::VolumeMute
    };
    [
        family(
            Family::Select,
            "tool-select",
            &[
                Tool::SelectRect,
                Tool::Select,
                Tool::Lasso,
                Tool::SelectColor,
            ],
        ),
        family(
            Family::Shape,
            "shape",
            &[Tool::Circle, Tool::Rect, Tool::Triangle, Tool::Hexagon],
        ),
        family(
            Family::Text,
            "tool-text",
            &[Tool::Text3d, Tool::Text, Tool::Annotate],
        ),
        run(Icon::Terminal, "words", Command::Words).with(vec![
            run(Icon::Book, "all-words", Command::AllWords),
            run(Icon::Debug, "debug", Command::Debug),
            panel(Icon::Help, "shortcuts", Panel::Keys),
            run(Icon::Calibrate, "calibrate", Command::Calibrate),
            panel(Icon::Settings, "settings", Panel::Settings),
        ]),
        panel(Icon::Person, "tray", Panel::Tray).with(vec![panel(
            Icon::Screen,
            "monitors",
            Panel::Monitors,
        )]),
        take(Tool::Measure).with(vec![
            run(Icon::DocumentBlank, "paper", Command::Paper),
            run(Icon::YAxis, "l-square", Command::Square),
            run(Icon::Area, "areas", Command::Areas),
            run(Icon::Ruler, "sizes", Command::Sizes),
        ]),
        run(Icon::MaterialRequest, "play", Command::Play).with(vec![run(
            sounds,
            "sounds",
            Command::Sounds,
        )]),
        open(Icon::SettingsView, "show").with(vec![
            run(Icon::Replicate, "depth", Command::Depth),
            run(Icon::ChoroplethMap, "topology", Command::Topology),
            run(Icon::CubeView, "hidden-lines", Command::HiddenLines),
            run(Icon::HintonPlot, "grid", Command::Grid),
            run(Icon::Grid, "sectors", Command::Sectors),
            run(Icon::Target, "snap-grid", Command::SnapGrid),
            run(Icon::CenterCircle, "snap-objects", Command::SnapObjects),
            run(Icon::WindStream, "forces", Command::Forces),
            run(Icon::Floorplan, "minimap", Command::Map),
            run(size, resize, Command::Maximize),
            full,
        ]),
        open(Icon::Layers, "versions").with(vec![
            run(Icon::Delete, "clear", Command::Clear),
            run(Icon::SubVolume, "new", Command::AddVersion),
            run(Icon::NextOutline, "next", Command::NextVersion),
            run(
                Icon::SoftwareResourceReference,
                "onionskin",
                Command::Onionskin,
            ),
            run(Icon::PreviousOutline, "previous", Command::PreviousVersion),
        ]),
        open(Icon::Catalog, "file").with(vec![
            run(Icon::Document, "new", Command::New),
            run(Icon::Folder, "open", Command::Open(None)),
            run(Icon::DocumentImport, "import", Command::Import),
            panel(Icon::Export, "export", Panel::Export),
            run(Icon::Contrast, "export-invert", Command::InvertExport),
            run(Icon::Opacity, "export-transparent", Command::ClearExport),
            run(Icon::Save, "save", Command::Save),
            run(Icon::SaveModel, "save-as", Command::SaveAs),
        ]),
        take(Tool::Eraser).with(vec![
            run(Icon::Undo, "undo", Command::Undo),
            run(Icon::Redo, "redo", Command::Redo),
            take(Tool::EraseAll),
        ]),
        take(Tool::Pen).with_family(vec![
            mode(PenMode::Shapes),
            mode(PenMode::Freehand),
            mode(PenMode::Spray),
        ]),
    ]
}

fn choice(items: &[Item; ICONS], dial: Dial, i: usize) -> Option<&Item> {
    items[dial.fan?].fan.get(i)
}

/// How many fan out of each icon, for the core to tell what's pointed at.
fn fans(items: &[Item; ICONS]) -> Fans {
    std::array::from_fn(|i| Fan {
        count: items[i].fan.len(),
        usual: items[i].usual,
    })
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

pub(crate) fn dash_name(dash: Dash) -> &'static str {
    match dash {
        Dash::Solid => "solid",
        Dash::Dashed => "dashed",
        Dash::Dotted => "dotted",
    }
}

/// A tool's icon and name.
fn tool_look(tool: Tool, mode: PenMode) -> (Icon, &'static str) {
    match tool {
        Tool::Select => (Icon::Cursor1, "tool-select"),
        Tool::SelectRect => (Icon::Select01, "tool-select-rect"),
        Tool::SelectColor => (Icon::ColorPalette, "tool-select-color"),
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
        Tool::EraseAll => (Icon::Clean, "tool-erase-whole"),
        Tool::Text => (Icon::Txt, "tool-text"),
        Tool::Text3d => (Icon::TextCreation, "tool-text-3d"),
        Tool::Annotate => (Icon::Stickies, "tool-annotate"),
        Tool::Measure => (Icon::RulerAlt, "tool-measure"),
        Tool::Known(_) => (Icon::Target, "type-known"),
        Tool::Stamp => (Icon::Person, "tray"),
    }
}

/// What something is now, to go after its name.
fn value(app: &App, item: &Item) -> Option<String> {
    let id = match &item.does {
        Does::Run(command) => match command {
            Command::Tool(Tool::Pen) => mode_name(app.board.mode),
            // The one of its family that it takes.
            Command::Tool(tool) => {
                let name = tool_look(*tool, app.board.mode).1;
                if name == item.text {
                    return None;
                }
                name
            }
            Command::FullScreen => on_off(item.is_on),
            Command::Paper
            | Command::Square
            | Command::Areas
            | Command::Sizes
            | Command::Onionskin
            | Command::InvertExport
            | Command::ClearExport
            | Command::Depth
            | Command::Topology
            | Command::HiddenLines
            | Command::Grid
            | Command::Sectors
            | Command::Forces
            | Command::Map
            | Command::Sounds
            | Command::SnapGrid
            | Command::SnapObjects => on_off(app.state(command).0),
            _ => return None,
        },
        Does::Open => return None,
    };
    Some(app.i18n.t(id))
}

fn on_off(is_on: bool) -> &'static str {
    if is_on { "on" } else { "off" }
}

pub fn show(app: &mut App, ui: &Ui, window: Rect) {
    let pointer = ui.ctx().pointer_latest_pos();
    let part = match app.puck.unfolding {
        Some(unfolding) if !app.settings.calm => unfolding.part(),
        _ => f32::from(u8::from(app.puck.is_open())),
    };
    if part <= 0.0 {
        app.puck.goes = None;
    }
    let on = |is_open: bool| Drawn {
        painter: ui
            .ctx()
            .layer_painter(LayerId::new(Order::Middle, Id::unique("puck"))),
        center: app.puck.center_of(window, is_open),
        scale: if is_open {
            app.puck.open_unit(window)
        } else {
            app.puck.unit(window)
        },
        turned: 0.0,
    };
    if app.puck.open.is_none() {
        let mut on = on(false);
        if app.puck.goes.is_some() {
            on.painter.multiply_opacity(1.0 - part);
        }
        closed(app, on, pointer.is_some_and(|p| app.puck.is_at(p, window)));
    }
    let Some(dial) = app.puck.open.or(app.puck.goes) else {
        return;
    };
    let mut on = on(true);
    on.unfold(part);
    let items = items(app, ui.ctx());
    let fans = fans(&items);
    icons(app, &on, &items, &fans, dial);
    middle(app, &on, dial);
    name(app, &on, &items, &fans, dial);
    if !app.puck.is_open() {
        return;
    }
    ui.ctx().set_cursor_icon(match app.puck.held {
        Some(Held::Size { .. }) => CursorIcon::Grabbing,
        _ if dial.hot == Some(Spot::Size) => CursorIcon::Grab,
        _ => CursorIcon::Default,
    });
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
    let icon = if app.board.is_picking() {
        Icon::CursorAlt3D
    } else {
        tool_look(app.board.tool(), app.board.mode).0
    };
    let at = Rect::from_center_size(on.center, Vec2::splat(HELD * on.scale));
    icon.paint(&on.painter, at, theme::DIAL);
}

/// Paints in the dial's units and angles.
pub(crate) struct Drawn {
    pub painter: Painter,
    pub center: Pos2,
    pub scale: f32,
    /// How far all of it is turned clockwise, degrees.
    pub turned: f64,
}

impl Drawn {
    /// Smaller, turned and faint where only part of it is open. What's where counts from the
    /// start: only how it looks takes a moment.
    pub fn unfold(&mut self, part: f32) {
        if part < 1.0 {
            self.scale *= OPENS_FROM + (1.0 - OPENS_FROM) * part;
            self.turned = OPENS_TURNED * f64::from(1.0 - part);
            self.painter.multiply_opacity(part);
            self.painter.ctx().request_repaint();
        }
    }

    pub fn len(&self, units: f64) -> f32 {
        units as f32 * self.scale
    }

    /// The place that way, so far from the center.
    pub fn at(&self, turn: f64, far: f64) -> Pos2 {
        let p = dial::place(turn + self.turned, far);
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

    /// Lines along the circle so far from the center, each from one direction to another, in
    /// black that clears what's behind them.
    pub fn lines(&self, lines: &[([f64; 2], f64, Color32)]) {
        for ([from, to], far, _) in lines {
            let thick = LINE + 2.0 * CLEAR;
            self.band(*from, *to, *far, thick, theme::CANVAS);
        }
        for ([from, to], far, color) in lines {
            self.band(*from, *to, *far, LINE, *color);
        }
    }

    /// Black around an icon, to clear what's behind it, or in all of the circle around it.
    pub fn clear(&self, spot: &Placed) {
        let rect = self.square(spot);
        let radius = match self.circle(spot) {
            Some(radius) => radius + self.len(LINE / 2.0 + CLEAR * 0.6),
            None => {
                let (at, side) = (rect.center(), rect.width());
                spot.icon
                    .paint_outline(&self.painter, at, side, spot.turn, theme::CANVAS);
                BACKING * self.len(dial::ICON)
            }
        };
        self.painter
            .circle_filled(rect.center(), radius, theme::CANVAS);
    }

    /// The icon, in a circle if it's pointed at.
    pub fn icon(&self, spot: &Placed) {
        let rect = self.square(spot);
        let color = spot.look.color();
        if let Some(radius) = self.circle(spot) {
            let line = Stroke::new(self.len(LINE), color);
            self.painter.circle_stroke(rect.center(), radius, line);
        }
        if spot.turn == 0.0 {
            spot.icon.paint(&self.painter, rect, color);
        } else {
            let (at, side) = (rect.center(), rect.width());
            spot.icon
                .paint_turned(&self.painter, at, side, spot.turn, color);
        }
    }

    fn square(&self, spot: &Placed) -> Rect {
        let part = match spot.icon {
            // Square to its corners, which would be far from the others.
            Icon::HintonPlot => 0.8,
            // Only marks a place.
            Icon::DotMark => 0.5,
            _ => 1.0,
        };
        let side = self.len(dial::ICON) * part;
        Rect::from_center_size(self.at(spot.at.0, spot.at.1), Vec2::splat(side))
    }

    /// The radius of the circle around it, if it's pointed at.
    fn circle(&self, spot: &Placed) -> Option<f32> {
        let part = circled(spot.icon, self.painter.ctx());
        let side = self.square(spot).width();
        spot.look.is_hot.then_some(part * side)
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

    /// A name along a circle, with a dark edge that keeps it apart from the drawing.
    pub fn named(&self, text: &Galley, at: (f64, f64)) {
        for i in 0..8 {
            let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let by = vec2(sin, cos) * HALO * self.scale;
            self.letters(text, at, by, Some(theme::CANVAS));
        }
        self.letters(text, at, Vec2::ZERO, None);
    }
}

/// What the dial and the map are sized by: a small circle on the line itself. Its two arrows
/// only show while it's pointed at.
pub(crate) struct Handle {
    pub at: Pos2,
    pub side: f32,
    /// Clockwise from where its arrows go up and down, radians.
    pub turn: f32,
    /// What it's on.
    pub ground: Color32,
    /// How much of the arrows there is, from nothing to 1.
    pub arrows: f32,
}

impl Handle {
    /// Clears what's behind it, before the line is drawn.
    pub fn clear(&self, painter: &Painter) {
        if self.arrows > 0.0 {
            let ground = self.ground.gamma_multiply(self.arrows);
            Icon::AutoScrollEnds.paint_outline(painter, self.at, self.side, self.turn, ground);
        }
    }

    /// Over the line.
    pub fn paint(&self, painter: &Painter, color: Color32) {
        /// The radius of its circle, to the middle of that's line, of its side.
        const CIRCLE: f32 = 3.0 / 32.0;
        // Not of the icon, which is on whole pixels while the line isn't: it'd be beside it.
        let line = Stroke::new(self.side / 16.0, color);
        painter.circle(self.at, CIRCLE * self.side, self.ground, line);
        if self.arrows > 0.0 {
            let color = color.gamma_multiply(self.arrows);
            Icon::AutoScrollEnds.paint_turned(painter, self.at, self.side, self.turn, color);
        }
    }
}

/// The radius of the circle that fits closely around an icon, of its side.
pub fn circled(icon: Icon, ctx: &Context) -> f32 {
    (icon.reach(ctx) + CIRCLE_OFF).max(CIRCLE_LEAST)
}

/// An icon on the dial: which way, how far from the center, and how it looks now.
pub(crate) struct Placed {
    pub icon: Icon,
    pub at: (f64, f64),
    /// Turned clockwise by so many radians.
    pub turn: f32,
    pub look: Look,
}

#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub is_hot: bool,
    pub is_on: bool,
    pub is_enabled: bool,
    pub is_dim: bool,
}

impl Look {
    fn color(self) -> Color32 {
        match self {
            Self {
                is_enabled: false, ..
            } => theme::OFF,
            Self {
                is_on: true,
                is_dim: true,
                is_hot: false,
                ..
            } => theme::ACCENT_DIM,
            Self { is_on: true, .. } => theme::ACCENT,
            Self { is_hot: true, .. } => theme::DIAL,
            Self { is_dim: true, .. } => theme::DIM,
            _ => theme::TEXT,
        }
    }
}

/// The icons around the dial and in the open fan, each on its line.
fn icons(app: &App, on: &Drawn, items: &[Item; ICONS], fans: &Fans, dial: Dial) {
    let state = |item: &Item| match &item.does {
        Does::Run(command) => {
            let (is_on, is_enabled) = app.state(command);
            (is_on || item.is_on, is_enabled)
        }
        Does::Open => (false, true),
    };
    let is_ring = matches!(dial.hot, Some(Spot::Icon(_)));
    let is_dim = is_ring || dial.fan.is_some();
    let edge = if is_dim { theme::DIM } else { theme::TEXT };
    let mut lines = vec![([0.0, 360.0], dial::RING, edge)];
    let mut placed = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let (is_on, is_enabled) = state(item);
        // The tool in hand that fans out of it stands in for it.
        let is_tool = |c: &&Item| matches!(c.does, Does::Run(Command::Tool(_))) && state(c).0;
        let held = item.fan.iter().find(is_tool);
        placed.push(Placed {
            icon: held.map_or(item.icon, |c| c.icon),
            at: (dial::icon_turn(i), dial::RING),
            turn: 0.0,
            look: Look {
                is_hot: dial.hot == Some(Spot::Icon(i)),
                is_on: is_on || held.is_some(),
                is_enabled,
                is_dim: is_dim && dial.fan != Some(i),
            },
        });
    }
    let way = dial::size_turn();
    let size = Look {
        is_hot: dial.hot == Some(Spot::Size) || matches!(app.puck.held, Some(Held::Size { .. })),
        is_on: false,
        is_enabled: true,
        is_dim,
    };
    let handle = Handle {
        at: on.at(way, dial::RING),
        side: on.len(dial::ICON),
        turn: (way + on.turned).to_radians() as f32,
        ground: theme::CANVAS,
        arrows: f32::from(u8::from(size.is_hot)),
    };
    if let Some(fan) = dial.fan {
        let turn = |i| fans[fan].turn(fan, i);
        // From the middle of the first to that of the last.
        let last = items[fan].fan.len().saturating_sub(1);
        lines.push(([turn(0), turn(last)], dial::FAN, theme::TEXT));
        for (i, item) in items[fan].fan.iter().enumerate() {
            let (is_on, is_enabled) = state(item);
            placed.push(Placed {
                icon: item.icon,
                at: (turn(i), dial::FAN),
                turn: 0.0,
                look: Look {
                    is_hot: dial.hot == Some(Spot::Choice(i)) && is_enabled,
                    is_on,
                    is_enabled,
                    is_dim: dial.hot.is_some() && !is_ring,
                },
            });
        }
    }
    handle.clear(&on.painter);
    on.lines(&lines);
    // All of the black first: no icon's then cuts into the next one.
    placed.iter().for_each(|p| on.clear(p));
    placed.iter().for_each(|p| on.icon(p));
    handle.paint(&on.painter, size.color());
}

/// The two colors, one over the other, and around them the line and every other color.
fn middle(app: &App, on: &Drawn, dial: Dial) {
    on.painter
        .circle_filled(on.center, on.len(dial::GROUND), theme::CANVAS);
    let style = app.board.style;
    let color = |i| theme::color(dial::color(i));
    let picked = match dial.hot {
        Some(Spot::Color(i)) => Some((dial::color_turn(i), color(i))),
        _ => None,
    };
    let now = picked.map_or(theme::color(style.color), |p| p.1);
    line(on, app.board.dash(), style.width, now);

    // The round ends first, or they'd lie over the next color.
    let last = dial::COLORS - 1;
    for (i, out) in [(0, 0.5), (last, -0.5)] {
        let end = dial::color_turn(i) + out * dial::COLOR_TURN;
        let at = on.at(end + TILT, dial::BAND);
        on.painter.circle_filled(at, on.len(COLORS / 2.0), color(i));
    }
    for i in 0..=last {
        // Each a little under the next, so that nothing shows between them.
        const UNDER_NEXT: f64 = 0.3;
        let (middle, half) = (dial::color_turn(i) + TILT, dial::COLOR_TURN / 2.0);
        let under = if i < last { UNDER_NEXT } else { 0.0 };
        let (from, to) = (middle - half - under, middle + half);
        on.band(from, to, dial::BAND, COLORS, color(i));
    }

    let other = theme::color(app.palette.other(style.color));
    let radius = on.len(dial::DISC);
    let below = on.at(180.0 + TILT, dial::DISC_AT);
    on.painter.circle_filled(below, radius, other);
    let above = on.at(TILT, dial::DISC_AT);
    let gap = on.len(3.0);
    on.painter.circle_filled(above, radius + gap, theme::CANVAS);
    on.painter.circle_filled(above, radius, now);
    if let Some((turn, color)) = picked {
        let edge = Stroke::new(on.len(2.5), theme::CANVAS);
        let at = on.at(turn + TILT, dial::BAND);
        on.painter.circle(at, on.len(9.0), color, edge);
    }
    let last = match app.board.last_tool() {
        Some((tool, mode)) => tool_look(tool, mode).0,
        None => Icon::Renew,
    };
    let is_picking = app.board.is_picking();
    let dim = matches!(dial.hot, Some(Spot::Icon(_) | Spot::Choice(_)));
    beside(on, last, 90.0, dial.hot == Some(Spot::Last), false, dim);
    beside(
        on,
        Icon::CursorAlt3D,
        270.0,
        dial.hot == Some(Spot::Picker),
        is_picking,
        dim,
    );
}

/// A small icon beside the colors, that way in the turned middle.
fn beside(on: &Drawn, icon: Icon, way: f64, is_hot: bool, is_on: bool, is_dim: bool) {
    let look = Look {
        is_hot,
        is_on,
        is_enabled: true,
        is_dim,
    };
    let circle = circled(icon, on.painter.ctx());
    let side = on.len(dial::SMALL).min(on.len(dial::SMALL_WITHIN) / circle);
    let at = on.at(way + TILT, dial::ASIDE);
    if is_hot || is_on {
        let line = Stroke::new(side / 16.0, look.color());
        on.painter.circle_stroke(at, circle * side, line);
    }
    let rect = Rect::from_center_size(at, Vec2::splat(side));
    icon.paint(&on.painter, rect, look.color());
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

/// A color as it's written.
pub(crate) fn rgb(Rgb([r, g, b]): Rgb) -> String {
    format!("RGB {r} {g} {b}")
}

/// Names what's pointed at, along the outside of the dial, with what it is now in gray.
fn name(app: &App, on: &Drawn, items: &[Item; ICONS], fans: &Fans, dial: Dial) {
    let t = |id| app.i18n.t(id);
    let Some(hot) = dial.hot else {
        return;
    };
    let (name, now, turn) = match hot {
        Spot::Icon(i) => (t(items[i].text), value(app, &items[i]), dial::icon_turn(i)),
        Spot::Choice(i) => {
            let (Some(fan), Some(item)) = (dial.fan, choice(items, dial, i)) else {
                return;
            };
            let now = value(app, item);
            let turn = fans[fan].turn(fan, i);
            (t(item.text), now, turn)
        }
        Spot::Line => {
            let width = format!("{} mm", app.board.style.width);
            (t(dash_name(app.board.dash())), Some(width), 0.0)
        }
        Spot::Color(i) => (t("color"), Some(rgb(dial::color(i))), 180.0),
        Spot::Last => {
            let last = app.board.last_tool().map(|last| match last {
                (Tool::Pen, mode) => mode_name(mode),
                (tool, mode) => tool_look(tool, mode).1,
            });
            let last = t(last.unwrap_or("last-tool-none"));
            (t("last-tool"), Some(last), 90.0 + TILT)
        }
        Spot::Size => {
            let size = app.puck.size(app.window)[0].round();
            (t("dial-size"), Some(format!("{size} %")), dial::size_turn())
        }
        Spot::Picker => (t("color-picker"), None, 270.0 + TILT),
        Spot::Now => (t("color-now"), Some(rgb(app.board.style.color)), 0.0),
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
    on.named(&text, (turn, dial.edge() + NAME_OFF));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_closes_from_how_far_it_was_open() {
        let half = Unfolding {
            since: Instant::now() - OPENS / 2,
            closes: false,
        };
        let closing = half.closed();
        assert!((half.part() - closing.part()).abs() < 0.05);
        let open = Unfolding {
            since: Instant::now() - 2 * OPENS,
            closes: false,
        };
        assert!(open.part() >= 1.0 && open.closed().part() > 0.9);
        let gone = Unfolding {
            closes: true,
            ..open
        };
        assert!(gone.part() <= 0.0);
    }

    #[test]
    fn thrown_it_glides_slows_down_and_stays_in_the_window() {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
        let mut puck = Puck::parked(Some([0.2, 0.5]));
        let from = puck.center(window);
        puck.glides = vec2(900.0, 0.0);
        let mut last = f32::INFINITY;
        let mut frames = 0;
        loop {
            let was = puck.center(window);
            let goes_on = puck.glide(window, 1.0 / 60.0);
            let step = puck.center(window).distance(was);
            assert!(step < last + 0.01);
            last = step;
            frames += 1;
            if !goes_on {
                break;
            }
        }
        assert!((60..300).contains(&frames), "{frames}");
        assert!((200.0..320.0).contains(&(puck.center(window).x - from.x)));
        // Against the edge it stops.
        puck.glides = vec2(-9000.0, 0.0);
        while puck.glide(window, 1.0 / 60.0) {}
        assert!(puck.center(window).x >= window.left() + PUCK);
    }
}
