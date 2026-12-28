//! What words make happen over the drawing: rain, an earthquake, night. None of it changes
//! the drawing.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use egui::{Context, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use ophanim_core::drawing::Rgb;
use ophanim_core::events::{Event, Kind, Mark, Scene};
use ophanim_core::fire::Around;
use ophanim_core::geom::{Bounds, pt};
use ophanim_core::play::Forces;
use ophanim_core::sound::{self, Call};

use crate::app::App;
use crate::canvas::Map;
use crate::theme;

/// The most at once.
const MOST: usize = 4;
/// A torch's edge has this many sides.
const TORCH: usize = 64;

/// Starts `kind`, or ends it if it's going on. One that's fading already comes anew.
pub fn toggle(app: &mut App, kind: Kind, strength: f64, stays: bool) {
    let mut events = app.events.iter_mut();
    if let Some(e) = events.find(|e| e.kind == kind && !e.is_fading()) {
        e.stop();
        return;
    }
    let sweeps = |kind| matches!(kind, Kind::Tsunami | Kind::Tornado);
    if sweeps(kind) {
        // Only one of them sweeps at a time.
        app.events.retain(|e| !sweeps(e.kind));
    }
    if app.events.len() == MOST {
        app.events.remove(0);
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let seed = now.unwrap_or_default().subsec_nanos().into();
    // A fire goes on until nothing burns, and those two until all is swept off.
    let stays = stays || matches!(kind, Kind::Fire | Kind::Tsunami | Kind::Tornado);
    app.events.push(Event::new(kind, seed, strength, stays));
}

pub fn stop(app: &mut App) {
    app.events.iter_mut().for_each(Event::stop);
}

/// Ends a fire, a tsunami or a tornado. Whether there was one.
pub fn put_out(app: &mut App) -> bool {
    let ends = |e: &&mut Event| {
        let is_large = matches!(e.kind, Kind::Fire | Kind::Tsunami | Kind::Tornado);
        is_large && !e.is_fading()
    };
    let found = app.events.iter_mut().find(ends);
    found.map(Event::stop).is_some()
}

/// What's heard of the events now: anything else is played instead.
#[derive(Debug, Default)]
pub struct Heard {
    /// What each of them is, and when it ends.
    events: Vec<(Kind, u64, f64)>,
    /// How often something called out.
    calls: u32,
}

/// Has what's happening be heard, once that's something else than before.
fn sound(app: &mut App) {
    let is_on = app.settings.sounds;
    let (calls, call) = app.playing.as_ref().map_or((0, Call::Bark), |p| p.call());
    let is_new = calls > app.heard.calls;
    app.heard.calls = calls;
    // Among other sounds it's only seen: one at a time is all there is.
    if is_new && is_on && app.events.is_empty() && app.heard.events.is_empty() {
        play(move || Some(sound::call(call)), false);
        return;
    }
    let events = app.events.iter().filter(|_| is_on);
    let now: Vec<_> = events.map(|e| (e.kind, e.seed, e.ends())).collect();
    if now == app.heard.events {
        return;
    }
    app.heard.events = now;
    let events: Vec<Event> = app.events.iter().filter(|_| is_on).copied().collect();
    let repeats = events.iter().any(|e| e.ends().is_infinite());
    play(move || sound::wav(&events), repeats);
}

fn play(make: impl FnOnce() -> Option<Vec<u8>> + Send + 'static, repeats: bool) {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let number = LAST.fetch_add(1, Ordering::SeqCst) + 1;
    // Off this thread: it's made in a moment, but Windows may take long to begin.
    std::thread::spawn(move || {
        let wav = make();
        // One after the other, and not if something else happened in the meantime.
        static TURN: Mutex<()> = Mutex::new(());
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        if LAST.load(Ordering::SeqCst) == number && !ophanim_win::sound::play(wav, repeats) {
            tracing::warn!("the sound can't be played");
        }
    });
}

/// Lets time pass.
pub fn advance(app: &mut App, ctx: &Context) {
    sound(app);
    if app.events.is_empty() {
        return;
    }
    let dt = ctx.input(|i| i.stable_dt).min(0.1);
    for e in &mut app.events {
        e.age += f64::from(dt);
    }
    app.events.retain(|e| !e.is_over());
    ctx.request_repaint();
}

/// How far all of the picture is off its place, points.
pub fn shake(app: &App, canvas: Rect) -> Vec2 {
    let scene = Scene {
        size: pt(f64::from(canvas.width()), f64::from(canvas.height())),
        calm: app.settings.calm,
        ..Scene::default()
    };
    app.events.iter().fold(Vec2::ZERO, |sum, e| {
        let by = e.shake(&scene);
        sum + vec2(by.x as f32, by.y as f32)
    })
}

/// What it does to things that play. `sight` is what the canvas shows, millimetres.
pub fn forces(app: &App, sight: Bounds) -> Forces {
    let mut forces = Forces {
        is_scary: app.events.iter().any(Event::is_scary),
        is_calm: app.settings.calm,
        ..Forces::default()
    };
    for e in &app.events {
        let strength = e.strength * e.presence();
        match e.kind {
            Kind::Earthquake => forces.quake += strength,
            Kind::Wind => forces.wind += strength,
            Kind::ZeroGravity => forces.gravity = 0.0,
            Kind::Rain | Kind::Thunderstorm => {
                forces.is_slippery = true;
                // Without flashes there's none to be hit by.
                let strike = e.strike().filter(|_| !app.settings.calm);
                forces.strike = strike
                    .map(|(number, part)| (number, sight.min.x + part * sight.width()))
                    .or(forces.strike);
            }
            Kind::Snow => forces.pace = 0.6,
            Kind::Flood => {
                // It rises from the canvas's edge, wherever the floor is.
                forces.water = e.water() * sight.height() - sight.max.y;
            }
            _ => {}
        }
    }
    forces
}

/// What a fire feels of it. The canvas's own pixels are points.
pub fn around_fire(app: &App, canvas: Rect, map: &Map, sprayed: Option<egui::Pos2>) -> Around {
    let forces = forces(app, map.sight(canvas));
    let wets = |e: &Event| {
        let much = match e.kind {
            Kind::Rain => 1.0,
            Kind::Thunderstorm => 1.5,
            Kind::Snow => 0.3,
            _ => 0.0,
        };
        much * e.strength * e.presence()
    };
    let water = app.events.iter().map(Event::water).fold(0.0, f64::max);
    let place = |p: egui::Pos2| pt((p.x - canvas.min.x).into(), (p.y - canvas.min.y).into());
    Around {
        wind: forces.wind,
        rain: app.events.iter().map(wets).sum(),
        water: (water > 0.0).then(|| f64::from(canvas.height()) * (1.0 - water)),
        sprayed: sprayed.map(place),
        stops: false,
    }
}

/// How much the wind moves the trees, and how much the ground.
pub fn sways(app: &App) -> (f64, f64) {
    let (mut wind, mut quake) = (0.0, 0.0);
    for e in &app.events {
        let strength = e.strength * e.presence();
        match e.kind {
            Kind::Wind => wind += 1.6 * strength,
            Kind::Tornado => wind += 2.2 * strength,
            Kind::Thunderstorm => wind += 1.2 * strength,
            Kind::Rain => wind += 0.4 * strength,
            Kind::Snow | Kind::Flood => wind += 0.25 * strength,
            Kind::Earthquake if !app.settings.calm => quake += strength,
            _ => {}
        }
    }
    (wind, quake)
}

pub fn show(app: &App, ui: &Ui, canvas: Rect, map: &Map) {
    if app.events.is_empty() {
        return;
    }
    let drawing = app.shown_drawing();
    let tops = drawing.objects().iter().map(|o| {
        let r = map.rect(o.shape.bounds());
        let [left, right] = [r.left_top(), r.right_top()].map(|p| p - canvas.min.to_vec2());
        (
            pt(left.x.into(), left.y.into()),
            pt(right.x.into(), right.y.into()),
        )
    });
    let sight = map.sight(canvas);
    let floor = [sight.min.x, sight.max.x].map(|x| map.pos(pt(x, 0.0)) - canvas.min.to_vec2());
    let floor = floor.map(|p| pt(p.x.into(), p.y.into()));
    let floor = app.board.view().is_level().then_some((floor[0], floor[1]));
    let pointer = app
        .playing
        .as_ref()
        .and_then(|p| p.figure_at())
        .map(|p| map.pos(p))
        .or(app.pointer)
        .map(|p| p - canvas.min)
        .map(|p| pt(p.x.into(), p.y.into()));
    let scene = Scene {
        size: pt(f64::from(canvas.width()), f64::from(canvas.height())),
        tops: tops.chain(floor).collect(),
        pointer,
        calm: app.settings.calm,
    };
    let painter = ui.painter_at(canvas);
    let at = |p: ophanim_core::geom::Pt| canvas.min + vec2(p.x as f32, p.y as f32);
    let shade =
        |color: Rgb, light: f64| theme::color(color).gamma_multiply(light.clamp(0.0, 1.0) as f32);
    for mark in app.events.iter().flat_map(|e| e.marks(&scene)) {
        match mark {
            Mark::Line {
                a,
                b,
                width,
                color,
                light,
            } => {
                let line = Stroke::new(width as f32, shade(color, light));
                painter.line_segment([at(a), at(b)], line);
            }
            Mark::Dot {
                at: middle,
                radius,
                color,
                light,
            } => {
                painter.circle_filled(at(middle), radius as f32, shade(color, light));
            }
            Mark::Ring {
                at: middle,
                radius,
                color,
                light,
            } => {
                let line = Stroke::new(1.5, shade(color, light));
                painter.circle_stroke(at(middle), radius as f32, line);
            }
            Mark::Veil { color, light } => {
                painter.rect_filled(canvas, 0.0, shade(color, light));
            }
            Mark::Band {
                top,
                bottom,
                color,
                light,
            } => {
                let y = |v: f64| canvas.min.y + v as f32;
                let band =
                    Rect::from_min_max(pos2(canvas.min.x, y(top)), pos2(canvas.max.x, y(bottom)));
                painter.rect_filled(band, 0.0, shade(color, light));
            }
            Mark::Torch {
                at: middle,
                radius,
                dark,
            } => {
                painter.add(torch(canvas, at(middle), radius as f32, dark));
            }
        }
    }
}

/// Darkness with a soft hole in it.
fn torch(canvas: Rect, at: egui::Pos2, radius: f32, dark: f64) -> Shape {
    let far = canvas.size().length() + at.distance(canvas.center());
    let night = egui::Color32::from_black_alpha((dark.clamp(0.0, 1.0) * 255.0) as u8);
    let rings = [
        (radius * 0.6, egui::Color32::TRANSPARENT),
        (radius, night),
        (far.max(radius), night),
    ];
    let mut mesh = egui::Mesh::default();
    for i in 0..=TORCH {
        let turn = i as f32 / TORCH as f32 * std::f32::consts::TAU;
        for (r, color) in rings {
            mesh.colored_vertex(at + egui::Vec2::angled(turn) * r, color);
        }
        if i > 0 {
            let v = 3 * i as u32;
            for k in 0..2 {
                mesh.add_triangle(v - 3 + k, v - 2 + k, v + k);
                mesh.add_triangle(v - 2 + k, v + k, v + 1 + k);
            }
        }
    }
    Shape::mesh(mesh)
}
