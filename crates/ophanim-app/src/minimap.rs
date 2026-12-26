//! The map at the top right: the room from above in squares, what's in sight of it, and who's
//! there. A click goes there.

use std::time::Duration;

use egui::{Align2, Area, Color32, Context, Id, Pos2, Rect, Sense, Stroke, StrokeKind, vec2};
use ophanim_core::geom::{Bounds, Pt, pt};
use ophanim_core::minimap::{COLUMNS, Minimap, ROWS};

use crate::app::App;
use crate::chrome::MARGIN;
use crate::screen::is_full_screen;
use crate::{canvas, labels, playing, theme};

/// A square's side, points.
const SQUARE: f32 = 9.0;
/// Someone, points.
const DOT: f32 = 2.5;
/// How long a player's dot is there, and isn't, seconds.
const BLINKS: f64 = 0.35;
/// How much of the accent is in a square where something stands, in sight and out of it.
const FULL: [f32; 2] = [0.55, 0.25];

pub fn show(app: &mut App, ctx: &Context) {
    if !app.settings.map {
        return;
    }
    let is_plan = app.board.is_plan();
    let sight = canvas::sight(app, ctx);
    let room = app.playing.is_some().then(|| app.board.drawing());
    let map = Minimap::new(app.shown_drawing(), room, is_plan, sight);
    let top = if is_full_screen(ctx) {
        MARGIN
    } else {
        labels::TOP
    };
    let clicked = Area::new(Id::unique("map"))
        .anchor(Align2::RIGHT_TOP, [-MARGIN, top])
        .show(ctx, |ui| {
            let size = vec2(COLUMNS as f32, ROWS as f32) * SQUARE;
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            paint(
                app,
                &ui.painter().with_clip_rect(rect.expand(1.0)),
                rect,
                &map,
            );
            let resp = resp.on_hover_text(app.i18n.t("map"));
            let at = resp
                .clicked()
                .then(|| resp.interact_pointer_pos())
                .flatten();
            at.map(|at| {
                let v = (at - rect.min) / SQUARE;
                map.corner + pt(f64::from(v.x), f64::from(v.y)) * map.step
            })
        });
    if let Some(to) = clicked.inner {
        // On the wall only aside: the floor stays where it is.
        let to = if is_plan {
            to
        } else {
            pt(to.x, sight.center().y)
        };
        let by = app.view.to_screen(sight.center()) - app.view.to_screen(to);
        app.view.pan(by);
    }
}

fn paint(app: &App, painter: &egui::Painter, rect: Rect, map: &Minimap) {
    let pos = |p: Pt| {
        let v = (p - map.corner) * (1.0 / map.step);
        rect.min + vec2(v.x as f32, v.y as f32) * SQUARE
    };
    let around = |b: Bounds| Rect::from_min_max(pos(b.min), pos(b.max)).intersect(rect);
    let sight = around(map.sight);
    painter.rect_filled(rect, 0.0, theme::PANEL);
    let is_full = |row: usize, column: usize| map.is_full.get(row).is_some_and(|r| r[column]);
    let square = |row: usize, column: usize| {
        let at = vec2(column as f32, row as f32) * SQUARE;
        Rect::from_min_size(rect.min + at, vec2(SQUARE, SQUARE))
    };
    let all = (0..ROWS).flat_map(|row| (0..COLUMNS).map(move |column| (row, column)));
    for (row, column) in all.clone() {
        let square = square(row, column);
        let is_seen = sight.contains(square.center());
        let color = match (is_full(row, column), is_seen) {
            (true, true) => mixed(FULL[0]),
            (true, false) => mixed(FULL[1]),
            (false, true) => theme::HOVER,
            (false, false) => continue,
        };
        // The gaps between them are the grid.
        painter.rect_filled(square.shrink(0.5), 0.0, color);
    }
    // Around what stands together, as around the rooms of a game.
    let edge = Stroke::new(1.0, theme::TEXT);
    for (row, column) in all.filter(|(row, column)| is_full(*row, *column)) {
        let b = square(row, column);
        let sides = [
            (
                row > 0 && is_full(row - 1, column),
                b.left_top(),
                b.right_top(),
            ),
            (is_full(row + 1, column), b.left_bottom(), b.right_bottom()),
            (
                column > 0 && is_full(row, column - 1),
                b.left_top(),
                b.left_bottom(),
            ),
            (
                column + 1 < COLUMNS && is_full(row, column + 1),
                b.right_top(),
                b.right_bottom(),
            ),
        ];
        for (_, from, to) in sides.into_iter().filter(|(is_inside, ..)| !is_inside) {
            painter.line_segment([from, to], edge);
        }
    }
    if app.board.is_plan() {
        painter.rect_stroke(
            sight,
            0.0,
            Stroke::new(1.0, theme::TEXT2),
            StrokeKind::Inside,
        );
    } else {
        // The wall that's looked at.
        let wall = Stroke::new(2.0, theme::TEXT2);
        painter.line_segment([sight.left_top(), sight.right_top()], wall);
    }
    people(app, painter, map, pos);
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, theme::LINE), StrokeKind::Middle);
}

/// Everyone, and the players blinking.
fn people(app: &App, painter: &egui::Painter, map: &Minimap, pos: impl Fn(Pt) -> Pos2) {
    for p in &map.people {
        painter.circle_filled(pos(*p), DOT, theme::TEXT2);
    }
    let Some(playing) = &app.playing else {
        return;
    };
    let ctx = painter.ctx();
    if playing::now(ctx).rem_euclid(2.0 * BLINKS) > BLINKS {
        return;
    }
    // As far from the wall as the one who walks was.
    let walker = playing.walker().and_then(|id| app.board.drawing().get(id));
    let deep = walker.and_then(|o| Some(o.shape.model()?.from_wall()));
    let deep = deep.unwrap_or(map.step / 2.0);
    let colors = [theme::TEXT, theme::ACCENT];
    for (at, color) in playing.players().into_iter().zip(colors) {
        let Some(at) = at else {
            continue;
        };
        let at = if app.board.is_plan() {
            at
        } else {
            pt(at.x, deep)
        };
        painter.circle_filled(pos(at), DOT + 1.0, color);
    }
    ctx.request_repaint_after(Duration::from_secs_f64(BLINKS));
}

fn mixed(much: f32) -> Color32 {
    theme::PANEL.lerp_to_gamma(theme::ACCENT, much)
}
