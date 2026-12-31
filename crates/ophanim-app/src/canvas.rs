//! The canvas: hands the pointer to the board, and paints the drawing.
//!
//! The view works in display pixels, egui in points; [`Map`] goes between them.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use egui::{CursorIcon, Event, PointerButton, Pos2, Rect, Sense, Shape, Stroke, Ui};
use ophanim_core::board::{Board, Button, ERASER_PX, Pointer, Tool, Way};
use ophanim_core::body::Said;
use ophanim_core::calibrate::Warp;
use ophanim_core::dash::Dash;
use ophanim_core::drawing::{self, Drawing, FADED, Object, ObjectId, Rgb, Style};
use ophanim_core::export;
use ophanim_core::eye::{Depth, Eye, Eyed, Held, Perspective};
use ophanim_core::file::Fit;
use ophanim_core::geom::{Bounds, Pt, pt};
use ophanim_core::grown::{Leaves, until_breeze};
use ophanim_core::hand;
use ophanim_core::heads;
use ophanim_core::mesh::View as Side;
use ophanim_core::model::Glass;
use ophanim_core::monitors;
use ophanim_core::notes;
use ophanim_core::paint::Dot;
use ophanim_core::part;
use ophanim_core::pen::{self, Look};
use ophanim_core::play::Liven;
use ophanim_core::scene::{self, Covered, Seen};
use ophanim_core::show::{self, Set};
use ophanim_core::size;
use ophanim_core::solid::{self, Shader};
use ophanim_core::topology::{self, Net, STRONG, Topology};
use ophanim_core::units::Unit;
use ophanim_core::view::{View, grid_step};

use crate::app::{App, Command};
use crate::icons::Icon;
use crate::pictures::{self, Pictures, Read};
use crate::playing::Playing;
use crate::screen::is_full_screen;
use crate::{burning, forces, graphics, happening, link, lit, sizes, sweeping, theme};

/// The smallest ring that shows the pen's size, points.
const PEN_RING: f32 = 3.0;
/// The ring around the pointer that shows the color it would pick, and its line, points.
const PICK_RING: f32 = 14.0;
const PICK_LINE: f32 = 4.0;
/// Lines thinner than this look broken on a projector, points.
pub const THINNEST: f32 = 1.0;
const HANDLE: f32 = 8.0;
/// How far a notch of the wheel turns what's held, degrees.
pub const TURN: f64 = 15.0;
/// Scrolling that counts as a notch, points, for touchpads.
const TURN_SCROLL: f32 = 50.0;
/// The part of the window a picture with no size of its own is placed at.
const PLACED: f64 = 0.5;
/// The least side of a numbered square, pixels.
const SQUARE_MIN_PX: f64 = 200.0;
/// How near to something a right click picks it to go along with, pixels.
const TRACKS_PX: f64 = 8.0;
/// Taken off a round end's radius, points: egui softens a circle's edge outwards, which
/// would make it look wider than its line.
const CAP_INSET: f32 = 0.35;
/// The smallest radius of a dotted line's dot, points: a thinner one's would hardly be seen
/// beside the gaps, which are as wide as three lines.
const DOT_LEAST: f32 = 0.75;
/// The most a text is laid out at, points; larger ones are that one magnified, as egui keeps
/// every letter of every size.
const LARGEST_FONT: f32 = 128.0;
/// The same for a plan that's to be measured: the larger, the more exact.
const PLAN_PLACED: f64 = 0.95;
/// A picture on a squared-up projection is bent in this many pieces each way.
const BENT: usize = 12;
/// The pieces are no smaller than this, pixels: so little can't be seen to bend.
const BENT_PX: f64 = 64.0;
/// The most tiles of a background each way.
const MOST_TILES: f64 = 100.0;
/// Around the point an object turns about, points.
const PIVOT: f32 = 6.0;

/// Between the drawing and the window.
#[derive(Clone, Copy)]
pub struct Map {
    view: View,
    /// The canvas's bottom-left corner: where the floor starts.
    corner: Pos2,
    /// Pixels per point.
    ppp: f64,
    /// What squares up a skewed projection.
    warp: Option<Warp>,
}

impl Map {
    fn new(app: &App, canvas: Rect, ppp: f32) -> Self {
        Self {
            view: app.view,
            corner: canvas.left_bottom(),
            ppp: f64::from(ppp),
            warp: app.screen.warp(),
        }
    }

    /// The same place with another view, as for the card.
    pub fn with_view(self, view: View) -> Self {
        Self { view, ..self }
    }

    /// As it is for what's so `near`, where `eye` sees what's farther smaller.
    fn at_depth(self, eye: Option<Eye>, near: f64) -> Self {
        let mut view = self.view;
        if let Some(eye) = eye {
            view.zoom_at(view.to_screen(eye.at), eye.shrinks(near));
        }
        Self { view, ..self }
    }

    fn shaken(self, by: egui::Vec2) -> Self {
        Self {
            corner: self.corner + by,
            ..self
        }
    }

    pub fn screen(&self, p: Pos2) -> Pt {
        let v = p - self.corner;
        let at = pt(f64::from(v.x) * self.ppp, f64::from(v.y) * self.ppp);
        self.warp.map_or(at, |w| w.undo(at))
    }

    pub fn world(&self, p: Pos2) -> Pt {
        self.view.to_world(self.screen(p))
    }

    /// Where a pixel of the view is shown.
    fn bend(&self, px: Pt) -> Pos2 {
        let s = self.warp.map_or(px, |w| w.apply(px)) * (1.0 / self.ppp);
        self.corner + egui::vec2(s.x as f32, s.y as f32)
    }

    pub fn pos(&self, world: Pt) -> Pos2 {
        self.bend(self.view.to_screen(world))
    }

    pub fn length(&self, mm: f64) -> f32 {
        (mm * self.view.px_per_mm() / self.ppp) as f32
    }

    /// What holds all of `b`, however it's turned and bent.
    pub fn rect(&self, b: Bounds) -> Rect {
        Rect::from_points(&b.corners().map(|p| self.pos(p)))
    }

    /// All of the drawing that shows in `rect`.
    pub fn sight(&self, rect: Rect) -> Bounds {
        around(rect, |p| self.world(p))
    }

    /// The pixels of the view that show in `rect`: more than it has where it's bent.
    fn view_of(&self, rect: Rect) -> Bounds {
        around(rect, |p| self.screen(p))
    }
}

/// What holds the corners of `rect` once `to` took them elsewhere.
fn around(rect: Rect, to: impl Fn(Pos2) -> Pt) -> Bounds {
    let sides = |a, b| Bounds::of(to(a), to(b));
    sides(rect.left_top(), rect.right_bottom()).union(sides(rect.right_top(), rect.left_bottom()))
}

