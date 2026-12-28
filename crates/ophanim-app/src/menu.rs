//! The menu of an object: its place in front of or behind the others, scaling and turning it,
//! what it does in Play, and copying and deleting it. Holding the drag button still on the
//! object opens it. Some rows open others beside the menu, so that its own never move.
//!
//! A selected screen has an icon in its middle that connects it to Seraphim.

use egui::{Align2, Context, Event, FontId, Id, LayerId, Order as Layer, PointerButton, Pos2};
use egui::{Color32, CursorIcon, Painter, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use ophanim_core::board::{Tool, Way};
use ophanim_core::dial::is_within;
use ophanim_core::drawing::{Motion, Object, Order, Shape};
use ophanim_core::geom::pt;
use ophanim_core::model::Kind;
use ophanim_core::size;

use crate::app::{App, Command};
use crate::icons::Icon;
use crate::{canvas, theme};

// Sizes in the puck's units, which grow with the window. Rows are tall enough to point at
// from afar.
const HIGH: f32 = 40.0;
/// Between the edge and the rows, and around what a row shows.
const PAD: f32 = 6.0;
const CORNER: f32 = 8.0;
const ICON: f32 = 24.0;
const TEXT: f32 = 15.0;
/// What a row is now, at its end, and at least so far from its name.
const VALUE: f32 = 13.0;
const APART: f32 = 16.0;
/// The arrow of a row that opens others.
const ARROW: f32 = 16.0;
/// The dot beside what's chosen.
const DOT: f32 = 3.0;
/// The space that sets copying and deleting apart, and the line in it.
const GAP: f32 = 11.0;
/// From the pointer, so that nothing is pointed at yet.
const BESIDE: f32 = 14.0;
/// Between the menu and what a row opened.
const BETWEEN: f32 = 4.0;
/// How far the pointer goes before it's told where it's heading, and how long it rests on
/// another row before that takes over, seconds.
const HEADING: f32 = 6.0;
const RESTS: f64 = 0.25;
/// The icon on a selected screen, and how far around it a press still counts.
const LINK: f32 = 28.0;
const LINK_REACH: f32 = 22.0;

/// Where it's open, and which of its sections is.
#[derive(Debug, Clone, Copy)]
pub struct Open {
    pub at: Pos2,
    section: Option<Section>,
    /// Where the pointer's way began that's looked at, and when it has rested on another row.
    from: Option<Pos2>,
    rests: Option<f64>,
}

/// The rows that are kept apart, to keep the menu short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Arrange,
    Transform,
    Picture,
    Motion,
}

enum Does {
    Run(Command),
    Open(Section),
}

struct Row {
    icon: Option<Icon>,
    text: &'static str,
    /// What it is now.
    value: Option<String>,
    does: Does,
    /// A gap goes before it.
    apart: bool,
}

fn row(icon: Icon, text: &'static str, command: Command) -> Row {
    Row {
        icon: Some(icon),
        text,
        value: None,
        does: Does::Run(command),
        apart: false,
    }
}

fn opens(icon: Icon, text: &'static str, section: Section) -> Row {
    Row {
        does: Does::Open(section),
        ..row(icon, text, Command::Escape)
    }
}

fn first(row: Row) -> Row {
    Row { apart: true, ..row }
}

/// Where it is and how it goes; then what else can be done with it; then copying it, and
/// deleting last.
fn rows(app: &App) -> Vec<Row> {
    let mut rows = vec![opens(Icon::BringToFront, "arrange", Section::Arrange)];
    if app.board.can_scale() {
        rows.push(opens(Icon::AreaCustom, "transform", Section::Transform));
    }
    if let Some((now, _)) = app.board.motions() {
        rows.push(Row {
            value: Some(app.i18n.t(motion(now))),
            ..opens(Icon::Activity, "motion", Section::Motion)
        });
    }
    let (icon, text) = if app.board.all_selected(|o| o.traits.locked) {
        (Icon::Unlocked, "unlock")
    } else {
        (Icon::Locked, "lock")
    };
    rows.push(row(icon, text, Command::Lock));
    let mut deeds = deeds(app).into_iter();
    rows.extend(deeds.next().map(first));
    rows.extend(deeds);
    rows.push(first(row(Icon::Copy, "duplicate", Command::Duplicate)));
    rows.push(row(Icon::TrashCan, "delete", Command::Delete));
    rows
}

