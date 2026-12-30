//! What can be done with an object, in a ring around where it was asked for: its place in front
//! of or behind the others, scaling and turning it, how it's drawn, what it does in Play, and
//! copying and deleting it. What only some objects have is at the right and in the middle.
//! Holding the drag button or the right one still on the object opens it, and goes on to a
//! choice in one go.
//!
//! A selected screen has an icon in its middle that connects it to Seraphim.

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, CursorIcon, Rect, Sense, Stroke, Ui, Vec2, vec2};
use egui::{Context, Event, FontId, Id, LayerId, Order as Layer, PointerButton, Pos2};
use ophanim_core::board::{Lifting, Tool, Way};
use ophanim_core::dial::{self, COLORS};
use ophanim_core::drawing::{Motion, Object, Order, Rgb, Shape};
use ophanim_core::geom::{Bounds, Pt, pt};
use ophanim_core::heads::Heads;
use ophanim_core::play::Liven;
use ophanim_core::ring::{self, FAN, Layout, PLACES, RING, Ring, Spot};
use ophanim_core::size;

use crate::app::{App, Command};
use crate::icons::Icon;
use crate::puck::{Drawn, Look, NAME, NAME_GAP, NAME_OFF, Placed, Unfolding, dash_name, rgb};
use crate::{canvas, theme};

/// How far outside the icons a name begins, in the dial's units: they may have circles.
const PAST_RING: f64 = 27.0;
const PAST_FAN: f64 = 25.0;
/// The press that opens it chooses only once it moved so far, in those units: hands shake.
const PURPOSE: f32 = 30.0;
/// How far a step of pivoting turns, degrees.
const PIVOTS: f64 = 15.0;
/// A color that fans out: its radius, the one that's in use, the one pointed at, and the gap
/// to the line around the one in use.
const SWATCH: f64 = 10.0;
const SWATCH_ON: f64 = 11.5;
const SWATCH_HOT: f64 = 13.0;
const SWATCH_GAP: f64 = 4.0;
/// The icon on a selected screen, and how far around it a press still counts.
const LINK: f32 = 28.0;
const LINK_REACH: f32 = 22.0;

/// Where it's open, and what's pointed at.
#[derive(Debug, Clone, Copy)]
pub struct Open {
    pub at: Pos2,
    ring: Ring,
    press: Option<Press>,
    unfolding: Unfolding,
}

/// How it looked last, to go in the way it came: what it was of may be gone.
#[derive(Default)]
pub struct Shown {
    center: Pos2,
    scale: f32,
    lines: Vec<([f64; 2], f64, Color32)>,
    placed: Vec<Placed>,
    colors: Vec<(Color32, (f64, f64), Look)>,
    unfolding: Option<Unfolding>,
}

/// A button that's down.
#[derive(Debug, Clone, Copy)]
struct Press {
    /// Where it opened the menu, until it moved from there on purpose.
    opened_at: Option<Pos2>,
    /// It opened the menu, so it chooses nothing in the middle, where it began.
    is_first: bool,
    /// It only opened what fans out of a place. A finger can't point first.
    only_opens: bool,
}

#[derive(Clone)]
enum Does {
    Run(Command),
    /// Only has choices.
    Open,
    /// Shows the colors in place of the choices.
    Spread,
}

/// What an item looks like.
#[derive(Clone, Copy)]
enum Face {
    Icon(Icon),
    Color(Rgb),
}

struct Item {
    face: Face,
    text: &'static str,
    /// What it is now.
    value: Option<String>,
    does: Does,
    fan: Vec<Self>,
    /// It's on, for what isn't told by its command.
    is_on: bool,
}

fn item(icon: Icon, text: &'static str, command: Command) -> Item {
    Item {
        face: Face::Icon(icon),
        text,
        value: None,
        does: Does::Run(command),
        fan: Vec::new(),
        is_on: false,
    }
}

fn opens(icon: Icon, text: &'static str, fan: Vec<Item>) -> Item {
    Item {
        does: Does::Open,
        fan,
        ..item(icon, text, Command::Escape)
    }
}