/// Shows the canvas, and gives where things are on it. When the pointer is `taken` by the
/// puck, it does nothing here.
pub fn show(app: &mut App, ui: &mut Ui, taken: bool) -> Map {
    let rect = ui.max_rect();
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let mut map = Map::new(app, rect, ui.pixels_per_point());
    if !app.board.is_dragging() && app.board.handling().is_none() {
        app.front = Depth::of(app.board.drawing()).near;
    }
    app.eye = eye(app, &map);
    let is_covered = taken;
    let is_aiming = burning::is_on(app);
    let taken = taken || app.playing.is_some() || sizes::input(app, ui, &map);
    if !taken {
        navigate(app, ui, &resp, &mut map);
        app.eye = eye(app, &map);
    }
    draw(app, ui, &resp, &mut map, taken || is_aiming);
    if app.playing.is_some()
        && !is_covered
        && !is_aiming
        && resp.secondary_clicked()
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let at = pointer_at(&map, pos, egui::Modifiers::NONE);
        if let Some(playing) = app.playing.as_mut() {
            let picked = playing.drawing().seen_at(at.at, at.mm(TRACKS_PX));
            playing.track(picked);
        }
    }
    if let Some(playing) = app.playing.as_ref().filter(|_| !is_covered && !is_aiming) {
        let at = resp.hover_pos().map(|p| map.world(p));
        if playing.holds() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if at.is_some_and(|at| playing.is_useful_at(at)) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let from = ui.input(|i| {
            i.pointer
                .primary_pressed()
                .then(|| i.pointer.press_origin())
        });
        let from = from.flatten().filter(|_| !playing.is_paused());
        if let Some(from) = from.filter(|_| resp.contains_pointer()) {
            // Whoever's there says how near it is.
            app.pressed = Some(pointer_at(&map, from, egui::Modifiers::NONE));
        }
    }
    if resp.double_clicked() && !is_covered && !is_aiming {
        fill_screen(app, ui.ctx());
    }

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme::CANVAS);
    let still = map;
    let map = map.shaken(happening::shake(app, rect));
    let side = app.board.view();
    if side.is_drawn_on() {
        background(app, &painter, still.view_of(rect), &map);
    }
    if app.board.grid {
        let [large, small] = app.board.grid_steps(map.view.px_per_mm());
        if small < large {
            grid(&painter, rect, &map, small, (1.0, theme::GRID_DOT));
        }
        grid(&painter, rect, &map, large, (1.5, theme::EDGE));
    }
    if app.board.sectors {
        sectors(&painter, rect, &map);
    }
    let eye = eye(app, &still);
    let wall = wall(side, eye, Depth::of(app.board.drawing()).far);
    if side.is_level() {
        floor(&painter, rect, &map);
        if app.settings.ceiling > 0.0 && app.tipping.is_none() {
            ceiling(app, &painter, rect, &map);
        }
    }
    let shader = if app.lit.is_able() {
        app.board.shader
    } else {
        Shader::Line
    };
    if let Some(playing) = &mut app.playing {
        playing.look_from(side, eye, app.board.drawing());
    }
    let mut pose = 0;
    let playing = app
        .playing
        .as_ref()
        .map(|p| match shader.poses(p.is_quick()) {
            None => p.drawing().clone(),
            Some(poses) => {
                pose = (ui.input(|i| i.time) * poses) as u64;
                app.lit.held(p.drawing(), pose, || p.solids())
            }
        });
    if playing.is_none() {
        app.lit.let_go();
    }
    let hand = app.board.hand;
    let frame = if let Some(playing) = &app.playing {
        (playing.clock() * hand::PER_SECOND) as u64
    } else {
        0
    };
    let mut seen = app.eyed.see(app.board.drawing(), eye);
    if let Some(tipping) = &app.tipping {
        seen = tipping.tipped(&seen);
    }
    // What's pointed at is looked for where it's seen.
    let is_off = eye.is_some() && app.playing.is_none() && app.tipping.is_none();
    app.board.see(is_off.then(|| seen.clone()));
    let drawing = playing.as_ref().unwrap_or(&seen);
    let shows_under = shows_under(app);
    let depth = shows_depth(app).then(|| Depth::of(app.board.drawing()));
    // What's farther is darker, but for what's selected.
    let light = |o: &Object| {
        let (Some(depth), before) = (depth, app.board.drawing()) else {
            return 1.0;
        };
        if app.playing.is_none() && app.board.selection().contains(&o.id) {
            return 1.0;
        }
        before
            .get(o.id)
            .map_or(1.0, |o| depth.light(Depth::near_of(o, side)) as f32)
    };
    let tracked = app.playing.as_ref().and_then(Playing::tracked);
    let shade = |o: &Object| {
        if tracked == Some(o.id) {
            theme::ACCENT
        } else {
            dimmed(o, o.style.color, light(o))
        }
    };
    let time = ui.input(|i| i.time);
    let sleepy = app.yawn.sleepy(
        drawing,
        time,
        // Only who was there when it opened.
        playing.is_some() || app.board.can_undo(),
    );
    let dt = app.passing(ui.ctx()).into();
    if let Some(liven) = &mut app.liven {
        liven.look_from(eye);
        liven.advance(dt);
        let o = app.board.drawing().get(liven.id());
        if playing.is_some()
            || liven.is_over()
            || !o.is_some_and(|o| liven.is_of(o) && Liven::can(o, side))
        {
            app.liven = None;
        }
        // Also once more, to be as before.
        ui.ctx().request_repaint();
    }
    let returns = app.returning.filter(|(_, since)| time - since < RETURNS);
    if !sleepy.is_empty() || returns.is_some() {
        ui.ctx().request_repaint();
    }
    let sprayed = resp
        .hover_pos()
        .filter(|_| is_aiming && !is_covered && resp.is_pointer_button_down_on());
    let around = happening::around_fire(app, rect, &map, sprayed);
    let now = burning::Now {
        drawing,
        before: app.board.drawing(),
        is_plan: app.board.is_plan(),
        canvas: rect,
        map: &map,
        around,
        dt,
    };
    burning::advance(&mut app.burning, &mut app.events, &now);
    let place = (&map, rect);
    sweeping::advance(&mut app.sweeping, &mut app.events, drawing, place, dt);
    if app.burning.is_some() || app.sweeping.is_some() {
        ui.ctx().request_repaint();
    }
    let swept = app.sweeping.as_ref();
    let swept = swept.map(|s| sweeping::moved(s, drawing, place));
    let drawing = swept.as_ref().unwrap_or(drawing);
    if app.forces {
        forces::field(app, &painter, rect, &map, drawing, time);
    }
    let (wind, quake) = happening::sways(app);
    let mut moved: HashMap<ObjectId, drawing::Shape> = HashMap::new();
    let mut swaying: HashMap<ObjectId, Box<dyn Fn(Pt) -> Pt>> = HashMap::new();
    let is_breezy = !app.board.is_dragging();
    let mut has_leaves = false;
    for o in drawing.objects() {
        let liven = app.liven.as_ref().filter(|l| l.id() == o.id);
        if let Some(shape) = liven.and_then(Liven::shape) {
            moved.insert(o.id, shape);
        } else if let Some((_, since)) = sleepy.iter().find(|(id, _)| *id == o.id) {
            moved.extend(o.shape.yawning(*since).map(|shape| (o.id, shape)));
        } else if let Some(leaves) = Leaves::of(o) {
            has_leaves = true;
            let playing = app.playing.as_ref();
            let wind = wind + playing.map_or(0.0, |p| p.passed(o.id));
            let fanned = playing.map_or(0.0, |p| p.fanned(o));
            let to: Box<dyn Fn(Pt) -> Pt> = if wind != 0.0 || quake > 0.0 {
                Box::new(leaves.sway(wind, quake, time))
            } else if let Some(to) = leaves
                .stir(o.id.0, time)
                .filter(|_| is_breezy && !app.board.selection().contains(&o.id))
            {
                Box::new(to)
            } else if fanned != 0.0 {
                Box::new(|p| p)
            } else {
                continue;
            };
            let flutter = leaves.flutter(fanned, time);
            let to: Box<dyn Fn(Pt) -> Pt> = Box::new(move |p| flutter(to(p)));
            moved.insert(o.id, o.shape.flat().map(&to));
            swaying.insert(o.id, to);
        }
    }
    if has_leaves && is_breezy && playing.is_none() {
        let often = shader.poses(false).unwrap_or(BREEZES);
        let next = until_breeze(time).max(1.0 / often);
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(next));
    }
    let is_still = playing.is_none()
        && moved.is_empty()
        && app.burning.is_none()
        && app.sweeping.is_none()
        && returns.is_none();
    let held = app.board.stamped();
    let presence = |id| {
        let mut seen = app.playing.as_ref().map_or(1.0, |p| p.presence(id));
        if let Some((_, since)) = returns.filter(|(who, _)| *who == id) {
            seen = (time - since) / RETURNS;
        }
        seen * sweeping::seen(app.sweeping.as_ref(), id)
    };
    if shader == Shader::Line {
        app.lit.rest();
    } else {
        let changes = !moved.is_empty()
            || app.burning.is_some()
            || app.sweeping.is_some()
            || returns.is_some();
        if playing.is_none() && changes {
            pose = 1 + (time * shader.poses(false).unwrap_or(BREEZES)) as u64;
        }
        let partly = drawing.objects().iter().filter_map(|o| {
            let partly = lit::Partly {
                id: o.id,
                seen: presence(o.id),
                burned: app.burning.as_ref().and_then(|b| b.burned(o.id)),
            };
            (partly.seen < 1.0 || partly.burned.is_some()).then_some(partly)
        });
        // One that's cut off is an ordinary monitor again.
        let showing = drawing.objects().iter();
        let showing: Vec<_> = showing
            .filter(|o| app.links.is_shown(ui.ctx(), o))
            .map(|o| o.id)
            .collect();
        app.lit.make(&lit::Now {
            shader,
            side,
            eye,
            light: &light,
            drawing,
            before: app.board.drawing(),
            swaying: &swaying,
            moved: &moved,
            pose,
            partly: partly.collect(),
            place: &|p| {
                let at = map.pos(p) - rect.min;
                pt(at.x.into(), at.y.into())
            },
            pieces: &|id| match &app.playing {
                Some(playing) => playing.pieces(id),
                None => app.liven.as_ref().filter(|l| l.id() == id)?.pieces(),
            },
            body: &|id| app.liven.as_ref().filter(|l| l.id() == id)?.solid(),
            showing: &showing,
            riders: &app.playing.as_ref().map_or_else(Vec::new, |p| p.riders()),
        });
    }
    let bodies = app.lit.drawn();
    // The hidden lines of what's in the room show too.
    let has_hidden = app.settings.hidden_lines;
    if has_hidden || app.settings.topology {
        app.topology.tidy(drawing);
    } else {
        app.topology.rest();
    }
    let mut nets: HashMap<ObjectId, Net> = HashMap::new();
    for o in drawing.objects().iter().filter(|_| app.settings.topology) {
        // Someone who moves is made of other pieces each time, and is still in the room.
        let is_there = app.board.drawing().get(o.id).is_some_and(is_in_room)
            || (app.playing.as_ref()).is_some_and(|playing| playing.is_someone(o.id));
        let posed = match &app.playing {
            Some(_) if is_in_room(o) => None,
            Some(playing) => match bodies.get(&o.id) {
                // Held in its pose.
                Some(body) if !body.pieces.is_empty() => Some(body.pieces.clone()),
                _ => playing.pieces(o.id).or_else(|| Some(o.shape.pieces())),
            },
            None => {
                let liven = app.liven.as_ref().filter(|l| l.id() == o.id);
                liven.and_then(Liven::pieces)
            }
        };
        let net = match posed.filter(|pieces| is_there && !pieces.is_empty()) {
            Some(pieces) => Some(Net::of(&pieces)),
            None => app.topology.net(o).map(|net| match swaying.get(&o.id) {
                Some(to) => net.map(to),
                None => net,
            }),
        };
        nets.extend(net.map(|net| (o.id, net)));
    }
    let covered = app.scene.take(
        (
            app.lit.bodies().number,
            eye,
            [has_hidden, app.settings.topology],
        ),
        (drawing, side),
        app.board.selection(),
        &held,
        is_still,
    );
    let covered = covered.unwrap_or_else(|| {
        let selected = app.board.selection();
        let objects = drawing.objects().iter().map(|o| {
            if let Some(body) = bodies.get(&o.id) {
                let is_selected = selected.contains(&o.id) && playing.is_none();
                return body.seen(o, is_selected || has_hidden);
            }
            let mut seen = Seen::of(o);
            seen.shape = moved.get(&o.id).unwrap_or(seen.shape);
            seen.is_ghost |= has_hidden && is_in_room(o);
            if let Some(to) = swaying.get(&o.id) {
                seen.pieces.iter_mut().flatten().for_each(|p| *p = to(*p));
            }
            if let Some(play) = &app.playing {
                if let Some(pieces) = play.pieces(o.id) {
                    seen.pieces = pieces;
                }
                seen.is_ghost |= play.is_someone(o.id);
                if play.presence(o.id) < lit::HIDES {
                    seen.pieces.clear();
                }
            } else {
                seen.is_ghost |= selected.contains(&o.id);
                let liven = app.liven.as_ref().filter(|l| l.id() == o.id);
                if let Some(pieces) = liven.and_then(Liven::pieces) {
                    seen.pieces = pieces;
                }
            }
            let is_going = burning::seen(app.burning.as_ref(), o.id) < 1.0
                || sweeping::seen(app.sweeping.as_ref(), o.id) < lit::HIDES;
            if is_going {
                seen.pieces.clear();
            }
            seen
        });
        let mut seen: Vec<_> = objects.collect();
        solid::add_beside(&mut seen, &bodies);
        topology::add_nets(&mut seen, &nets);
        // What's about to be placed hides what's there already.
        seen.extend(held.iter().map(|(shape, _)| Seen {
            id: HELD,
            shape,
            pieces: shape.pieces(),
            is_ghost: true,
            is_painted: false,
        }));
        // It's behind everything.
        let wall = wall.iter().map(|shape| Seen {
            id: WALL,
            shape,
            pieces: Vec::new(),
            is_ghost: false,
            is_painted: false,
        });
        seen.splice(0..0, wall);
        Rc::new(scene::cover(&seen))
    });
    app.scene.covered = Rc::clone(&covered);
    if let Some(wall) = &wall {
        let shown = covered.get(&WALL).map_or(wall, |c| &c.shown);
        for line in shown.lines() {
            let line = line.iter().map(|p| map.pos(*p)).collect();
            painter.line(line, Stroke::new(1.0, theme::LINE));
        }
    }
    if shows_under {
        let kept = (&mut app.under, &mut app.pictures);
        under(&app.board, kept, &painter, &map, eye);
    }
    for i in solid::in_order(drawing.objects(), &bodies) {
        let Some(o) = i.and_then(|i| drawing.objects().get(i)) else {
            // Seen through the holes in them.
            let glasses = app.lit.glasses();
            for o in drawing.objects() {
                if let Some(glass) = glasses.get(&o.id) {
                    let parts = (&mut app.links, &mut app.pictures, &app.i18n);
                    let glass = as_hung(&app.board, app.playing.is_some(), o, *glass);
                    link::paint(parts, &painter, &map, o, glass);
                }
            }
            let shake = map.corner - still.corner;
            painter.add(lit(app.lit.bodies(), rect, &map, shake, shader));
            continue;
        };
        let hidden = covered.get(&o.id);
        if let Some(body) = bodies.get(&o.id) {
            let burned = app.burning.as_ref().and_then(|b| b.burned(o.id));
            let there = presence(o.id).clamp(0.0, 1.0) as f32;
            let seen = there * burned.map_or(1.0, |b| b.whole().part as f32);
            let own = shade(o).gamma_multiply(seen);
            // What's faint has hardly a body: its lines are as they are without.
            let dark = if tracked == Some(o.id) {
                theme::ACCENT
            } else if o.traits.faded {
                dimmed(o, body.ink, light(o))
            } else {
                theme::color(body.ink)
            };
            let shown = hidden.map_or(&body.lines, |c| &c.shown);
            let style = body.style(o.style);
            let look = Look { hand, seed: 0 };
            let line = dark.gamma_multiply(there * body.strength);
            if let Some(burned) = burned {
                burning::object(&painter, (&map, rect), (shown, style), line, look, burned);
            } else {
                object(&painter, &map, shown, style, line, look);
            }
            // What's finer shows more of it.
            let dark = dark.gamma_multiply(seen * body.strength.sqrt());
            // On white, or on what's before all of it, only what's dark shows.
            let ghostly = if has_hidden {
                dark.gamma_multiply(STRONG)
            } else if shader == Shader::Clay {
                dark
            } else {
                own
            };
            if let Some(behind) = hidden.and_then(|c| c.hidden.as_ref()) {
                object(
                    &painter,
                    &map,
                    behind,
                    scene::ghost(o.style),
                    ghostly,
                    Look::default(),
                );
            }
            if has_hidden {
                let bend = swaying.get(&o.id).map(|to| &**to);
                hidden_lines(&mut app.topology, &painter, &map, o, bend, ghostly);
            }
            if let Some(made) = nets.get(&o.id) {
                let covered = covered.get(&topology::net_of(o.id));
                net(&painter, &map, o, made, covered, dark);
            }
            if let Some(shape) = &body.beside {
                let shown = covered
                    .get(&solid::beside(o.id))
                    .map_or(shape, |c| &c.shown);
                object(
                    &painter,
                    &map,
                    shown,
                    o.style,
                    own,
                    Look::of(hand, o, frame),
                );
            }
            app.sprays.show(&painter, &map, o, hidden, (seen, light(o)));
            continue;
        }
        if let drawing::Shape::Picture { .. } = o.shape {
            let swept = sweeping::seen(app.sweeping.as_ref(), o.id) as f32;
            let seen = burning::seen(app.burning.as_ref(), o.id) * swept;
            picture(&mut app.pictures, &app.board, &painter, &map, o, seen);
            app.sprays.show(&painter, &map, o, hidden, (seen, light(o)));
        } else {
            let mut color = shade(o);
            // On a canvas that's filled, a painting takes the ink the easel is drawn with.
            let easel = app.playing.as_ref().and_then(|p| p.painting_on(o.id));
            if let Some(body) = easel.and_then(|id| bodies.get(&id))
                && shader != Shader::Line
            {
                color = theme::color(body.ink);
            }
            let mut seen = app.playing.as_ref().map_or(1.0, |p| p.presence(o.id));
            if let Some((_, since)) = returns.filter(|(id, _)| *id == o.id) {
                seen = (time - since) / RETURNS;
            }
            seen *= sweeping::seen(app.sweeping.as_ref(), o.id);
            if let drawing::Shape::Note { text, at, on, .. } = &o.shape {
                if let Some(on) = on {
                    // It's gone with what it's on.
                    seen = seen.min(presence(*on));
                    seen *= f64::from(burning::seen(app.burning.as_ref(), *on));
                }
                seen *= f64::from(burning::seen(app.burning.as_ref(), o.id));
                if o.traits.faded {
                    seen *= FADED;
                }
                if seen > 0.0 {
                    note(&painter, &map, text, *at, seen as f32);
                }
                continue;
            }
            if seen <= 0.0 {
                continue;
            }
            if seen < 1.0 {
                color = color.gamma_multiply(seen as f32);
            }
            let mut moved = moved.remove(&o.id);
            let parts = (&mut app.links, &mut app.pictures, &app.i18n);
            let hung = |glass| as_hung(&app.board, app.playing.is_some(), o, glass);
            let glass = o.shape.glass().map(hung);
            if glass.is_some_and(|glass| link::paint(parts, &painter, &map, o, glass)) {
                if let drawing::Shape::Screen { a, b, turn } = o.shape {
                    // Without the test pattern.
                    moved = Some(drawing::Shape::Rect { a, b, turn });
                } else if let Some(covered) = hidden {
                    clear(&painter, &map, o, covered);
                }
            }
            let shape = moved.as_ref().unwrap_or(&o.shape);
            let look = Look::of(hand, o, frame);
            let burned = app.burning.as_ref().and_then(|b| b.burned(o.id));
            if let Some(burned) = burned {
                let part = burned.whole().part as f32;
                if let drawing::Shape::Text { .. } = shape {
                    color = color.gamma_multiply(part);
                    object(&painter, &map, shape, o.style, color, look);
                } else {
                    let place = (&map, rect);
                    burning::object(&painter, place, (shape, o.style), color, look, burned);
                }
                app.sprays
                    .show(&painter, &map, o, hidden, (seen as f32 * part, light(o)));
                continue;
            }
            let shown = hidden.map_or(shape, |c| &c.shown);
            object(&painter, &map, shown, o.style, color, look);
            // Of a line that's cut off where something is before it.
            if let Some(heads) = hidden.and_then(|c| heads::seen(shape, &c.shown, o.style)) {
                let style = Style {
                    dash: Dash::Solid,
                    ..o.style
                };
                object(&painter, &map, &heads, style, color, look);
            }
            let ghostly = if has_hidden && is_in_room(o) {
                color.gamma_multiply(STRONG)
            } else {
                color
            };
            if let Some(behind) = hidden.and_then(|c| c.hidden.as_ref()) {
                object(
                    &painter,
                    &map,
                    behind,
                    scene::ghost(o.style),
                    ghostly,
                    Look::default(),
                );
            }
            if has_hidden {
                let bend = swaying.get(&o.id).map(|to| &**to);
                hidden_lines(&mut app.topology, &painter, &map, o, bend, ghostly);
            }
            if let Some(made) = nets.get(&o.id) {
                let covered = covered.get(&topology::net_of(o.id));
                net(&painter, &map, o, made, covered, color);
            }
            app.sprays
                .show(&painter, &map, o, hidden, (seen as f32, light(o)));
        }
    }
    if app.forces {
        forces::pulls(app, &painter, &map);
    }
    for (id, word) in app.playing.iter().flat_map(|p| p.words()) {
        let color = drawing.get(id).map_or(theme::TEXT, shade);
        said(&painter, &map, &word, color);
    }
    let tails = app.playing.as_ref().map(Playing::tails).unwrap_or_default();
    let passed = app.passing(ui.ctx()).into();
    burning::exhaust(&mut app.exhaust, &painter, (&map, rect), &tails, passed);
    if let Some(burning) = &mut app.burning {
        burning.show(&painter, rect);
    }
    if let Some(sweeping) = &mut app.sweeping {
        sweeping.show(&painter, rect);
    }
    app.sprays.tidy();
    app.pictures.tidy();
    app.links.tidy();
    let color = theme::color(app.board.style.color);
    // What's being drawn or placed is as large as it is where it goes.
    let there = still.at_depth(eye.filter(|_| !is_tipping(app)), app.near);
    let map = if playing.is_none() { there } else { map };
    if let Some(shape) = app.board.preview() {
        object(
            &painter,
            &map,
            &shape,
            app.board.style,
            color,
            Look { hand, seed: 0 },
        );
    }
    for (shape, style) in held {
        object(
            &painter,
            &map,
            &shape,
            style,
            theme::color(style.color),
            Look { hand, seed: 0 },
        );
    }
    let is_at_rest = playing.is_none() && app.sweeping.is_none() && app.tipping.is_none();
    let held = held_map(app, &still);
    if is_at_rest {
        selection(app, &painter, &map, &held);
    }
    let thin = Stroke::new(1.0, theme::ACCENT);
    for g in app.board.guides() {
        painter.line_segment([map.pos(g.from), map.pos(g.to)], thin);
    }
    let map = if playing.is_none() { there } else { still };
    let free = resp.hover_pos().filter(|_| !taken);
    if is_at_rest {
        sizes::show(app, &painter, &still, free);
    }
    if is_aiming && !is_covered {
        if let Some(at) = resp.hover_pos() {
            let wide = map.length(app.board.style.width).max(THINNEST);
            burning::extinguisher(&painter, at, &map, wide);
        }
        return map;
    }
    if taken {
        // The open ring takes the pointer, but beside it the pen still shows its size.
        let beside = resp
            .hover_pos()
            .filter(|p| app.puck.is_beside(*p, app.window));
        if let Some(at) = beside.filter(|_| app.board.tool() == Tool::Pen) {
            pen_ring(app, &painter, &map, at);
        }
        return map;
    }
    let Some(pointer) = resp.hover_pos().or_else(|| {
        app.board
            .is_dragging()
            .then(|| ui.ctx().pointer_latest_pos())
            .flatten()
    }) else {
        return map;
    };
    size_label(app, &painter, pointer);
    let cursor = match app.board.tool() {
        _ if app.panning => CursorIcon::Grabbing,
        // In a ring of the color it would take.
        _ if app.board.is_picking() => {
            let there = self::pointer(app, ui.ctx()).and_then(|p| app.board.color_at(p));
            let line = there.map_or(Stroke::new(1.0, theme::TEXT2), |color| {
                Stroke::new(PICK_LINE, theme::color(color))
            });
            painter.circle_stroke(pointer, PICK_RING, line);
            CursorIcon::Crosshair
        }
        _ if app.board.handling().is_some() => CursorIcon::Grab,
        tool if matches!(tool, Tool::Eraser | Tool::EraseAll) || app.board.is_erasing() => {
            let radius = (ERASER_PX / map.ppp) as f32;
            painter.circle_stroke(pointer, radius, Stroke::new(1.0, theme::TEXT2));
            CursorIcon::None
        }
        _ if app.board.is_spraying() => {
            let around = map.length(app.board.spread(map.view.px_per_mm()));
            let color = theme::color(app.board.style.color);
            painter.circle_stroke(pointer, around, Stroke::new(1.0, color));
            CursorIcon::None
        }
        // Over a size it was set already.
        Tool::Select => return map,
        Tool::Pen => {
            pen_ring(app, &painter, &map, pointer);
            CursorIcon::Crosshair
        }
        _ => CursorIcon::Crosshair,
    };
    ui.ctx().set_cursor_icon(cursor);
    map
}

