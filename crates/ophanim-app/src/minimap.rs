//! The round map at the top right: a second camera in the same room, and what goes along its
//! edge while it's pointed at. The angles look from the front, left, back and right, the eye
//! from above or at a slant, and the corners change how it looks.
//!
//! While it's hidden an icon in its place looks from above and back, which fades when nobody
//! points. Dragged out, it's the map again.

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4, TAU};
use std::time::Duration;

use egui::{
    Align2, Context, CursorIcon, Event, FontId, Id, PointerButton, Pos2, Rect, Response, Sense,
    Stroke, Ui, Vec2, vec2,
};
use ophanim_core::eye::Perspective;
use ophanim_core::geom::{Pt, pt};
use ophanim_core::hand::Hand;
use ophanim_core::mesh::View as Side;
use ophanim_core::minimap::{Map, Played, REACH, Towards};
use ophanim_core::play::Elsewhere;
use ophanim_core::settings::{MAP_LEAST, MAP_MOST};
use ophanim_core::solid::Shader;

use crate::app::{App, Command};
use crate::icons::Icon;
use crate::puck::Handle;
use crate::screen::is_full_screen;
use crate::{labels, puck, theme};

/// How wide it is at 100 %, points, and at most, of the window's shorter side.
const SIZE: f32 = 240.0;
const MOST: f32 = 0.8;
/// How far it is from the window's edge, for its icons to have room there.
const ASIDE: f32 = 36.0;
/// The icons and what can be pressed around them, whatever the map's size.
const ICON: f32 = 32.0;
const HIT: f32 = 44.0;
/// The edge and the ticks are as wide as the icons' lines, and what's in the room is finer.
const EDGE: f32 = 2.0;
const WIDTH: f32 = 1.25;
const TICK: f32 = 22.0;
/// What an icon clears around its lines.
const CLEARS: f32 = 5.5;
/// The same around the circle of one that's pointed at.
const CIRCLE_CLEARS: f32 = 3.5;
/// How quickly the icons come and go, and how quickly two of them turn, seconds.
const COMES: f32 = 0.15;
const TURNS: f32 = 0.35;
/// Dragged smaller than its least the map folds up here, and opens again a little later than
/// that, points across.
const FOLDS: f32 = 84.0;
const OPENS: f32 = 106.0;
/// A press that moves less is a click.
const HARDLY: f32 = 5.0;
/// A player: a circle with their number, points.
const PLAYER: f32 = 9.0;
/// How far over the middle of a player that is, millimetres.
const OVER: f64 = 1350.0;
/// The icon fades once the pointer has kept still for so long, and takes so long, seconds.
const STILL: f64 = 10.0;
const FADES: f64 = 0.4;

/// Whether somebody points, with whatever it is: the mouse, the remote, a gamepad or a finger.
#[derive(Debug, Clone, Copy, Default)]
pub struct Waking {
    /// When they did last, in egui's seconds.
    since: f64,
    /// Whether the icon was there before this frame's events, so that it can be pressed.
    was_there: bool,
}

impl Waking {
    /// Goes on with a frame's `events`.
    pub fn follow(&mut self, events: &[Event], now: f64) {
        self.was_there = self.part(now) > 0.0;
        let points = |e: &Event| {
            matches!(
                e,
                Event::PointerMoved(_) | Event::PointerButton { .. } | Event::Touch { .. }
            )
        };
        if events.iter().any(points) {
            self.since = now;
        }
    }

    /// How much of the icon there is, from 1 to nothing.
    fn part(self, now: f64) -> f32 {
        (1.0 - (now - self.since - STILL) / FADES).clamp(0.0, 1.0) as f32
    }
}

/// What's done to the map now.
#[derive(Debug, Clone, Default)]
pub struct Held {
    /// What plays, as it's seen from there.
    elsewhere: Elsewhere,
    drag: Option<Drag>,
    pan: Option<Pan>,
    /// A finger tapped it: its icons stay, as nothing points at it then.
    is_tapped: bool,
    /// The finger that's down came to show the icons: it doesn't press one yet.
    only_shows: bool,
    /// How often Render and Lines were pressed: they turn a third each time, always onward.
    turned: [u32; 2],
}

