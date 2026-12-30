//! Arrows for the forces: small ones for what pushes everywhere, larger ones for gravity and
//! friction on what falls, and in the accent's opposite for what makes other things move. The
//! clearer an arrow, the stronger the force.

use egui::{Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};
use ophanim_core::drawing::{Drawing, Shape as Drawn};
use ophanim_core::field::Field;
use ophanim_core::geom::{Bounds, Pt, pt};
use ophanim_core::grown::Leaves;
use ophanim_core::play::Pulls;

use crate::app::App;
use crate::canvas::Map;
use crate::{happening, theme};

/// How far apart the arrows are, millimetres, and how near on the screen at least, points:
/// seen from farther, there are fewer.
const STEP: f64 = 125.0;
const NEAREST: f32 = 20.0;
/// How long an arrow is, of the way to the next one, and never more than so many points.
const LONG: f32 = 0.7;
const LONGEST: f32 = 40.0;
/// The head's length and half its width, of the arrow's length, and that of large ones, points.
const HEAD: Vec2 = vec2(0.42, 0.32);
const PULL_HEAD: Vec2 = vec2(9.0, 6.0);
const LINE: f32 = 1.25;
/// Gravity and friction: how long, millimetres, and at least, points.
const PULL: f64 = 190.0;
const SHORTEST: f32 = 26.0;
const PULL_LINE: f32 = 2.0;
/// Friction is dashed, points.
const DASH: [f32; 2] = [4.0, 3.0];
/// How clear the weakest friction is.
const FAINTEST: f64 = 0.35;

/// Shows what pushes at each place. Call it before the drawing is painted.
pub fn field(app: &App, painter: &Painter, rect: Rect, map: &Map, drawing: &Drawing, time: f64) {
    let sight = map.sight(rect);
    let forces = happening::forces(app, sight);
    let playing = app.playing.as_ref();
    let is_plan = app.board.is_plan();
    let has_fans = playing.is_some_and(|p| p.has_fans());
    if !has_fans && forces.wind <= 0.0 && (forces.water <= 0.0 || is_plan) {
        return;
    }
    let fans = |p: Pt| playing.map_or(Pt::default(), |play| play.air(p));
    let blocks = drawing.objects().iter().filter(|o| {
        // Leaves let it through, and it comes from the fans.
        !matches!(o.shape, Drawn::Picture { .. } | Drawn::Note { .. })
            && Leaves::of(o).is_none()
            && !playing.is_some_and(|p| p.is_fan(o.id))
            && !o.shape.pieces().is_empty()
    });
    let field = Field::new(&fans, forces.wind, forces.water, is_plan)
        .round(blocks.map(|o| o.shape.bounds()), time);
    let mut step = STEP;
    while map.length(step) < NEAREST {
        step *= 2.0;
    }
    let long = (map.length(step) * LONG).min(LONGEST);
    let along = |a: f64, b: f64| (a / step - 0.5).ceil() as i64..=(b / step - 0.5).floor() as i64;
    let Bounds { min, max } = sight;
    let mut shapes = Vec::new();
    for y in along(min.y, max.y) {
        for x in along(min.x, max.x) {
            let p = pt((x as f64 + 0.5) * step, (y as f64 + 0.5) * step);
            let Some(push) = field.at(p) else {
                continue;
            };
            let at = map.pos(p);
            let by = way(map, p, push) * long;
            let line = Stroke::new(LINE, clear(push.len()));
            shapes.push(Shape::line_segment([at - by / 2.0, at + by / 2.0], line));
            shapes.push(head(at + by / 2.0, by, HEAD * long, line));
        }
    }
    painter.extend(shapes);
}

/// Shows gravity and friction on what falls and slides, and what moves the rest. Call it after the drawing is painted.
pub fn pulls(app: &App, painter: &Painter, map: &Map) {
    let Some(playing) = &app.playing else {
        return;
    };
    let long = map.length(PULL).max(SHORTEST);
    for pull in playing.pulls() {
        let at = map.pos(pull.at);
        // Shorter if it goes to or from who looks.
        let long = long * pull.way.len().min(1.0) as f32;
        let by = way(map, pull.at, pull.way) * long;
        let ends = [at, at + by];
        let color = match pull.what {
            Pulls::Gravity => clear(pull.much),
            Pulls::Friction => clear(FAINTEST + pull.much),
            Pulls::Motion => {
                let much = (FAINTEST + pull.much).min(1.0);
                theme::OPPOSITE.gamma_multiply(much as f32)
            }
        };
        let line = Stroke::new(PULL_LINE, color);
        if pull.what != Pulls::Friction {
            painter.circle_filled(at, PULL_LINE * 1.25, line.color);
            painter.line_segment(ends, line);
        } else {
            painter.extend(Shape::dashed_line(&ends, line, DASH[0], DASH[1]));
        }
        painter.add(head(ends[1], by, PULL_HEAD, line));
    }
}

fn clear(much: f64) -> egui::Color32 {
    theme::ACCENT.gamma_multiply(much.clamp(0.0, 1.0) as f32)
}

/// Which way `by` goes on the screen, however the view is turned and bent.
fn way(map: &Map, at: Pt, by: Pt) -> Vec2 {
    // Far enough to be told, and near enough to be straight.
    let to = at + by * (10.0 / by.len().max(f64::EPSILON));
    (map.pos(to) - map.pos(at)).normalized()
}

/// An open head, as `>`.
fn head(tip: Pos2, by: Vec2, size: Vec2, line: Stroke) -> Shape {
    let along = by.normalized();
    let back = tip - along * size.x;
    let aside = along.rot90() * size.y;
    Shape::line(vec![back + aside, tip, back - aside], line)
}