fn is_tipping(app: &App) -> bool {
    app.tipping.is_some()
}

/// Whether what's farther is darker now: where there's a depth that isn't seen otherwise.
fn shows_depth(app: &App) -> bool {
    let is_flat = match app.board.view() {
        Side::Above => return false,
        Side::Isometric => true,
        _ => app.settings.perspective == Perspective::Off,
    };
    app.settings.depth && is_flat
}

/// The eye it's seen from now, before or over the middle of the window.
fn eye(app: &App, map: &Map) -> Option<Eye> {
    let middle = map.world(app.window.center());
    let off = if app.settings.remote_eye {
        app.remote.eye
    } else {
        Held::default()
    };
    let eye = match (app.board.view(), app.settings.perspective) {
        (Side::Isometric, _) => return None,
        (Side::Above, _) => app.settings.plan_perspective.then(|| Eye::over(middle))?,
        (_, Perspective::Off) => return None,
        (_, Perspective::Receding) => Eye::receding(middle.x, off, app.front),
        _ => Eye::flat(middle.x, off),
    };
    // On the way to another side it goes far away and comes back.
    Some(match &app.tipping {
        Some(tipping) => eye.farther(tipping.between()),
        None => eye,
    })
}

/// Follows what's pointed at: how near it is, for a press or a drag there to be where it's
/// seen. What's held stays as near as it was.
fn follow_depth(app: &mut App, map: &Map, pos: Pos2) {
    if app.board.is_dragging() || app.board.handling().is_some() {
        return;
    }
    let Some(eye) = eye(app, map) else {
        app.near = 0.0;
        return;
    };
    app.eye = Some(eye);
    app.near = eye.plane.map_or(0.0, |plane| {
        let side = app.board.view();
        let on_wall = match side {
            Side::Front | Side::Back => 0.0,
            _ => plane,
        };
        if app.board.tool().is_drawing() {
            return on_wall;
        }
        // The corners of what's selected are beside it.
        let held = held_map(app, map);
        let slack = held.view.to_mm(f64::from(HANDLE) * map.ppp);
        let at = held.world(pos);
        let is_held = app.board.selection_frame();
        if is_held.is_some_and(|b| b.meets(&Bounds::of(at, at), slack)) {
            return held_near(app).unwrap_or(on_wall);
        }
        let at = map.world(pos);
        let slack = map.view.to_mm(f64::from(HANDLE) * map.ppp);
        if side == Side::Above && app.board.drawing().hit(at, slack).is_some() {
            return plane;
        }
        let seen = app.eyed.see(app.board.drawing(), Some(eye));
        let hit = seen
            .hit(at, slack)
            .and_then(|id| app.board.drawing().get(id));
        hit.map_or(on_wall, |o| match o.shape.model() {
            Some(m) if side == Side::Above => m.nearest(),
            _ => Depth::near_of(o, side),
        })
    });
}