/// The places on the ring clockwise from the top, empty where there's nothing to do. Those
/// every object has are always at the same place; what only some have is at the right.
fn places(app: &App, is_spread: bool) -> [Option<Item>; PLACES] {
    let (icon, text) = if app.board.all_selected(|o| o.traits.locked) {
        (Icon::Unlocked, "unlock")
    } else {
        (Icon::Locked, "lock")
    };
    let similar = item(Icon::SelectWindow, "select-similar", Command::SelectSimilar);
    [
        Some(opens(Icon::BringToFront, "arrange", arrange(app))),
        app.board
            .can_scale()
            .then(|| opens(Icon::AreaCustom, "transform", transform())),
        own(app),
        app.board.can_reroll().then(|| Item {
            // How large a monitor is, which has others in other sizes.
            value: app
                .board
                .selected_inches()
                .map(|inches| format!("{inches}″")),
            ..item(Icon::IbmDataProductExchange, "reroll", Command::Reroll)
        }),
        draw(app, is_spread),
        Some(item(Icon::TrashCan, "delete", Command::Delete)),
        Some(Item {
            fan: vec![similar],
            ..item(Icon::Copy, "duplicate", Command::Duplicate)
        }),
        Some(item(icon, text, Command::Lock)),
        motions(app),
    ]
}

fn arrange(app: &App) -> Vec<Item> {
    let order = |icon, text, order| item(icon, text, Command::Order(order));
    let mut all = vec![
        order(Icon::BringToFront, "bring-to-front", Order::Front),
        order(Icon::BringForward, "bring-forward", Order::Forward),
        order(Icon::SendBackward, "send-backward", Order::Backward),
        order(Icon::SendToBack, "send-to-back", Order::Back),
    ];
    if app.board.selection().len() > 1 {
        let text = if app.board.is_group_selected() {
            "ungroup"
        } else {
            "group"
        };
        all.push(item(Icon::GroupObjects, text, Command::Group));
    }
    all
}

fn transform() -> Vec<Item> {
    let flip = |icon, text, vertical| item(icon, text, Command::Flip { vertical });
    let handle = |icon, text, way| item(icon, text, Command::Handle(way));
    vec![
        flip(Icon::ReflectHorizontal, "flip-horizontal", false),
        flip(Icon::ReflectVertical, "flip-vertical", true),
        handle(Icon::Scale, "way-scale", Way::Scale),
        handle(Icon::RotateClockwise, "way-rotate", Way::Rotate),
    ]
}

/// What only this kind of object has on the ring.
fn own(app: &App) -> Option<Item> {
    if app.board.has_picture_selected() {
        let remove = Command::RemoveBackground;
        let mut all = vec![item(Icon::CutOut, "remove-background", remove)];
        if let Some(o) = app.board.only_selected() {
            let known = Command::Tool(Tool::Known(o.id));
            all.extend([
                item(Icon::AssetMovement, "replace", Command::Replace(o.id)),
                item(Icon::RulerAlt, "known-length", known),
                item(Icon::Image, "as-background", Command::AsBackground),
            ]);
        }
        return Some(opens(Icon::Image, "picture", all));
    }
    if app.board.can_handle(Way::Pivot) {
        let step = |icon, text, by| item(icon, text, Command::Pivot(by));
        return Some(Item {
            fan: vec![
                step(Icon::RotateCounterclockwise, "pivot-ccw", -PIVOTS),
                item(Icon::Rotate360, "pivot-reset", Command::FaceFront),
                step(Icon::RotateClockwise, "pivot-cw", PIVOTS),
            ],
            ..item(Icon::Rotate, "way-pivot", Command::Handle(Way::Pivot))
        });
    }
    if app.board.can_be_solid() {
        let command = Command::Solid { is_ball: false };
        return Some(item(Icon::Software3D, "make-solid", command));
    }
    let shape = &app.board.only_selected()?.shape;
    let b = shape.frame();
    matches!(shape, Shape::Screen { .. }).then(|| Item {
        value: size::proportions(pt(b.width(), b.height())),
        ..item(Icon::Screen, "next-proportions", Command::Screen)
    })
}

