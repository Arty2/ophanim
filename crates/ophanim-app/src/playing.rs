//! Playing the drawing: loose things fall, doors swing, and the chosen figure walks. When it
//! ends, everything is where it was, unless it's kept.

use std::collections::HashMap;

use egui::{Context, Key};
use ophanim_core::body::Said;
use ophanim_core::build::BUILDS;
use ophanim_core::drawing::{Drawing, Object, ObjectId, Rgb, Style};
use ophanim_core::eye::Eye;
use ophanim_core::geom::{Pt, pt};
use ophanim_core::grown::Leaves;
use ophanim_core::pad::{Button, Pad};
use ophanim_core::play::{Controls, PLAYERS, Play, Pull, can_walk};
use ophanim_core::seats::Seats;
use ophanim_core::solid::Solid;
use ophanim_core::sound;

use crate::app::App;
use crate::{canvas, happening, menu, puck, theme};

pub struct Playing {
    play: Play,
    walker: Option<ObjectId>,
    drawing: Drawing,
    seats: Seats,
    calls: [Call; PLAYERS],
    /// Whom − and + change: who was called last.
    called: usize,
    /// Whether the buttons for that were held before: anyone's, and each player's gamepad's.
    changed: [[bool; 2]; 1 + PLAYERS],
    /// It ends once everyone has left.
    is_ending: bool,
    /// Trees and plants that someone passed, and how much they still rustle.
    rustling: Vec<(ObjectId, f64)>,
    /// Seconds since each player came, while they're here.
    came: [Option<f64>; PLAYERS],
}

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

    /// Gives whether it was pressed just now.
    fn take(
        &mut self,
        play: &mut Play,
        player: usize,
        is_down: bool,
        dt: f64,
        as_who: (Style, u8),
    ) -> bool {
        let is_pressed = is_down && !self.was_down;
        if is_pressed {
            self.held = 0.0;
            self.may_fill = play.has_figure(player);
            match (self.may_fill, player) {
                (true, _) => play.wave(player),
                (false, 0) => play.come_back(),
                (false, _) => play.join(as_who.0),
            }
            if !self.may_fill {
                play.change(player, as_who.1.into());
            }
        }
        self.was_down = is_down;
        self.held += dt;
        play.fill(player, is_down && self.may_fill && self.held > HOLDS);
        is_pressed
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
        &self.drawing
    }

    /// What someone hides, or what's bent; `None` for what hides what its shape does.
    pub fn pieces(&self, id: ObjectId) -> Option<Vec<Vec<Pt>>> {
        self.play.pieces(id)
    }

    pub fn is_someone(&self, id: ObjectId) -> bool {
        self.play.is_someone(id)
    }

    /// Has it seen from there.
    pub fn look_from(&mut self, eye: Option<Eye>) {
        self.play.look_from(eye);
    }

    /// The bodies of those who move, for the shaders.
    pub fn solids(&self) -> HashMap<ObjectId, Solid> {
        self.play.solids()
    }

    /// Whether something moves so fast that a few poses a second aren't enough.
    pub fn is_quick(&self) -> bool {
        self.play.is_quick()
    }

    /// Where each player is.
    pub fn players(&self) -> [Option<Pt>; PLAYERS] {
        std::array::from_fn(|player| self.play.figure_at(player))
    }

    /// Who still sits on the chair they're drawn on.
    pub fn sitters(&self) -> Vec<ObjectId> {
        self.play.sitters()
    }

    pub fn figure_at(&self) -> Option<Pt> {
        self.play.figure_at(0).or_else(|| self.play.figure_at(1))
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
        self.play.words()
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
        self.play.wind_at(plant.shape.bounds())
    }

    /// The air of the fans at a place, of 1.
    pub fn air(&self, p: Pt) -> Pt {
        self.play.air(p)
    }

    pub fn has_fans(&self) -> bool {
        self.play.has_fans()
    }

    pub fn is_fan(&self, id: ObjectId) -> bool {
        self.play.is_fan(id)
    }

    /// Gravity and friction on what falls and slides.
    pub fn pulls(&self) -> Vec<Pull> {
        self.play.pulls()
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
            for player in 0..PLAYERS {
                playing.play.leave(player);
            }
        }
        Some(_) => app.playing = None,
        None => start(app, ctx, None),
    }
}

/// Starts with `walker`, or whoever is selected if that's none.
pub fn start(app: &mut App, ctx: &Context, walker: Option<ObjectId>) {
    puck::close(app);
    app.end_tipping();
    app.board.cancel();
    let drawing = app.board.drawing().clone();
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
    play.change(0, app.settings.players[0].into());
    app.playing = Some(Playing {
        play,
        walker,
        drawing,
        seats: Seats::default(),
        calls: std::array::from_fn(|_| Call::new()),
        called: 0,
        // Those held now were for something else.
        changed: [[true; 2]; 1 + PLAYERS],
        is_ending: false,
        rustling: Vec::new(),
        came: [None; PLAYERS],
    });
}

