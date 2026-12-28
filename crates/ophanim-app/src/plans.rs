//! Plans: a PDF dropped on the window. A box shows its pages one at a time and asks for the
//! scale; the page is then laid behind the drawing, as large as what it shows is.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use egui::{Color32, Context, Key, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, pos2, vec2};
use ophanim_core::geom::pt;
use ophanim_core::mesh::View;
use ophanim_core::plan;

use crate::app::App;
use crate::dialog::{self, Buttons};
use crate::pictures::{self, Page, Reading, Refused, Sheets};
use crate::{canvas, theme};

/// The part of the window's height that a page is shown at.
const PAGE_PART: f32 = 0.35;
/// Room for a scale.
const SCALE_WIDE: f32 = 72.0;

#[derive(Default)]
pub struct Plans {
    open: Option<Open>,
    waiting: VecDeque<PathBuf>,
    /// The scale, as typed or picked last: many plans of a house have the same.
    scale: String,
}

/// The file the box is about.
struct Open {
    path: PathBuf,
    sheets: Result<Sheets, Reading<Sheets>>,
    /// The page that's shown, counted from nothing.
    at: usize,
    page: Result<Result<Page, Refused>, Option<Reading<Page>>>,
}

enum Answer {
    Place,
    Measure,
    Cancel,
    Page(usize),
}

impl Plans {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }
}

/// Opens the box for a PDF, once nothing else is open.
pub fn start(app: &mut App, path: PathBuf) {
    app.plans.waiting.push_back(path);
}

/// Opens the box for the next one that waits.
fn next(app: &mut App, ctx: &Context) {
    if app.plans.is_open() || app.is_busy() || app.words.is_some() {
        return;
    }
    let Some(path) = app.plans.waiting.pop_front() else {
        return;
    };
    if app.plans.scale.is_empty() {
        app.plans.scale = written(plan::SCALES[1]);
    }
    match pictures::sheets(ctx, path.clone()) {
        Ok(reading) => {
            // One box at a time.
            app.panel = None;
            app.plans.open = Some(Open {
                path,
                sheets: Err(reading),
                at: 0,
                page: Err(None),
            });
        }
        Err(_) => app.say_refused(&path, Refused::Unreadable),
    }
}

impl Open {
    fn turn(&mut self, ctx: &Context, to: usize) {
        self.at = to;
        if let Ok(sheets) = &self.sheets {
            // The one before is given up.
            self.page = pictures::page(ctx, Arc::clone(&sheets.pdf), to)
                .map_or(Ok(Err(Refused::Unreadable)), |reading| Err(Some(reading)));
        }
    }

    /// Takes what was read meanwhile, or says why the file can't be.
    fn poll(&mut self, ctx: &Context) -> Result<(), Refused> {
        if let Err(reading) = &self.sheets
            && let Some(read) = reading.poll(ctx)
        {
            self.sheets = Ok(read?);
            self.turn(ctx, 0);
        }
        if let Err(Some(reading)) = &self.page
            && let Some(read) = reading.poll(ctx)
        {
            self.page = Ok(read);
        }
        Ok(())
    }

    fn page(&self) -> Option<&Page> {
        self.page.as_ref().ok()?.as_ref().ok()
    }
}

fn written(scale: f64) -> String {
    format!("1:{scale}")
}

pub fn show(app: &mut App, ctx: &Context) {
    next(app, ctx);
    // These can't wait, and this can.
    if app.is_asked() {
        return;
    }
    let Some(mut open) = app.plans.open.take() else {
        return;
    };
    if let Err(why) = open.poll(ctx) {
        app.say_refused(&open.path, why);
        return;
    }
    let escape = ctx.input(|i| i.key_pressed(Key::Escape));
    let title = app.i18n.t("plan-title");
    let answer = dialog::show(ctx, "plan", &title, dialog::MEDIUM, |ui| {
        ask(app, ui, &open)
    });
    if escape {
        return;
    }
    match answer {
        Some(Answer::Cancel) => return,
        Some(Answer::Page(page)) => open.turn(ctx, page),
        Some(Answer::Place) => {
            place(app, ctx, open, true);
            return;
        }
        Some(Answer::Measure) => {
            place(app, ctx, open, false);
            return;
        }
        None => {}
    }
    app.plans.open = Some(open);
}

fn place(app: &mut App, ctx: &Context, open: Open, is_known: bool) {
    let Ok(Ok(page)) = open.page else {
        return;
    };
    let size = plan::scale(&app.plans.scale).and_then(|s| plan::real(page.paper, s));
    app.playing = None;
    let size = size.filter(|_| is_known);
    app.end_tipping();
    app.look_from(ctx, View::Above);
    app.end_tipping();
    canvas::place_plan(app, page, size, ctx.pixels_per_point());
}