/// How it's drawn. A picture and a note have no lines, and a text only a color.
fn draw(app: &App, is_spread: bool) -> Option<Item> {
    let has_color = |o: &Object| !matches!(o.shape, Shape::Picture { .. } | Shape::Note { .. });
    if !app.board.any_selected(has_color) {
        return None;
    }
    let now = app.board.color();
    if is_spread {
        let color = |i: usize| {
            let color = dial::color(i);
            Item {
                face: Face::Color(color),
                value: Some(rgb(color)),
                is_on: color == now,
                ..item(Icon::ColorPalette, "line-color", Command::Color(color))
            }
        };
        // The first is at the left, and what fans out begins at the right.
        return Some(opens(
            Icon::Draw,
            "draw",
            (0..COLORS).rev().map(color).collect(),
        ));
    }
    let mut all = Vec::new();
    if app
        .board
        .any_selected(|o| has_color(o) && !matches!(o.shape, Shape::Text { .. }))
    {
        all.push(Item {
            value: Some(app.i18n.t(dash_name(app.board.dash()))),
            ..item(Icon::Fade, "line-style", Command::LineStyle)
        });
    }
    all.push(Item {
        value: Some(rgb(now)),
        does: Does::Spread,
        ..item(Icon::ColorPalette, "line-color", Command::Escape)
    });
    Some(opens(Icon::Draw, "draw", all))
}

/// What it does in Play, with the icon of that, unless it's what such a thing usually does.
fn motions(app: &App) -> Option<Item> {
    let (now, all) = app.board.motions()?;
    let choice = |m: Motion| {
        let (icon, text) = motion(m);
        item(icon, text, Command::Motion(m))
    };
    let (icon, text) = motion(now);
    let icon = if app.board.has_usual_motion() {
        Icon::IbmCloudEventNotification
    } else {
        icon
    };
    Some(Item {
        value: Some(app.i18n.t(text)),
        ..opens(icon, "motion", all.into_iter().map(choice).collect())
    })
}

/// What it does while the drawing plays.
fn motion(motion: Motion) -> (Icon, &'static str) {
    match motion {
        Motion::Fixed => (Icon::Router, "motion-fixed"),
        Motion::Loose => (Icon::Wikis, "motion-loose"),
        Motion::Hinge(_) => (Icon::Connect, "motion-hinge"),
        Motion::Motor(_) => (Icon::Gears, "motion-motor"),
        Motion::Slider => (Icon::ArrowsHorizontal, "motion-slider"),
        Motion::Propeller => (Icon::Cloud, "motion-propeller"),
        Motion::Spring => (Icon::Waveform, "motion-spring"),
        Motion::Rope => (Icon::CurvedLineSolid, "motion-rope"),
    }
}

/// What's done with one press, often several times over: three at most.
fn actions(app: &App) -> Vec<Item> {
    let mut all = Vec::new();
    if let Some(next) = app.board.next_lift() {
        let (icon, text) = match next {
            Lifting::Raise => (Icon::ArrowUp, "raise"),
            Lifting::Halfway => (Icon::DragVertical, "halfway"),
            Lifting::Lower => (Icon::ArrowDown, "lower"),
        };
        all.push(item(icon, text, Command::Lift));
    }
    if let Some(open) = app.board.open_ends() {
        let value = match open {
            0 => "open-ends-none",
            1 => "open-ends-one",
            _ => "open-ends-two",
        };
        all.push(Item {
            value: Some(app.i18n.t(value)),
            ..item(Icon::Compare, "open-ends", Command::OpenEnd)
        });
    }
    if app.board.can_stand_up() {
        all.push(item(Icon::RotateClockwise, "stand-up", Command::StandUp));
    }
    if let Some(runs) = app.board.fans() {
        let text = if runs { "turn-off" } else { "turn-on" };
        all.push(Item {
            is_on: runs,
            ..item(Icon::Activity, text, Command::Pause)
        });
    }
    if let Some(heads) = app.board.heads() {
        // It shows what comes next.
        let (icon, text) = match heads.next() {
            Heads::End => (Icon::ArrowUpRight, "heads-end"),
            Heads::Start => (Icon::ArrowDownLeft, "heads-start"),
            Heads::Both => (Icon::ArrowsDiagonal, "heads-both"),
            Heads::None => (Icon::DiagonalLineSolid, "heads-none"),
        };
        all.push(item(icon, text, Command::NextHeads));
    }
    if app.has_moving_picture() {
        let (icon, text) = if app.board.all_selected(|o| o.traits.paused) {
            (Icon::Play, "let-move")
        } else {
            (Icon::PauseFilled, "pause")
        };
        all.push(item(icon, text, Command::Pause));
    }
    if app.board.can_be_ball() {
        let command = Command::Solid { is_ball: true };
        all.push(item(Icon::ProgressBarRound, "make-ball", command));
    }
    all.extend(app.board.only_selected().and_then(|o| deed(app, o)));
    // It shows the way it goes next, and comes last: third on the trolley's, after its lift.
    if let Some(portrait) = app.board.selected_portrait() {
        let (icon, text) = if portrait {
            (Icon::RotateCounterclockwise, "turn-landscape")
        } else {
            (Icon::RotateClockwise, "turn-portrait")
        };
        all.push(item(icon, text, Command::TurnScreen));
    }
    all.truncate(3);
    all
}

