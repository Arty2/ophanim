//! Arrows at the sides of every view but the front, which only moves when it's dragged. Each
//! brings the nearest that's beyond its side into view, or else moves on a little.

use egui::{Area, Context, Id, Order, Rect, Vec2, pos2};
use ophanim_core::geom::pt;
use ophanim_core::mesh::View;

use crate::app::App;
use crate::chrome::MARGIN;
use crate::icons::Icon;
use crate::{canvas, dialog, notes, theme};

/// The arrows, points.
const SIZE: f32 = 36.0;
/// The room left beside what an arrow brings into view, points.
const ROOM: f32 = 48.0;
/// The most one click moves by, of the width that's seen: what's very long is gone along.
const MOST: f32 = 0.8;
/// What sticks out less than this isn't missed, points.
const HARDLY: f32 = 1.0;
/// How far it goes with nothing beyond, of the width that's seen.
const ON: f32 = 0.2;

/// How far left and right the view would have to move to show the nearest thing beyond its
/// sides, points; `None` on a side with nothing beyond.
fn beyond(things: impl Iterator<Item = Rect>, seen: Rect) -> [Option<f32>; 2] {
    let mut nearest: [Option<f32>; 2] = [None; 2];
    for r in things {
        let over = [seen.left() - r.left(), r.right() - seen.right()];
        for (nearest, over) in nearest.iter_mut().zip(over) {
            if over > HARDLY {
                *nearest = Some(nearest.map_or(over, |n| n.min(over)));
            }
        }
    }
    nearest.map(|over| over.map(|over| (over + ROOM).min(seen.width() * MOST)))
}

/// With nothing beyond a side it goes on by a part of the width, as long as some of `all` stays
/// in sight.
fn onward(all: Rect, seen: Rect) -> [f32; 2] {
    let left = [
        seen.right() - ROOM - all.left(),
        all.right() - seen.left() - ROOM,
    ];
    left.map(|left| left.clamp(0.0, seen.width() * ON))
}

pub fn show(app: &mut App, ctx: &Context, window: Rect) {
    if app.side() == View::Front {
        return;
    }
    let mut seen = window;
    seen.min.x += notes::covers(app, ctx, window);
    let drawing = app.board.drawing();
    let things: Vec<_> = drawing
        .objects()
        .iter()
        .map(|o| canvas::of_object(app, ctx, o))
        .collect();
    let all = things.iter().copied().reduce(Rect::union).unwrap_or(seen);
    let on = onward(all, seen);
    let [left, right] = beyond(things.into_iter(), seen);
    let middle = seen.center().y - SIZE / 2.0;
    let sides = [
        (
            left.unwrap_or(on[0]),
            1.0,
            Icon::ChevronLeft,
            "beyond-left",
            seen.left() + MARGIN,
        ),
        (
            right.unwrap_or(on[1]),
            -1.0,
            Icon::ChevronRight,
            "beyond-right",
            seen.right() - MARGIN - SIZE,
        ),
    ];
    for (by, way, icon, tip, x) in sides {
        let name = app.i18n.t(tip);
        let pressed = Area::new(Id::unique(tip))
            .order(Order::Foreground)
            .fixed_pos(pos2(x, middle))
            .show(ctx, |ui| {
                dialog::icon(ui, Vec2::splat(SIZE), icon, theme::TEXT, &name)
            });
        if pressed.inner {
            let by = way * by * ctx.pixels_per_point();
            app.view.pan(pt(by.into(), 0.0));
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_beyond_each_side_is_gone_to() {
        let seen = Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 500.0));
        let thing = |left: f32, right: f32| Rect::from_min_max(pos2(left, 0.0), pos2(right, 10.0));
        let none = beyond([thing(10.0, 20.0)].into_iter(), seen);
        assert_eq!(none, [None, None]);
        let both = [
            thing(-400.0, -300.0),
            thing(-100.0, -90.0),
            thing(990.0, 1100.0),
        ];
        assert_eq!(beyond(both.into_iter(), seen), [Some(148.0), Some(148.0)]);
        let long = beyond([thing(0.0, 5000.0)].into_iter(), seen);
        assert_eq!(long, [None, Some(800.0)]);
        // With nothing more it goes on a little, until only the end of it is left.
        assert_eq!(onward(thing(300.0, 700.0), seen), [200.0, 200.0]);
        assert_eq!(onward(thing(900.0, 1300.0), seen), [52.0, 200.0]);
        assert_eq!(onward(thing(970.0, 1300.0), seen)[0], 0.0);
    }
}
