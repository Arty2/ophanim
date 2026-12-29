//! The settings: a list of sections beside all of them in one scroll, as
//! `design/mockups/settings.html` had it. Everything counts at once and is kept as soon as the
//! pointer is let go.

use std::path::{Path, PathBuf};

use egui::{
    Align, CornerRadius, Rect, RichText, ScrollArea, Sense, Slider, Stroke, Ui, UiBuilder, pos2,
    vec2,
};
use ophanim_core::eye::Perspective;
use ophanim_core::settings::{
    GRAVITIES, GRAVITY_MOST, MAP_LEAST, MAP_MOST, Settings, UI_LEAST, UI_MOST,
};
use ophanim_core::solid::Shader;
use ophanim_core::units::Unit;
use ophanim_core::view;

use crate::app::{App, Command};
use crate::dialog::{self, Buttons};
use crate::i18n::I18n;
use crate::icons::Icon;
use crate::panels::{Panel, Press, length};
use crate::updater::Offer;
use crate::{chrome, debug, theme, tray};

/// The box, the list of sections and a name with its tip, points.
pub const WIDTH: f32 = 760.0;
const LIST: f32 = 170.0;
const NAMES: f32 = 220.0;
/// As high as the box gets, and what's kept free above and below it.
const HIGH: f32 = 520.0;
const AROUND: f32 = 120.0;
/// How high an entry in the list is.
const ENTRY: f32 = 36.0;
/// A section's heading that's so near the top, or above it, is the one that's read.
const READ: f32 = 48.0;
const HEADING: f32 = 20.0;
const GAP: f32 = 8.0;
/// The columns what's beside the names stands in, and what's between two of them; and how many
/// of them a word on a button takes, a short one, and a slider.
const COLUMNS: f32 = 8.0;
const GUTTER: f32 = 6.0;
const WORD: f32 = 2.0;
const SHORT: f32 = 1.0;
const SLIDER: f32 = 6.0;
const LOGO: f32 = 64.0;
const REPORT: f32 = 12.0;
const SITE: &str = "https://heracl.es/ophanim";
const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// The finest and widest grid, millimetres.
const GRID_LEAST: f64 = 10.0;
const GRID_MOST: f64 = 10_000.0;
/// From where to where it's slid, and each how much it stays, millimetres.
const GRID_SLID: std::ops::RangeInclusive<f64> = 50.0..=1000.0;
const GRID_SNAPS: f64 = 50.0;
/// The same for the floor and the ceiling.
const EDGE_SLID: std::ops::RangeInclusive<f64> = 0.0..=1000.0;
const EDGE_SNAPS: f64 = 10.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    About,
    Application,
    Canvas,
    Appearance,
    Play,
    Debug,
}

const SECTIONS: [(Section, &str, Icon); 6] = [
    (Section::About, "prefs-about", Icon::Information),
    (Section::Application, "prefs-app", Icon::Settings),
    (Section::Canvas, "prefs-canvas", Icon::SettingsView),
    (Section::Appearance, "prefs-look", Icon::ColorPalette),
    (Section::Play, "prefs-play", Icon::MaterialRequest),
    (Section::Debug, "debug", Icon::Debug),
];

/// Where one is in the settings.
#[derive(Debug, Default)]
pub struct Prefs {
    /// The section that's read, and the one to scroll to.
    pub current: Section,
    pub jump: Option<Section>,
    log_open: bool,
    /// The settings as they were last written, while the box is open.
    saved: Option<(Settings, Unit)>,
}

/// What opening the settings starts from: at the top, or at Debug after a crash.
pub fn opened(app: &mut App) {
    if app.prefs.saved.is_some() {
        return;
    }
    app.prefs.saved = Some((app.settings.clone(), app.board.unit));
    let at = if app.last_run.crashed() {
        Section::Debug
    } else {
        Section::About
    };
    app.prefs.jump.get_or_insert(at);
}

/// Writes what was changed.
pub fn keep(app: &mut App) {
    let Some((was, unit)) = &app.prefs.saved else {
        return;
    };
    if *was == app.settings && *unit == app.board.unit {
        return;
    }
    if was.check_updates != app.settings.check_updates {
        app.updates.look_by_itself(app.settings.check_updates);
    }
    app.updates.pick_channel(app.settings.pre_releases);
    app.save_settings();
    app.prefs.saved = Some((app.settings.clone(), app.board.unit));
}