/// What can only be done with one at a time.
fn deed(app: &App, o: &Object) -> Option<Item> {
    match &o.shape {
        _ if Liven::can(o, app.board.view()) => {
            let lives = app.lives(o.id);
            let icon = if lives {
                Icon::FaceWink
            } else {
                Icon::FaceActivated
            };
            Some(Item {
                is_on: lives,
                ..item(icon, "animate", Command::Liven(o.id))
            })
        }
        _ if is_screen(o) => {
            let is_linked = app.links.has(o);
            let (icon, text) = if is_linked {
                (Icon::Unlink, "unlink")
            } else {
                (Icon::Link, "link")
            };
            Some(Item {
                is_on: is_linked,
                ..item(icon, text, Command::Link)
            })
        }
        Shape::Note { .. } => Some(item(
            Icon::TextCreation,
            "edit-text",
            Command::WriteNote(o.id),
        )),
        Shape::Rect { .. } => Some(item(Icon::Screen, "make-screen", Command::Screen)),
        shape => {
            let is_text = matches!(shape, Shape::Text { .. })
                || shape.model().is_some_and(|m| m.text().is_some());
            is_text.then(|| item(Icon::TextCreation, "edit-text", Command::Reword(o.id)))
        }
    }
}

/// Opens it around the pointer, for the selection.
pub fn open(app: &mut App) {
    app.menu = app.pointer.map(|at| Open {
        at,
        ring: Ring::default(),
        press: None,
        unfolding: Unfolding::opens(),
    });
}

/// The same while a button is held down: it can go on to a choice and let go there.
pub fn open_held(app: &mut App) {
    open(app);
    if let Some(open) = &mut app.menu {
        open.press = Some(Press {
            opened_at: Some(open.at),
            is_first: true,
            only_opens: false,
        });
    }
}

pub fn close(app: &mut App) {
    if let Some(open) = app.menu.take() {
        app.menu_shown.unfolding = Some(open.unfolding.closed());
        app.board.leave_selection();
    }
}

/// All there is to do, and where it is.
struct Whole {
    places: [Option<Item>; PLACES],
    actions: Vec<Item>,
    layout: Layout,
    center: Pos2,
    scale: f32,
}

impl Whole {
    fn of(app: &App, open: &Open, window: Rect) -> Self {
        let places = places(app, open.ring.is_spread);
        let actions = actions(app);
        let scale = app.puck.open_unit(window).max(f32::EPSILON);
        let units = |v: Vec2| pt(f64::from(v.x / scale), f64::from(v.y / scale));
        let middle = ring::center(units(open.at - window.min), units(window.size()));
        let center = window.min + vec2(middle.x as f32, middle.y as f32) * scale;
        let fan = |p: &Option<Item>| p.as_ref().map_or(0, |p| p.fan.len());
        Self {
            layout: Layout {
                fans: std::array::from_fn(|i| fan(&places[i])),
                has: std::array::from_fn(|i| places[i].is_some()),
                middle: actions.len(),
                window: Bounds::of(units(window.min - center), units(window.max - center)),
            },
            places,
            actions,
            center,
            scale,
        }
    }

    /// Where that is from its middle, in its own units.
    fn units_at(&self, at: Pos2) -> Pt {
        let v = (at - self.center) / self.scale;
        pt(v.x.into(), v.y.into())
    }

    fn item(&self, ring: &Ring) -> Option<&Item> {
        match ring.hot? {
            Spot::Middle(i) => self.actions.get(i),
            Spot::Place(i) => self.places.get(i)?.as_ref(),
            Spot::Choice(i) => self.places.get(ring.fan?)?.as_ref()?.fan.get(i),
        }
    }
}