/// What can be done with only some objects.
fn deeds(app: &App) -> Vec<Row> {
    let mut rows = Vec::new();
    if app.board.can_reroll() {
        rows.push(row(Icon::Renew, "reroll", Command::Reroll));
    }
    if let Some(lift) = app.board.selected_lift() {
        rows.push(if lift < 0.5 {
            row(Icon::ArrowUp, "raise", Command::Lift)
        } else {
            row(Icon::ArrowDown, "lower", Command::Lift)
        });
    }
    if app.board.can_stand_up() {
        rows.push(row(Icon::RotateClockwise, "stand-up", Command::StandUp));
    }
    if app.board.has_picture_selected() {
        rows.push(opens(Icon::Image, "picture", Section::Picture));
    }
    if let Some(o) = app.board.only_selected() {
        match &o.shape {
            Shape::Text { .. } => {
                rows.push(row(Icon::Txt, "edit-text", Command::Reword(o.id)));
            }
            Shape::Model(model) if model.text().is_some() => {
                rows.push(row(Icon::Txt, "edit-text", Command::Reword(o.id)));
            }
            Shape::Note { .. } => {
                rows.push(row(
                    Icon::TextCreation,
                    "edit-text",
                    Command::WriteNote(o.id),
                ));
            }
            Shape::Rect { .. } => {
                rows.push(row(Icon::Screen, "make-screen", Command::Screen));
            }
            Shape::Screen { .. } => {
                let b = o.shape.frame();
                rows.push(Row {
                    value: size::proportions(pt(b.width(), b.height())),
                    ..row(Icon::Screen, "next-proportions", Command::Screen)
                });
            }
            _ => {}
        }
    }
    if app.board.selection().len() > 1 {
        let text = if app.board.is_group_selected() {
            "ungroup"
        } else {
            "group"
        };
        rows.push(row(Icon::GroupObjects, text, Command::Group));
    }
    rows
}

fn inner_rows(app: &App, section: Section) -> Vec<Row> {
    match section {
        Section::Arrange => {
            let order = |icon, text, order| row(icon, text, Command::Order(order));
            vec![
                order(Icon::BringToFront, "bring-to-front", Order::Front),
                order(Icon::BringForward, "bring-forward", Order::Forward),
                order(Icon::SendBackward, "send-backward", Order::Backward),
                order(Icon::SendToBack, "send-to-back", Order::Back),
            ]
        }
        Section::Transform => {
            let flip = |icon, text, vertical| row(icon, text, Command::Flip { vertical });
            let handle = |icon, text, way| row(icon, text, Command::Handle(way));
            let mut rows = vec![
                flip(Icon::ReflectHorizontal, "flip-horizontal", false),
                flip(Icon::ReflectVertical, "flip-vertical", true),
                handle(Icon::Scale, "way-scale", Way::Scale),
                handle(Icon::RotateClockwise, "way-rotate", Way::Rotate),
            ];
            if app.board.can_handle(Way::Pivot) {
                rows.push(handle(Icon::Rotate, "way-pivot", Way::Pivot));
            }
            rows
        }
        Section::Picture => {
            let (icon, text) = if app.board.all_selected(|o| o.traits.paused) {
                (Icon::Play, "let-move")
            } else {
                (Icon::PauseFilled, "pause")
            };
            let mut rows = vec![
                row(Icon::CutOut, "remove-background", Command::RemoveBackground),
                row(icon, text, Command::Pause),
            ];
            if let Some(o) = app.board.only_selected() {
                let known = Command::Tool(Tool::Known(o.id));
                rows.push(row(Icon::RulerAlt, "known-length", known));
                rows.push(row(Icon::Image, "as-background", Command::AsBackground));
            }
            rows
        }
        Section::Motion => {
            let (_, all) = app.board.motions().unwrap_or_default();
            let rows = all.into_iter().map(|m| Row {
                icon: None,
                ..row(Icon::Activity, motion(m), Command::Motion(m))
            });
            rows.collect()
        }
    }
}

