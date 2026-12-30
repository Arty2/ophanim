//! A sheet of paper and an L-shaped square at their real size, whatever the view shows, to hold
//! real ones against and to drag about. They lie over the drawing and aren't part of it.

use egui::{
    Align2, Area, Button, Context, Event, FontId, Id, Order, PointerButton, Pos2, Stroke,
    StrokeKind,
};
use egui::{CursorIcon, Painter, Rect, Shape, Ui};
use ophanim_core::geom::{Pt, pt};
use ophanim_core::square::{self, End, Measure};
use ophanim_core::units::{self, Unit};
use ophanim_core::view::View;

use crate::app::App;
use crate::canvas::{self, Map};
use crate::notes;
use crate::panels::unit_name;
use crate::theme;

const LINE: f32 = 2.0;
const MARK: f32 = 1.25;
const TEXT: f32 = 16.0;
/// How large the dots are that an arm is dragged by, points.
const KNOB: f32 = 4.0;
/// From the top left, points: under the logo's two rows, where nothing stands on the floor.
const EXIT_AT: [f32; 2] = [12.0, 80.0];
/// How near a press takes one, points.
const REACH: f32 = 6.0;
/// From the window's edges and between the two at first, points.
const FROM: f64 = 32.0;

/// Where they are, millimetres on the wall from the window's bottom left; `None` until they're
/// moved.
#[derive(Debug, Default)]
pub struct Real {
    /// Which of them show.
    pub has_paper: bool,
    pub has_square: bool,
    square: Option<Pt>,
    /// How long the square's long arm was made; `None` for the longest that fits.
    long: Option<f64>,
    sheet: Option<Pt>,
    /// What's dragged, and from the pointer to it.
    held: Option<(Which, Pt)>,
}

impl Real {
    /// Whether any of them shows.
    pub fn is_on(&self) -> bool {
        self.has_paper || self.has_square
    }

