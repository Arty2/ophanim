//! The panels, one at a time: the tray, the remote, exporting, the background, the settings and
//! the controls.

use egui::{Context, Slider, Ui, vec2};
use ophanim_core::eye::Perspective;
use ophanim_core::file::{Fit, TILES};
use ophanim_core::settings::{
    GRAVITIES, GRAVITY_MOST, MAP_LEAST, MAP_MOST, Settings, UI_LEAST, UI_MOST,
};
use ophanim_core::solid::Shader;
use ophanim_core::units::Unit;
use ophanim_core::view::{self, View};
use ophanim_win::pairing::Failed;

use crate::app::{App, Command};
use crate::dialog::{self, Buttons};
use crate::i18n::I18n;
use crate::remote::{self, State};
use crate::{aiming, controls, exporting, theme, tray};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Tray,
    Remote,
    Export,
    Background,
    Settings,
    /// The controls.
    Keys,
}

/// As much of the window's height as the camera's picture may take: a low window still
/// shows all of the box.
const CAMERA_PART: f32 = 0.25;

/// What a panel's button asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Close,
    /// Keeps the settings as they are now.
    Keep,
    OpenFolder,
    /// The objects from the top, or from the front.
    View {
        is_top: bool,
    },
    Pair,
    Align,
    Record,
    Export,
    RemoveBackground,
}

pub fn show(app: &mut App, ctx: &Context) {
    app.remote.watch(app.panel == Some(Panel::Remote));
    if app.panel != Some(Panel::Settings) {
        // Closed in any other way than with OK.
        revert(app);
    } else if app.before.is_none() {
        app.before = Some(Before::of(app));
    }
    let Some(panel) = app.panel else {
        return;
    };
    let title = match panel {
        Panel::Tray => "tray",
        Panel::Remote => "remote",
        Panel::Export => "export",
        Panel::Background => "background",
        Panel::Settings => "settings",
        Panel::Keys => "shortcuts",
    };
    let width = match panel {
        Panel::Tray => dialog::WIDE,
        Panel::Settings => dialog::LARGE,
        Panel::Keys => dialog::WIDEST,
        _ => dialog::MEDIUM,
    };
    let title = app.i18n.t(title);
    let answer = dialog::show(ctx, "panel", &title, width, |ui| match panel {
        Panel::Tray => tray::panel(app, ui),
        Panel::Remote => remote_panel(app, ui),
        Panel::Export => exporting::panel(app, ui),
        Panel::Background => background(app, ui),
        Panel::Settings => settings(app, ui),
        Panel::Keys => {
            let held = controls::Held {
                remote: app.remote.held_now(),
                pad: app.pads.merged(),
            };
            controls::panel(&app.i18n, &held, ui);
            Buttons::new(app.i18n.t("close"), Press::Close)
        }
    });
    match answer {
        None => {}
        Some(Press::Close) => close(app),
        Some(Press::Keep) => {
            keep(app, ctx);
            close(app);
        }
        Some(Press::OpenFolder) => tray::open_folder(app),
        Some(Press::View { is_top }) => app.tray.is_top = Some(is_top),
        Some(Press::Pair) => app.remote.pair(),
        Some(Press::Align) => aiming::start(app, ctx),
        Some(Press::Record) => {
            let folder = app.folder();
            app.remote.toggle_recording(folder.as_deref());
        }
        Some(Press::Export) => exporting::start(app, ctx),
        Some(Press::RemoveBackground) => app.board.remove_background(),
    }
}

pub fn close(app: &mut App) {
    if app.panel.take() == Some(Panel::Settings) && !app.settings.guide_seen {
        app.settings.guide_seen = true;
        app.save_settings();
    }
}