/// What it does while the drawing plays.
fn motion(motion: Motion) -> &'static str {
    match motion {
        Motion::Fixed => "motion-fixed",
        Motion::Loose => "motion-loose",
        Motion::Hinge(_) => "motion-hinge",
        Motion::Motor(_) => "motion-motor",
        Motion::Slider => "motion-slider",
        Motion::Propeller => "motion-propeller",
        Motion::Spring => "motion-spring",
        Motion::Rope => "motion-rope",
    }
}

/// Opens it beside the pointer, for the selection.
pub fn open(app: &mut App) {
    app.menu = app.pointer.map(|at| Open {
        at,
        section: None,
        from: None,
        rests: None,
    });
}

pub fn close(app: &mut App) {
    if app.menu.take().is_some() {
        app.board.leave_selection();
    }
}

/// Rows with their places in the window.
struct Placed {
    rows: Vec<Row>,
    all: Rect,
    places: Vec<Rect>,
}

impl Placed {
    /// The row at `at`, and its place.
    fn row(&self, at: Pos2) -> Option<(&Row, Rect)> {
        let mut rows = self.rows.iter().zip(self.places.iter().copied());
        rows.find(|(_, place)| place.contains(at))
    }
}

/// How large the menu is for all its texts to be on one line, in the puck's units.
fn size(app: &App, ctx: &Context, rows: &[Row]) -> Vec2 {
    let long = |text: String, size: f32| {
        let font = FontId::proportional(size);
        ctx.fonts_mut(|f| f.layout_no_wrap(text, font, theme::DIAL).size().x)
    };
    let wide = |row: &Row| {
        let value = row.value.clone().map_or(0.0, |v| APART + long(v, VALUE));
        let arrow = match row.does {
            Does::Open(_) => PAD + ARROW,
            Does::Run(_) => 0.0,
        };
        PAD + ICON + 2.0 * PAD + long(app.i18n.t(row.text), TEXT) + value + arrow + PAD
    };
    let gaps = rows.iter().filter(|r| r.apart).count() as f32 * GAP;
    let wide = rows.iter().map(wide).fold(0.0, f32::max).ceil();
    vec2(wide, HIGH * rows.len() as f32 + gaps) + Vec2::splat(2.0 * PAD)
}

/// Rows from `min` down, `size` large with everything around them.
fn put(rows: Vec<Row>, min: Pos2, size: Vec2, scale: f32) -> Placed {
    let mut top = min + Vec2::splat(PAD * scale);
    let row = vec2(size.x - 2.0 * PAD * scale, HIGH * scale);
    let places = rows
        .iter()
        .map(|r| {
            if r.apart {
                top.y += GAP * scale;
            }
            let place = Rect::from_min_size(top, row);
            top.y += row.y;
            place
        })
        .collect();
    Placed {
        rows,
        all: Rect::from_min_size(min, size),
        places,
    }
}