impl Held {
    /// Something was pressed, by a finger or not, on the map or elsewhere. When a finger is
    /// lifted, which is the click, it no longer counts as one: so it's told apart here.
    fn tap(&mut self, is_touched: bool, is_there: bool) {
        self.only_shows = is_touched && !self.is_tapped;
        self.is_tapped = is_touched && is_there;
    }
}

/// The map was dragged elsewhere, until there's something else to go along with.
#[derive(Debug, Clone, Copy)]
struct Pan {
    /// Its middle, and from which side.
    to: Pt,
    side: Side,
    /// What it went along with then.
    after: Option<[f64; 3]>,
    /// Where the pointer has it, while it's held.
    held: Option<Pos2>,
}

#[derive(Debug, Clone, Copy)]
struct Drag {
    from: Pos2,
    /// How much larger the map was than where the pointer had it.
    off: f32,
    /// The size to keep if it's folded up, percent.
    was: f64,
    has_moved: bool,
}

/// The map in the window.
#[derive(Debug, Clone, Copy)]
struct Place {
    middle: Pos2,
    radius: f32,
}

impl Place {
    fn at(self, x: f32, y: f32) -> Pos2 {
        self.middle + vec2(x, y) * self.radius
    }

    fn rect(self) -> Rect {
        Rect::from_center_size(self.middle, Vec2::splat(2.0 * self.radius))
    }

    /// The two at the top left are as far from each other as a button is wide, on both sides of
    /// the tick, or evenly between the angles if that's less.
    fn turn(self) -> f32 {
        (HIT / (2.0 * self.radius)).asin().min(TAU / 24.0)
    }

    fn hit(self) -> f32 {
        (2.0 * self.radius * self.turn().sin()).min(HIT)
    }
}

/// What can be pressed on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    From(Side),
    Eye,
    /// From above or at a slant.
    Down,
    Perspective,
    Render,
    Lines,
    Grip,
}

impl Spot {
    const ALL: [Self; 10] = [
        Self::From(Side::Front),
        Self::From(Side::Left),
        Self::From(Side::Back),
        Self::From(Side::Right),
        Self::Eye,
        Self::Down,
        Self::Perspective,
        Self::Render,
        Self::Lines,
        Self::Grip,
    ];

    fn place(self, map: Place) -> Pos2 {
        const D: f32 = FRAC_1_SQRT_2;
        let beside = |way: f32| {
            let (sin, cos) = (FRAC_PI_4 + way * map.turn()).sin_cos();
            map.at(-sin, -cos)
        };
        match self {
            Self::From(Side::Left) => map.at(-1.0, 0.0),
            Self::From(Side::Back) => map.at(0.0, -1.0),
            Self::From(Side::Right) => map.at(1.0, 0.0),
            Self::From(_) => map.at(0.0, 1.0),
            Self::Eye => map.middle,
            Self::Down => map.at(D, -D),
            Self::Perspective => map.at(D, D),
            Self::Render => beside(-1.0),
            Self::Lines => beside(1.0),
            Self::Grip => map.at(-D, D),
        }
    }

    fn command(self, app: &App) -> Option<Command> {
        Some(match self {
            Self::From(side) => Command::Look(side),
            Self::Eye => eye(app),
            Self::Down => Command::Isometric,
            Self::Perspective => Command::Perspective,
            Self::Render => Command::NextShader,
            Self::Lines => Command::NextHand,
            Self::Grip => return None,
        })
    }

