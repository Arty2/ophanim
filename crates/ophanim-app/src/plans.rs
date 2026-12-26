//! Plans: a PDF dropped on the window. A box shows its pages one at a time and asks for the
//! scale; the page is then laid behind the drawing, as large as what it shows is.

use std::path::PathBuf;
use std::sync::Arc;

use egui::{Color32, Context, Key, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, pos2, vec2};
use ophanim_core::geom::pt;
use ophanim_core::plan;

use crate::app::App;
use crate::dialog::{self, Buttons};
use crate::pictures::{self, Refused, Sheet, SheetJob, Source};
use crate::{canvas, theme};

/// The part of the window's height that a page is shown at.
const PAGE_PART: f32 = 0.35;
/// Room for a scale.
const SCALE_WIDE: f32 = 72.0;

#[derive(Default)]
pub struct Plans {
    open: Option<Open>,
    /// The scale, as typed or picked last: many plans of a house have the same.
    scale: String,
}

/// The file the box is about.
struct Open {
    path: PathBuf,
    page: usize,
    job: Option<SheetJob>,
    sheet: Option<Sheet>,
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

/// Opens the box for a PDF.
pub fn start(app: &mut App, ctx: &Context, path: PathBuf) {
    if app.plans.scale.is_empty() {
        app.plans.scale = written(plan::SCALES[1]);
    }
    match pictures::sheet(ctx, Source::File(path.clone()), 0) {
        Ok(job) => {
            // One box at a time.
            app.panel = None;
            app.plans.open = Some(Open {
                path,
                page: 0,
                job: Some(job),
                sheet: None,
            });
        }
        Err(_) => app.say_refused(&path, Refused::Unreadable),
    }
}

fn written(scale: f64) -> String {
    format!("1:{scale}")
}

pub fn show(app: &mut App, ctx: &Context) {
    let Some(mut open) = app.plans.open.take() else {
        return;
    };
    if let Some(done) = open.job.as_ref().and_then(|job| job.poll(ctx)) {
        open.job = None;
        match (done, &mut open.sheet) {
            (Ok(sheet), _) => open.sheet = Some(sheet),
            // The others can still be looked at.
            (Err(why), Some(sheet)) => sheet.page = Err(why),
            (Err(why), None) => {
                app.say_refused(&open.path, why);
                return;
            }
        }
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
        Some(Answer::Page(page)) => {
            if let Some(sheet) = &open.sheet {
                let pdf = Arc::clone(&sheet.pdf);
                // The one before is given up.
                open.job = pictures::sheet(ctx, Source::Read(pdf), page).ok();
                open.page = page;
            }
        }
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
    let Some(Ok(page)) = open.sheet.map(|s| s.page) else {
        return;
    };
    let size = plan::scale(&app.plans.scale).and_then(|s| plan::real(page.paper, s));
    app.playing = None;
    let size = size.filter(|_| is_known);
    canvas::place_plan(app, page, size, ctx.pixels_per_point());
}

/// What's in the box.
fn ask(app: &mut App, ui: &mut Ui, open: &Open) -> Buttons<Answer> {
    let mut turned = None;
    let page = match &open.sheet {
        Some(sheet) if open.job.is_none() => Some(&sheet.page),
        _ => None,
    };
    look(app, ui, page);
    let t = |id| app.i18n.t(id);
    if let Some(sheet) = open.sheet.as_ref().filter(|s| s.of > 1) {
        ui.add_space(4.0);
        dialog::row(ui, |ui| {
            let is_first = open.page == 0;
            let previous = egui::Button::new(t("plan-previous"));
            if ui.add_enabled(!is_first, previous).clicked() {
                turned = Some(open.page - 1);
            }
            let next = egui::Button::new(t("plan-next"));
            if ui.add_enabled(open.page + 1 < sheet.of, next).clicked() {
                turned = Some(open.page + 1);
            }
            let args = [
                ("n", (open.page + 1).to_string().into()),
                ("of", sheet.of.to_string().into()),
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
        let Some(Ok(page)) = page else {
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
    let page = page.and_then(|p| p.as_ref().ok());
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
fn look(app: &mut App, ui: &mut Ui, page: Option<&Result<pictures::Page, Refused>>) {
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
                Refused::TooLarge => "plan-too-detailed",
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
    if let Some(texture) = app.pictures.texture(ui.ctx(), key, &page.svg, px, false) {
        let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(texture.id(), at, all, Color32::WHITE);
    }
    let line = Stroke::new(1.0, theme::LINE);
    ui.painter().rect_stroke(at, 0.0, line, StrokeKind::Inside);
}