/// How near what's selected is: its nearest thing. From above that's where it stands.
fn held_near(app: &App) -> Option<f64> {
    if app.board.is_plan() {
        return Some(0.0);
    }
    let held = app.board.selection().iter();
    let held = held.filter_map(|id| app.board.drawing().get(*id));
    held.map(|o| Depth::near_of(o, app.board.view()))
        .reduce(f64::max)
}

/// As it is for what's selected.
fn held_map(app: &App, map: &Map) -> Map {
    held_near(app).map_or(*map, |near| map.at_depth(app.eye, near))
}

/// As it is for an object.
pub fn map_of(app: &App, map: &Map, o: &Object) -> Map {
    if app.board.is_plan() {
        return *map;
    }
    map.at_depth(app.eye, Depth::near_of(o, app.board.view()))
}

/// The drawing as it's seen on the canvas now, for an export.
pub fn seen(app: &mut App, ctx: &egui::Context) -> Drawing {
    let map = Map::new(app, app.window, ctx.pixels_per_point());
    let eye = eye(app, &map);
    app.eyed.see(app.board.drawing(), eye)
}

/// All bodies, lit, on the canvas.
fn lit(
    bodies: Arc<graphics::Bodies>,
    rect: Rect,
    map: &Map,
    shake: egui::Vec2,
    shader: Shader,
) -> Shape {
    let size = [rect.width(), rect.height()].map(|v| f64::from(v) * map.ppp);
    let shake = [shake.x, shake.y].map(|v| f64::from(v) * map.ppp);
    let shifted = pt(shake[0], size[1] + shake[1]);
    let (there, back) = lit::sight(|p| map.view.to_screen(p), map.warp.as_ref(), shifted);
    let sight = graphics::Sight {
        there,
        back,
        size: size.map(|v| (v.round() as u32).max(1)),
        is_clay: shader == Shader::Clay,
    };
    // Clay is soft, so it can be worked out a little coarser where there's a lot of it.
    let most = if sight.is_clay { CLAY_MOST } else { CELL_MOST };
    let part = (most / (size[0] * size[1])).sqrt().min(1.0);
    graphics::Paint {
        bodies,
        sight,
        part,
    }
    .on(rect)
}

/// Ctrl and the wheel, or a pinch, zoom at the pointer; the wheel alone only turns what's held.
fn navigate(app: &mut App, ui: &Ui, resp: &egui::Response, map: &mut Map) {
    if app.board.holds_object() {
        turn(app, ui, map);
    } else if let Some(p) = resp.hover_pos() {
        let factor = f64::from(ui.input(|i| i.zoom_delta()));
        if factor != 1.0 {
            app.view.zoom_at(map.screen(p), factor);
        }
    }
    map.view = app.view;
}

fn pointer_at(map: &Map, at: Pos2, modifiers: egui::Modifiers) -> Pointer {
    Pointer {
        at: map.world(at),
        px_per_mm: map.view.px_per_mm(),
        constrain: modifiers.shift,
        add: modifiers.command,
    }
}

/// Where the pointer is on the canvas, with no keys held.
pub fn pointer(app: &App, ctx: &egui::Context) -> Option<Pointer> {
    let map = Map::new(app, app.window, ctx.pixels_per_point());
    // In Play, what's there says how near it is.
    let eye = app.eye.filter(|_| app.playing.is_none());
    let map = map.at_depth(eye, app.near);
    Some(pointer_at(&map, app.pointer?, egui::Modifiers::NONE))
}

/// The pixel of the view at a place in the window.
pub fn pixel(app: &App, ctx: &egui::Context, at: Pos2) -> Pt {
    Map::new(app, app.window, ctx.pixels_per_point()).screen(at)
}

/// Between the drawing and the window, as it is now.
pub fn map(app: &App, ctx: &egui::Context) -> Map {
    Map::new(app, app.window, ctx.pixels_per_point())
}

/// Where a part of the drawing is in the window.
pub fn on_window(app: &App, ctx: &egui::Context, b: Bounds) -> Rect {
    Map::new(app, app.window, ctx.pixels_per_point()).rect(b)
}

/// What's flat, where it isn't as it's drawn: from the sides. What plays is
/// already as it's seen.
fn on_wall(app: &App, o: &Object) -> Option<drawing::Shape> {
    let shape = o.shape.on_wall(app.board.view());
    shape.filter(|_| app.playing.is_none())
}

/// Where an object is in the window.
pub fn of_object(app: &App, ctx: &egui::Context, o: &Object) -> Rect {
    let map = Map::new(app, app.window, ctx.pixels_per_point());
    let on_wall = on_wall(app, o);
    map_of(app, &map, o).rect(on_wall.as_ref().unwrap_or(&o.shape).bounds())
}

/// Where the middle of what a screen shows is in the window: a monitor's glass is only a part
/// of it, which goes up and down.
pub fn screen_middle(app: &App, ctx: &egui::Context, o: &Object) -> egui::Pos2 {
    screen_place(app, ctx, o).center()
}

/// The glass of a screen as Seraphim knows it: what falls while it plays has its picture fall
/// with it, and isn't a portrait one from then on.
fn as_hung(board: &Board, is_playing: bool, o: &Object, glass: Glass) -> Glass {
    let hung = board.drawing().get(o.id).filter(|_| is_playing);
    Glass {
        quarter: hung.map_or(glass.quarter, |o| {
            // What plays is as it's seen from here.
            let seen = o.shape.on_wall(board.view());
            monitors::quarter(seen.as_ref().unwrap_or(&o.shape))
        }),
        ..glass
    }
}

/// Where what a screen shows is in the window, or all of it where that isn't seen.
pub fn screen_place(app: &App, ctx: &egui::Context, o: &Object) -> Rect {
    let on_wall = on_wall(app, o);
    let Some(glass) = on_wall.as_ref().unwrap_or(&o.shape).glass() else {
        return of_object(app, ctx, o);
    };
    let map = Map::new(app, app.window, ctx.pixels_per_point());
    let map = map_of(app, &map, o);
    let (across, down) = (glass.across * glass.size.x, glass.down * glass.size.y);
    let far = [Pt::default(), across, across + down, down];
    Rect::from_points(&far.map(|p| map.pos(glass.corner + p)))
}

/// All of the drawing that shows in the window.
pub fn sight(app: &App, ctx: &egui::Context) -> Bounds {
    Map::new(app, app.window, ctx.pixels_per_point()).sight(app.window)
}

/// The wheel turns what's held, a step a notch: up is counterclockwise.
fn turn(app: &mut App, ui: &Ui, map: &Map) {
    let steps: f32 = ui.input(|i| {
        let notches = i.events.iter().map(|e| match e {
            Event::MouseWheel { unit, delta, .. } => match unit {
                egui::MouseWheelUnit::Point => delta.y / TURN_SCROLL,
                _ => delta.y,
            },
            _ => 0.0,
        });
        notches.sum()
    });
    if let (Some(at), true) = (app.pointer, steps != 0.0) {
        let at = pointer_at(map, at, ui.input(|i| i.modifiers));
        app.board.turn_held(-TURN * f64::from(steps), at);
    }
}

/// Puts a picture that was read in the drawing, in the middle of `at`: at the size it says
/// it has, or half the window's.
pub fn place(app: &mut App, ctx: &egui::Context, read: Read, at: Option<Pos2>) {
    if read.form.is_none() {
        app.look_at_wall(ctx);
    }
    let ppp = ctx.pixels_per_point();
    let map = Map::new(app, app.window, ppp);
    let at = at.unwrap_or(app.window.center());
    let window = map.sight(app.window);
    if let Some(form) = read.form {
        // At its own size, on the floor.
        let at = map.world(at);
        let foot = if app.board.view().is_level() {
            pt(at.x, 0.0)
        } else {
            at
        };
        app.board.add_form(read.data, form, foot);
        return;
    }
    let fits = |size: Pt, part: f64| {
        let (w, h) = (window.width() * part, window.height() * part);
        (w / size.x.max(1e-9)).min(h / size.y.max(1e-9))
    };
    let [w, h] = read.about.size;
    let size = match read.about.real {
        Some([w, h]) if fits(pt(w, h), 1.0) >= 1.0 => pt(w, h),
        _ => pt(w, h) * fits(pt(w, h), PLACED),
    };
    // All of it in sight.
    let half = size * 0.5;
    let middle = map.world(at);
    let within = |v: f64, from: f64, to: f64| v.min(to).max(from);
    let middle = pt(
        within(middle.x, window.min.x + half.x, window.max.x - half.x),
        within(middle.y, window.min.y + half.y, window.max.y - half.y),
    );
    let at = Bounds::of(middle - half, middle + half);
    let id = app.board.add_picture(read.data, at, read.about.inverted);
    if let Some(video) = read.video {
        app.board.add_video(id, &video);
    }
}

/// Lays a page of a plan behind the drawing, in the middle of the window: at its real size, or
/// all in sight if that's to be measured first.
pub fn place_plan(app: &mut App, page: pictures::Page, size: Option<Pt>, ppp: f32) {
    let map = Map::new(app, app.window, ppp);
    let window = map.sight(app.window);
    let fits = (window.width() / page.paper.x).min(window.height() / page.paper.y);
    let half = size.unwrap_or(page.paper * (fits * PLAN_PLACED)) * 0.5;
    let middle = window.center();
    let at = Bounds::of(middle - half, middle + half);
    let is_known = size.is_some();
    app.board.add_plan(page.svg, at, page.inverted, is_known);
}

/// How long someone takes to be back after playing, seconds.
const RETURNS: f64 = 0.5;

/// The people yawn when Ophanim is opened with them on the canvas, one after the other.
#[derive(Debug, Default)]
pub struct Yawn {
    since: Option<f64>,
    is_over: bool,
}