    /// Its icon and how far that's turned, quarters.
    fn look(self, app: &App) -> (Icon, f32) {
        match self {
            Self::From(side) if app.side() == side => (Icon::ViewFilled, 0.0),
            Self::From(side) => (Icon::AnglePlain, (side.round() / 90.0) as f32),
            Self::Eye if !app.side().is_level() => (Icon::ViewFilled, 0.0),
            Self::Eye => (Icon::View, 0.0),
            Self::Down => (down_icon(app), 0.0),
            Self::Perspective => match perspective(app) {
                Perspective::Off => (Icon::Table, 1.0),
                Perspective::Flat => (Icon::Plan, 0.0),
                Perspective::Receding => (Icon::Chart3D, 0.0),
            },
            Self::Render => (Icon::IbmDataProductExchange, 0.0),
            Self::Lines => (Icon::IbmPowerVs, 0.0),
            Self::Grip => (Icon::AutoScroll, 0.5),
        }
    }

    /// Whether it stands out as what's on.
    fn is_on(self, app: &App) -> bool {
        match self {
            Self::From(side) => app.side() == side,
            Self::Eye => !app.side().is_level(),
            Self::Perspective => app.state(&Command::Perspective).0,
            _ => false,
        }
    }

    /// What it says when it's pointed at: what a press does, or what's on now.
    fn text(self, app: &App) -> String {
        let is = |name: &str, now: &str| format!("{}: {}", app.i18n.t(name), app.i18n.t(now));
        match self {
            Self::From(Side::Left) => app.i18n.t("map-left"),
            Self::From(Side::Back) => app.i18n.t("map-back"),
            Self::From(Side::Right) => app.i18n.t("map-right"),
            Self::From(_) => app.i18n.t("map-front"),
            Self::Eye => app.i18n.t(goes(app)),
            Self::Down if app.settings.isometric => is("map-size", "isometric"),
            Self::Down => is("map-size", "from-above"),
            Self::Perspective => {
                let now = match perspective(app) {
                    Perspective::Off => "off",
                    Perspective::Flat => "perspective-flat",
                    Perspective::Receding => "perspective-receding",
                };
                let now = if app.side() == Side::Above && now != "off" {
                    "on"
                } else {
                    now
                };
                is("perspective", now)
            }
            Self::Render => is(
                "shader",
                match app.board.shader {
                    Shader::Line => "shader-line",
                    Shader::Cell => "shader-cell",
                    Shader::Clay => "shader-clay",
                },
            ),
            Self::Lines => is(
                "hand-drawn",
                match app.board.hand {
                    Hand::Clean => "hand-clean",
                    Hand::Wobbly => "hand-wobbly",
                    Hand::Jittery => "hand-jittery",
                },
            ),
            Self::Grip => app.i18n.t("map-resize"),
        }
    }
}

/// What the perspective is on the side it's seen from.
fn perspective(app: &App) -> Perspective {
    match app.side() {
        Side::Isometric => Perspective::Off,
        Side::Above if app.settings.plan_perspective => Perspective::Receding,
        Side::Above => Perspective::Off,
        _ => app.settings.perspective,
    }
}

/// What the eye does, and the icon while the map is hidden: to above, or at a slant, and back
/// to the front.
fn eye(app: &App) -> Command {
    Command::Look(if app.side() == app.down() {
        Side::Front
    } else {
        app.down()
    })
}

fn goes(app: &App) -> &'static str {
    match app.down() {
        down if app.side() == down => "map-front",
        Side::Isometric => "map-isometric",
        _ => "map-above",
    }
}

fn down_icon(app: &App) -> Icon {
    if app.settings.isometric {
        Icon::IbmCloudVpcBlockStorageSnapshots
    } else {
        Icon::Floorplan
    }
}

/// What the map shows: never what the big view does.
fn shows(app: &App) -> Side {
    match app.side() {
        Side::Above => Side::Front,
        Side::Isometric => Side::Above,
        _ => app.down(),
    }
}

/// The map's top right corner, which stays where it is at every size.
fn corner(ctx: &Context, window: Rect) -> Pos2 {
    let top = if is_full_screen(ctx) {
        ASIDE
    } else {
        labels::TOP + ASIDE / 2.0
    };
    window.right_top() + vec2(-ASIDE, top)
}

/// Where the icon is that stands in for the map.
fn icon_place(ctx: &Context, window: Rect) -> Rect {
    let corner = corner(ctx, window) + vec2(ASIDE - 24.0, 24.0 - ASIDE);
    Rect::from_min_max(corner - vec2(HIT, 0.0), corner + vec2(0.0, HIT))
}

