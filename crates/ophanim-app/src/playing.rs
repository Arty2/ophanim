//! Playing the drawing: loose things fall, doors swing, and the chosen figure walks. When it
//! ends, everything is where it was, unless it's kept.

use std::collections::HashMap;

use egui::{Context, Key};
use ophanim_core::body::Said;
use ophanim_core::drawing::{Drawing, Object, ObjectId, Rgb, Style};
use ophanim_core::eye::Eye;
use ophanim_core::geom::{Pt, pt};
use ophanim_core::grown::Leaves;
use ophanim_core::mesh::View;
use ophanim_core::pad::{Button, Pad};
use ophanim_core::play::{Controls, Elsewhere, PLAYERS, Play, Pull, can_walk};
use ophanim_core::seats::Seats;
use ophanim_core::solid::Solid;
use ophanim_core::sound;

use crate::app::{App, Command};
use crate::{canvas, happening, menu, puck, theme};

pub struct Playing {
    play: Play,
    walker: Option<ObjectId>,
    /// It as it is now, from the side it's played on.
    drawing: Drawing,
    /// The side it's looked at from now, and the drawing from there if it's another one.
    view: View,
    elsewhere: Option<Elsewhere>,
    eye: Option<Eye>,
    seats: Seats,
    calls: [Call; PLAYERS],
    /// It ends once everyone has left.
    is_ending: bool,
    /// Trees and plants that someone passed, and how much they still rustle.
    rustling: Vec<(ObjectId, f64)>,
    /// Seconds since each player came, while they're here.
    came: [Option<f64>; PLAYERS],
    /// Where the mouse was, and what it was over.
    mouse: Option<Pt>,
    touched: Option<ObjectId>,
    /// Time stands still.
    is_paused: bool,
    /// Seconds of it that have passed.
    clock: f64,
    tracked: Option<ObjectId>,
    /// The first player was moved with the keys last, and not with a gamepad.
    by_keys: bool,
}

/// So near to something a press takes it, pixels.
const NEAR: f64 = 8.0;

/// How long 1 or 2 is held before it's more than a press.
const HOLDS: f64 = 0.35;
/// How near a tree's middle someone passes to have it rustle, millimetres, and how quickly
/// that's over.
const RUSTLES: f64 = 1100.0;
const CALMS: f64 = 1.2;
/// How quickly it begins, in a second.
const STIRS: f64 = 3.0;

/// A player's button: a press has them come or wave; held, they fill with air.
struct Call {
    /// Seconds.
    held: f64,
    was_down: bool,
    /// Not with the press that they came by.
    may_fill: bool,
}

impl Call {
    fn new() -> Self {
        Self {
            held: 0.0,
            // It may still be held from starting to play.
            was_down: true,
            may_fill: false,
        }
    }

    fn take(&mut self, play: &mut Play, player: usize, is_down: bool, dt: f64, guest: Style) {
        let is_pressed = is_down && !self.was_down;
        if is_pressed {
            self.held = 0.0;
            self.may_fill = play.has_figure(player);
            match (self.may_fill, player) {
                (true, _) => play.wave(player),
                (false, 0) => play.come_back(),
                (false, _) => play.join(guest),
            }
            if !self.may_fill {
                play.dress(player);
            }
        }
        self.was_down = is_down;
        self.held += dt;
        play.fill(player, is_down && self.may_fill && self.held > HOLDS);
    }
}

impl Playing {
    /// Who was chosen to walk.
    pub fn walker(&self) -> Option<ObjectId> {
        self.walker
    }

    /// How many seconds ago each player came, if they're here.
    pub fn came(&self) -> [Option<f64>; PLAYERS] {
        self.came
    }

    /// The drawing as it is now.
    pub fn drawing(&self) -> &Drawing {
        let there = self.elsewhere.as_ref().map(|e| &e.drawing);
        there.unwrap_or(&self.drawing)
    }

    /// It as it's seen from a side, once it was seen as it `was`. `room` is the drawing before.
    pub fn seen_from(&self, view: View, room: &Drawing, was: &Elsewhere) -> Elsewhere {
        self.play.seen_from(view, room, None, was)
    }

    /// What someone hides, or what's bent; `None` for what hides what its shape does.
    pub fn pieces(&self, id: ObjectId) -> Option<Vec<Vec<Pt>>> {
        match &self.elsewhere {
            Some(there) => there.pieces(id),
            None => self.play.pieces(id),
        }
    }