/// The box was closed.
pub fn closed(app: &mut App) {
    keep(app);
    app.prefs.saved = None;
    app.prefs.jump = None;
}

/// What's in the box. It's closed by its × alone.
pub fn panel(app: &mut App, ui: &mut Ui) -> Buttons<Press> {
    let high = (ui.ctx().content_rect().height() - AROUND).clamp(ENTRY, HIGH);
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    // Lines under the title and beside the list, up to the box's edges, and the sections
    // scroll right down to its bottom.
    let pad = f32::from(theme::PAD.left);
    let bottom = all.bottom() + pad;
    let line = Stroke::new(1.0, theme::LINE);
    let across = (all.left() - pad)..=(all.right() + pad);
    let split = all.left() + LIST + GAP;
    let painter = ui.painter().with_clip_rect(ui.clip_rect().expand(pad));
    painter.hline(across, all.top(), line);
    painter.vline(split, all.top()..=bottom, line);
    let list = Rect::from_min_max(
        pos2(all.left(), all.top() + GAP),
        pos2(all.left() + LIST, bottom - GAP),
    );
    let page = Rect::from_min_max(
        pos2(split + GAP, all.top() + 1.0),
        pos2(all.right(), bottom - 1.0),
    );
    let mut side = ui.new_child(UiBuilder::new().max_rect(list));
    sections(app, &mut side);
    let mut rest = ui.new_child(UiBuilder::new().max_rect(page));
    rest.set_clip_rect(page.intersect(ui.clip_rect().expand(pad)));
    pages(app, &mut rest, page.height());
    Buttons::new(app.i18n.t("close"), Press::Close)
}

fn sections(app: &mut App, ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 2.0;
    let has_crashed = app.last_run.crashed();
    for (section, id, icon) in SECTIONS {
        let size = vec2(LIST, ENTRY);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let is_read = app.prefs.current == section;
        if is_read || resp.hovered() {
            // Square where the line at its left marks it.
            let round = if is_read {
                CornerRadius {
                    nw: 0,
                    sw: 0,
                    ne: theme::RADIUS,
                    se: theme::RADIUS,
                }
            } else {
                CornerRadius::same(theme::RADIUS)
            };
            ui.painter().rect_filled(rect, round, theme::HOVER);
        }
        if is_read {
            let mark = Rect::from_min_size(rect.min, vec2(2.0, rect.height()));
            ui.painter().rect_filled(mark, 0.0, theme::ACCENT);
        }
        let color = if is_read { theme::TEXT } else { theme::TEXT2 };
        let at = pos2(rect.left() + 12.0, rect.center().y);
        let place = Rect::from_min_size(at - vec2(0.0, 8.0), vec2(16.0, 16.0));
        icon.paint(ui.painter(), place, color);
        let name = app.i18n.t(id);
        ui.painter().text(
            at + vec2(26.0, 0.0),
            egui::Align2::LEFT_CENTER,
            &name,
            egui::TextStyle::Button.resolve(ui.style()),
            color,
        );
        if section == Section::Debug && has_crashed {
            let dot = pos2(rect.right() - 12.0, rect.center().y);
            ui.painter().circle_filled(dot, 3.5, theme::WARNING);
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        if resp.clicked() {
            app.prefs.jump = Some(section);
        }
    }
    ui.with_layout(egui::Layout::bottom_up(Align::Min), |ui| {
        let reset_button = egui::Button::new(app.i18n.t("prefs-reset"));
        let size = vec2(LIST, ui.spacing().interact_size.y);
        if ui.add_sized(size, reset_button).clicked() {
            reset(app, ui.ctx());
        }
    });
}

/// Everything here as it is at first. What was calibrated and aimed stays.
fn reset(app: &mut App, ctx: &egui::Context) {
    let new = Settings::default();
    let s = &mut app.settings;
    (s.check_updates, s.pre_releases, s.stats) = (new.check_updates, new.pre_releases, new.stats);
    (s.calm, s.sounds, s.gravity) = (new.calm, new.sounds, new.gravity);
    (s.map, s.map_size, s.ui_scale) = (new.map, new.map_size, new.ui_scale);
    (s.perspective, s.remote_eye) = (new.perspective, new.remote_eye);
    (s.floor, s.ceiling) = (new.floor, new.ceiling);
    (s.grid, s.fine_grid) = (new.grid, new.fine_grid);
    app.board.unit = new.unit;
    app.board.shader = Shader::Line;
    app.board.grid = true;
    app.board.grid_mm = [new.grid, new.fine_grid];
    app.set_scale(ctx, 1.0);
}

fn pages(app: &mut App, ui: &mut Ui, high: f32) {
    // Seen without pointing at it, or one wouldn't know there's more.
    ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
    let mut read = Section::About;
    let out = ScrollArea::vertical()
        .id_salt("prefs")
        .auto_shrink([false, false])
        .max_height(high)
        .min_scrolled_height(high)
        .show(ui, |ui| {
            ui.add_space(GAP);
            for (section, id, _) in SECTIONS {
                let top = heading(app, ui, section, id);
                if top - ui.clip_rect().top() <= READ {
                    read = section;
                }
                match section {
                    Section::About => about(app, ui),
                    Section::Application => application(app, ui),
                    Section::Canvas => canvas(app, ui),
                    Section::Appearance => appearance(app, ui),
                    Section::Play => gravity_row(app, ui),
                    Section::Debug => report(app, ui),
                }
                ui.add_space(3.0 * GAP);
            }
        });
    // At the very bottom the last one is read, however short.
    let end = out.content_size.y - out.inner_rect.height();
    if end > 0.0 && out.state.clamped_offset().y >= end - 1.0 {
        read = Section::Debug;
    }
    app.prefs.current = read;
}

/// Gives where it is.
fn heading(app: &mut App, ui: &mut Ui, section: Section, id: &str) -> f32 {
    let resp = ui.horizontal(|ui| {
        ui.label(RichText::new(app.i18n.t(id)).size(HEADING).strong());
        if section == Section::Debug {
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if ui.button(app.i18n.t("copy")).clicked() {
                    let text = debug::text(app, ui.ctx());
                    ui.ctx().copy_text(text);
                }
            });
        }
    });
    let rect = resp.response.rect;
    ui.separator();
    if app.prefs.jump == Some(section) {
        app.prefs.jump = None;
        ui.scroll_to_rect(rect, Some(Align::TOP));
    }
    rect.top()
}