/// The widest it can be, points.
fn widest(window: Rect) -> f32 {
    (SIZE * MAP_MOST as f32 / 100.0).min(window.size().min_elem() * MOST)
}

fn place(app: &App, ctx: &Context, window: Rect) -> Place {
    let wide = (SIZE * app.settings.map_size as f32 / 100.0).min(widest(window));
    let radius = wide / 2.0;
    let middle = corner(ctx, window) + vec2(-radius, radius);
    Place { middle, radius }
}

fn is_shown(app: &App) -> bool {
    app.controls && app.settings.map
}

/// How far down the window it goes.
pub fn bottom(app: &App, ctx: &Context, window: Rect) -> f32 {
    if !is_shown(app) {
        return icon_place(ctx, window).bottom();
    }
    place(app, ctx, window).rect().bottom() + ICON / 2.0
}

/// Whether a place in the window is on the map or one of its icons.
fn is_on(app: &App, ctx: &Context, window: Rect, at: Pos2) -> bool {
    if !app.settings.map {
        return app.waking.was_there && icon_place(ctx, window).contains(at);
    }
    let map = place(app, ctx, window);
    let is_near = |spot: Spot| {
        let hit = Rect::from_center_size(spot.place(map), Vec2::splat(map.hit()));
        hit.contains(at)
    };
    at.distance(map.middle) <= map.radius || Spot::ALL.into_iter().any(is_near)
}

/// Whether the map has the pointer, which then isn't the canvas's.
pub fn input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    if !app.controls || app.board.is_dragging() || app.panning {
        return false;
    }
    if app.on_map.drag.is_some() || app.on_map.pan.is_some_and(|p| p.held.is_some()) {
        return true;
    }
    let ctx = ui.ctx();
    let is_on = |p: Pos2| is_on(app, ctx, window, p);
    // Pressed in this very frame, the pointer was never there before.
    let pressed = ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            Event::PointerButton {
                pos, pressed: true, ..
            } => Some(*pos),
            _ => None,
        })
    });
    if let Some(at) = pressed {
        return is_on(at);
    }
    let began = ui.input(|i| i.pointer.press_origin().filter(|_| i.pointer.any_down()));
    takes(began.map(is_on), ctx.pointer_hover_pos().map(is_on))
}

/// Whether the pointer is the map's, by where it was pressed and where it is. What began on the
/// canvas, as moving the view, goes on across it.
fn takes(began: Option<bool>, now: Option<bool>) -> bool {
    began.unwrap_or(true) && now.unwrap_or(false)
}

fn look(app: &mut App, ctx: &Context) -> Map {
    let after = app.followed();
    let side = shows(app);
    // What it goes along with moved, or it looks from elsewhere.
    let is_kept = |p: &Pan| p.side == side && (p.held.is_some() || p.after == after);
    app.on_map.pan = app.on_map.pan.filter(is_kept);
    let mut minimap = std::mem::take(&mut app.minimap);
    if let Some(playing) = &app.playing {
        let was = std::mem::take(&mut app.on_map.elsewhere);
        app.on_map.elsewhere = playing.seen_from(side, app.board.drawing(), &was);
    }
    let played = app
        .playing
        .as_ref()
        .map_or_else(Played::default, |_| Played {
            room: Some(app.board.drawing()),
            elsewhere: Some(&app.on_map.elsewhere),
        });
    let chosen = if app.playing.is_none() {
        app.board.selection()
    } else {
        &[]
    };
    let towards = Towards {
        after,
        held: app.on_map.pan.map(|p| p.to),
        chosen,
    };
    let dt = ctx.input(|i| i.stable_dt).into();
    let dt = (!app.settings.calm).then_some(dt);
    let map = minimap.look(app.shown_drawing(), &played, side, towards, dt);
    app.minimap = minimap;
    if map.is_moving {
        ctx.request_repaint();
    }
    map
}