    /// Where rockets that are off throw their gas out, and where to, as they're seen.
    pub fn tails(&self) -> Vec<[Pt; 2]> {
        if self.is_own() && self.recedes().is_none() {
            self.play.tails()
        } else {
            Vec::new()
        }
    }

    /// The easel that what's shown as `id` is painted on.
    pub fn painting_on(&self, id: ObjectId) -> Option<ObjectId> {
        self.play.painting_on(id)
    }

    /// What was picked to go along with, instead of the first player.
    pub fn tracked(&self) -> Option<ObjectId> {
        self.tracked
    }

    /// Goes along with `id`, or with the player again if it's that already or nothing.
    pub fn track(&mut self, id: Option<ObjectId>) {
        self.tracked = id.filter(|id| self.tracked != Some(*id));
    }

    pub fn clock(&self) -> f64 {
        self.clock
    }

    pub fn is_paused(&self) -> bool {
        self.is_paused
    }

    /// Whether the mouse has hold of something.
    pub fn holds(&self) -> bool {
        self.play.holds().is_some()
    }

    /// Whether a click or a drag at a place of the drawing does something.
    pub fn is_useful_at(&self, at: Pt) -> bool {
        let seen = self.drawing().seen_at(at, 0.0);
        !self.is_paused && seen.is_some_and(|id| self.play.is_useful(id))
    }

    /// Who rides which bicycle.
    pub fn riders(&self) -> Vec<(ObjectId, ObjectId)> {
        self.play.riders()
    }

    pub fn is_someone(&self, id: ObjectId) -> bool {
        self.play.is_someone(id)
    }

    /// Has it seen from there. `room` is the drawing before it was played.
    pub fn look_from(&mut self, view: View, eye: Option<Eye>, room: &Drawing) {
        let own = self.play.view() == view;
        let recedes = eye.and_then(|eye| eye.recedes(view)).is_some();
        self.play.look_from(eye.filter(|_| own && !recedes));
        let is_new = self.view != view || self.eye != eye && (recedes || self.recedes().is_some());
        (self.view, self.eye) = (view, eye);
        if is_new {
            self.elsewhere = None;
            self.touched = None;
            self.mouse = None;
            self.look(room);
        }
    }

    /// The eye that sees all of the room get smaller towards its back, if it does.
    fn recedes(&self) -> Option<Eye> {
        self.eye?.recedes(self.view)
    }

    /// Whether it's looked at from the side it's played on.
    fn is_own(&self) -> bool {
        self.play.view() == self.view
    }

    /// Works out how it's seen from another side, or in a room that recedes.
    fn look(&mut self, room: &Drawing) {
        let was = self.elsewhere.take().unwrap_or_default();
        self.elsewhere = match self.recedes() {
            Some(eye) if self.is_own() => Some(self.play.receded(eye, &was)),
            _ if self.is_own() => None,
            _ => Some(self.play.seen_from(self.view, room, self.eye, &was)),
        };
    }

    /// The bodies of those who move, for the shaders.
    pub fn solids(&self) -> HashMap<ObjectId, Solid> {
        match (&self.elsewhere, self.recedes()) {
            (Some(_), Some(eye)) if self.is_own() => self.play.solids_receded(eye),
            (Some(there), _) => there.solids(),
            (None, _) => self.play.solids(),
        }
    }

    /// Whether something moves so fast that a few poses a second aren't enough.
    pub fn is_quick(&self) -> bool {
        self.play.is_quick()
    }

    /// Where each player is in the room.
    pub fn spots(&self) -> [Option<[f64; 3]>; PLAYERS] {
        std::array::from_fn(|player| self.play.spot_of(player))
    }

    /// Where what's gone along with is in the room: what was picked, or the first who's
    /// there.
    pub fn spot(&self) -> Option<[f64; 3]> {
        let picked = self.tracked.and_then(|id| self.play.spot_of_thing(id));
        picked.or_else(|| self.spots().into_iter().flatten().next())
    }

    /// And where they're seen.
    pub fn figure_at(&self) -> Option<Pt> {
        Some(self.view.see(self.spot()?).0)
    }

    /// Whether there's someone to walk about.
    pub fn has_figure(&self) -> bool {
        self.play.has_anyone()
    }

    /// How many horns and bells sounded, and the last of them.
    pub fn call(&self) -> (u32, sound::Call) {
        self.play.call()
    }

    /// The words that are heard now, and who says them.
    pub fn words(&self) -> Vec<(ObjectId, Said)> {
        self.play.words_from(self.view, self.eye)
    }