/// Does what's asked of it this frame; gives whether it has the pointer, which then isn't
/// the canvas's.
pub fn input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    if link_input(app, ui, window) {
        return true;
    }
    if app.menu.is_none() {
        return false;
    }
    let (events, time) = ui.input(|i| (i.events.clone(), i.time));
    let is_touch = events.iter().any(|e| matches!(e, Event::Touch { .. }));
    for e in events {
        let Some(mut open) = app.menu else {
            break;
        };
        if app.board.selection().is_empty() {
            close(app);
            break;
        }
        match e {
            Event::PointerMoved(pos) => {
                let whole = Whole::of(app, &open, window);
                if let Some(press) = &mut open.press
                    && let Some(at) = press.opened_at
                {
                    if at.distance(pos) < PURPOSE * whole.scale {
                        continue;
                    }
                    press.opened_at = None;
                }
                open.ring.follow(&whole.layout, whole.units_at(pos), time);
                app.menu = Some(open);
            }
            Event::PointerButton {
                pos,
                button,
                pressed: true,
                ..
            } => {
                let whole = Whole::of(app, &open, window);
                let p = whole.units_at(pos);
                if button != PointerButton::Primary || open.ring.is_outside(p) {
                    close(app);
                    break;
                }
                let was = open.ring.fan;
                open.ring.point(&whole.layout, p);
                open.press = Some(Press {
                    opened_at: None,
                    is_first: false,
                    only_opens: is_touch && open.ring.fan.is_some() && open.ring.fan != was,
                });
                app.menu = Some(open);
            }
            Event::PointerButton { pressed: false, .. } => {
                let Some(press) = open.press.take() else {
                    continue;
                };
                app.menu = Some(open);
                let is_meant = match open.ring.hot {
                    Some(Spot::Place(_)) => !press.only_opens,
                    Some(Spot::Middle(_)) => !press.is_first,
                    Some(Spot::Choice(_)) => true,
                    None => false,
                };
                if press.opened_at.is_none() && is_meant {
                    choose(app, ui.ctx(), &open, window);
                }
            }
            _ => {}
        }
    }
    rest(app, ui.ctx(), window, time);
    true
}

/// Opens what the pointer rests on, or comes back when it will have.
fn rest(app: &mut App, ctx: &Context, window: Rect, time: f64) {
    let (Some(mut open), Some(at)) = (app.menu, ctx.pointer_latest_pos()) else {
        return;
    };
    let Some(until) = open.ring.rests else {
        return;
    };
    if time >= until {
        let whole = Whole::of(app, &open, window);
        open.ring.follow(&whole.layout, whole.units_at(at), time);
        app.menu = Some(open);
        ctx.request_repaint();
    } else {
        ctx.request_repaint_after_secs((until - time) as f32);
    }
}

/// Does what's pointed at.
fn choose(app: &mut App, ctx: &Context, open: &Open, window: Rect) {
    let whole = Whole::of(app, open, window);
    let Some(item) = whole.item(&open.ring) else {
        return;
    };
    match &item.does {
        Does::Open => {}
        Does::Spread => {
            if let Some(open) = &mut app.menu {
                (open.ring.is_spread, open.ring.hot) = (true, None);
            }
        }
        Does::Run(command) if app.state(command).1 => {
            let was_screen = app
                .board
                .any_selected(|o| matches!(o.shape, Shape::Screen { .. }));
            app.run(ctx, command.clone());
            if !stays(command) || app.links.is_asking() {
                close(app);
            } else if let Some(open) = &mut app.menu
                && !was_screen
                && matches!(command, Command::Screen | Command::Solid { .. })
            {
                // It's something else now, with others to choose from.
                open.ring = Ring::default();
            }
        }
        Does::Run(_) => {}
    }
}

/// Whether it's often wanted several times over, or with something else after it.
fn stays(command: &Command) -> bool {
    matches!(
        command,
        Command::Order(Order::Forward | Order::Backward)
            | Command::Motion(_)
            | Command::Reroll
            | Command::OpenEnd
            | Command::Lift
            | Command::TurnScreen
            | Command::StandUp
            | Command::Screen
            | Command::Solid { .. }
            | Command::Pivot(_)
            | Command::FaceFront
            | Command::LineStyle
            | Command::NextHeads
            | Command::Color(_)
            | Command::Pause
            | Command::Link
    )
}