/// What's in the box.
fn ask(app: &mut App, ui: &mut Ui, open: &Open) -> Buttons<Answer> {
    let mut turned = None;
    look(app, ui, open.page.as_ref().ok());
    let page = open.page();
    let t = |id| app.i18n.t(id);
    if let Some(sheets) = open.sheets.as_ref().ok().filter(|s| s.count > 1) {
        ui.add_space(4.0);
        dialog::row(ui, |ui| {
            let is_first = open.at == 0;
            let previous = egui::Button::new(t("plan-previous"));
            if ui.add_enabled(!is_first, previous).clicked() {
                turned = Some(open.at - 1);
            }
            let next = egui::Button::new(t("plan-next"));
            if ui.add_enabled(open.at + 1 < sheets.count, next).clicked() {
                turned = Some(open.at + 1);
            }
            let args = [
                ("n", (open.at + 1).to_string().into()),
                ("of", sheets.count.to_string().into()),
            ];
            ui.colored_label(theme::TEXT2, app.i18n.t_args("plan-page", &args));
        });
    }
    ui.add_space(4.0);
    dialog::choice(ui, t("type-scale"), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let was = plan::scale(&app.plans.scale);
        let mut now = was;
        for scale in plan::SCALES {
            dialog::pick(ui, &mut now, Some(scale), written(scale));
        }
        if let Some(scale) = now.filter(|_| now != was) {
            app.plans.scale = written(scale);
        }
    });
    dialog::choice(ui, String::new(), |ui| {
        ui.add(TextEdit::singleline(&mut app.plans.scale).desired_width(SCALE_WIDE));
        let Some(page) = page else {
            return;
        };
        let size = plan::scale(&app.plans.scale).and_then(|s| plan::real(page.paper, s));
        match size {
            Some(size) => {
                let unit = app.board.unit;
                let size = format!("{} × {}", unit.text(size.x), unit.text(size.y));
                ui.colored_label(theme::TEXT2, size);
            }
            None => {
                ui.colored_label(theme::WARNING, t("type-no-sense"));
            }
        }
    });
    dialog::tip(ui, 2, |ui| {
        ui.colored_label(theme::TEXT2, t("plan-tip"));
    });
    let has_size = page.is_some_and(|p| {
        let scale = plan::scale(&app.plans.scale);
        scale.and_then(|s| plan::real(p.paper, s)).is_some()
    });
    let buttons = Buttons::new(t("close"), Answer::Cancel)
        .main(t("plan-place"), Answer::Place, has_size)
        .then_if(t("known-length"), Answer::Measure, page.is_some())
        .then(t("cancel"), Answer::Cancel);
    match turned {
        Some(page) => buttons.answered(Answer::Page(page)),
        None => buttons,
    }
}

/// The page, or why there's none. Its room is there from the start, so that nothing moves.
fn look(app: &mut App, ui: &mut Ui, page: Option<&Result<Page, Refused>>) {
    let high = ui.ctx().content_rect().height() * PAGE_PART;
    let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    let say = |id: &str, color| {
        ui.painter().text(
            room.center(),
            egui::Align2::CENTER_CENTER,
            app.i18n.t(id),
            egui::TextStyle::Body.resolve(ui.style()),
            color,
        );
    };
    let page = match page {
        None => return say("plan-reading", theme::TEXT2),
        Some(Err(why)) => {
            let id = match why {
                Refused::TooLarge | Refused::TooSlow => "plan-too-detailed",
                _ => "plan-page-unreadable",
            };
            return say(id, theme::WARNING);
        }
        Some(Ok(page)) => page,
    };
    let size = pt(f64::from(room.width()), f64::from(room.height()));
    let k = (size.x / page.paper.x).min(size.y / page.paper.y);
    let size = page.paper * k;
    let at = Rect::from_center_size(room.center(), vec2(size.x as f32, size.y as f32));
    let px = size.x.max(size.y) * f64::from(ui.ctx().pixels_per_point());
    let key = (page.id, page.inverted);
    // It may be on the canvas already, larger: that's fine here too.
    let px = px.max(app.pictures.level(key));
    if let Some(texture) = app.pictures.texture(ui.ctx(), key, &page.svg, px, false) {
        let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(texture.id(), at, all, Color32::WHITE);
    }
    let line = Stroke::new(1.0, theme::LINE);
    ui.painter().rect_stroke(at, 0.0, line, StrokeKind::Inside);
}
