//! The map at the top right: the whole room, seen from the other side, and where the players are. A click has the drawing be seen from there.

use std::time::Duration;

use egui::{
    Context, CursorIcon, Event, Id, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
    vec2,
};
use ophanim_core::geom::{Pt, pt};
use ophanim_core::minimap::{Map, Played};

use crate::app::{App, Command};
use crate::chrome::MARGIN;
use crate::screen::is_full_screen;
use crate::{canvas, labels, playing, theme};

/// How wide and how high it is at most at 100 %, points: it's as large as fits in there. And
/// at most, of the window's shorter side.
const SIZE: Vec2 = vec2(368.0, 256.0);
const MOST: f32 = 0.8;
/// How wide it is, of its height, before the room was looked at.
const PROPORTION: f32 = 1.5;
/// Every line of it, its edge too, points.
const WIDTH: f32 = 1.25;
/// A player, points.
const DOT: f32 = 3.5;
/// How high the middle of a player is, seen from the front, millimetres.
const MIDDLE: f64 = 900.0;
/// How long a player's dot is there, and isn't, seconds.
const BLINKS: f64 = 0.35;

/// Where it is in the window, in the proportion of what's on it.
fn place(app: &App, ctx: &Context, window: Rect) -> Rect {
    let top = if is_full_screen(ctx) {
        MARGIN
    } else {
        labels::TOP
    };
    let wide = app.minimap.proportion().map_or(PROPORTION, |v| v as f32);
    let most = window.size().min_elem() * MOST;
    let size = size(wide, app.settings.map_size as f32 / 100.0, most);
    Rect::from_min_size(window.right_top() + vec2(-MARGIN - size.x, top), size)
}

/// How large it is if it's so `wide`, of its height, enlarged `by`, and with no side longer
/// than `most`.
fn size(wide: f32, by: f32, most: f32) -> Vec2 {
    let within = (SIZE * by).min(Vec2::splat(most));
    let high = within.y.min(within.x / wide);
    vec2(high * wide, high)
}

fn is_shown(app: &App) -> bool {
    app.controls && app.settings.map
}

/// How far down the window it goes.
pub fn bottom(app: &App, ctx: &Context, window: Rect) -> f32 {
    if !is_shown(app) {
        return window.top() + labels::TOP;
    }
    place(app, ctx, window).bottom()
}

/// Looks from the other side when the map is clicked; gives whether it has the pointer, which
/// then isn't the canvas's.
pub fn input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    if !is_shown(app) || app.board.is_dragging() || app.board.is_panning() {
        return false;
    }
    let ctx = ui.ctx();
    let place = place(app, ctx, window);
    let clicked = ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } => Some(*pos).filter(|p| place.contains(*p)),
            _ => None,
        })
    });
    if clicked.is_some() {
        app.run(ctx, Command::Plan);
        return true;
    }
    let began = ui.input(|i| i.pointer.press_origin().filter(|_| i.pointer.any_down()));
    takes(place, began, ctx.pointer_hover_pos())
}

/// Whether the pointer is the map's. What `began` on the canvas, as moving the view, goes on
/// across it.
fn takes(place: Rect, began: Option<Pos2>, now: Option<Pos2>) -> bool {
    began.is_none_or(|p| place.contains(p)) && now.is_some_and(|p| place.contains(p))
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
    let place = place(app, ui.ctx(), window);
    let painter = ui.painter();
    let scale = f64::from(place.width()) / (2.0 * map.reach.x);
    let pos = |p: Pt| {
        let v = (p - map.middle) * scale;
        place.center() + vec2(v.x as f32, v.y as f32)
    };
    painter.rect_filled(place, 0.0, theme::PANEL);
    for line in &map.lines {
        let line: Vec<_> = line.iter().map(|p| pos(*p)).collect();
        painter.line(line, Stroke::new(WIDTH, theme::TEXT));
    }
    players(app, painter, &map, pos);
    let edge = if hovered(app, ui, place) {
        theme::ACCENT
    } else {
        theme::TEXT
    };
    painter.rect_stroke(place, 0.0, Stroke::new(WIDTH, edge), StrokeKind::Middle);
}

/// Whether a click would be on the map, which then says what that does.
fn hovered(app: &App, ui: &Ui, place: Rect) -> bool {
    let ctx = ui.ctx();
    let began = ui.input(|i| i.pointer.press_origin().filter(|_| i.pointer.any_down()));
    let is_free = app.tipping.is_none() && !app.board.is_dragging() && !app.board.is_panning();
    if !is_free || !takes(place, began, ctx.pointer_hover_pos()) {
        return false;
    }
    let resp = ui.interact(place, Id::unique("map"), Sense::hover());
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
        if map.has(at) {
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
        let place = Rect::from_center_size(pos2(500.0, 100.0), SIZE);
        let (on, off) = (pos2(510.0, 110.0), pos2(100.0, 400.0));
        assert!(takes(place, None, Some(on)));
        assert!(takes(place, Some(on), Some(on)));
        assert!(!takes(place, Some(off), Some(on)));
        assert!(!takes(place, None, Some(off)));
        assert!(!takes(place, None, None));
    }

    #[test]
    fn it_is_as_large_as_fits_in_the_proportion_of_the_room() {
        for wide in [0.35, 1.0, 1.5, 2.8] {
            for (by, most) in [(1.0, 900.0), (2.5, 640.0), (0.25, 900.0), (1.0, 190.0)] {
                let size = size(wide, by, most);
                assert!((size.x / size.y - wide).abs() < 1e-3);
                let within = (SIZE * by).min(Vec2::splat(most));
                let left = within - size;
                assert!(left.min_elem().abs() < 1e-2 && left.max_elem() > -1e-2);
            }
        }
    }
}