pub fn show(app: &mut App, ui: &Ui, window: Rect) {
    link_icon(app, ui, window);
    let on = |shown: &Shown, unfolding: Unfolding| {
        let mut on = Drawn {
            painter: ui
                .ctx()
                .layer_painter(LayerId::new(Layer::Middle, Id::unique("menu"))),
            center: shown.center,
            scale: shown.scale,
            turned: 0.0,
        };
        if !app.settings.calm {
            on.unfold(unfolding.part());
        }
        on
    };
    let Some(open) = app.menu else {
        let goes = app.menu_shown.unfolding;
        match goes.filter(|u| !app.settings.calm && u.part() > 0.0) {
            Some(unfolding) => app.menu_shown.paint(&on(&app.menu_shown, unfolding)),
            None if goes.is_some() => app.menu_shown = Shown::default(),
            None => {}
        }
        return;
    };
    ui.ctx().set_cursor_icon(CursorIcon::Default);
    if app.board.selection().is_empty() {
        return;
    }
    let whole = Whole::of(app, &open, window);
    let shown = look(app, &whole, &open.ring);
    let on = on(&shown, open.unfolding);
    shown.paint(&on);
    name(app, &on, &whole, &open.ring);
    app.menu_shown = shown;
}

impl Shown {
    fn paint(&self, on: &Drawn) {
        on.lines(&self.lines);
        // All of the black first: no icon's then cuts into the next one.
        self.placed.iter().for_each(|p| on.clear(p));
        for (color, at, look) in &self.colors {
            swatch(on, *color, on.at(at.0, at.1), *look);
        }
        self.placed.iter().for_each(|p| on.icon(p));
    }
}

fn look(app: &App, whole: &Whole, ring: &Ring) -> Shown {
    let is_dim = matches!(ring.hot, Some(Spot::Place(_))) || ring.fan.is_some();
    let mut placed = Vec::new();
    let mut colors = Vec::new();
    let mut put = |item: &Item, spot: Spot, at: (f64, f64), is_dim: bool| {
        let (is_on, is_enabled) = match &item.does {
            Does::Run(command) => app.state(command),
            Does::Open | Does::Spread => (false, true),
        };
        let look = Look {
            is_hot: is_enabled && ring.hot == Some(spot),
            is_on: is_on || item.is_on,
            is_enabled,
            is_dim,
        };
        match item.face {
            Face::Icon(icon) => placed.push(Placed {
                icon,
                at,
                turn: 0.0,
                look,
            }),
            Face::Color(color) => colors.push((theme::color(color), at, look)),
        }
    };
    for (i, action) in whole.actions.iter().enumerate() {
        let at = ring::middle_at(i, whole.actions.len());
        put(action, Spot::Middle(i), at, is_dim);
    }
    let edge = if is_dim { theme::DIM } else { theme::TEXT };
    let mut lines = vec![([0.0, 360.0], RING, edge)];
    for (i, place) in whole.places.iter().enumerate() {
        let is_dim = is_dim && ring.fan != Some(i);
        if let Some(item) = place {
            put(item, Spot::Place(i), (ring::place_turn(i), RING), is_dim);
        }
    }
    let fan = ring.fan.and_then(|i| whole.places[i].as_ref());
    if let (Some(turns), Some(item)) = (whole.layout.turns(ring), fan) {
        lines.push(([turns.first, turns.last()], FAN, theme::TEXT));
        let is_dim = matches!(ring.hot, Some(Spot::Choice(_)));
        for (i, item) in item.fan.iter().enumerate() {
            put(item, Spot::Choice(i), (turns.at(i), FAN), is_dim);
        }
    }
    let empty = (0..PLACES).filter(|i| whole.places[*i].is_none());
    placed.extend(empty.map(|i| Placed {
        icon: Icon::DotMark,
        at: (ring::place_turn(i), RING),
        turn: 0.0,
        look: Look {
            is_hot: false,
            is_on: false,
            is_enabled: true,
            is_dim,
        },
    }));
    Shown {
        center: whole.center,
        scale: whole.scale,
        lines,
        placed,
        colors,
        unfolding: None,
    }
}