/// Drags what the map shows with the middle button, or with A and B of the remote.
fn pan(app: &mut App, ctx: &Context, place: Place, map: &Map, is_there: bool) {
    let (at, pressed, down) = ctx.input(|i| {
        let p = &i.pointer;
        let middle = PointerButton::Middle;
        let both = p.primary_down() && p.secondary_down();
        let pressed = p.button_pressed(middle)
            || both && (p.button_pressed(PointerButton::Primary) || p.secondary_pressed());
        (p.interact_pos(), pressed, p.button_down(middle) || both)
    });
    let Some(at) = at else {
        return;
    };
    if pressed && is_there && app.on_map.drag.is_none() {
        app.on_map.pan = Some(Pan {
            to: map.middle,
            side: shows(app),
            after: app.followed(),
            held: Some(at),
        });
    }
    let Some(pan) = &mut app.on_map.pan else {
        return;
    };
    let Some(from) = pan.held else {
        return;
    };
    let by = (from - at) * (REACH as f32 / place.radius);
    // From where it's kept inside the room.
    pan.to = map.middle + pt(by.x.into(), by.y.into());
    pan.held = down.then_some(at);
    if down {
        ctx.set_cursor_icon(CursorIcon::Grabbing);
    }
    if by != Vec2::ZERO {
        ctx.request_repaint();
    }
}

/// Resizes the map as its corner is dragged, or folds it up, or out of its icon. Gives whether
/// it was a click and no drag.
fn drag(app: &mut App, resp: &Response, window: Rect) -> bool {
    let ctx = &resp.ctx;
    let pointer = ctx.input(|i| i.pointer.interact_pos());
    let corner = corner(ctx, window);
    // The map that would have its bottom left there, points across.
    let reach = |p: Pos2| {
        let part = (1.0 + FRAC_1_SQRT_2) / 2.0;
        ((corner.x - p.x) + (p.y - corner.y)) / 2.0 / part
    };
    let began = resp.is_pointer_button_down_on() && app.on_map.drag.is_none();
    if let Some(from) = pointer.filter(|_| began) {
        let off = if app.settings.map {
            2.0 * place(app, ctx, window).radius - reach(from)
        } else {
            0.0
        };
        app.on_map.drag = Some(Drag {
            from,
            off,
            was: app.settings.map_size,
            has_moved: false,
        });
    }
    let Some(mut drag) = app.on_map.drag else {
        return false;
    };
    if let Some(at) = pointer {
        drag.has_moved |= drag.from.distance(at) > HARDLY;
        if drag.has_moved {
            let to = reach(at) + drag.off;
            app.settings.map = to >= if app.settings.map { FOLDS } else { OPENS };
            let size = f64::from(to.min(widest(window)) / SIZE) * 100.0;
            app.settings.map_size = size.clamp(MAP_LEAST, MAP_MOST);
        }
        app.on_map.drag = Some(drag);
    }
    if ctx.input(|i| i.pointer.any_down()) {
        ctx.set_cursor_icon(CursorIcon::Grabbing);
        return false;
    }
    app.on_map.drag = None;
    if drag.has_moved {
        if !app.settings.map {
            // It opens again as large as it was.
            app.settings.map_size = drag.was;
        }
        app.save_settings();
    }
    !drag.has_moved
}

/// The icon in place of the map.
fn stand_in(app: &mut App, ui: &Ui, window: Rect) {
    let ctx = ui.ctx();
    let part = app.waking.part(ui.input(|i| i.time));
    if part <= 0.0 && app.on_map.drag.is_none() {
        return;
    }
    let place = icon_place(ctx, window);
    let resp = ui.interact(place, Id::unique("map grip"), Sense::click_and_drag());
    let is_free = !app.board.is_dragging() && !app.panning;
    let mut color = theme::TEXT2;
    if !app.side().is_level() {
        color = theme::ACCENT;
    }
    if (resp.hovered() || resp.has_focus()) && is_free {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(place, theme::RADIUS, theme::HOVER.gamma_multiply(part));
        if app.side().is_level() {
            color = theme::TEXT;
        }
        resp.clone().on_hover_text(app.i18n.t(goes(app)));
    }
    let at = Rect::from_center_size(place.center(), Vec2::splat(ICON));
    down_icon(app).paint(ui.painter(), at, color.gamma_multiply(part));
    // Until it begins to fade, and then all along.
    let left = app.waking.since + STILL - ui.input(|i| i.time);
    ctx.request_repaint_after(Duration::from_secs_f64(left.max(0.0)));
    drag(app, &resp, window);
    if resp.clicked() {
        let command = eye(app);
        app.run(ctx, command);
    }
}