/// A name with its tip under it, and beside them what sets it, in columns: with it comes how
/// wide one that takes so many of them is.
fn row(ui: &mut Ui, name: String, tip: String, add: impl FnOnce(&mut Ui, &dyn Fn(f32) -> f32)) {
    ui.add_space(GAP / 2.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(NAMES);
            ui.label(name);
            ui.label(RichText::new(tip).small().color(theme::TEXT2));
        });
        // In a row of their own, as high as a button, or each would stand a little lower than
        // the one before.
        dialog::row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = GUTTER;
            ui.spacing_mut().button_padding.x = 4.0;
            let one = (ui.available_width() + GUTTER) / COLUMNS;
            add(ui, &|many| (many * one - GUTTER).floor());
        });
    });
    ui.add_space(GAP / 2.0);
    ui.separator();
}

/// A row with Off and On.
fn switch(app: &I18n, ui: &mut Ui, id: &str, tip: &str, on: &mut bool) {
    row(ui, app.t(id), app.t(tip), |ui, wide| {
        for (this, id) in [(false, "off"), (true, "on")] {
            dialog::pick_in(ui, wide(WORD), on, this, app.t(id));
        }
    });
}

fn about(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(LOGO, LOGO), Sense::hover());
        chrome::logo(ui.painter(), rect.center(), LOGO);
        ui.vertical(|ui| {
            ui.add_space(GAP);
            let name = RichText::new("OPHANIM").size(28.0).family(theme::light());
            ui.label(name);
            let version = ophanim_core::update::current();
            ui.label(RichText::new(version).color(theme::TEXT2));
        });
    });
    ui.add_space(GAP);
    ui.label(app.i18n.t("about-text"));
    ui.add_space(GAP);
    let site = ui
        .horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            Icon::Launch.paint(ui.painter(), rect, theme::ACCENT);
            let text = RichText::new("heracl.es/ophanim").color(theme::ACCENT);
            ui.add(egui::Button::new(text).frame(false))
        })
        .inner;
    if site.clicked() {
        tray::show(Path::new(SITE));
    }
    ui.add_space(GAP);
    ui.colored_label(theme::TEXT2, app.i18n.t("about-licenses"));
    ui.colored_label(
        theme::TEXT2,
        RichText::new(app.i18n.t("about-made")).italics(),
    );
    ui.separator();
    folders(app, ui);
    updates(app, ui);
    changelog(app, ui);
}

