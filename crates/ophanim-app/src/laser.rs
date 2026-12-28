//! The laser pointer: a red dot with a trail that fades, to point things out to others.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use egui::{Context, Id, LayerId, Order, Pos2, Stroke};

use crate::app::App;
use crate::theme;

/// How long a piece of the trail shows.
const FADES: Duration = Duration::from_millis(900);
/// The dot stays this long after the Nunchuk's stick is let go.
const LINGERS: Duration = Duration::from_millis(1500);
const RADIUS: f32 = 6.0;
const GLOW: f32 = 14.0;

#[derive(Debug, Default)]
pub struct Laser {
    trail: VecDeque<(Pos2, Instant)>,
    /// A button of the remote is held for it.
    pub is_held: bool,
    steered: Option<Instant>,
}

impl Laser {
    /// Notes that the Nunchuk moves it.
    pub fn steer(&mut self) {
        self.steered = Some(Instant::now());
    }
}

pub fn show(app: &mut App, ctx: &Context) {
    let typing = ctx.egui_wants_keyboard_input();
    // While it's played, Z is the figure's.
    let is_free = !typing && app.playing.is_none();
    let key = is_free && ctx.input(|i| i.key_down(egui::Key::Z) && i.modifiers.is_none());
    let laser = &mut app.laser;
    let lingers = laser
        .steered
        .map(|t| LINGERS.saturating_sub(t.elapsed()))
        .filter(|left| !left.is_zero());
    let is_on = key || laser.is_held || lingers.is_some();
    let now = Instant::now();
    laser.trail.retain(|(_, at)| now - *at < FADES);
    if let (true, Some(at)) = (is_on, app.pointer) {
        // A dot that rests keeps its last place fresh.
        if laser.trail.back().is_some_and(|(last, _)| *last == at) {
            laser.trail.pop_back();
        }
        laser.trail.push_back((at, now));
    }
    if laser.trail.is_empty() {
        return;
    }
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("laser")));
    let left = |at: Instant| 1.0 - (now - at).as_secs_f32() / FADES.as_secs_f32();
    for ((a, _), (b, at)) in laser.trail.iter().zip(laser.trail.iter().skip(1)) {
        let left = left(*at);
        let line = Stroke::new(RADIUS * 1.5 * left, theme::LASER.gamma_multiply(left));
        painter.line_segment([*a, *b], line);
    }
    if let (true, Some((at, _))) = (is_on, laser.trail.back()) {
        painter.circle_filled(*at, GLOW, theme::LASER.gamma_multiply(0.25));
        painter.circle_filled(*at, RADIUS, theme::LASER);
        painter.circle_filled(*at, RADIUS * 0.4, theme::DIAL);
    }
    // It fades only while it moves; a resting dot needs no new frames but for its end.
    if laser.trail.len() > 1 || !is_on {
        ctx.request_repaint();
    } else if let Some(left) = lingers {
        ctx.request_repaint_after(left);
    }
}