    /// Whether two play.
    pub fn has_second(&self) -> bool {
        self.play.has_figure(1)
    }

    /// How much of an object is seen, from 0 to 1.
    pub fn presence(&self, id: ObjectId) -> f64 {
        self.play.presence(id)
    }

    /// How a plant moves as someone passed it, of the usual wind.
    pub fn passed(&self, plant: ObjectId) -> f64 {
        const PASSES: f64 = 0.7;
        let found = self.rustling.iter().find(|(id, _)| *id == plant);
        found.map_or(0.0, |(_, much)| PASSES * *much)
    }

    /// How strongly fans blow at a plant, of 1: to the left if it's less than 0.
    pub fn fanned(&self, plant: &Object) -> f64 {
        let own = self.drawing.get(plant.id).unwrap_or(plant);
        self.play.wind_at(own.shape.bounds())
    }

    /// The air of the fans at a place, of 1. It's only known on the side it's played on.
    pub fn air(&self, p: Pt) -> Pt {
        if !self.is_own() {
            return Pt::default();
        }
        self.play
            .air(self.recedes().map_or(p, |eye| eye.unsees(p, 0.0)))
    }

    pub fn has_fans(&self) -> bool {
        self.play.has_fans()
    }

    pub fn is_fan(&self, id: ObjectId) -> bool {
        self.play.is_fan(id)
    }

    /// Gravity and friction on what falls and slides, and what makes other things move.
    pub fn pulls(&self) -> Vec<Pull> {
        self.play.pulls_from(self.view, self.eye)
    }

    fn rustle(&mut self, dt: f64) {
        for (_, much) in &mut self.rustling {
            *much *= (-dt * CALMS).exp();
        }
        self.rustling.retain(|(_, much)| *much > 0.001);
        // It starts gently.
        let more = dt * STIRS;
        let passing = self.play.passing();
        let plants = self.drawing.objects().iter();
        for tree in plants.filter(|o| Leaves::of(o).is_some()) {
            let b = tree.shape.bounds();
            let near = passing.iter().filter(|p| p.y > b.min.y && p.y < b.max.y);
            let near = near.map(|p| 1.0 - (p.x - b.center().x).abs() / RUSTLES);
            let much = near.fold(0.0, f64::max);
            let much = much.max(self.play.stirred(tree.id));
            if much <= 0.0 {
                continue;
            }
            match self.rustling.iter_mut().find(|(id, _)| *id == tree.id) {
                Some((_, was)) => *was = was.max(much.min(*was + more)),
                None => self.rustling.push((tree.id, much.min(more))),
            }
        }
    }
}

/// Starts, with the selected person to walk about, or else one of them; or ends it, once
/// whoever is there has left.
pub fn toggle(app: &mut App, ctx: &Context) {
    match &mut app.playing {
        Some(playing) if playing.has_figure() && !playing.is_ending => {
            playing.is_ending = true;
            playing.is_paused = false;
            for player in 0..PLAYERS {
                playing.play.leave(player);
            }
        }
        Some(_) => app.playing = None,
        None => start(app, ctx, None),
    }
}

/// Has time stand still, or go on.
pub fn pause(app: &mut App) {
    if let Some(playing) = &mut app.playing {
        playing.is_paused = !playing.is_paused;
        playing.play.drop_it();
    }
}

/// Starts with `walker`, or whoever is selected if that's none.
pub fn start(app: &mut App, ctx: &Context, walker: Option<ObjectId>) {
    puck::close(app);
    app.end_tipping();
    let is_slanted = app.board.view() == View::Isometric;
    if is_slanted {
        // There's no gravity on a slope: it's played on the side it was seen from before, and
        // looked at from here.
        app.run(ctx, Command::Plan);
        app.end_tipping();
    }
    app.board.cancel();
    let drawing = app.board.drawing().on_wall();
    let selected = app
        .board
        .only_selected()
        .filter(|o| can_walk(o, app.board.is_plan()));
    let walker = walker.or(selected.map(|o| o.id)).or_else(|| {
        // The one nearest to the middle.
        let middle = canvas::sight(app, ctx).center().x;
        let far = |o: &Object| (o.shape.bounds().center().x - middle).abs();
        let people = drawing
            .objects()
            .iter()
            .filter(|o| can_walk(o, app.board.is_plan()));
        let nearest = people.min_by(|a, b| far(a).total_cmp(&far(b)));
        nearest.map(|o| o.id)
    });
    menu::close(app);
    let mut play = Play::new(&drawing, app.board.is_plan(), walker);
    play.keep_within(canvas::sight(app, ctx), canvas::ceiling_at(app, ctx));
    play.dress(0);
    app.playing = Some(Playing {
        view: play.view(),
        elsewhere: None,
        eye: None,
        play,
        walker,
        drawing,
        seats: Seats::default(),
        calls: std::array::from_fn(|_| Call::new()),
        is_ending: false,
        rustling: Vec::new(),
        came: [None; PLAYERS],
        mouse: None,
        touched: None,
        is_paused: false,
        clock: 0.0,
        tracked: None,
        by_keys: false,
    });
    if is_slanted {
        app.run(ctx, Command::Look(View::Isometric));
    }
}