fn folders(app: &mut App, ui: &mut Ui) {
    let exe = std::env::current_exe().ok();
    let beside = exe.as_deref().and_then(Path::parent).map(Path::to_owned);
    let data = app.folder();
    let stencils = data.as_ref().map(|d| d.join(tray::FOLDER));
    for (id, tip, folder) in [
        ("app-folder", "tip-app-folder", beside),
        ("config-folder", "tip-config-folder", data),
        ("stencil-folder", "tip-stencil-folder", stencils),
    ] {
        let Some(folder) = folder else {
            continue;
        };
        folder_row(&app.i18n, ui, id, tip, folder);
    }
}

fn folder_row(i18n: &I18n, ui: &mut Ui, id: &str, tip: &str, folder: PathBuf) {
    row(ui, i18n.t(id), i18n.t(tip), |ui, wide| {
        let path = folder.display().to_string();
        let size = vec2(wide(SLIDER), ui.spacing().interact_size.y);
        let text = RichText::new(&path).color(theme::TEXT2);
        ui.add_sized(size, egui::Label::new(text).truncate())
            .on_hover_text(path);
        let size = vec2(wide(WORD), ui.spacing().interact_size.y);
        if ui
            .add_sized(size, egui::Button::new(i18n.t("show-folder")))
            .clicked()
        {
            // It's made if it's not there yet.
            if let Err(e) = std::fs::create_dir_all(&folder) {
                tracing::warn!("making a folder to show: {e}");
            }
            tray::show(&folder);
        }
    });
}

fn updates(app: &mut App, ui: &mut Ui) {
    let is_release = app.updates.is_release();
    let ctx = ui.ctx().clone();
    let mut asked = None;
    if is_release {
        let mut on = app.settings.check_updates;
        switch(
            &app.i18n,
            ui,
            "check-at-start",
            "tip-check-at-start",
            &mut on,
        );
        app.settings.check_updates = on;
        let takes = app.updates.takes_pre_releases();
        let mut picked = takes;
        row(
            ui,
            app.i18n.t("channel"),
            app.i18n.t("tip-channel"),
            |ui, wide| {
                for (this, id) in [(false, "channel-release"), (true, "channel-pre")] {
                    dialog::pick_in(ui, wide(3.0), &mut picked, this, app.i18n.t(id));
                }
            },
        );
        if picked != takes {
            app.settings.pre_releases = Some(picked);
            app.updates.pick_channel(Some(picked));
        }
    }
    let tag = |tag: &str| [("tag", tag.to_owned().into())];
    let state = match app.updates.offer() {
        _ if !is_release => app.i18n.t("update-not-a-release"),
        Offer::Newer(t) => app.i18n.t_args("version-available", &tag(t)),
        Offer::Ready(t) => app.i18n.t_args("restart-to-update", &tag(t)),
        Offer::Downloading(part) => {
            let percent = format!("{:.0}", part * 100.0);
            app.i18n
                .t_args("downloading", &[("percent", percent.into())])
        }
        Offer::None => String::new(),
    };
    let can_update = matches!(app.updates.offer(), Offer::Newer(_) | Offer::Ready(_));
    let previous = app.updates.previous.clone().filter(|_| is_release);
    row(ui, app.i18n.t("updates"), state, |ui, wide| {
        if !is_release {
            return;
        }
        let high = ui.spacing().interact_size.y;
        let mut button = |ui: &mut Ui, many: f32, text: String, command: Command, is_on| {
            let button = egui::Button::new(text);
            let size = vec2(wide(many), high);
            if ui
                .add_enabled_ui(is_on, |ui| ui.add_sized(size, button))
                .inner
                .clicked()
            {
                asked = Some(command);
            }
        };
        if let Some(was) = &previous {
            let text = app
                .i18n
                .t_args("go-back", &[("version", was.clone().into())]);
            button(ui, 3.0, text, Command::GoBack, true);
        }
        let check = app.i18n.t("check-now");
        button(ui, 3.0, check, Command::CheckUpdates, true);
        let update = app.i18n.t("update-now");
        button(ui, 2.0, update, Command::Update, can_update);
    });
    if let Some(command) = asked {
        app.run(&ctx, command);
    }
}