    /// Shows both, or neither.
    pub fn show_all(&mut self, is_on: bool) {
        (self.has_paper, self.has_square) = (is_on, is_on);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Which {
    Square,
    /// An end of the square, which makes it larger or smaller.
    End(End),
    Sheet,
}

impl Which {
    /// The pointer over it: this hand, or arrows where it's made larger or smaller.
    fn cursor(self, hand: CursorIcon) -> CursorIcon {
        match self {
            Self::Square | Self::Sheet => hand,
            Self::End(End::Long) => CursorIcon::ResizeHorizontal,
            Self::End(End::Upright) => CursorIcon::ResizeVertical,
        }
    }
}

/// Both as they are now.
struct Placed {
    map: Map,
    measure: Measure,
    /// How long the square's long arm is.
    long: f64,
    /// Its corner.
    square: Pt,
    has_square: bool,
    /// The sheet's top left; `None` where one doesn't fit, or shouldn't show.
    sheet: Option<Pt>,
    /// Millimetres in a point.
    mm: f64,
}

fn placed(app: &App, ui: &Ui, window: Rect) -> Placed {
    let map = canvas::map(app, ui.ctx()).with_view(View::new(app.screen.mm_per_px()));
    let mm = app.screen.mm_per_px() * f64::from(ui.ctx().pixels_per_point());
    let all = pt(window.width().into(), window.height().into()) * mm;
    let measure = Measure::from(app.board.unit);
    let from = FROM * mm;
    // Smaller than the window: 1 by 0.5 m, or 36 by 18 inches, where there's room.
    let room = all - pt(from, from);
    let long = measure.nearest(app.real.long.unwrap_or(f64::INFINITY), room);
    let paper = measure.paper();
    // All of each stays in the window.
    let within = |p: Pt, high: f64, size: Pt| {
        pt(
            p.x.min(all.x - size.x).max(0.0),
            p.y.max(size.y + high - all.y).min(high),
        )
    };
    // Beside the annotations, where they're open.
    let covered = f64::from(notes::covers(app, ui.ctx(), window)) * mm;
    let square = app.real.square.unwrap_or(pt(covered + from, -from));
    let square = within(square, 0.0, pt(long, long / 2.0));
    let nook = square + pt(1.0, -1.0) * (square::width(long) + from / 2.0) - pt(0.0, paper.y);
    let beside = square + pt(long + from / 2.0, -paper.y);
    let fits_nook = square::width(long) + from / 2.0 + paper.x <= long;
    let sheet = app
        .real
        .sheet
        .unwrap_or(if fits_nook { nook } else { beside });
    let has_room = paper.x <= all.x && paper.y <= all.y;
    Placed {
        map,
        measure,
        long,
        square,
        has_square: app.real.has_square,
        sheet: (has_room && app.real.has_paper).then(|| within(sheet, -paper.y, paper)),
        mm,
    }
}

impl Placed {
    fn at(&self, pos: Pos2) -> Option<(Which, Pt)> {
        let p = self.map.world(pos);
        let near = f64::from(REACH) * self.mm;
        if self.has_square
            && let Some(end) = End::at(self.long, p - self.square, near)
        {
            let middle = self.square + end.middle(self.long);
            return Some((Which::End(end), middle - p));
        }
        if self.has_square && square::is_on(self.long, p - self.square, near) {
            return Some((Which::Square, self.square - p));
        }
        let sheet = self.sheet?;
        let on = p - sheet;
        let paper = self.measure.paper();
        let is_on = (0.0..=paper.x).contains(&on.x) && (0.0..=paper.y).contains(&on.y);
        is_on.then(|| (Which::Sheet, sheet - p))
    }
}

/// Drags them; gives whether they have the pointer, which then isn't the canvas's.
pub fn input(app: &mut App, ui: &Ui, window: Rect) -> bool {
    if !app.real.is_on() {
        app.real.held = None;
        return false;
    }
    if app.board.is_dragging() || app.panning {
        return false;
    }
    let was_held = app.real.held.is_some();
    for e in ui.input(|i| i.events.clone()) {
        match e {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary | PointerButton::Middle,
                pressed,
                ..
            } => {
                let on = pressed.then(|| placed(app, ui, window).at(pos)).flatten();
                app.real.held = on;
            }
            Event::PointerMoved(pos) => {
                if let Some((which, by)) = app.real.held {
                    let was = placed(app, ui, window);
                    let to = was.map.world(pos) + by;
                    match which {
                        Which::Square => app.real.square = Some(to),
                        Which::End(end) => {
                            app.real.long = Some(end.long_for(to - was.square));
                            // It lay beside the square: it stays there.
                            app.real.sheet = was.sheet.or(app.real.sheet);
                        }
                        Which::Sheet => app.real.sheet = Some(to),
                    }
                    // Where it was kept in the window, not where the pointer went. The sheet
                    // stays when the square goes.
                    let now = placed(app, ui, window);
                    app.real.square = Some(now.square);
                    app.real.sheet = now.sheet.or(app.real.sheet);
                }
            }
            _ => {}
        }
    }
    if let Some((which, _)) = app.real.held {
        ui.ctx().set_cursor_icon(which.cursor(CursorIcon::Grabbing));
        return true;
    }
    let pressing = ui.input(|i| i.pointer.any_down());
    let over = ui.ctx().pointer_hover_pos().filter(|_| !pressing);
    let over = over.and_then(|p| placed(app, ui, window).at(p));
    if let Some((which, _)) = over {
        ui.ctx().set_cursor_icon(which.cursor(CursorIcon::Grab));
    }
    was_held || over.is_some()
}

pub fn show(app: &App, ui: &Ui, window: Rect) {
    if !app.real.is_on() {
        return;
    }
    let now = placed(app, ui, window);
    let painter = ui.painter_at(window);
    let line = Stroke::new(LINE, theme::DIAL);
    if let Some(sheet) = now.sheet {
        let on = |p: Pt| now.map.pos(sheet + p);
        let (outline, fold) = square::sheet(now.measure.paper());
        painter.add(Shape::convex_polygon(
            outline.map(on).to_vec(),
            theme::CANVAS,
            line,
        ));
        painter.add(Shape::line(fold.map(on).to_vec(), line));
        // As large as in the sheet's drawing, but not too small to read.
        let size = (64.0 / now.mm) as f32;
        let font = FontId::proportional(size.clamp(TEXT * 0.75, 128.0));
        let (middle, name) = (on(now.measure.paper() * 0.5), now.measure.paper_name());
        painter.text(middle, Align2::CENTER_CENTER, name, font, theme::TEXT);
    }
    if !now.has_square {
        return;
    }
    draw(
        app,
        &painter,
        now.long,
        |p| now.map.pos(now.square + p),
        [theme::DIAL; 2],
    );
    for end in End::ALL {
        let at = now.map.pos(now.square + end.middle(now.long));
        painter.circle_filled(at, KNOB, theme::DIAL);
    }
}

/// While they show, a way to put them away.
pub fn exit(app: &mut App, ctx: &Context) {
    if !app.real.is_on() {
        return;
    }
    Area::new(Id::unique("exit calibration"))
        .order(Order::Foreground)
        .anchor(Align2::LEFT_TOP, EXIT_AT)
        .show(ctx, |ui| {
            // Opaque, so that no line of the drawing shows through it.
            let button = Button::new(app.i18n.t("calibration-exit")).fill(theme::CANVAS);
            if ui.add(button).clicked() {
                app.real.show_all(false);
            }
        });
}

/// How long an arm of the square is, with its unit: `1000 mm`, or `36"`.
pub fn length(app: &App, mm: f64) -> String {
    match app.board.unit {
        Unit::Feet => units::inches(mm),
        unit => unit.text(mm) + &unit_name(unit, &app.i18n),
    }
}

/// The square, with how long its arms are: `on` says where a place of it is in the window. Its
/// long arm and its short one each have a color.
pub fn draw(
    app: &App,
    painter: &Painter,
    long: f64,
    on: impl Fn(Pt) -> Pos2,
    colors: [egui::Color32; 2],
) {
    let outline = square::outline(long);
    let wide = square::width(long);
    // Two pieces, as only what's convex is filled.
    let inner = pt(0.0, -wide);
    for piece in [
        [outline[0], outline[1], outline[2], inner],
        [inner, outline[3], outline[4], outline[5]],
    ] {
        let piece = piece.map(&on).to_vec();
        painter.add(Shape::convex_polygon(piece, theme::CANVAS, Stroke::NONE));
    }
    let [up, along] = colors.map(|color| Stroke::new(LINE, color));
    let arms = [
        (vec![outline[5], outline[0], outline[1], outline[2]], up),
        (vec![outline[2], outline[3], outline[4], outline[5]], along),
    ];
    for (arm, line) in arms {
        painter.add(Shape::line(arm.into_iter().map(&on).collect(), line));
    }
    for [a, b] in Measure::from(app.board.unit).marks(long) {
        painter.line_segment([on(a), on(b)], Stroke::new(MARK, theme::DIAL));
    }
    let name = |mm: f64| length(app, mm);
    let gap = egui::vec2(6.0, 6.0);
    for (at, align, by, text) in [
        (
            outline[1],
            Align2::LEFT_TOP,
            egui::vec2(gap.x, 0.0),
            long / 2.0,
        ),
        (
            outline[3],
            Align2::RIGHT_BOTTOM,
            egui::vec2(0.0, -gap.y),
            long,
        ),
    ] {
        let font = FontId::proportional(TEXT);
        let text = painter.layout_no_wrap(name(text), font, theme::TEXT);
        let place = align.anchor_size(on(at) + by, text.size());
        painter.rect(
            place.expand(2.0),
            0.0,
            theme::CANVAS,
            Stroke::NONE,
            StrokeKind::Middle,
        );
        painter.galley(place.min, text, theme::TEXT);
    }
}