/// One of the colors, with a line around the one that's in use.
fn swatch(on: &Drawn, color: Color32, at: Pos2, look: Look) {
    let radius = match look {
        Look { is_hot: true, .. } => SWATCH_HOT,
        Look { is_on: true, .. } => SWATCH_ON,
        _ => SWATCH,
    };
    let black = on.len(radius + SWATCH_GAP);
    on.painter.circle_filled(at, black, theme::CANVAS);
    if look.is_on {
        let line = Stroke::new(on.len(crate::puck::LINE), color);
        on.painter.circle_stroke(at, on.len(radius), line);
        on.painter
            .circle_filled(at, on.len(radius - SWATCH_GAP), color);
    } else {
        on.painter.circle_filled(at, on.len(radius), color);
    }
}

/// Names what's pointed at, along the outside, with what it is now in gray.
fn name(app: &App, on: &Drawn, whole: &Whole, ring: &Ring) {
    let (Some(hot), Some(item)) = (ring.hot, whole.item(ring)) else {
        return;
    };
    let turns = whole.layout.turns(ring);
    let turn = match (hot, turns) {
        (Spot::Middle(_), _) => 0.0,
        (Spot::Choice(i), Some(turns)) => turns.at(i),
        (Spot::Place(_), Some(turns)) => turns.middle(),
        (Spot::Place(i) | Spot::Choice(i), None) => ring::place_turn(i),
    };
    let edge = if turns.is_some() {
        FAN + PAST_FAN
    } else {
        RING + PAST_RING
    };
    let font = FontId::proportional(NAME * on.scale);
    let format = |color| TextFormat::simple(font.clone(), color);
    let mut job = LayoutJob::default();
    job.append(&app.i18n.t(item.text), 0.0, format(theme::DIAL));
    if let Some(value) = &item.value {
        job.append(value, NAME_GAP * on.scale, format(theme::TEXT2));
    }
    let text = on.painter.layout_job(job);
    let far = edge + NAME_OFF;
    let long = f64::from(text.size().x / on.scale);
    // With the height of its letters.
    let room = far + f64::from(NAME) / 2.0;
    let turn = whole.layout.name_turn(turn, room, long);
    on.named(&text, (turn, far));
}

/// Whether it can show what Seraphim does.
fn is_screen(o: &Object) -> bool {
    match &o.shape {
        Shape::Screen { .. } => true,
        Shape::Model(model) => model.kind().is_monitor(),
        _ => false,
    }
}

/// Where the icon is that connects the selected screen, and which that is.
fn link_place<'a>(app: &'a App, ctx: &Context) -> Option<(&'a Object, Pos2)> {
    let is_free = app.menu.is_none()
        && app.board.handling().is_none()
        && !app.board.is_dragging()
        && !app.panning
        && !app.puck.is_open();
    let o = app
        .board
        .only_selected()
        .filter(|o| is_free && is_screen(o))?;
    Some((o, canvas::screen_middle(app, ctx, o)))
}

/// Connects the selected screen, or disconnects it, when its icon is clicked.
fn link_input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    let ctx = ui.ctx();
    let Some((_, at)) = link_place(app, ctx) else {
        return false;
    };
    let reach = LINK_REACH * app.puck.open_unit(window);
    let is_pressed = ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(e, Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } if pos.distance(at) <= reach)
        })
    });
    if !is_pressed {
        return false;
    }
    app.run(ctx, Command::Link);
    true
}

fn link_icon(app: &App, ui: &Ui, window: Rect) {
    let ctx = ui.ctx();
    let Some((o, at)) = link_place(app, ctx) else {
        return;
    };
    let (icon, tip) = if app.links.has(o) {
        (Icon::Unlink, "unlink")
    } else {
        (Icon::Link, "link")
    };
    let scale = app.puck.open_unit(window);
    let around = |side: f32| Rect::from_center_size(at, Vec2::splat(side * scale));
    let id = Id::unique("link icon");
    let resp = ui.interact(around(2.0 * LINK_REACH), id, Sense::hover());
    let mut color: Color32 = theme::TEXT;
    if resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
        color = theme::ACCENT;
        resp.on_hover_text(app.i18n.t(tip));
    }
    icon.paint(ui.painter(), around(LINK), color);
}