fn changelog(app: &mut App, ui: &mut Ui) {
    let open = app.prefs.log_open;
    let icon = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    ui.add_space(GAP);
    let resp = ui
        .horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            icon.paint(ui.painter(), rect, theme::TEXT);
            ui.add(egui::Button::new(app.i18n.t("changelog")).frame(false))
        })
        .inner;
    if resp.clicked() {
        app.prefs.log_open = !open;
    }
    if !open {
        return;
    }
    egui::Frame::new()
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(theme::RADIUS)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for line in CHANGELOG.lines() {
                written(ui, line);
            }
        });
}

/// A line of the changelog, without its marks. What's before the first version is left out.
fn written(ui: &mut Ui, line: &str) {
    let plain = |text: &str| text.replace('`', "");
    if let Some(version) = line.strip_prefix("## ") {
        ui.add_space(GAP);
        ui.label(RichText::new(plain(version)).strong().color(theme::ACCENT));
    } else if let Some(part) = line.strip_prefix("### ") {
        ui.label(
            RichText::new(part.to_uppercase())
                .small()
                .color(theme::TEXT2),
        );
    } else if let Some(entry) = line.strip_prefix("- ") {
        ui.label(format!("• {}", plain(entry)));
    }
}

fn application(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let state = if app.remote.is_connected() {
        "tip-remote-connected"
    } else {
        "tip-remote"
    };
    let mut connect = false;
    row(ui, app.i18n.t("remote"), app.i18n.t(state), |ui, wide| {
        let button = egui::Button::new(app.i18n.t("prefs-connect"));
        let size = vec2(wide(WORD), ui.spacing().interact_size.y);
        connect = ui.add_sized(size, button).clicked();
    });
    if connect {
        app.run(&ctx, Command::Panel(Panel::Remote));
        return;
    }
    ui_row(app, ui);
    let App { i18n, settings, .. } = app;
    switch(i18n, ui, "sounds", "tip-sounds", &mut settings.sounds);
    switch(i18n, ui, "calm", "tip-calm", &mut settings.calm);
    switch(i18n, ui, "stats", "tip-stats", &mut settings.stats);
}

fn canvas(app: &mut App, ui: &mut Ui) {
    row(
        ui,
        app.i18n.t("units"),
        app.i18n.t("tip-units"),
        |ui, wide| {
            for (this, id) in [
                (Unit::Mm, "unit-mm"),
                (Unit::Cm, "unit-cm"),
                (Unit::M, "unit-m"),
                (Unit::Feet, "unit-feet"),
            ] {
                dialog::pick_in(ui, wide(WORD), &mut app.board.unit, this, app.i18n.t(id));
            }
        },
    );
    scale_row(app, ui);
    grid_row(app, ui);
    edge_rows(app, ui);
}

/// The style, whose eye it's seen from, and the map.
fn appearance(app: &mut App, ui: &mut Ui) {
    if app.lit.is_able() {
        row(
            ui,
            app.i18n.t("shader"),
            app.i18n.t("tip-shader"),
            |ui, wide| {
                for (this, id) in [
                    (Shader::Line, "shader-line"),
                    (Shader::Cell, "shader-cell"),
                    (Shader::Clay, "shader-clay"),
                ] {
                    let shader = &mut app.board.shader;
                    dialog::pick_in(ui, wide(WORD), shader, this, app.i18n.t(id));
                }
            },
        );
    }
    row(
        ui,
        app.i18n.t("perspective"),
        app.i18n.t("tip-perspective"),
        |ui, wide| {
            for (this, id) in [
                (Perspective::Off, "off"),
                (Perspective::Flat, "perspective-flat"),
                (Perspective::Receding, "perspective-receding"),
            ] {
                let way = &mut app.settings.perspective;
                dialog::pick_in(ui, wide(WORD), way, this, app.i18n.t(id));
            }
        },
    );
    row(
        ui,
        app.i18n.t("perspective-eye"),
        app.i18n.t("tip-eye"),
        |ui, wide| {
            for (this, id) in [(false, "perspective-standing"), (true, "remote")] {
                let from = &mut app.settings.remote_eye;
                dialog::pick_in(ui, wide(WORD), from, this, app.i18n.t(id));
            }
        },
    );
    map_row(app, ui);
}