fn remote_panel(app: &App, ui: &mut Ui) -> Buttons<Press> {
    let t = |id| app.i18n.t(id);
    let high = ui.ctx().content_rect().height() * CAMERA_PART;
    remote::view(&app.remote, ui, high);
    if !app.remote.is_connected() {
        let (id, color) = match app.remote.state {
            State::Looking | State::Connected => ("remote-looking", theme::TEXT),
            State::Pairing => ("remote-pairing", theme::ACCENT),
            State::Failed(Failed::NoBluetooth) => ("remote-no-bluetooth", theme::WARNING),
            State::Failed(Failed::NoneFound) => ("remote-none-found", theme::WARNING),
            State::Failed(Failed::Refused) => ("remote-refused", theme::WARNING),
            State::Failed(Failed::NotKept) => ("remote-not-kept", theme::WARNING),
        };
        dialog::tip(ui, 4, |ui| {
            ui.colored_label(color, t(id));
            ui.colored_label(theme::TEXT2, t("remote-how"));
        });
        let is_free = app.remote.state != State::Pairing;
        return Buttons::new(t("close"), Press::Close).main(t("remote-pair"), Press::Pair, is_free);
    }
    let is_aimed = app.settings.aim(app.screen.key()).is_some();
    readings(app, ui, is_aimed);
    let (tip, color) = if dots_missing(app) {
        ("remote-no-bar", theme::WARNING)
    } else if is_aimed {
        ("remote-connected", theme::TEXT2)
    } else {
        ("remote-not-aimed", theme::WARNING)
    };
    dialog::tip(ui, 1, |ui| {
        ui.colored_label(color, t(tip));
    });
    let record = if app.remote.is_recording {
        "remote-record-stop"
    } else {
        "remote-record"
    };
    Buttons::new(t("close"), Press::Close)
        .apart(t(record), Press::Record)
        .main(t("remote-aim"), Press::Align, true)
}

/// What the remote reports, in two columns.
fn readings(app: &App, ui: &mut Ui, is_aimed: bool) {
    let t = |id| app.i18n.t(id);
    let none = || "–".to_owned();
    let input = app.remote.input;
    let held = match input.buttons.names() {
        names if names.is_empty() => none(),
        names => names,
    };
    let nunchuk = input.nunchuk.map_or_else(none, |n| {
        let held = [(n.c, " C"), (n.z, " Z")];
        let held: String = held.iter().filter(|h| h.0).map(|h| h.1).collect();
        format!("{:+.1} {:+.1}{held}", n.stick.x, n.stick.y)
    });
    let battery = app.remote.battery;
    let battery = battery.map_or_else(none, |b| format!("{:.0} %", b * 100.0));
    let dots = input.dots.iter().flatten().count().to_string();
    let shake = app.remote.steadiness.spread();
    let shake = shake.map_or_else(none, |s| format!("{s:.1}"));
    let aligned = if is_aimed {
        "remote-aligned"
    } else {
        "remote-not-aligned"
    };
    ui.add_space(8.0);
    dialog::halves(ui, |left, right| {
        dialog::reading(left, t("remote-buttons"), held);
        dialog::reading(left, t("remote-nunchuk"), nunchuk);
        dialog::reading(left, t("remote-battery"), battery);
        dialog::reading(right, t("remote-pointer"), t(aligned));
        dialog::reading(right, t("remote-dots"), dots);
        dialog::reading(right, t("remote-steady"), shake);
    });
}

fn dots_missing(app: &App) -> bool {
    app.remote.input.dots.iter().all(Option::is_none)
}

fn background(app: &mut App, ui: &mut Ui) -> Buttons<Press> {
    let Some(mut b) = app.board.background else {
        ui.label(app.i18n.t("background-how"));
        return Buttons::new(app.i18n.t("close"), Press::Close);
    };
    ui.horizontal(|ui| {
        for (fit, id) in [
            (Fit::Fit, "fit-fit"),
            (Fit::Cover, "fit-cover"),
            (Fit::Stretch, "fit-stretch"),
            (Fit::Tile, "fit-tile"),
        ] {
            dialog::pick(ui, &mut b.fit, fit, app.i18n.t(id));
        }
    });
    ui.add(Slider::new(&mut b.brightness, 0.0..=1.0).text(app.i18n.t("brightness")));
    if b.fit == Fit::Tile {
        let tile = Slider::new(&mut b.tile_mm, TILES)
            .logarithmic(true)
            .suffix(" mm");
        ui.add(tile.text(app.i18n.t("tile-width")));
    }
    dialog::check(ui, &mut b.inverted, app.i18n.t("invert"));
    app.board.background = Some(b);
    Buttons::new(app.i18n.t("close"), Press::Close)
        .apart(app.i18n.t("remove"), Press::RemoveBackground)
}