/// The menu, and what one of its rows opened, with the scale: as large as the puck, or as
/// fits the window.
fn placed(app: &App, ctx: &Context, open: Open, window: Rect) -> (Placed, Option<Placed>, f32) {
    let rows = rows(app);
    let of = |r: &Row| matches!(r.does, Does::Open(s) if open.section == Some(s));
    let opened = rows.iter().position(of);
    let inner = opened.and(open.section).map(|s| inner_rows(app, s));
    let own = size(app, ctx, &rows);
    // As large whatever is open.
    let high = [
        Section::Arrange,
        Section::Transform,
        Section::Picture,
        Section::Motion,
    ]
    .map(|s| HIGH * inner_rows(app, s).len() as f32 + 2.0 * PAD);
    let high = high.into_iter().fold(own.y, f32::max);
    let scale = app.puck.unit(window).min(window.height() / high);
    let fit = |min: Pos2, size: Vec2| min.clamp(window.min, (window.max - size).max(window.min));
    let own = own * scale;
    let menu = put(
        rows,
        fit(pos2(open.at.x + BESIDE * scale, open.at.y), own),
        own,
        scale,
    );
    let fan = opened.zip(inner).map(|(i, inner)| {
        let size = size(app, ctx, &inner) * scale;
        let right = menu.all.right() + BETWEEN * scale;
        let left = menu.all.left() - BETWEEN * scale - size.x;
        let x = if right + size.x <= window.right() {
            right
        } else {
            left
        };
        let y = menu.places[i].top() - PAD * scale;
        put(inner, fit(pos2(x, y), size), size, scale)
    });
    (menu, fan, scale)
}

/// Opens what the pointer is on. While it heads for what's open, that stays, though the way
/// leads over other rows; it gives way when the pointer turns elsewhere or rests.
fn follow(open: &mut Open, menu: &Placed, fan: Option<&Placed>, at: Pos2, time: f64) {
    let on = menu.row(at).map(|(row, _)| match row.does {
        Does::Open(section) => Some(section),
        Does::Run(_) => None,
    });
    let is_there = fan.is_some_and(|f| f.all.contains(at));
    let Some(section) = on.filter(|s| !is_there && *s != open.section) else {
        if on.is_some() || is_there {
            (open.from, open.rests) = (Some(at), None);
        }
        return;
    };
    let from = open.from.unwrap_or(at);
    let is_far = from.distance(at) >= HEADING;
    let is_toward = fan.is_some_and(|f| {
        let side = if f.all.left() > menu.all.left() {
            f.all.left()
        } else {
            f.all.right()
        };
        let p = |p: Pos2| pt(f64::from(p.x), f64::from(p.y));
        let ends = [f.all.top(), f.all.bottom()].map(|y| p(pos2(side, y)));
        is_within([p(from), ends[0], ends[1]], p(at))
    });
    let has_rested = open.rests.is_some_and(|until| time >= until);
    if fan.is_none() || has_rested || is_far && !is_toward {
        (open.section, open.from, open.rests) = (section, Some(at), None);
        return;
    }
    if is_far {
        open.from = Some(at);
    }
    if is_far || open.rests.is_none() {
        open.rests = Some(time + RESTS);
    }
}

/// Does what's asked of it this frame; gives whether it has the pointer, which then isn't
/// the canvas's.
pub fn input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    if link_input(app, ui, window) {
        return true;
    }
    let Some(mut open) = app.menu else {
        return false;
    };
    if app.board.selection().is_empty() {
        close(app);
        return true;
    }
    let ctx = ui.ctx();
    let (menu, fan, _) = placed(app, ctx, open, window);
    let time = ui.input(|i| i.time);
    if let Some(at) = ctx.pointer_latest_pos() {
        follow(&mut open, &menu, fan.as_ref(), at, time);
        app.menu = Some(open);
        if let Some(until) = open.rests {
            ctx.request_repaint_after_secs((until - time).max(0.0) as f32);
        }
    }
    for e in ui.input(|i| i.events.clone()) {
        let Event::PointerButton {
            pos,
            button,
            pressed: true,
            ..
        } = e
        else {
            continue;
        };
        // What was in sight when it was pressed.
        let on = [fan.as_ref(), Some(&menu)]
            .into_iter()
            .flatten()
            .find(|m| m.all.contains(pos));
        let Some(on) = on else {
            close(app);
            break;
        };
        let row = on.row(pos).filter(|_| button == PointerButton::Primary);
        let Some((row, _)) = row else {
            continue;
        };
        match &row.does {
            Does::Open(section) => {
                app.menu = Some(Open {
                    section: Some(*section),
                    from: Some(pos),
                    rests: None,
                    ..open
                });
                // The rows are others now.
                break;
            }
            Does::Run(command) if app.state(command).1 => {
                app.run(ui.ctx(), command.clone());
                // A step is often wanted several times over.
                if !matches!(
                    command,
                    Command::Order(Order::Forward | Order::Backward)
                        | Command::Motion(_)
                        | Command::Reroll
                        | Command::StandUp
                        | Command::Screen
                ) {
                    close(app);
                }
                break;
            }
            Does::Run(_) => {}
        }
    }
    true
}