impl Yawn {
    /// How long a drawing may take to open, seconds.
    const WAITS: f64 = 5.0;
    /// Between one and the next.
    const CATCHES: f64 = 0.6;

    /// Who yawns now, and since how many seconds.
    fn sleepy(&mut self, drawing: &Drawing, time: f64, is_busy: bool) -> Vec<(ObjectId, f64)> {
        if self.is_over {
            return Vec::new();
        }
        let is_person = |o: &&std::sync::Arc<Object>| o.shape.yawning(0.0).is_some();
        let mut people: Vec<_> = drawing.objects().iter().filter(is_person).collect();
        if people.is_empty() || is_busy {
            self.is_over = is_busy || time > Self::WAITS || self.since.is_some();
            return Vec::new();
        }
        people.sort_by(|a, b| a.shape.frame().min.x.total_cmp(&b.shape.frame().min.x));
        // The window is there first.
        let since = time - *self.since.get_or_insert(time + 0.4);
        let last = Self::CATCHES * (people.len() - 1) as f64;
        self.is_over = since > last + ophanim_core::symbol::YAWN;
        let turns = people.iter().enumerate();
        turns
            .map(|(i, o)| (o.id, since - Self::CATCHES * i as f64))
            .collect()
    }
}

/// An object's color, dimmed if it's faded: on black that looks the same as seeing through
/// it, and lines that cross themselves stay even.
fn dimmed(o: &Object, color: Rgb, light: f32) -> egui::Color32 {
    let color = theme::color(color);
    let color = if light < 1.0 {
        egui::Color32::BLACK.lerp_to_gamma(color, light)
    } else {
        color
    };
    if o.traits.faded {
        egui::Color32::BLACK.lerp_to_gamma(color, FADED as f32)
    } else {
        color
    }
}

/// Whether it's a thing in the room, and not drawn by hand.
fn is_in_room(o: &Object) -> bool {
    o.shape.model().is_some()
}

/// The lines of a thing that it hides itself, bent as its leaves are.
fn hidden_lines(
    known: &mut Topology,
    painter: &egui::Painter,
    map: &Map,
    o: &Object,
    bend: Option<&dyn Fn(Pt) -> Pt>,
    color: egui::Color32,
) {
    let Some(hidden) = known.hidden(o) else {
        return;
    };
    let hidden = match bend {
        Some(to) => hidden.map(to),
        None => hidden,
    };
    let style = scene::ghost(o.style);
    object(painter, map, &hidden, style, color, Look::default());
}

/// The edges and corners a thing is made of, where nothing is before them.
fn net(
    painter: &egui::Painter,
    map: &Map,
    o: &Object,
    net: &Net,
    covered: Option<&Covered>,
    color: egui::Color32,
) {
    let edges = covered.map_or(&net.edges, |c| &c.shown);
    // Where there are many it's not to become one spot of color.
    let dense = (map.length(net.grain()) / LOOSE).clamp(FAINTEST, 1.0);
    let strong = color.gamma_multiply(STRONG * dense);
    let style = topology::edge(o.style);
    object(painter, map, edges, style, strong, Look::default());
    let least = f64::from(SMALLEST_CORNER / map.length(1.0));
    let radius = map.length(net.dot(o.style.width, least));
    // One mesh: there can be thousands.
    let mut mesh = egui::Mesh::default();
    for p in &net.corners {
        if !covered.is_some_and(|c| c.hides(*p)) {
            add_dot(&mut mesh, map.pos(*p), radius, color);
        }
    }
    painter.add(mesh);
}

/// Takes what's in front of a monitor out of what it shows.
fn clear(painter: &egui::Painter, map: &Map, o: &Object, covered: &Covered) {
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(map.rect(o.shape.bounds())));
    for piece in covered.pieces() {
        let points = piece.iter().map(|p| map.pos(*p)).collect();
        // The line closes the seams between pieces, whose edges are smoothed.
        let seam = Stroke::new(1.0, theme::CANVAS);
        painter.add(Shape::convex_polygon(points, theme::CANVAS, seam));
    }
}

/// How many pictures of a breeze there are in a second: it's slow, and nothing else moves.
const BREEZES: f64 = 24.0;
/// The most pixels that are lit, so that a usual graphics card keeps up; what's more is shown
/// larger than it was worked out.
const CELL_MOST: f64 = 9e6;
const CLAY_MOST: f64 = 5e6;
/// What's about to be placed isn't in the drawing yet. No object has this number.
const HELD: ObjectId = ObjectId(u64::MAX - 1);
/// Nor is where the wall meets the floor.
const WALL: ObjectId = ObjectId(u64::MAX - 2);

/// Whether the previous version is shown under this one.
pub fn shows_under(app: &App) -> bool {
    app.onionskin == Some(true) && app.playing.is_none() && app.board.shown().1 > 1
}

/// What's kept of the version that's under the one shown.
#[derive(Debug, Default)]
pub struct Under {
    eyed: Eyed,
    scene: Scene,
}

/// How light the lines of the version under the one shown are.
const UNDER: f32 = 0.4;

/// Draws the previous version under the one shown, darker, to compare them.
fn under(
    board: &Board,
    (kept, pictures): (&mut Under, &mut Pictures),
    painter: &egui::Painter,
    map: &Map,
    eye: Option<Eye>,
) {
    let Some((_, previous)) = board.previous() else {
        return;
    };
    let drawing = kept.eyed.see(previous, eye);
    let of = (&drawing, board.view());
    let covered = kept.scene.take((0, eye, [false; 2]), of, &[], &[], true);
    let covered = covered.unwrap_or_else(|| {
        let seen: Vec<_> = drawing.objects().iter().map(|o| Seen::of(o)).collect();
        Rc::new(scene::cover(&seen))
    });
    kept.scene.covered = Rc::clone(&covered);
    for o in drawing.objects() {
        if let drawing::Shape::Note { .. } = o.shape {
            continue;
        }
        if let drawing::Shape::Picture { .. } = o.shape {
            picture(pictures, board, painter, map, o, UNDER);
            continue;
        }
        let shown = covered.get(&o.id).map_or(&o.shape, |c| &c.shown);
        let color = dimmed(o, o.style.color, UNDER);
        let look = Look::of(board.hand, o, 0);
        object(painter, map, shown, o.style, color, look);
    }
}

/// What's hidden by what, kept while nothing changes.
#[derive(Debug, Default)]
pub struct Scene {
    /// Of this drawing, seen from there, with these selected and this held.
    of: Option<(Drawing, Side, Vec<ObjectId>, Vec<drawing::Shape>)>,
    covered: Rc<HashMap<ObjectId, Covered>>,
    /// With these bodies, seen from there, and whether all that's hidden and how it's
    /// made shows.
    from: (u64, Option<Eye>, [bool; 2]),
}

impl Scene {
    /// What's kept, if it's still that. Nothing is kept while things move.
    fn take(
        &mut self,
        from: (u64, Option<Eye>, [bool; 2]),
        (drawing, side): (&Drawing, Side),
        selected: &[ObjectId],
        held: &[(drawing::Shape, Style)],
        is_still: bool,
    ) -> Option<Rc<HashMap<ObjectId, Covered>>> {
        if !is_still || self.from != from {
            self.of = None;
        }
        self.from = from;
        if !is_still {
            return None;
        }
        let is_same = self.of.as_ref().is_some_and(|(of, was_side, was, shapes)| {
            *was_side == side
                && was == selected
                && shapes.iter().eq(held.iter().map(|(shape, _)| shape))
                && of == drawing
        });
        if is_same {
            return Some(Rc::clone(&self.covered));
        }
        let shapes = held.iter().map(|(shape, _)| shape.clone()).collect();
        self.of = Some((drawing.clone(), side, selected.to_vec(), shapes));
        None
    }
}

/// The dots of the paint on objects, kept while those stay as they are.
#[derive(Debug, Default)]
pub struct Sprays {
    made: HashMap<ObjectId, Sprayed>,
}

#[derive(Debug)]
struct Sprayed {
    /// Holding on to it, no other can be in its place in memory.
    of: Arc<Object>,
    dots: Vec<Dot>,
    is_shown: bool,
}

impl Sprays {
    /// Paints what was sprayed on an object, which is there by the part `seen`.
    fn show(
        &mut self,
        painter: &egui::Painter,
        map: &Map,
        o: &Arc<Object>,
        covered: Option<&Covered>,
        (seen, light): (f32, f32),
    ) {
        let Some(paint) = &o.paint else {
            return;
        };
        let clip = painter.clip_rect();
        if !clip.intersects(map.rect(o.shape.bounds())) {
            return;
        }
        let make = || Sprayed {
            of: Arc::clone(o),
            dots: paint.dots(&o.shape),
            is_shown: true,
        };
        let sprayed = self.made.entry(o.id).or_insert_with(make);
        if !Arc::ptr_eq(&sprayed.of, o) {
            *sprayed = make();
        }
        sprayed.is_shown = true;
        // One mesh: there are thousands.
        let mut mesh = egui::Mesh::default();
        let mut last = None;
        for dot in &sprayed.dots {
            let at = map.pos(dot.at);
            if !clip.contains(at) || covered.is_some_and(|c| c.hides(dot.at)) {
                continue;
            }
            let color = match last {
                Some((of, color)) if of == dot.color => color,
                _ => dimmed(o, dot.color, light).gamma_multiply(seen),
            };
            last = Some((dot.color, color));
            add_dot(&mut mesh, at, map.length(dot.radius).max(FINEST), color);
        }
        painter.add(mesh);
    }

    /// Forgets those that weren't shown since the last time.
    fn tidy(&mut self) {
        self.made
            .retain(|_, s| std::mem::replace(&mut s.is_shown, false));
    }
}

/// A round dot, or a square where nobody can tell.
fn add_dot(mesh: &mut egui::Mesh, at: Pos2, radius: f32, color: egui::Color32) {
    if radius < ROUND {
        let square = Rect::from_center_size(at, egui::Vec2::splat(radius * 2.0));
        mesh.add_colored_rect(square, color);
        return;
    }
    let sides = if radius < ROUND * 4.0 { 8 } else { 20 };
    let first = mesh.vertices.len() as u32;
    for i in 0..sides {
        let turn = i as f32 / sides as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(at + egui::Vec2::angled(turn) * radius, color);
    }
    for i in 2..sides {
        mesh.add_triangle(first, first + i - 1, first + i);
    }
}

/// The smallest dot of paint, and the smallest that's round, points.
const FINEST: f32 = 0.5;
const ROUND: f32 = 1.5;
/// The smallest dot at a corner of what something is made of, points.
const SMALLEST_CORNER: f32 = 1.8;
/// Edges are fainter if they're shorter than this, points, and how faint they get, of 1.
const LOOSE: f32 = 8.0;
const FAINTEST: f32 = 0.35;