/// What the settings were when they were opened: all of them count at once, and go back to
/// this unless they're kept.
#[derive(Debug)]
pub struct Before {
    settings: Settings,
    unit: Unit,
    shader: Shader,
    has_grid: bool,
    view: View,
}

impl Before {
    fn of(app: &App) -> Self {
        Self {
            settings: app.settings.clone(),
            unit: app.board.unit,
            shader: app.board.shader,
            has_grid: app.board.grid,
            view: app.tipping.map_or(app.view, |t| t.to().1),
        }
    }
}

/// Keeps the settings as they are now.
fn keep(app: &mut App, ctx: &Context) {
    let before = app.before.take();
    let on = app.settings.check_updates;
    if before.is_some_and(|b| b.settings.check_updates != on) {
        // Only now, as it may ask GitHub.
        app.run(ctx, Command::CheckAtStart(on));
    }
    app.save_settings();
}

/// Puts everything in the settings back to how it was when they were opened, if they're open.
pub fn revert(app: &mut App) {
    let Some(before) = app.before.take() else {
        return;
    };
    app.board.unit = before.unit;
    app.board.shader = before.shader;
    app.board.grid = before.has_grid;
    app.board.grid_mm = [before.settings.grid, before.settings.fine_grid];
    let was = &before.settings;
    if app.view.scale() != before.view.scale() || app.settings.floor != was.floor {
        // Both move it about. Otherwise it's where one went meanwhile.
        app.view = before.view;
    }
    // Only what's in the box: the rest may have changed meanwhile.
    let (now, was) = (&mut app.settings, before.settings);
    now.perspective = was.perspective;
    now.remote_eye = was.remote_eye;
    now.sounds = was.sounds;
    now.calm = was.calm;
    now.gravity = was.gravity;
    now.check_updates = was.check_updates;
    (now.map, now.map_size) = (was.map, was.map_size);
    now.ui_scale = was.ui_scale;
    (now.floor, now.ceiling) = (was.floor, was.ceiling);
    (now.grid, now.fine_grid) = (was.grid, was.fine_grid);
    // Something else may have saved them since.
    app.save_settings();
}

/// Rows in groups: what's set up once, what's measured, how it looks, and what's switched on
/// and off. All of it stands in the same columns.
fn settings(app: &mut App, ui: &mut Ui) -> Buttons<Press> {
    let high = (ui.ctx().content_rect().height() - AROUND_ROWS).max(ROWS_LEAST);
    // Seen without pointing at it, or one wouldn't know there's more.
    ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .max_height(high)
        // Else it grows a little with every frame.
        .min_scrolled_height(high)
        .show(ui, |ui| {
            set_up(app, ui);
            group(ui);
            units_row(app, ui);
            scale_row(app, ui);
            grid_row(app, ui);
            edge_rows(app, ui);
            group(ui);
            looks(app, ui);
            map_row(app, ui);
            ui_row(app, ui);
            group(ui);
            gravity_row(app, ui);
            switches(app, ui);
        });
    Buttons::new(app.i18n.t("close"), Press::Close)
        .main(app.i18n.t("ok"), Press::Keep, true)
        .then(app.i18n.t("cancel"), Press::Close)
}

/// What's above and below the rows of the settings: their title, the buttons and some of the
/// window around the box, points. And the least that's left for them.
const AROUND_ROWS: f32 = 160.0;
const ROWS_LEAST: f32 = 96.0;

/// Between two groups.
fn group(ui: &mut Ui) {
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
}

/// The columns a word on a button takes, a short one, and a slider.
const WORD: f32 = 2.0;
const SHORT: f32 = 1.0;
const SLIDER: f32 = 6.0;