pub fn show(app: &mut App, ui: &Ui, window: Rect) {
    if !app.controls {
        app.on_map.drag = None;
        return;
    }
    if !app.settings.map {
        stand_in(app, ui, window);
        return;
    }
    let ctx = ui.ctx();
    let map = look(app, ctx);
    let place = place(app, ctx, window);
    let scale = f64::from(place.radius) / REACH;
    let pos = |p: Pt| {
        let v = (p - map.middle) * scale;
        place.middle + vec2(v.x as f32, v.y as f32)
    };
    let painter = ui.painter();
    painter.circle_filled(place.middle, place.radius, theme::PANEL);
    for line in &map.lines {
        let line: Vec<_> = line.iter().map(|p| pos(*p)).collect();
        painter.line(line, Stroke::new(WIDTH, theme::TEXT));
    }
    for line in &map.chosen {
        let line: Vec<_> = line.iter().map(|p| pos(*p)).collect();
        painter.line(line, Stroke::new(WIDTH, theme::ACCENT));
    }
    players(app, painter, &map, pos);
    let all = ui.interact(place.rect(), Id::unique("map"), Sense::click());
    let icons: Vec<_> = Spot::ALL
        .into_iter()
        .map(|spot| {
            let hit = Rect::from_center_size(spot.place(place), Vec2::splat(place.hit()));
            let (id, sense) = match spot {
                // The same as that of the icon it folds up into, so that the drag goes on.
                Spot::Grip => (Id::unique("map grip"), Sense::click_and_drag()),
                _ => (Id::unique("map").with(format!("{spot:?}")), Sense::click()),
            };
            (spot, ui.interact(hit, id, sense))
        })
        .collect();
    let is_touched = ctx.input(|i| i.any_touches());
    let pointer = ctx.input(|i| i.pointer.latest_pos());
    let is_there = pointer.is_some_and(|p| is_on(app, ctx, window, p));
    pan(app, ctx, place, &map, is_there);
    let pressed = ctx.input(|i| i.pointer.any_pressed());
    if pressed {
        app.on_map.tap(is_touched, is_there);
    }
    let has_focus = icons.iter().any(|(_, resp)| resp.has_focus());
    let is_free = app.tipping.is_none() && !app.board.is_dragging() && !app.panning;
    let is_pointed = is_there && (all.hovered() || icons.iter().any(|(_, resp)| resp.hovered()))
        || app.on_map.is_tapped
        || app.on_map.drag.is_some();
    let is_open = is_pointed && !app.board.is_dragging() && !app.panning || has_focus;
    let part = ctx.animate_bool_with_time(Id::unique("map icons"), is_open, COMES);
    let is_sized = app.on_map.drag.is_some()
        || icons
            .iter()
            .any(|(spot, resp)| *spot == Spot::Grip && (resp.hovered() || resp.has_focus()));
    let arrows = ctx.animate_bool_with_time(Id::unique("map arrows"), is_sized, COMES);
    let handle = handle(place, arrows);
    handle.clear(painter);
    let edge = Stroke::new(EDGE, theme::TEXT);
    // egui puts a circle's line around its radius: this one goes through the handle's center.
    painter.circle_stroke(place.middle, place.radius - EDGE / 2.0, edge);
    ticks(painter, place, 1.0 - part);
    let mut chosen = None;
    for (spot, resp) in &icons {
        if *spot == Spot::Grip {
            let color = if is_sized { theme::DIAL } else { theme::TEXT };
            handle.paint(painter, color);
        }
        if part > 0.0 {
            icon(app, painter, *spot, resp, (place, part));
        }
        // A finger's first tap only shows them.
        if resp.clicked() && !app.on_map.only_shows && is_free {
            chosen = Some(*spot);
        }
    }
    if let Some((_, grip)) = icons.iter().find(|(spot, _)| *spot == Spot::Grip) {
        drag(app, grip, window);
        if grip.double_clicked() {
            app.settings.map_size = 100.0;
            app.save_settings();
        }
    }
    if let Some(spot) = chosen {
        press(app, ctx, spot);
    } else if all.clicked() && app.playing.is_none() && is_free {
        // Something in the room, or nothing.
        let at = all.interact_pointer_pos();
        if let Some(at) = at.filter(|p| p.distance(place.middle) <= place.radius) {
            let off = (at - place.middle) / scale as f32;
            let id = app.minimap.hit(map.middle + pt(off.x.into(), off.y.into()));
            let adds = ctx.input(|i| i.modifiers.command);
            app.board.point_to(id, adds);
        }
    }
}