/// Starts with whoever's selected, and with the second player if it's them.
pub fn start_with(app: &mut App, ctx: &Context, player: usize) {
    start(app, ctx, None);
    if player > 0 {
        join(app);
    }
}

/// Has the second player join, beside the first.
pub fn join(app: &mut App) {
    if let Some(playing) = &mut app.playing {
        playing.play.join(guest(app.board.style));
        playing.play.dress(1);
    }
}

/// How the second player is drawn: as the pen draws, but in the accent's color.
fn guest(style: Style) -> Style {
    let accent = theme::ACCENT;
    Style {
        color: Rgb([accent.r(), accent.g(), accent.b()]),
        ..style
    }
}

/// Ends it, and keeps everything where it is now, as one step.
pub fn keep(app: &mut App) {
    if let Some(playing) = app.playing.take() {
        let mut kept = playing.play.kept();
        if !playing.play.view().is_drawn_on() {
            kept = kept.with_flat_of(app.board.drawing());
        }
        app.board.take_on(kept);
    }
}

/// Lets time pass. Call it each frame.
pub fn advance(app: &mut App, ctx: &Context) {
    let forces = happening::forces(app, canvas::sight(app, ctx));
    let is_walking = app.is_walking();
    let remote = app.remote.controls();
    let is_remote = app.remote.is_connected();
    let called = app.remote.calls();
    let here = app.pads.now;
    let typing = ctx.egui_wants_keyboard_input();
    let style = guest(app.board.style);
    let pointer = canvas::pointer(app, ctx);
    let mouse = pointer.as_ref().map(|p| p.at);
    // Where it was pressed: it may have gone on since.
    let press = app.pressed.take().map(|p| (p.at, p.mm(NEAR)));
    let is_down = ctx.input(|i| i.pointer.primary_down());
    let Some(playing) = app.playing.as_mut().filter(|p| !p.is_paused) else {
        return;
    };
    let dt = f64::from(ctx.input(|i| i.stable_dt));
    playing.clock += dt;
    for (player, came) in playing.came.iter_mut().enumerate() {
        let is_here = playing.play.has_figure(player);
        *came = is_here.then(|| came.map_or(0.0, |ago| ago + dt));
    }
    let mut controls = [Controls::default(); PLAYERS];
    if is_walking && !playing.is_ending {
        let there = std::array::from_fn(|player| playing.play.has_figure(player));
        let seats = playing.seats.settle(here.map(|p| p.is_some()), there);
        let found = seats.map(|pad| pad.and_then(|p| here[p]));
        let pads = found.map(|p| p.as_ref().map(Pad::controls).unwrap_or_default());
        let keys = |which| {
            if typing {
                Controls::default()
            } else {
                keys(ctx, which)
            }
        };
        let play = &mut playing.play;
        let first = both(remote, pads[0]);
        controls = if there == [true; PLAYERS] {
            // The second has a gamepad, or else what the first has no need of.
            match (found[1].is_some(), is_remote || found[0].is_some()) {
                (true, _) => [both(first, keys(Keys::All)), pads[1]],
                (false, true) => [first, keys(Keys::All)],
                (false, false) => [keys(Keys::Letters), keys(Keys::Arrows)],
            }
        } else {
            pads.map(|pad| both(both(remote, pad), keys(Keys::All)))
        };
        let is_used = |c: &Controls| *c != Controls::default();
        if pads.iter().any(is_used) {
            playing.by_keys = false;
        } else if is_used(&keys(Keys::All)) {
            playing.by_keys = true;
        }
        let mut numbers = ctx.input(|i| [Key::Num1, Key::Num2].map(|k| i.key_down(k) && !typing));
        // Enter is the first player's too; with Ctrl it fills the screen.
        numbers[0] |= !typing && ctx.input(|i| i.key_down(Key::Enter) && !i.modifiers.command);
        let mut joins = found.map(|p| p.is_some_and(|p| p.buttons.has(Button::View)));
        if there != [true; PLAYERS] && playing.by_keys && found.iter().flatten().count() == 1 {
            // Beside the one with the keys, a single gamepad brings the second, who then has it.
            joins = [false, joins[0] || joins[1]];
        }
        for (player, call) in playing.calls.iter_mut().enumerate() {
            let is_down = called[player] || numbers[player] || joins[player];
            call.take(play, player, is_down, dt, style);
        }
    } else {
        // Whatever is held now isn't for them.
        for player in 0..PLAYERS {
            playing.play.fill(player, false);
        }
        playing.calls = std::array::from_fn(|_| Call::new());
    }
    for controls in &mut controls {
        controls.across = controls.across.clamp(-1.0, 1.0);
        controls.along = controls.along.clamp(-1.0, 1.0);
        if app.board.is_plan() && playing.play.view() == View::Above {
            // As it looks, however the view is turned.
            let way = app.view.way(pt(controls.across, controls.along));
            (controls.across, controls.along) = (way.x, way.y);
        }
    }
    // From behind, right is left.
    let own = playing.play.view();
    let [from, to] = [0.0, 1.0].map(|x| playing.view.see(own.unsee(pt(x, 0.0), 0.0)).0.x);
    if own.is_level() && to < from {
        controls.iter_mut().for_each(|c| c.across = -c.across);
    }
    if let (Some(from), Some(to)) = (playing.mouse, mouse)
        && from != to
    {
        let there = |id, p| playing.play.there(id, playing.view, playing.eye, p);
        let (at, was) = (there(None, to), there(None, from));
        let held = there(playing.play.holds(), to);
        playing.play.push_at(at, at - was, dt);
        playing.play.drag(held);
        playing.play.drag_deep(playing.view, from, to);
        let touched = playing.drawing().seen_at(to, 0.0);
        if let Some(id) = touched.filter(|_| touched != playing.touched) {
            playing.play.brush(id);
        }
        playing.touched = touched;
    }
    if let Some((from, slack)) = press {
        if let Some(id) = playing.drawing().seen_at(from, slack) {
            let there = |p| playing.play.there(Some(id), playing.view, playing.eye, p);
            let (from, to) = (there(from), there(mouse.unwrap_or(from)));
            playing.play.grab(id, from);
            playing.play.drag(to);
        }
    } else if !is_down {
        playing.play.drop_it();
    }
    playing.mouse = mouse;
    let was_there = playing.play.has_anyone();
    playing.play.advance(dt, controls, &forces);
    playing.drawing = playing.play.posed();
    playing.look(app.board.drawing());
    playing.rustle(dt);
    if was_there && !playing.play.has_anyone() {
        // Everyone has left.
        app.returning = app
            .playing
            .take()
            .and_then(|p| p.walker)
            .map(|id| (id, now(ctx)));
    }
    ctx.request_repaint();
}