fn set_up(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let is_calibrated = app.screen.is_calibrated();
    let (size, color) = if is_calibrated {
        ("settings-calibrated", theme::TEXT2)
    } else {
        ("settings-not-calibrated", theme::WARNING)
    };
    let remote = if app.remote.is_connected() {
        "remote-connected"
    } else {
        "settings-no-remote"
    };
    for (name, button, command, state, color) in [
        (
            "settings-size",
            "settings-calibrate",
            Command::Calibrate,
            size,
            color,
        ),
        (
            "remote",
            "settings-connect",
            Command::Panel(Panel::Remote),
            remote,
            // It's not needed.
            theme::TEXT2,
        ),
    ] {
        dialog::cells(ui, app.i18n.t(name), |ui, wide| {
            let button = egui::Button::new(app.i18n.t(button));
            let size = vec2(wide(WORD), ui.spacing().interact_size.y);
            if ui.add_sized(size, button).clicked() {
                // It's on to the next box, not back.
                keep(app, &ctx);
                close(app);
                app.run(&ctx, command);
            }
            ui.colored_label(color, app.i18n.t(state));
        });
    }
}

fn units_row(app: &mut App, ui: &mut Ui) {
    dialog::cells(ui, app.i18n.t("units"), |ui, wide| {
        for (this, id) in [
            (Unit::Mm, "unit-mm"),
            (Unit::Cm, "unit-cm"),
            (Unit::M, "unit-m"),
            (Unit::Feet, "unit-feet"),
        ] {
            dialog::pick_in(ui, wide(WORD), &mut app.board.unit, this, app.i18n.t(id));
        }
    });
}