fn press(app: &mut App, ctx: &Context, spot: Spot) {
    let Some(command) = spot.command(app).filter(|c| app.state(c).1) else {
        return;
    };
    match spot {
        Spot::Render => app.on_map.turned[0] += 1,
        Spot::Lines => app.on_map.turned[1] += 1,
        _ => {}
    }
    app.run(ctx, command);
}

/// Short lines across the edge, between the sides: what sizes it is at the fourth.
fn ticks(painter: &egui::Painter, map: Place, part: f32) {
    let stroke = Stroke::new(EDGE, theme::TEXT.gamma_multiply(part));
    for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let out = vec2(x, y) * FRAC_1_SQRT_2;
        let ends = [-0.5, 0.5].map(|by| map.middle + out * (map.radius + by * TICK));
        painter.line_segment(ends, stroke);
    }
}

/// What it's sized by.
fn handle(map: Place, arrows: f32) -> Handle {
    Handle {
        at: Spot::Grip.place(map),
        side: ICON,
        // Its arrows point out from the middle.
        turn: TAU * 5.0 / 8.0,
        ground: theme::PANEL,
        arrows,
    }
}

fn icon(
    app: &App,
    painter: &egui::Painter,
    spot: Spot,
    resp: &Response,
    (map, part): (Place, f32),
) {
    let ctx = painter.ctx();
    let is_able = spot.command(app).is_none_or(|c| app.state(&c).1);
    let is_pointed = resp.hovered() || resp.has_focus();
    let is_grip = spot == Spot::Grip;
    let color = match () {
        () if !is_able => theme::OFF,
        () if spot.is_on(app) => theme::ACCENT,
        () if is_pointed => theme::DIAL,
        () => theme::TEXT,
    };
    let (icon, quarters) = spot.look(app);
    let thirds = match spot {
        Spot::Render => app.on_map.turned[0],
        Spot::Lines => app.on_map.turned[1],
        _ => 0,
    };
    let takes = if app.settings.calm { 0.0 } else { TURNS };
    let id = Id::unique("map turns").with(format!("{spot:?}"));
    let thirds = ctx.animate_value_with_time(id, thirds as f32, takes);
    let turn = TAU * (quarters / 4.0 + thirds / 3.0);
    let at = spot.place(map);
    let clear = theme::PANEL.gamma_multiply(part);
    if is_grip {
        // It's always there.
    } else if is_pointed {
        // A circle close around it, as on the dial.
        let radius = puck::circled(icon, ctx) * ICON;
        let line = Stroke::new(EDGE, color.gamma_multiply(part));
        painter.circle_filled(at, radius + EDGE / 2.0 + CIRCLE_CLEARS, clear);
        painter.circle_stroke(at, radius, line);
    } else {
        // An outline in the map's black clears the edge and what's in the room behind it.
        let around = |far: f32, count: u8| {
            (0..count).map(move |i| Vec2::angled(TAU * f32::from(i) / f32::from(count)) * far)
        };
        for off in around(CLEARS, 20).chain(around(CLEARS * 0.55, 10)) {
            icon.paint_turned(painter, at + off, ICON, turn, clear);
        }
    }
    if !is_grip {
        icon.paint_turned(painter, at, ICON, turn, color.gamma_multiply(part));
    }
    if resp.has_focus() {
        let around = Rect::from_center_size(at, Vec2::splat(map.hit()));
        let line = Stroke::new(EDGE, theme::ACCENT);
        painter.rect_stroke(around, theme::RADIUS, line, egui::StrokeKind::Inside);
    }
    if is_pointed && app.on_map.drag.is_none() {
        ctx.set_cursor_icon(match () {
            () if is_grip => CursorIcon::Grab,
            () if is_able => CursorIcon::PointingHand,
            () => CursorIcon::Default,
        });
        resp.clone().on_hover_text(spot.text(app));
    }
}