pub fn show(app: &App, ui: &Ui, window: Rect) {
    link_icon(app, ui, window);
    let Some(open) = app.menu else {
        return;
    };
    ui.ctx().set_cursor_icon(CursorIcon::Default);
    if app.board.selection().is_empty() {
        return;
    }
    let (menu, fan, scale) = placed(app, ui.ctx(), open, window);
    let painter = ui
        .ctx()
        .layer_painter(LayerId::new(Layer::Middle, Id::unique("menu")));
    paint(app, &painter, &menu, open.section, scale);
    if let Some(fan) = fan {
        paint(app, &painter, &fan, None, scale);
    }
}

/// One of its two parts; `opened` is the row that opened the other.
fn paint(app: &App, painter: &Painter, menu: &Placed, opened: Option<Section>, scale: f32) {
    let pointer = painter.ctx().pointer_latest_pos();
    let corner = CORNER * scale;
    painter.rect(
        menu.all,
        corner + PAD * scale,
        theme::PANEL,
        Stroke::new(1.0, theme::EDGE),
        StrokeKind::Inside,
    );
    for (row, place) in menu.rows.iter().zip(&menu.places) {
        if row.apart {
            let y = place.top() - GAP * scale / 2.0;
            let ends = place.shrink(PAD * scale).x_range();
            painter.hline(ends, y, Stroke::new(1.0, theme::LINE));
        }
        let (is_on, is_able) = match &row.does {
            Does::Run(command) => app.state(command),
            Does::Open(_) => (false, true),
        };
        let is_open = matches!(row.does, Does::Open(s) if opened == Some(s));
        let is_hot = is_open || is_able && pointer.is_some_and(|p| place.contains(p));
        if is_hot {
            painter.rect_filled(*place, corner, theme::DIAL);
        }
        let color = match (is_hot, is_able) {
            (true, _) => theme::CANVAS,
            (_, false) => theme::OFF,
            _ => theme::DIAL,
        };
        let side = ICON * scale;
        let icon = place.left_center() + vec2(PAD * scale + side / 2.0, 0.0);
        let square = |at, side| Rect::from_center_size(at, Vec2::splat(side));
        if let Some(face) = row.icon {
            face.paint(painter, square(icon, side), color);
        } else if is_on {
            painter.circle_filled(icon, DOT * scale, color);
        }
        painter.text(
            icon + vec2(side / 2.0 + 2.0 * PAD * scale, 0.0),
            Align2::LEFT_CENTER,
            app.i18n.t(row.text),
            FontId::proportional(TEXT * scale),
            color,
        );
        let mut end = place.right_center() - vec2(PAD * scale, 0.0);
        if let Does::Open(_) = row.does {
            let side = ARROW * scale;
            let at = end - vec2(side / 2.0, 0.0);
            Icon::ChevronRight.paint(painter, square(at, side), color);
            end.x -= side + PAD * scale;
        }
        if let Some(value) = &row.value {
            let color = if is_hot { color } else { theme::TEXT2 };
            let font = FontId::proportional(VALUE * scale);
            painter.text(end, Align2::RIGHT_CENTER, value, font, color);
        }
    }
}

