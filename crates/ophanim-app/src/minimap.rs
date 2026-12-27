//! The round map at the top right: the whole room, seen from the other side, and where the players are. A click has the drawing be seen from there.

use std::time::Duration;

use egui::{
    Context, CursorIcon, Event, Id, PointerButton, Pos2, Rect, Sense, Stroke, Ui, Vec2, vec2,
};
use ophanim_core::geom::{Pt, pt};
use ophanim_core::minimap::{Map, Played};

use crate::app::{App, Command};
use crate::chrome::MARGIN;
use crate::screen::is_full_screen;
use crate::{canvas, labels, playing, theme};

/// From its middle to its edge at 100 %, points, and at most, of the window's shorter side.
const RADIUS: f32 = 152.0;
const MOST: f32 = 0.4;
/// Every line of it, its edge too, points.
const WIDTH: f32 = 1.25;
/// A player, points.
const DOT: f32 = 3.5;
/// How high the middle of a player is, seen from the front, millimetres.
const MIDDLE: f64 = 900.0;
/// How long a player's dot is there, and isn't, seconds.
const BLINKS: f64 = 0.35;

fn radius(app: &App, window: Rect) -> f32 {
    let wanted = RADIUS * app.settings.map_size as f32 / 100.0;
    wanted.min(window.size().min_elem() * MOST)
}

fn center(ctx: &Context, window: Rect, radius: f32) -> Pos2 {
    let top = if is_full_screen(ctx) {
        MARGIN
    } else {
        labels::TOP
    };
    window.right_top() + vec2(-MARGIN - radius, top + radius)
}

fn is_shown(app: &App) -> bool {
    app.controls && app.settings.map
}

/// How far down the window it goes.
pub fn bottom(app: &App, ctx: &Context, window: Rect) -> f32 {
    if !is_shown(app) {
        return window.top() + labels::TOP;
    }
    let radius = radius(app, window);
    center(ctx, window, radius).y + radius
}

/// Looks from the other side when the map is clicked; gives whether it has the pointer, which
/// then isn't the canvas's.
pub fn input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    if !is_shown(app) || app.board.is_dragging() || app.board.is_panning() {
        return false;
    }
    let ctx = ui.ctx();
    let radius = radius(app, window);
    let center = center(ctx, window, radius);
    let is_on = |p: &Pos2| p.distance(center) <= radius;
    let clicked = ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } => Some(*pos).filter(is_on),
            _ => None,
        })
    });
    if clicked.is_some() {
        app.run(ctx, Command::Plan);
        return true;
    }
    let began = ui.input(|i| i.pointer.press_origin().filter(|_| i.pointer.any_down()));
    takes((center, radius), began, ctx.pointer_hover_pos())
}

/// Whether the pointer is the map's. What `began` on the canvas, as moving the view, goes on
/// across it.
fn takes((center, radius): (Pos2, f32), began: Option<Pos2>, now: Option<Pos2>) -> bool {
    let is_on = |p: Pos2| p.distance(center) <= radius;
    began.is_none_or(is_on) && now.is_some_and(is_on)
}

fn look(app: &mut App, ctx: &Context) -> Map {
    let sight = canvas::sight(app, ctx);
    let is_plan = app.board.is_plan();
    let mut minimap = std::mem::take(&mut app.minimap);
    let played = app
        .playing
        .as_ref()
        .map_or_else(Played::default, |p| Played {
            room: Some(app.board.drawing()),
            walker: p.walker(),
            sitters: p.sitters(),
        });
    let dt = ctx.input(|i| i.stable_dt).into();
    let map = minimap.look(app.shown_drawing(), &played, is_plan, sight, dt);
    app.minimap = minimap;
    if map.is_moving {
        ctx.request_repaint();
    }
    map
}

pub fn show(app: &mut App, ui: &Ui, window: Rect) {
    if !is_shown(app) {
        return;
    }
    let map = look(app, ui.ctx());
    let radius = radius(app, window);
    let center = center(ui.ctx(), window, radius);
    let painter = ui.painter();
    let pos = |p: Pt| {
        let v = (p - map.middle) * (1.0 / map.reach);
        center + Vec2::new(v.x as f32, v.y as f32) * radius
    };
    painter.circle_filled(center, radius, theme::PANEL);
    for line in &map.lines {
        let line: Vec<_> = line.iter().map(|p| pos(*p)).collect();
        painter.line(line, Stroke::new(WIDTH, theme::TEXT));
    }
    players(app, painter, &map, pos);
    let edge = if hovered(app, ui, (center, radius)) {
        theme::ACCENT
    } else {
        theme::TEXT
    };
    painter.circle_stroke(center, radius, Stroke::new(WIDTH, edge));
}

/// Whether a click would be on the map, which then says what that does.
fn hovered(app: &App, ui: &Ui, (center, radius): (Pos2, f32)) -> bool {
    let ctx = ui.ctx();
    let began = ui.input(|i| i.pointer.press_origin().filter(|_| i.pointer.any_down()));
    let is_free = app.tipping.is_none() && !app.board.is_dragging() && !app.board.is_panning();
    if !is_free || !takes((center, radius), began, ctx.pointer_hover_pos()) {
        return false;
    }
    let rect = Rect::from_center_size(center, Vec2::splat(2.0 * radius));
    let resp = ui.interact(rect, Id::unique("map"), Sense::hover());
    if !resp.hovered() {
        // Under a panel or a menu.
        return false;
    }
    ctx.set_cursor_icon(CursorIcon::PointingHand);
    resp.on_hover_text(app.i18n.t(if app.board.is_plan() {
        "map-front"
    } else {
        "map-above"
    }));
    true
}

/// The players, blinking.
fn players(app: &App, painter: &egui::Painter, map: &Map, pos: impl Fn(Pt) -> Pos2) {
    let Some(playing) = &app.playing else {
        return;
    };
    let ctx = painter.ctx();
    ctx.request_repaint_after(Duration::from_secs_f64(BLINKS));
    if playing::now(ctx).rem_euclid(2.0 * BLINKS) > BLINKS {
        return;
    }
    // As far from the wall as the one who walks was.
    let walker = playing.walker().and_then(|id| app.board.drawing().get(id));
    let deep = walker.and_then(|o| Some(o.shape.model()?.from_wall()));
    let deep = deep.unwrap_or(0.0);
    let colors = [theme::TEXT, theme::ACCENT];
    for (at, color) in playing.players().into_iter().zip(colors) {
        let Some(at) = at else {
            continue;
        };
        let at = if app.board.is_plan() {
            pt(at.x, -MIDDLE)
        } else {
            pt(at.x, deep)
        };
        if at.dist(map.middle) < map.reach {
            painter.circle_filled(pos(at), DOT, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn moving_the_view_goes_on_across_the_map() {
        let center = pos2(500.0, 100.0);
        let (on, off) = (pos2(510.0, 110.0), pos2(100.0, 400.0));
        assert!(takes((center, RADIUS), None, Some(on)));
        assert!(takes((center, RADIUS), Some(on), Some(on)));
        assert!(!takes((center, RADIUS), Some(off), Some(on)));
        assert!(!takes((center, RADIUS), None, Some(off)));
        assert!(!takes((center, RADIUS), None, None));
        // Round: its corners are the canvas's.
        let corner = center + Vec2::splat(RADIUS * 0.9);
        assert!(!takes((center, RADIUS), None, Some(corner)));
    }
}