/// The players, with their numbers.
fn players(app: &App, painter: &egui::Painter, map: &Map, pos: impl Fn(Pt) -> Pos2) {
    let Some(playing) = &app.playing else {
        return;
    };
    let colors = [theme::TEXT, theme::ACCENT];
    let players = playing.spots().into_iter().zip(colors).enumerate();
    for (i, (spot, color)) in players {
        let Some([x, y, z]) = spot else {
            continue;
        };
        // Over their head, but for from above.
        let at = shows(app).see([x, y, z + OVER]).0;
        if map.has(at) {
            let at = pos(at);
            painter.circle(at, PLAYER, theme::PANEL, Stroke::new(WIDTH, color));
            let font = FontId::proportional(PLAYER * 1.4);
            painter.text(at, Align2::CENTER_CENTER, i + 1, font, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn moving_the_view_goes_on_across_the_map() {
        assert!(takes(None, Some(true)));
        assert!(takes(Some(true), Some(true)));
        assert!(!takes(Some(false), Some(true)));
        assert!(!takes(None, Some(false)));
        assert!(!takes(None, None));
    }

    #[test]
    fn its_icon_fades_when_nobody_points_and_cant_be_pressed_then() {
        let moved = [Event::PointerMoved(pos2(1.0, 1.0))];
        let mut waking = Waking::default();
        waking.follow(&moved, 100.0);
        waking.follow(&[], 100.0 + STILL - 0.1);
        assert!(waking.was_there && waking.part(100.0 + STILL) == 1.0);
        assert!((waking.part(100.0 + STILL + FADES / 2.0) - 0.5).abs() < 1e-3);
        // What brings it back doesn't press it yet.
        waking.follow(&moved, 120.0);
        assert!(!waking.was_there && waking.part(120.0) == 1.0);
        waking.follow(&moved, 120.1);
        assert!(waking.was_there);
        // Keys are no pointer.
        waking.follow(&[Event::Copy], 125.0);
        waking.follow(&[Event::Copy], 131.0);
        assert!(!waking.was_there);
    }

    #[test]
    fn a_fingers_first_tap_only_shows_the_icons() {
        let mut held = Held::default();
        held.tap(true, true);
        assert!(held.is_tapped && held.only_shows);
        held.tap(true, true);
        assert!(held.is_tapped && !held.only_shows);
        // Elsewhere hides them again.
        held.tap(true, false);
        held.tap(true, true);
        assert!(held.only_shows);
        // The mouse has pointed first.
        held.tap(false, true);
        assert!(!held.only_shows);
    }

    #[test]
    fn its_icons_never_touch() {
        for size in [MAP_LEAST, 100.0, MAP_MOST] {
            let map = Place {
                middle: pos2(500.0, 300.0),
                radius: SIZE * size as f32 / 200.0,
            };
            let places = Spot::ALL.map(|spot| spot.place(map));
            for (i, a) in places.iter().enumerate() {
                for b in &places[..i] {
                    assert!(a.distance(*b) >= map.hit() - 0.5, "{size}: {a:?} {b:?}");
                }
            }
            assert!(map.hit() >= ICON, "{size}");
        }
    }
}