/// Whether it can show what Seraphim does.
fn is_screen(o: &Object) -> bool {
    match &o.shape {
        Shape::Screen { .. } => true,
        Shape::Model(model) => model.kind() == Kind::Monitor,
        _ => false,
    }
}

/// Where the icon is that connects the selected screen, and which that is.
fn link_place<'a>(app: &'a App, ctx: &Context) -> Option<(&'a Object, Pos2)> {
    let is_free = app.board.handling().is_none()
        && !app.board.is_dragging()
        && !app.panning
        && !app.puck.is_open();
    let o = app
        .board
        .only_selected()
        .filter(|o| is_free && is_screen(o))?;
    Some((o, canvas::screen_middle(app, ctx, o)))
}

/// Connects the selected screen, or disconnects it, when its icon is clicked.
fn link_input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    let ctx = ui.ctx();
    let Some((_, at)) = link_place(app, ctx) else {
        return false;
    };
    let is_covered = app.menu.is_some_and(|open| {
        let (menu, fan, _) = placed(app, ctx, open, window);
        menu.all.contains(at) || fan.is_some_and(|f| f.all.contains(at))
    });
    let reach = LINK_REACH * app.puck.unit(window);
    let is_pressed = ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(e, Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } if pos.distance(at) <= reach)
        })
    });
    if !is_pressed || is_covered {
        return false;
    }
    app.run(ctx, Command::Link);
    close(app);
    true
}

fn link_icon(app: &App, ui: &Ui, window: Rect) {
    let ctx = ui.ctx();
    let Some((o, at)) = link_place(app, ctx) else {
        return;
    };
    let (icon, tip) = if app.links.has(o) {
        (Icon::Unlink, "unlink")
    } else {
        (Icon::Link, "link")
    };
    let scale = app.puck.unit(window);
    let around = |side: f32| Rect::from_center_size(at, Vec2::splat(side * scale));
    let id = Id::unique("link icon");
    let resp = ui.interact(around(2.0 * LINK_REACH), id, Sense::hover());
    let mut color: Color32 = theme::TEXT;
    if resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
        color = theme::ACCENT;
        resp.on_hover_text(app.i18n.t(tip));
    }
    icon.paint(ui.painter(), around(LINK), color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_row_opened_stays_while_the_pointer_heads_for_it() {
        let rows = || {
            vec![
                opens(Icon::Copy, "arrange", Section::Arrange),
                opens(Icon::Copy, "transform", Section::Transform),
                row(Icon::Copy, "lock", Command::Lock),
            ]
        };
        let menu = put(rows(), pos2(0.0, 0.0), vec2(200.0, 132.0), 1.0);
        let fan = put(rows(), pos2(204.0, 0.0), vec2(200.0, 132.0), 1.0);
        let mut open = Open {
            at: Pos2::ZERO,
            section: None,
            from: None,
            rests: None,
        };
        follow(&mut open, &menu, None, pos2(100.0, 20.0), 0.0);
        assert_eq!(open.section, Some(Section::Arrange));
        // Slanting over the next row, to the last choice.
        for i in 1..=10 {
            let part = i as f32 / 10.0;
            let at = pos2(100.0, 20.0).lerp(pos2(230.0, 110.0), part);
            follow(&mut open, &menu, Some(&fan), at, f64::from(part) * 0.1);
            assert_eq!(open.section, Some(Section::Arrange), "{at:?}");
        }
        // Straight down.
        let mut down = open;
        follow(&mut down, &menu, Some(&fan), pos2(100.0, 20.0), 1.0);
        follow(&mut down, &menu, Some(&fan), pos2(98.0, 60.0), 1.1);
        assert_eq!(down.section, Some(Section::Transform));
        // Resting on the way.
        follow(&mut open, &menu, Some(&fan), pos2(100.0, 35.0), 2.0);
        for time in [2.1, 2.2, 2.5] {
            follow(&mut open, &menu, Some(&fan), pos2(120.0, 50.0), time);
        }
        assert_eq!(open.section, Some(Section::Transform));
    }
}