/// A picture, or its outline until it can be shown.
fn picture(
    pictures: &mut Pictures,
    board: &Board,
    painter: &egui::Painter,
    map: &Map,
    o: &Object,
    seen: f32,
) {
    let drawing::Shape::Picture {
        picture,
        mirrored,
        inverted,
        ..
    } = o.shape
    else {
        return;
    };
    if !painter.clip_rect().intersects(map.rect(o.shape.bounds())) {
        return;
    }
    let frame = o.shape.frame();
    let at = |u: f64, v: f64| {
        let p = frame.min + pt(frame.width() * u, frame.height() * v);
        map.view.to_screen(p.turned(o.shape.turn(), frame.center()))
    };
    let px = frame.width().max(frame.height()) * map.view.px_per_mm();
    let moving = !o.traits.paused;
    let video = board.pictures().video(picture);
    let frame_now =
        video.and_then(|path| pictures.video(painter.ctx(), (picture, inverted), path, px, moving));
    let texture = frame_now.or_else(|| {
        let data = board.pictures().get(picture)?;
        pictures.texture(painter.ctx(), (picture, inverted), data, px, moving)
    });
    let Some(texture) = texture else {
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let corners = corners.map(|(u, v)| map.bend(at(u, v)));
        let thin = Stroke::new(1.0, theme::LINE);
        painter.add(Shape::closed_line(corners.to_vec(), thin));
        return;
    };
    let light = if o.traits.faded { FADED as f32 } else { 1.0 };
    let tint = egui::Color32::WHITE.gamma_multiply(light * seen);
    let uv = |u: f64, v: f64| (if mirrored { 1.0 - u } else { u }, v);
    let px = pt(frame.width(), frame.height()) * map.view.px_per_mm();
    let window = map.sight(painter.clip_rect());
    let sharp = drawing_part(o, window, mirrored)
        .filter(|_| video.is_none())
        .and_then(|sight| {
            let data = board.pictures().get(picture)?;
            let key = (picture, inverted);
            pictures.part(painter.ctx(), o.id, key, data, (sight, px))
        });
    let mut mesh = egui::Mesh::with_texture(texture.id());
    // Beside one another: what's half clear would show twice.
    let (piece, around) = match &sharp {
        Some((_, piece)) => (
            Some(flipped(*piece, mirrored)),
            around_piece(*piece, mirrored),
        ),
        None => (None, vec![WHOLE]),
    };
    let on =
        |b: Bounds| move |u: f64, v: f64| at(b.min.x + b.width() * u, b.min.y + b.height() * v);
    for b in around {
        let uv = |u: f64, v: f64| uv(b.min.x + b.width() * u, b.min.y + b.height() * v);
        paste(&mut mesh, map, on(b), uv, tint);
    }
    painter.add(mesh);
    if let (Some((texture, _)), Some(b)) = (&sharp, piece) {
        let mut mesh = egui::Mesh::with_texture(texture.id());
        paste(&mut mesh, map, on(b), uv, tint);
        painter.add(mesh);
    }
    if video.is_some() && !moving {
        // A tap plays it.
        let middle = map.bend(at(0.5, 0.5));
        let room = map.rect(o.shape.bounds()).size().min_elem();
        let size = (room / 3.0).min(theme::PLAY_SIGN);
        let around = Rect::from_center_size(middle, egui::Vec2::splat(size));
        painter.circle_filled(middle, size * 0.75, theme::CANVAS.gamma_multiply(0.6));
        Icon::Play.paint(painter, around, theme::TEXT);
    }
}

/// All of a picture, in parts of it.
const WHOLE: Bounds = Bounds {
    min: pt(0.0, 0.0),
    max: pt(1.0, 1.0),
};

/// The part of an object's picture that shows in `window`.
fn drawing_part(o: &Object, window: Bounds, mirrored: bool) -> Option<Bounds> {
    part::sight(o.shape.frame(), o.shape.turn(), mirrored, window)
}

/// Where a part of a picture is on an object that shows it `mirrored`, or the other way.
fn flipped(part: Bounds, mirrored: bool) -> Bounds {
    if !mirrored {
        return part;
    }
    Bounds {
        min: pt(1.0 - part.max.x, part.min.y),
        max: pt(1.0 - part.min.x, part.max.y),
    }
}

/// What's left of a picture's object around a part of it.
fn around_piece(piece: Bounds, mirrored: bool) -> Vec<Bounds> {
    let Bounds { min, max } = flipped(piece, mirrored);
    let sides = [
        Bounds::of(pt(0.0, 0.0), pt(1.0, min.y)),
        Bounds::of(pt(0.0, max.y), pt(1.0, 1.0)),
        Bounds::of(pt(0.0, min.y), pt(min.x, max.y)),
        Bounds::of(pt(max.x, min.y), pt(1.0, max.y)),
    ];
    let sides = sides.into_iter();
    sides
        .filter(|b| b.width() > 0.0 && b.height() > 0.0)
        .collect()
}

/// Adds a picture to `mesh`: `at` gives the view's pixel for each part across and down, `uv`
/// the picture's part there.
fn paste(
    mesh: &mut egui::Mesh,
    map: &Map,
    at: impl Fn(f64, f64) -> Pt,
    uv: impl Fn(f64, f64) -> (f64, f64),
    tint: egui::Color32,
) {
    // Two triangles can't show what's bent.
    let is_bent = map.warp.is_some_and(|w| !w.is_straight());
    let long = at(0.0, 0.0).dist(at(1.0, 1.0));
    let n = if is_bent {
        ((long / BENT_PX).ceil() as usize).clamp(1, BENT)
    } else {
        1
    };
    let first = mesh.vertices.len() as u32;
    for row in 0..=n {
        for column in 0..=n {
            let (u, v) = (column as f64 / n as f64, row as f64 / n as f64);
            let (tu, tv) = uv(u, v);
            mesh.vertices.push(egui::epaint::Vertex {
                pos: map.bend(at(u, v)),
                uv: egui::pos2(tu as f32, tv as f32),
                color: tint,
            });
        }
    }
    let wide = n as u32 + 1;
    for i in (0..n as u32).flat_map(|row| (0..n as u32).map(move |c| first + row * wide + c)) {
        mesh.add_triangle(i, i + 1, i + wide);
        mesh.add_triangle(i + 1, i + wide, i + wide + 1);
    }
}

/// Paints on a screen of the drawing. Places are in millimetres from its left top corner, and
/// nothing shows outside the part that's given.
pub struct Brush<'a> {
    painter: &'a egui::Painter,
    map: &'a Map,
    glass: Glass,
    light: f32,
    /// The pieces it's bent in, each way.
    pieces: usize,
}

impl<'a> Brush<'a> {
    pub fn new(painter: &'a egui::Painter, map: &'a Map, o: &Object, glass: Glass) -> Self {
        let long = glass.size.len() * map.view.px_per_mm();
        let is_bent = map.warp.is_some_and(|w| !w.is_straight());
        Self {
            painter,
            map,
            glass,
            light: if o.traits.faded { FADED as f32 } else { 1.0 },
            pieces: if is_bent {
                ((long / BENT_PX).ceil() as usize).clamp(1, BENT)
            } else {
                1
            },
        }
    }

    fn pos(&self, p: Pt) -> Pos2 {
        let Glass {
            corner,
            across,
            down,
            ..
        } = self.glass;
        self.map.pos(corner + across * p.x + down * p.y)
    }

    /// The longest side of a place, pixels.
    pub fn px(&self, quad: [Pt; 4]) -> f64 {
        let side = quad[0].dist(quad[1]).max(quad[0].dist(quad[3]));
        side * self.map.view.px_per_mm()
    }

    /// Adds what's within `part` of a texture's part `uv`, laid on `quad`.
    fn lay(
        &self,
        mesh: &mut egui::Mesh,
        quad: [Pt; 4],
        part: Bounds,
        uv: Rect,
        tint: egui::Color32,
    ) {
        let n = self.pieces;
        let step = pt(part.width() / n as f64, part.height() / n as f64);
        for (x, y) in (0..n).flat_map(|y| (0..n).map(move |x| (x, y))) {
            let min = part.min + pt(step.x * x as f64, step.y * y as f64);
            let shape = show::cut(quad, Bounds::of(min, min + step));
            let first = mesh.vertices.len() as u32;
            for (p, u) in &shape {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: self.pos(*p),
                    uv: uv.lerp_inside(egui::vec2(u.x as f32, u.y as f32)),
                    color: tint,
                });
            }
            for i in 2..shape.len() as u32 {
                mesh.add_triangle(first, first + i - 1, first + i);
            }
        }
    }

    pub fn fill(&self, quad: [Pt; 4], part: Bounds, color: egui::Color32) {
        let mut mesh = egui::Mesh::default();
        let white = Rect::from_min_max(egui::epaint::WHITE_UV, egui::epaint::WHITE_UV);
        self.lay(&mut mesh, quad, part, white, self.dim(color));
        self.painter.add(mesh);
    }

    pub fn picture(&self, texture: egui::TextureId, quad: [Pt; 4], part: Bounds) {
        self.textured(texture, quad, part, egui::Color32::WHITE);
    }

    pub fn icon(&self, icon: Icon, quad: [Pt; 4], part: Bounds, color: egui::Color32) {
        let side = (self.px(quad).ceil() as u32)
            .next_power_of_two()
            .clamp(16, 256);
        if let Some(texture) = icon.texture(self.painter.ctx(), [side, side]) {
            self.textured(texture.id(), quad, part, color);
        }
    }

    fn textured(&self, id: egui::TextureId, quad: [Pt; 4], part: Bounds, tint: egui::Color32) {
        let mut mesh = egui::Mesh::with_texture(id);
        let whole = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
        self.lay(&mut mesh, quad, part, whole, self.dim(tint));
        self.painter.add(mesh);
    }

    fn dim(&self, color: egui::Color32) -> egui::Color32 {
        if self.light < 1.0 {
            color.gamma_multiply(self.light)
        } else {
            color
        }
    }

    /// Writes in the middle of `quad`, letter by letter, as each may be cut off or bent.
    pub fn text(&self, words: &str, quad: [Pt; 4], part: Bounds, set: Set, color: egui::Color32) {
        let [from, right, _, down] = quad;
        let (wide, high) = (from.dist(right), from.dist(down));
        let px = high * self.map.view.px_per_mm() / self.map.ppp;
        // Too small to read, and to lay out.
        if px < 1.0 || wide <= 0.0 {
            return;
        }
        let font = (px as f32).log2().ceil().exp2().clamp(8.0, LARGEST_FONT);
        let font = theme::written(font);
        let lay_out = |words: &str| {
            let words = words.to_owned();
            self.painter.layout_no_wrap(words, font.clone(), color)
        };
        let galley = lay_out(words);
        let (around, k) = match set {
            Set::Line => {
                let size = galley.size();
                let k = (high / f64::from(size.y)).min(wide * 0.96 / f64::from(size.x.max(1.0)));
                (Rect::from_min_size(Pos2::ZERO, size), k)
            }
            Set::Capitals => {
                let capital = lay_out("0").mesh_bounds.height();
                (galley.mesh_bounds, high / f64::from(capital.max(1.0)))
            }
        };
        let (across, along) = ((right - from) * (1.0 / wide), (down - from) * (1.0 / high));
        let middle = quad[0].lerp(quad[2], 0.5);
        let at = |p: Pos2| {
            let p = (p - around.center()) * k as f32;
            middle + across * f64::from(p.x) + along * f64::from(p.y)
        };
        let [w, h] = self.painter.ctx().fonts(|f| f.font_image_size());
        let mut mesh = egui::Mesh::default();
        for row in &galley.rows {
            // Four corners a letter.
            for letter in row.visuals.mesh.vertices.chunks_exact(4) {
                let corner = |i: usize| letter[i].pos + row.pos.to_vec2();
                let its = Rect::from_points(&[corner(0), corner(1), corner(2), corner(3)]);
                let uv = letter
                    .iter()
                    .map(|v| egui::pos2(v.uv.x / w as f32, v.uv.y / h as f32));
                let uv = Rect::from_points(&uv.collect::<Vec<_>>());
                let quad = [
                    its.left_top(),
                    its.right_top(),
                    its.right_bottom(),
                    its.left_bottom(),
                ];
                self.lay(&mut mesh, quad.map(at), part, uv, self.dim(color));
            }
        }
        self.painter.add(mesh);
    }
}