fn report(app: &mut App, ui: &mut Ui) {
    let text = debug::text(app, ui.ctx());
    let text = RichText::new(text)
        .font(egui::FontId::monospace(REPORT))
        .color(theme::TEXT2);
    ui.add(egui::Label::new(text).selectable(true).wrap());
}

/// How high the floor and the ceiling are.
fn edge_rows(app: &mut App, ui: &mut Ui) {
    let high = app.screen.height_mm();
    let unit = app.board.unit;
    for (id, tip) in [("floor", "tip-floor"), ("ceiling", "tip-ceiling")] {
        let App { i18n, settings, .. } = app;
        let (edge, other) = if id == "floor" {
            (&mut settings.floor, settings.ceiling)
        } else {
            (&mut settings.ceiling, settings.floor)
        };
        // The two never pass each other.
        let most = (high - other).max(0.0);
        row(ui, i18n.t(id), i18n.t(tip), |ui, wide| {
            let (mut slid, mut typed) = (*edge, *edge);
            let size = [wide(SLIDER), wide(WORD)];
            let field = length(&mut typed, unit, most, i18n);
            match slider(ui, size, Slider::new(&mut slid, EDGE_SLID), field) {
                [true, _] => *edge = ((slid / EDGE_SNAPS).round() * EDGE_SNAPS).min(most),
                [_, true] => *edge = typed,
                _ => {}
            }
        });
    }
}

/// A slider, and beside it a field that says how far it is, to type in: what each of them
/// was changed to.
fn slider(
    ui: &mut Ui,
    [wide, beside]: [f32; 2],
    slider: Slider<'_>,
    field: egui::DragValue<'_>,
) -> [bool; 2] {
    let high = ui.spacing().interact_size.y;
    ui.spacing_mut().slider_width = wide;
    let slider = slider
        .show_value(false)
        // One that's farther than that stays.
        .clamping(egui::SliderClamping::Never);
    let slid = ui.add_sized(vec2(wide, high), slider).changed();
    let field = field.update_while_editing(false);
    let typed = ui.add_sized(vec2(beside, high), field).changed();
    [slid, typed]
}

/// From real size on to where a whole house is on the wall; any scale can be typed.
fn scale_row(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let was = app.view.scale();
    let (mut slid, mut typed) = (was, was);
    row(
        ui,
        app.i18n.t("scale"),
        app.i18n.t("tip-scale"),
        |ui, wide| {
            let field = egui::DragValue::new(&mut typed)
                .speed(0.0)
                .custom_formatter(|scale, _| view::written(scale))
                .custom_parser(view::parse_scale);
            match slider(
                ui,
                [wide(SLIDER), wide(WORD)],
                Slider::new(&mut slid, view::SLID).logarithmic(true),
                field,
            ) {
                [true, _] => app.set_scale(&ctx, view::round_scale(slid)),
                [_, true] => app.set_scale(&ctx, typed),
                _ => {}
            }
        },
    );
}

/// How large the map is, or that there's none.
fn map_row(app: &mut App, ui: &mut Ui) {
    let was = if app.settings.map {
        app.settings.map_size
    } else {
        0.0
    };
    let (mut slid, mut typed) = (was, was);
    row(
        ui,
        app.i18n.t("map-size"),
        app.i18n.t("tip-map"),
        |ui, wide| {
            let hidden = app.i18n.t("map-hidden");
            let field = egui::DragValue::new(&mut typed)
                .range(0.0..=MAP_MOST)
                .speed(0.0)
                .custom_formatter(|size, _| {
                    if size > 0.0 {
                        format!("{size:.0} %")
                    } else {
                        hidden.clone()
                    }
                })
                .custom_parser(|text| text.trim().trim_end_matches('%').trim().parse().ok());
            let size = match slider(
                ui,
                [wide(SLIDER), wide(WORD)],
                Slider::new(&mut slid, 0.0..=MAP_MOST),
                field,
            ) {
                // In steps that are told apart.
                [true, _] => (slid / 5.0).round() * 5.0,
                [_, true] => typed.round(),
                _ => return,
            };
            // Below half of the smallest there's none.
            app.settings.map = size >= MAP_LEAST / 2.0;
            if app.settings.map {
                // Hidden, it keeps the size it had.
                app.settings.map_size = size.max(MAP_LEAST);
            }
        },
    );
}