/// Has the second player join, beside the first.
pub fn join(app: &mut App) {
    if let Some(playing) = &mut app.playing {
        playing.called = 1;
        playing.play.join(guest(app.board.style));
        playing.play.change(1, app.settings.players[1].into());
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
        app.board.take_on(playing.play.kept());
    }
}

/// Lets time pass. Call it each frame.
pub fn advance(app: &mut App, ctx: &Context) {
    let forces = happening::forces(app, canvas::sight(app, ctx));
    let is_walking = app.is_walking();
    let remote = app.remote.controls();
    let is_remote = app.remote.is_connected();
    let called = app.remote.calls();
    let changes = app.remote.changes();
    let here = app.pads.now;
    let mut players = app.settings.players;
    let typing = ctx.egui_wants_keyboard_input();
    let style = guest(app.board.style);
    let Some(playing) = &mut app.playing else {
        return;
    };
    let dt = f64::from(ctx.input(|i| i.stable_dt));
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
        let numbers = ctx.input(|i| [Key::Num1, Key::Num2].map(|k| i.key_down(k) && !typing));
        let mut joins = found.map(|p| p.is_some_and(|p| p.buttons.has(Button::Menu)));
        if there != [true; PLAYERS] && found.iter().flatten().count() == 1 {
            // A single gamepad brings the second, who then has it.
            joins = [false, joins[0] || joins[1]];
        }
        for (player, call) in playing.calls.iter_mut().enumerate() {
            let is_down = called[player] || numbers[player] || joins[player];
            if call.take(play, player, is_down, dt, (style, players[player])) {
                playing.called = player;
            }
        }
        // The one who was called last, or who's left.
        let whose = |player: usize| {
            if play.has_figure(player) {
                player
            } else {
                1 - player
            }
        };
        let has_key = |keys: &[Key]| !typing && ctx.input(|i| keys.iter().any(|k| i.key_down(*k)));
        let keys = [has_key(&[Key::Minus]), has_key(&[Key::Plus, Key::Equals])];
        let held = [
            (whose(playing.called), [0, 1].map(|i| keys[i] || changes[i])),
            // Each gamepad's own player.
            (whose(0), found[0].map_or([false; 2], |p| p.changes())),
            (whose(1), found[1].map_or([false; 2], |p| p.changes())),
        ];
        for ((player, now), was) in held.into_iter().zip(&mut playing.changed) {
            let pressed = [0, 1].map(|i| now[i] && !was[i]);
            *was = now;
            let many = BUILDS.len() as u8;
            let who = &mut players[player];
            *who = match pressed {
                [true, false] => (*who % many + many - 1) % many,
                [false, true] => (*who % many + 1) % many,
                _ => continue,
            };
            play.change(player, (*who).into());
        }
    } else {
        // Whatever is held now isn't for them.
        for player in 0..PLAYERS {
            playing.play.fill(player, false);
        }
        playing.calls = std::array::from_fn(|_| Call::new());
        playing.changed = [[true; 2]; 1 + PLAYERS];
    }
    app.settings.players = players;
    for controls in &mut controls {
        controls.across = controls.across.clamp(-1.0, 1.0);
        controls.along = controls.along.clamp(-1.0, 1.0);
        if app.board.is_plan() {
            // As it looks, however the view is turned.
            let way = app.view.way(pt(controls.across, controls.along));
            (controls.across, controls.along) = (way.x, way.y);
        }
    }
    let was_there = playing.play.has_anyone();
    playing.play.advance(dt, controls, &forces);
    playing.drawing = playing.play.posed();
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
        let letter = |k: Key| which != Keys::Arrows && i.key_down(k);
        let arrow = |k: Key| which != Keys::Letters && i.key_down(k);
        let way = |less: bool, more: bool| f64::from(i8::from(more) - i8::from(less));
        let up = letter(Key::W) || arrow(Key::ArrowUp);
        let down = letter(Key::S) || arrow(Key::ArrowDown);
        let is_first = which != Keys::Arrows;
        Controls {
            across: way(
                letter(Key::A) || arrow(Key::ArrowLeft),
                letter(Key::D) || arrow(Key::ArrowRight),
            ),
            along: way(up, down),
            run: is_first && i.modifiers.shift,
            jump: up || letter(Key::Space),
            crouch: down || is_first && i.modifiers.command,
            // Enter for who has the whole keyboard; of two, the first has E.
            act: arrow(Key::Enter) || letter(Key::E),
        }
    })
}