/// The picture behind the drawing. It fills the projection however the view is moved; only
/// tiles have a size of their own. `all` is the canvas in the view's pixels.
fn background(app: &mut App, painter: &egui::Painter, all: Bounds, map: &Map) {
    let Some(b) = app.board.background else {
        return;
    };
    let Some(data) = app.board.pictures().get(b.picture) else {
        return;
    };
    let size = pt(all.width(), all.height());
    let tile = b.tile_mm * map.view.px_per_mm();
    let px = match b.fit {
        Fit::Tile => tile,
        _ => size.x.max(size.y),
    };
    let key = (b.picture, b.inverted);
    let texture = app.pictures.texture(painter.ctx(), key, data, px, true);
    let Some(texture) = texture else {
        return;
    };
    let [w, h] = texture.size().map(|v| v as f64);
    let (across, down) = (size.x / w, size.y / h);
    let mut mesh = egui::Mesh::with_texture(texture.id());
    let tint = egui::Color32::WHITE.gamma_multiply(b.brightness as f32);
    let middle = all.center();
    let mut put = |center: Pt, half: Pt| {
        let at = |u: f64, v: f64| center + pt(half.x * (2.0 * u - 1.0), half.y * (2.0 * v - 1.0));
        paste(&mut mesh, map, at, |u, v| (u, v), tint);
    };
    match b.fit {
        Fit::Stretch => put(middle, size * 0.5),
        Fit::Fit => put(middle, pt(w, h) * (across.min(down) / 2.0)),
        Fit::Cover => put(middle, pt(w, h) * (across.max(down) / 2.0)),
        Fit::Tile => {
            let half = pt(tile, tile * h / w) * 0.5;
            let many = |size: f64, half: f64| (size / (4.0 * half) + 0.5).ceil();
            let (nx, ny) = (many(size.x, half.x), many(size.y, half.y));
            // Too small to see each one: rather none than a hundred thousand.
            if nx > MOST_TILES || ny > MOST_TILES {
                return;
            }
            let (nx, ny) = (nx as i32, ny as i32);
            for (x, y) in (-nx..=nx).flat_map(|x| (-ny..=ny).map(move |y| (x, y))) {
                let by = pt(half.x * 2.0 * f64::from(x), half.y * 2.0 * f64::from(y));
                put(middle + by, half);
            }
        }
    }
    painter.add(mesh);
}

/// So near it a double click is on something, pixels.
const BESIDE: f64 = 6.0;

/// A double click where there's nothing, and which draws nothing, fills the screen.
fn fill_screen(app: &mut App, ctx: &egui::Context) {
    let selects = matches!(
        app.board.tool(),
        Tool::Select | Tool::SelectRect | Tool::Lasso | Tool::SelectColor
    );
    if is_full_screen(ctx) || app.playing.is_none() && !selects {
        return;
    }
    let Some(p) = pointer(app, ctx) else {
        return;
    };
    let (drawing, slack) = (app.shown_drawing(), p.mm(BESIDE));
    let is_empty = drawing.hit(p.at, slack).is_none() && drawing.hit_locked(p.at, slack).is_none();
    if is_empty {
        app.run(ctx, Command::FullScreen);
    }
}

/// Every pointer event, in order: a frame can hold several, and a quick curve drawn from
/// only the last of each would have corners.
fn draw(app: &mut App, ui: &Ui, resp: &egui::Response, map: &mut Map, elsewhere: bool) {
    let events = ui.input(|i| {
        i.events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    Event::PointerMoved(_) | Event::PointerButton { .. } | Event::PointerGone
                )
            })
            .cloned()
            .collect::<Vec<_>>()
    });
    let modifiers = ui.input(|i| i.modifiers);
    let at =
        |app: &App, map: &Map, p: Pos2| pointer_at(&map.at_depth(app.eye, app.near), p, modifiers);
    let mut last = app.pointer;
    // After calibrating, until Exit calibration, a drag moves the view without Ctrl.
    app.board.set_pans(app.real.is_on());
    for e in events {
        match e {
            Event::PointerButton {
                pos,
                button,
                pressed,
                ..
            } => {
                last = Some(pos);
                follow_depth(app, map, pos);
                // Letting go counts anywhere, pressing only on the canvas.
                let is_on = resp.contains_pointer() && !elsewhere;
                let button = match button {
                    PointerButton::Primary => Button::Draw,
                    // B on the remote and on a gamepad rubs out; the mouse selects.
                    PointerButton::Secondary if !pressed => {
                        press(app, Button::Erase, false, at(app, map, pos));
                        Button::Select
                    }
                    PointerButton::Secondary if app.remote.is_b_held() || app.pads.is_b_held() => {
                        Button::Erase
                    }
                    PointerButton::Secondary => Button::Select,
                    PointerButton::Middle => {
                        if pressed && is_on && modifiers.command {
                            app.panning = true;
                        } else if pressed
                            || app.board.is_drag_held()
                            || !std::mem::take(&mut app.panning)
                        {
                            app.middle_button(pos, pressed, is_on);
                            if !pressed || is_on {
                                press(app, Button::Drag, pressed, at(app, map, pos));
                            }
                        }
                        continue;
                    }
                    _ => continue,
                };
                if !pressed || is_on {
                    press(app, button, pressed, at(app, map, pos));
                }
            }
            Event::PointerMoved(pos) => {
                if app.panning
                    && let Some(last) = last
                {
                    app.view.pan(map.screen(pos) - map.screen(last));
                    map.view = app.view;
                }
                follow_depth(app, map, pos);
                app.board.moved(at(app, map, pos));
                last = Some(pos);
            }
            _ => {}
        }
    }
    app.pointer = last;
}

/// Tells the board, and follows whether that began or ended a drag of the view.
fn press(app: &mut App, button: Button, down: bool, p: Pointer) {
    let was_held = app.board.is_drag_held();
    app.board.button(button, down, p);
    let is_held = app.board.is_drag_held();
    if is_held && !was_held && app.board.pans() {
        app.panning = true;
    } else if was_held && !is_held {
        app.panning = false;
    }
}

/// Where the ceiling is, in the view's pixels. It stays there however the view is moved.
fn ceiling_px(app: &App, rect: Rect, map: &Map) -> f64 {
    let [_, lowered] = app.edges();
    map.screen(rect.center_top()).y + lowered / app.screen.mm_per_px()
}

/// The ceiling's height in the drawing, if it's lowered.
pub fn ceiling_at(app: &App, ctx: &egui::Context) -> Option<f64> {
    let is_low = app.settings.ceiling > 0.0 && app.board.view().is_level();
    is_low.then(|| {
        let map = Map::new(app, app.window, ctx.pixels_per_point());
        let y = ceiling_px(app, app.window, &map);
        map.view.to_world(pt(0.0, y)).y
    })
}

fn ceiling(app: &App, painter: &egui::Painter, rect: Rect, map: &Map) {
    let y = ceiling_px(app, rect, map);
    let sight = map.view_of(rect);
    let ends = [sight.min.x, sight.max.x].map(|x| map.bend(pt(x, y)));
    painter.line_segment(ends, Stroke::new(1.0, theme::LINE));
}

/// The floor's line, where it isn't the bottom edge.
fn floor(painter: &egui::Painter, rect: Rect, map: &Map) {
    let sight = map.sight(rect);
    let ends = [sight.min.x, sight.max.x].map(|x| map.pos(pt(x, 0.0)));
    if ends.iter().any(|p| p.y < rect.max.y - 1.0) {
        painter.line_segment(ends, Stroke::new(1.0, theme::LINE));
    }
}

/// Where wall and floor meet, where it's seen: at a slant, and where the room recedes. From above
/// it says how high things are only with perspective. From the other sides the wall isn't behind
/// things, and the floor ends behind the farthest of them, at `far`.
fn wall(side: Side, eye: Option<Eye>, far: f64) -> Option<drawing::Shape> {
    /// To both sides, millimetres: farther than any window sees.
    const FAR: f64 = 1e5;
    let is_seen = match side {
        Side::Isometric => true,
        _ => eye.is_some_and(|eye| eye.plane.is_some()),
    };
    let [a, b] = [-FAR, FAR].map(|x| {
        let (at, near) = match side {
            Side::Isometric | Side::Above | Side::Front => (side.see([x, 0.0, 0.0]).0, 0.0),
            _ => (pt(x, 0.0), far),
        };
        eye.map_or(at, |eye| eye.sees(at, near))
    });
    is_seen.then_some(drawing::Shape::Line { a, b })
}

/// Dots this far apart, of this radius in pixels.
fn grid(
    painter: &egui::Painter,
    rect: Rect,
    map: &Map,
    step: f64,
    (r, color): (f32, egui::Color32),
) {
    let Bounds { min, max } = map.sight(rect);
    let along = |a: f64, b: f64| (a / step).ceil() as i64..=(b / step).floor() as i64;
    let side = (1.0 / map.ppp) as f32;
    // One mesh: a big projection has thousands of dots.
    let mut mesh = egui::Mesh::default();
    for y in along(min.y, max.y) {
        for x in along(min.x, max.x) {
            let p = map.pos(pt(x as f64 * step, y as f64 * step));
            let dot = Rect::from_center_size(p, egui::Vec2::splat(2.0 * r * side));
            mesh.add_colored_rect(dot, color);
        }
    }
    painter.add(mesh);
}

/// Sectors: large squares with their names, to copy a drawing by hand: letters to the right, numbers
/// up from the floor, `A1` at the bottom left.
fn sectors(painter: &egui::Painter, rect: Rect, map: &Map) {
    let step = grid_step(map.view.px_per_mm(), SQUARE_MIN_PX);
    let Bounds { min, max } = map.sight(rect);
    let line = Stroke::new(1.0, theme::LINE);
    for x in (min.x / step).ceil() as i64..=(max.x / step).floor() as i64 {
        let x = x as f64 * step;
        painter.line_segment([pt(x, min.y), pt(x, max.y)].map(|p| map.pos(p)), line);
    }
    for y in (min.y / step).ceil() as i64..=(max.y / step).floor() as i64 {
        let y = y as f64 * step;
        painter.line_segment([pt(min.x, y), pt(max.x, y)].map(|p| map.pos(p)), line);
    }
    let font = theme::written(16.0);
    let columns = (min.x / step).floor().max(0.0) as u32..=(max.x / step).floor().max(0.0) as u32;
    let rows = (-max.y / step).floor().max(0.0) as u32..=(-min.y / step).floor().max(0.0) as u32;
    for (x, y) in columns.flat_map(|x| rows.clone().map(move |y| (x, y))) {
        // At the top, as sizes sit at the bottom of what stands on the floor.
        let (x0, y0) = (f64::from(x) * step, -f64::from(y) * step);
        let square = Bounds::of(pt(x0, y0), pt(x0 + step, y0 - step));
        let corner = map.rect(square).min;
        let name = format!("{}{}", column(x), y + 1);
        let at = corner + egui::vec2(6.0, 4.0);
        painter.text(at, egui::Align2::LEFT_TOP, name, font.clone(), theme::TEXT2);
    }
}

