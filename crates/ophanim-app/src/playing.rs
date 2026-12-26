//! Playing the drawing: loose things fall, doors swing, and the chosen figure walks. When it
//! ends, everything is where it was, unless it's kept.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use egui::{Context, Key};
use ophanim_core::devices::Pad;
use ophanim_core::drawing::{Drawing, ObjectId};
use ophanim_core::geom::{Pt, pt};
use ophanim_core::play::{Controls, Play, can_walk};

use crate::app::App;
use crate::{canvas, happening, menu, puck};

/// How often the gamepad is read, and looked for while there's none: that takes Windows long.
const PAD_EVERY: Duration = Duration::from_millis(8);
const PAD_LOOK: Duration = Duration::from_secs(3);

pub struct Playing {
    play: Play,
    walker: Option<ObjectId>,
    drawing: Drawing,
    pads: Pads,
}

impl Playing {
    /// Who was chosen to walk.
    pub fn walker(&self) -> Option<ObjectId> {
        self.walker
    }

    /// The drawing as it is now.
    pub fn drawing(&self) -> &Drawing {
        &self.drawing
    }

    pub fn figure_at(&self) -> Option<Pt> {
        self.play.figure_at()
    }

    pub fn has_figure(&self) -> bool {
        self.play.has_figure()
    }
}

/// Reads the gamepad on a thread, while it's wanted.
struct Pads {
    now: Arc<Mutex<Pad>>,
    over: Arc<AtomicBool>,
}

impl Pads {
    fn start() -> Self {
        let pads = Self {
            now: Arc::default(),
            over: Arc::default(),
        };
        let (now, over) = (Arc::clone(&pads.now), Arc::clone(&pads.over));
        std::thread::spawn(move || {
            while !over.load(Ordering::Relaxed) {
                let pad = ophanim_win::gamepad::read();
                *now.lock().unwrap_or_else(PoisonError::into_inner) = pad.unwrap_or_default();
                if pad.is_some() {
                    std::thread::sleep(PAD_EVERY);
                } else {
                    std::thread::park_timeout(PAD_LOOK);
                }
            }
        });
        pads
    }

    fn now(&self) -> Pad {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Pads {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
    }
}

/// Starts, with the selected person to walk about, or else the only one; or ends it.
pub fn toggle(app: &mut App, ctx: &Context) {
    if app.playing.take().is_some() {
        return;
    }
    start(app, ctx, None);
}

/// Starts with `walker`, or whoever is selected if that's none.
pub fn start(app: &mut App, ctx: &Context, walker: Option<ObjectId>) {
    puck::close(app);
    app.board.cancel();
    let drawing = app.board.drawing().clone();
    let selected = app.board.only_selected().filter(|o| can_walk(o));
    let walker = walker.or(selected.map(|o| o.id)).or_else(|| {
        let mut people = drawing.objects().iter().filter(|o| can_walk(o));
        let first = people.next()?;
        people.next().is_none().then_some(first.id)
    });
    menu::close(app);
    let mut play = Play::new(&drawing, app.board.plan, walker);
    play.keep_within(canvas::sight(app, ctx));
    app.playing = Some(Playing {
        play,
        walker,
        drawing,
        pads: Pads::start(),
    });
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
    let typing = ctx.egui_wants_keyboard_input();
    let Some(playing) = &mut app.playing else {
        return;
    };
    let mut controls = Controls::default();
    if is_walking {
        controls = both(remote, pad(playing.pads.now()));
        if !typing {
            controls = both(controls, keys(ctx));
        }
    }
    controls.across = controls.across.clamp(-1.0, 1.0);
    controls.along = controls.along.clamp(-1.0, 1.0);
    if app.board.plan {
        // As it looks, however the view is turned.
        let way = app.view.way(pt(controls.across, controls.along));
        (controls.across, controls.along) = (way.x, way.y);
    }
    let dt = f64::from(ctx.input(|i| i.stable_dt));
    playing.play.advance(dt, controls, &forces);
    playing.drawing = playing.play.posed();
    ctx.request_repaint();
}

fn both(a: Controls, b: Controls) -> Controls {
    Controls {
        across: a.across + b.across,
        along: a.along + b.along,
        run: a.run || b.run,
        jump: a.jump || b.jump,
        crouch: a.crouch || b.crouch,
    }
}

fn pad(pad: Pad) -> Controls {
    let [across, along] = pad.steer;
    Controls {
        across,
        along,
        run: pad.run,
        jump: pad.jump,
        crouch: pad.crouch,
    }
}

fn keys(ctx: &Context) -> Controls {
    ctx.input(|i| {
        let down = |keys: [Key; 2]| keys.iter().any(|k| i.key_down(*k));
        let way = |less, more| f64::from(i8::from(down(more)) - i8::from(down(less)));
        Controls {
            across: way([Key::A, Key::ArrowLeft], [Key::D, Key::ArrowRight]),
            along: way([Key::W, Key::ArrowUp], [Key::S, Key::ArrowDown]),
            run: i.modifiers.shift,
            jump: i.key_down(Key::Space) || down([Key::W, Key::ArrowUp]),
            crouch: i.modifiers.command || down([Key::S, Key::ArrowDown]),
        }
    })
}