/// How high the floor and the ceiling are.
fn edge_rows(app: &mut App, ui: &mut Ui) {
    let high = f64::from(app.screen.canvas()[1]) * app.screen.mm_per_px();
    let unit = app.board.unit;
    for id in ["floor", "ceiling"] {
        let App { i18n, settings, .. } = app;
        let (edge, other) = if id == "floor" {
            (&mut settings.floor, settings.ceiling)
        } else {
            (&mut settings.ceiling, settings.floor)
        };
        // The two never pass each other.
        let most = (high - other).max(0.0);
        dialog::cells(ui, i18n.t(id), |ui, wide| {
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

/// The style, and whose eye it's seen from.
fn looks(app: &mut App, ui: &mut Ui) {
    if app.lit.is_able() {
        dialog::cells(ui, app.i18n.t("shader"), |ui, wide| {
            for (this, id) in [
                (Shader::Line, "shader-line"),
                (Shader::Cell, "shader-cell"),
                (Shader::Clay, "shader-clay"),
            ] {
                let shader = &mut app.board.shader;
                dialog::pick_in(ui, wide(WORD), shader, this, app.i18n.t(id));
            }
        });
    }
    dialog::cells(ui, app.i18n.t("perspective"), |ui, wide| {
        for (this, id) in [
            (Perspective::Off, "off"),
            (Perspective::Flat, "perspective-flat"),
            (Perspective::Receding, "perspective-receding"),
        ] {
            let way = &mut app.settings.perspective;
            dialog::pick_in(ui, wide(WORD), way, this, app.i18n.t(id));
        }
    });
    dialog::cells(ui, app.i18n.t("perspective-eye"), |ui, wide| {
        for (this, id) in [(false, "perspective-standing"), (true, "remote")] {
            let from = &mut app.settings.remote_eye;
            dialog::pick_in(ui, wide(WORD), from, this, app.i18n.t(id));
        }
    });
}

fn switches(app: &mut App, ui: &mut Ui) {
    let is_release = app.updates.is_release();
    let App { i18n, settings, .. } = app;
    for (id, on, is_shown) in [
        ("sounds", &mut settings.sounds, true),
        ("calm", &mut settings.calm, true),
        ("check-at-start", &mut settings.check_updates, is_release),
    ] {
        if is_shown {
            dialog::cells(ui, i18n.t(id), |ui, wide| {
                for (this, id) in [(false, "off"), (true, "on")] {
                    dialog::pick_in(ui, wide(WORD), on, this, i18n.t(id));
                }
            });
        }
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
    dialog::cells(ui, app.i18n.t("scale"), |ui, wide| {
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
    });
}

/// How large the map is, or that there's none.
fn map_row(app: &mut App, ui: &mut Ui) {
    let was = if app.settings.map {
        app.settings.map_size
    } else {
        0.0
    };
    let (mut slid, mut typed) = (was, was);
    dialog::cells(ui, app.i18n.t("map-size"), |ui, wide| {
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
    });
}

/// How strong gravity is in Play: it holds where it's as in a place one knows.
fn gravity_row(app: &mut App, ui: &mut Ui) {
    /// So near to one of them it's that one.
    const HOLDS: f64 = 0.07;
    let near = |g: f64| GRAVITIES.into_iter().find(|(_, at)| (at - g).abs() < HOLDS);
    let was = app.settings.gravity;
    let (mut slid, mut typed) = (was, was);
    dialog::cells(ui, app.i18n.t("gravity"), |ui, wide| {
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
    });
}

/// How large the dial and the menu of an object are.
fn ui_row(app: &mut App, ui: &mut Ui) {
    let was = app.settings.ui_scale;
    let (mut slid, mut typed) = (was, was);
    dialog::cells(ui, app.i18n.t("ui-scale"), |ui, wide| {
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
    });
}

/// How far apart the grid's large and small dots are, or that there are none.
fn grid_row(app: &mut App, ui: &mut Ui) {
    let unit = app.board.unit;
    dialog::cells(ui, app.i18n.t("grid"), |ui, wide| {
        for (this, id) in [(false, "off"), (true, "on")] {
            dialog::pick_in(ui, wide(SHORT), &mut app.board.grid, this, app.i18n.t(id));
        }
        let size = [wide(SLIDER - 2.0 * SHORT), wide(WORD)];
        if let Some(mm) = apart(ui, size, app.settings.grid, unit, &app.i18n) {
            (app.board.grid, app.settings.grid) = (true, mm);
        }
    });
    dialog::cells(ui, app.i18n.t("fine-grid"), |ui, wide| {
        let size = [wide(SLIDER), wide(WORD)];
        if let Some(mm) = apart(ui, size, app.settings.fine_grid, unit, &app.i18n) {
            (app.board.grid, app.settings.fine_grid) = (true, mm);
        }
    });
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

/// What goes after a length: feet are written with their marks.
pub fn unit_name(unit: Unit, i18n: &I18n) -> String {
    let name = match unit {
        Unit::Mm => Some("unit-mm"),
        Unit::Cm => Some("unit-cm"),
        Unit::M => Some("unit-m"),
        Unit::Feet => None,
    };
    name.map_or(String::new(), |id| format!(" {}", i18n.t(id)))
}

/// A length to click and type.
fn length<'a>(mm: &'a mut f64, unit: Unit, most: f64, i18n: &I18n) -> egui::DragValue<'a> {
    let name = unit_name(unit, i18n);
    egui::DragValue::new(mm)
        .range(0.0..=most)
        // One set on a larger wall is kept.
        .clamp_existing_to_range(false)
        .speed(0.0)
        .update_while_editing(false)
        .custom_formatter(move |mm, _| unit.text(mm) + &name)
        .custom_parser(move |text| unit.parse_from_none(text))
}

/// The finest and widest grid, millimetres.
const GRID_LEAST: f64 = 10.0;
const GRID_MOST: f64 = 10_000.0;
/// From where to where it's slid, and each how much it stays, millimetres.
const GRID_SLID: std::ops::RangeInclusive<f64> = 50.0..=1000.0;
const GRID_SNAPS: f64 = 50.0;
/// The same for the floor and the ceiling.
const EDGE_SLID: std::ops::RangeInclusive<f64> = 0.0..=1000.0;
const EDGE_SNAPS: f64 = 10.0;