/// `A` to `Z`, then `AA`, `AB` and so on, as in a spreadsheet.
fn column(mut i: u32) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, char::from(b'A' + (i % 26) as u8));
        if i < 26 {
            return name;
        }
        i = i / 26 - 1;
    }
}

fn object(
    painter: &egui::Painter,
    map: &Map,
    shape: &drawing::Shape,
    style: Style,
    color: egui::Color32,
    look: Look,
) {
    let width = map.length(style.width).max(THINNEST);
    if !painter.clip_rect().intersects(
        map.rect(shape.bounds())
            .expand(width + map.length(heads::reach(style))),
    ) {
        return;
    }
    if let drawing::Shape::Text { text: words, .. } = shape {
        text(painter, map, shape, words, color);
        return;
    }
    if let drawing::Shape::Note { text, at, .. } = shape {
        note(painter, map, text, *at, 1.0);
        return;
    }
    // By the width as seen, or hairlines' dots would run together.
    let unit = style.width.max(f64::from(THINNEST / map.length(1.0)));
    for line in pen::pieces(shape, style, unit, look) {
        let points: Vec<Pos2> = line.points.iter().map(|p| map.pos(*p)).collect();
        let stroke = Stroke::new((width * line.weight as f32).max(THINNEST), color);
        if line.is_closed {
            closed_line(painter, points, stroke);
        } else {
            open_line(painter, points, stroke);
        }
    }
    let thin = Stroke::new((width * export::PATTERN as f32).max(THINNEST), color);
    for line in shape.pattern() {
        painter.add(Shape::line(
            line.iter().map(|p| map.pos(*p)).collect(),
            thin,
        ));
    }
}

/// A line that goes round. Around a very sharp corner egui would draw it far beyond the point,
/// but not on a line with ends: such a one begins and ends in the middle of a side.
fn closed_line(painter: &egui::Painter, mut points: Vec<Pos2>, stroke: Stroke) {
    if let [first, second, .., last] = points[..]
        && has_sharp_corner(&points)
    {
        let middle = first.lerp(second, 0.5);
        if last == first {
            points.pop();
        }
        points[0] = middle;
        points.extend([first, middle]);
        painter.add(Shape::line(points, stroke));
    } else {
        painter.add(Shape::closed_line(points, stroke));
    }
}

/// Whether it nearly turns back somewhere, sharper than some 40°.
fn has_sharp_corner(points: &[Pos2]) -> bool {
    let count = points.len();
    (0..count).any(|i| {
        let [a, b, c] = [0, 1, 2].map(|by| points[(i + by) % count]);
        (b - a).normalized().dot((c - b).normalized()) < -0.77
    })
}

/// A word that's heard, as large as it is now.
fn said(painter: &egui::Painter, map: &Map, said: &Said, color: egui::Color32) {
    /// How high a tall letter of the font is, in parts of the font's size.
    const TALL: f32 = 0.78;
    let high = map.length(said.size) / TALL;
    if high < 1.0 {
        return;
    }
    // It swells: the letters are laid out in one size.
    let font = high.log2().ceil().exp2().clamp(8.0, LARGEST_FONT);
    let galley = painter.layout_no_wrap(said.text.to_owned(), theme::written(font), color);
    // How far down the line is that the letters stand on.
    let first = galley.rows.first().and_then(|r| r.glyphs.first());
    let down = first.map_or(galley.size().y, |g| g.pos.y);
    let k = high / font;
    let corner = map.pos(said.at) - egui::vec2(galley.size().x / 2.0, down) * k;
    let mut shape = Shape::Text(egui::epaint::TextShape::new(Pos2::ZERO, galley, color));
    shape.transform(egui::emath::TSTransform::new(corner.to_vec2(), k));
    painter.add(shape);
}

/// A text's width for its height.
pub fn text_ratio(ctx: &egui::Context, words: &str) -> f64 {
    let font = theme::written(LARGEST_FONT);
    let size = ctx.fonts_mut(|f| f.layout_no_wrap(words.to_owned(), font, theme::TEXT).size());
    f64::from(size.x / size.y)
}

fn text(
    painter: &egui::Painter,
    map: &Map,
    shape: &drawing::Shape,
    words: &str,
    color: egui::Color32,
) {
    let frame = shape.frame();
    let at = |p: Pt| map.pos(p.turned(shape.turn(), frame.center()));
    let [left_top, right_top, _, left_bottom] = frame.corners().map(at);
    text_at(painter, words, [left_top, right_top, left_bottom], color);
}

/// A note, upright however the drawing is seen, and as large as a real one.
fn note(painter: &egui::Painter, map: &Map, text: &str, at: Pt, seen: f32) {
    let side = notes::SIDE * map.view.scale() * map.view.px_per_mm();
    let corner = map.view.to_screen(at) - pt(side, side) * 0.5;
    let on = |p: Pt| map.bend(corner + p * side);
    let around = Rect::from_points(&[on(pt(0.0, 0.0)), on(pt(1.0, 1.0))]);
    if !painter.clip_rect().intersects(around) {
        return;
    }
    let line = |text: &str, corners, color| text_at(painter, text, corners, color);
    crate::notes::paint(painter, text, on, line, seen);
}

/// Text in one line with its top left, top right and bottom left here.
fn text_at(
    painter: &egui::Painter,
    words: &str,
    [left_top, right_top, left_bottom]: [Pos2; 3],
    color: egui::Color32,
) {
    let high = left_top.distance(left_bottom);
    // Too small to read, and to lay out.
    if high < 1.0 {
        return;
    }
    // Few sizes: zooming would fill egui's store of letters with one of each.
    let font = (high.log2().ceil().exp2()).clamp(8.0, LARGEST_FONT);
    let galley = painter.layout_no_wrap(words.to_owned(), theme::written(font), color);
    let along = right_top - left_top;
    let k = (along.length() / galley.size().x).min(high / galley.size().y);
    let mut shape = egui::epaint::TextShape::new(Pos2::ZERO, galley, color);
    shape.angle = along.angle();
    let mut shape = Shape::Text(shape);
    shape.transform(egui::emath::TSTransform::new(left_top.to_vec2(), k));
    painter.add(shape);
}

/// A line with round ends, which also make a single point a dot.
pub fn open_line(painter: &egui::Painter, points: Vec<Pos2>, stroke: Stroke) {
    let mut radius = stroke.width / 2.0 - CAP_INSET;
    if points.windows(2).all(|w| w[0] == w[1]) {
        radius = radius.max(DOT_LEAST);
    }
    for end in [points.first(), points.last()].into_iter().flatten() {
        painter.circle_filled(*end, radius, stroke.color);
    }
    painter.add(Shape::line(points, stroke));
}

/// A ring as large as the pen's line at the pointer.
fn pen_ring(app: &App, painter: &egui::Painter, map: &Map, at: Pos2) {
    let around = (map.length(app.board.style.width) / 2.0).max(PEN_RING);
    let color = theme::color(app.board.style.color);
    painter.circle_stroke(at, around, Stroke::new(1.0, color));
}

fn selection(app: &App, painter: &egui::Painter, map: &Map, held: &Map) {
    let thin = Stroke::new(1.0, theme::ACCENT);
    let outline = |map: &Map, b: Bounds| {
        painter.rect_stroke(map.rect(b), 0.0, thin, egui::StrokeKind::Middle);
    };
    if let Some(b) = app.board.marquee() {
        outline(map, b);
    }
    let lasso = app.board.lasso();
    if lasso.len() > 1 {
        let points = lasso.iter().map(|p| map.pos(*p)).collect();
        // Only what was drawn: it closes by itself when it's let go.
        painter.add(Shape::line(points, thin));
    }
    let Some(b) = app.board.selection_frame() else {
        return;
    };
    outline(held, b);
    if let Some((_, at)) = app.board.pivot() {
        let at = held.pos(at + app.board.seen_off());
        painter.circle(at, PIVOT, theme::ACCENT, Stroke::new(2.0, theme::CANVAS));
    }
    if !app.board.can_scale() || app.board.tool() == Tool::SelectRect {
        // That tool only draws rectangles.
        return;
    }
    for c in b.corners() {
        let handle = Rect::from_center_size(held.pos(c), egui::Vec2::splat(HANDLE));
        painter.rect(handle, 0.0, theme::CANVAS, thin, egui::StrokeKind::Middle);
    }
}

/// The size of what's being drawn or scaled, beside the pointer.
fn size_label(app: &App, painter: &egui::Painter, pointer: Pos2) {
    let is_waiting = app.board.handling().filter(|_| app.menu.is_none());
    if is_waiting.is_none() && !app.board.is_dragging() {
        return;
    }
    let text = match app.board.preview() {
        None if is_waiting.is_some() => {
            let way = is_waiting.map(|way| match way {
                Way::Scale => "drag-scale",
                Way::Rotate => "drag-rotate",
                Way::Pivot => "drag-pivot",
            });
            way.map(|id| app.i18n.t(id)).unwrap_or_default()
        }
        Some(drawing::Shape::Line { a, b } | drawing::Shape::Measure { a, b }) => {
            let long = app.board.unit.text(a.dist(b));
            format!("{long} @ {:.0}°", size::angle(a, b))
        }
        // Words have no size to tell.
        Some(drawing::Shape::Stroke { .. } | drawing::Shape::Text { .. }) => return,
        Some(s) => size_of(s.bounds(), size::is_round(&s), app.board.unit),
        None if app.board.held_turn().is_some() => {
            let turn = app.board.held_turn().unwrap_or_default();
            // Counterclockwise is up, as with lines' angles.
            format!("{:+.0}°", 180.0 - (turn + 180.0).rem_euclid(360.0))
        }
        None => match app.board.selection_bounds() {
            Some(b) if app.board.marquee().is_none() && app.board.can_scale() => {
                if let [id] = app.board.selection() {
                    let o = app.board.drawing().get(*id);
                    if o.is_some_and(|o| matches!(o.shape, drawing::Shape::Text { .. })) {
                        return;
                    }
                }
                let is_round = match app.board.selection() {
                    [id] => {
                        let o = app.board.drawing().get(*id);
                        o.is_some_and(|o| size::is_round(&o.shape))
                    }
                    _ => false,
                };
                size_of(b, is_round, app.board.unit)
            }
            _ => return,
        },
    };
    // What's typed so far, instead of what it makes.
    let text = match app.board.typed() {
        Some(typed) if !typed.is_empty() => format!("{typed}|"),
        _ => text,
    };
    let font = theme::written(16.0);
    let galley = painter.layout_no_wrap(text, font, theme::TEXT);
    let at = pointer + egui::vec2(16.0, -16.0 - galley.size().y);
    let back = Rect::from_min_size(at, galley.size()).expand(4.0);
    painter.rect_filled(back, theme::RADIUS, theme::PANEL);
    painter.galley(at, galley, theme::TEXT);
}

fn size_of(b: Bounds, is_round: bool, unit: Unit) -> String {
    let size = pt(b.width(), b.height());
    if is_round && size::is_even(size) {
        size::diameter(size, unit)
    } else {
        size::text_of(size, unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_named_as_in_a_spreadsheet() {
        for (i, name) in [(0, "A"), (25, "Z"), (26, "AA"), (51, "AZ"), (52, "BA")] {
            assert_eq!(column(i), name);
        }
    }
}