/// How strong gravity is in Play: it holds where it's as in a place one knows.
fn gravity_row(app: &mut App, ui: &mut Ui) {
    /// So near to one of them it's that one.
    const HOLDS: f64 = 0.07;
    let near = |g: f64| GRAVITIES.into_iter().find(|(_, at)| (at - g).abs() < HOLDS);
    let was = app.settings.gravity;
    let (mut slid, mut typed) = (was, was);
    row(
        ui,
        app.i18n.t("gravity"),
        app.i18n.t("tip-gravity"),
        |ui, wide| {
            let field = egui::DragValue::new(&mut typed)
                .range(0.0..=GRAVITY_MOST)
                .speed(0.0)
                .custom_formatter(|g, _| format!("{} g", (g * 100.0).round() / 100.0))
                .custom_parser(|text| text.trim().trim_end_matches('g').trim().parse().ok());
            match slider(
                ui,
                [wide(SLIDER), wide(SHORT)],
                Slider::new(&mut slid, 0.0..=GRAVITY_MOST),
                field,
            ) {
                [true, _] => {
                    let g = near(slid).map_or((slid * 20.0).round() / 20.0, |(_, at)| at);
                    app.settings.gravity = g;
                }
                [_, true] => app.settings.gravity = typed,
                _ => {}
            }
            let at = GRAVITIES
                .into_iter()
                .find(|(_, at)| (at - was).abs() < 0.005);
            if let Some((id, _)) = at {
                ui.colored_label(theme::TEXT2, app.i18n.t(id));
            }
        },
    );
}

/// How large the dial and the menu of an object are.
fn ui_row(app: &mut App, ui: &mut Ui) {
    let was = app.settings.ui_scale;
    let (mut slid, mut typed) = (was, was);
    row(
        ui,
        app.i18n.t("ui-scale"),
        app.i18n.t("tip-menu-size"),
        |ui, wide| {
            let field = egui::DragValue::new(&mut typed)
                .range(UI_LEAST..=UI_MOST)
                .speed(0.0)
                .custom_formatter(|size, _| format!("{size:.0} %"))
                .custom_parser(|text| text.trim().trim_end_matches('%').trim().parse().ok());
            match slider(
                ui,
                [wide(SLIDER), wide(WORD)],
                Slider::new(&mut slid, UI_LEAST..=UI_MOST),
                field,
            ) {
                [true, _] => app.settings.ui_scale = (slid / 5.0).round() * 5.0,
                [_, true] => app.settings.ui_scale = typed.round(),
                _ => {}
            }
        },
    );
}

/// How far apart the grid's large and small dots are, or that there are none.
fn grid_row(app: &mut App, ui: &mut Ui) {
    let unit = app.board.unit;
    row(
        ui,
        app.i18n.t("grid"),
        app.i18n.t("tip-grid"),
        |ui, wide| {
            for (this, id) in [(false, "off"), (true, "on")] {
                dialog::pick_in(ui, wide(SHORT), &mut app.board.grid, this, app.i18n.t(id));
            }
            let size = [wide(SLIDER - 2.0 * SHORT), wide(WORD)];
            if let Some(mm) = apart(ui, size, app.settings.grid, unit, &app.i18n) {
                (app.board.grid, app.settings.grid) = (true, mm);
            }
        },
    );
    row(
        ui,
        app.i18n.t("fine-grid"),
        app.i18n.t("tip-fine-grid"),
        |ui, wide| {
            let size = [wide(SLIDER), wide(WORD)];
            if let Some(mm) = apart(ui, size, app.settings.fine_grid, unit, &app.i18n) {
                (app.board.grid, app.settings.fine_grid) = (true, mm);
            }
        },
    );
    app.board.grid_mm = [app.settings.grid, app.settings.fine_grid];
}

/// Asks how far apart dots are; gives what it's changed to.
fn apart(ui: &mut Ui, size: [f32; 2], now: f64, unit: Unit, i18n: &I18n) -> Option<f64> {
    let (mut slid, mut typed) = (now, now);
    let field = length(&mut typed, unit, GRID_MOST, i18n);
    match slider(ui, size, Slider::new(&mut slid, GRID_SLID), field) {
        [true, _] => Some((slid / GRID_SNAPS).round() * GRID_SNAPS),
        [_, true] => Some(typed.max(GRID_LEAST)),
        _ => None,
    }
}