pub fn now(ctx: &Context) -> f64 {
    ctx.input(|i| i.time)
}

fn both(a: Controls, b: Controls) -> Controls {
    Controls {
        across: a.across + b.across,
        along: a.along + b.along,
        run: a.run || b.run,
        jump: a.jump || b.jump,
        crouch: a.crouch || b.crouch,
        act: a.act || b.act,
    }
}

/// Which of the keys: two share a keyboard by its letters and its arrows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keys {
    All,
    Letters,
    Arrows,
}

fn keys(ctx: &Context, which: Keys) -> Controls {
    ctx.input(|i| {
        let first = |k: Key| which != Keys::Arrows && i.key_down(k);
        let second = |k: Key| which != Keys::Letters && i.key_down(k);
        let way = |less: bool, more: bool| f64::from(i8::from(more) - i8::from(less));
        let along = way(
            first(Key::W) || second(Key::ArrowUp),
            first(Key::S) || second(Key::ArrowDown),
        );
        let acts = first(Key::ShiftLeft) || second(Key::ShiftRight);
        Controls {
            across: way(
                first(Key::A) || second(Key::ArrowLeft),
                first(Key::D) || second(Key::ArrowRight),
            ),
            along,
            // Held on the way, it's in a hurry.
            run: acts,
            jump: along < 0.0 || first(Key::AltLeft) || second(Key::AltRight) || first(Key::Space),
            crouch: along > 0.0 || first(Key::ControlLeft) || second(Key::ControlRight),
            act: acts,
        }
    })
}
