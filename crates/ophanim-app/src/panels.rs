//! The panels, one at a time: the tray, the remote, exporting, the background, the settings and
//! the controls.

use egui::{Context, Slider, Ui, vec2};
use ophanim_core::board::Board;
use ophanim_core::eye::Perspective;
use ophanim_core::file::{Fit, TILES};
use ophanim_core::settings::{MAP_LEAST, MAP_MOST};
use ophanim_core::solid::Shader;
use ophanim_core::units::Unit;
use ophanim_core::view::SCALES;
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
    /// Keeps the settings' changes.
    Save,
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
        // Closed without saving them.
        app.changes = Changes::default();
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
            controls::panel(&app.i18n, ui);
            Buttons::new(app.i18n.t("close"), Press::Close)
        }
    });
    match answer {
        None => {}
        Some(Press::Close) => close(app),
        Some(Press::Save) => {
            save(app, ctx);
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

/// What was changed in the settings, until it's saved.
#[derive(Debug, Clone, Copy, Default)]
pub struct Changes {
    unit: Option<Unit>,
    shader: Option<Shader>,
    perspective: Option<Perspective>,
    sounds: Option<bool>,
    calm: Option<bool>,
    /// Percent; 0 hides it.
    map: Option<f64>,
    check_updates: Option<bool>,
    scale: Option<f64>,
    /// The floor's and the ceiling's heights.
    edges: Option<[f64; 2]>,
    /// Whether the grid shows, and how far apart its dots are.
    grid: Option<(bool, f64)>,
}

fn save(app: &mut App, ctx: &Context) {
    let changes = std::mem::take(&mut app.changes);
    app.board.unit = changes.unit.unwrap_or(app.board.unit);
    app.board.shader = changes.shader.unwrap_or(app.board.shader);
    app.settings.perspective = changes.perspective.unwrap_or(app.settings.perspective);
    app.settings.sounds = changes.sounds.unwrap_or(app.settings.sounds);
    app.settings.calm = changes.calm.unwrap_or(app.settings.calm);
    if let Some(size) = changes.map {
        app.settings.map = size > 0.0;
        if app.settings.map {
            // Hidden, it keeps the size it had.
            app.settings.map_size = size.max(MAP_LEAST);
        }
    }
    if let Some(on) = changes.check_updates {
        app.run(ctx, Command::CheckAtStart(on));
    }
    if let Some(scale) = changes.scale {
        app.set_scale(ctx, scale);
    }
    if let Some(edges) = changes.edges {
        [app.settings.floor, app.settings.ceiling] = edges;
    }
    if let Some((is_shown, step)) = changes.grid {
        app.board.grid = is_shown;
        app.settings.grid = step;
        app.board.grid_mm = step;
    }
    app.save_settings();
}

/// What's set once, then what's switched on and off.
fn settings(app: &mut App, ui: &mut Ui) -> Buttons<Press> {
    let ctx = ui.ctx().clone();
    let set_up = |is_done| {
        if is_done {
            theme::TEXT2
        } else {
            theme::WARNING
        }
    };
    let is_calibrated = app.screen.is_calibrated();
    let is_connected = app.remote.is_connected();
    let size = if is_calibrated {
        "settings-calibrated"
    } else {
        "settings-not-calibrated"
    };
    let remote = if is_connected {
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
            set_up(is_calibrated),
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
        dialog::choice(ui, app.i18n.t(name), |ui| {
            let button = egui::Button::new(app.i18n.t(button)).min_size(vec2(SET_UP, 0.0));
            if ui.add(button).clicked() {
                // It's on to the next box, not back.
                save(app, &ctx);
                close(app);
                app.run(&ctx, command);
            }
            ui.add_space(4.0);
            ui.colored_label(color, app.i18n.t(state));
        });
    }
    let mut unit = app.changes.unit.unwrap_or(app.board.unit);
    dialog::choice(ui, app.i18n.t("units"), |ui| {
        for (this, id) in [
            (Unit::Mm, "unit-mm"),
            (Unit::Cm, "unit-cm"),
            (Unit::M, "unit-m"),
            (Unit::Feet, "unit-feet"),
        ] {
            dialog::pick(ui, &mut unit, this, app.i18n.t(id));
        }
    });
    if unit != app.changes.unit.unwrap_or(app.board.unit) {
        app.changes.unit = Some(unit);
    }
    if app.lit.is_able() {
        dialog::choice(ui, app.i18n.t("shader"), |ui| {
            for (this, id) in [
                (Shader::Line, "shader-line"),
                (Shader::Cell, "shader-cell"),
                (Shader::Clay, "shader-clay"),
            ] {
                let mut shader = app.changes.shader.unwrap_or(app.board.shader);
                if dialog::pick(ui, &mut shader, this, app.i18n.t(id)) {
                    app.changes.shader = Some(shader);
                }
            }
        });
    }
    dialog::choice(ui, app.i18n.t("perspective"), |ui| {
        for (this, id) in [
            (Perspective::Off, "perspective-off"),
            (Perspective::Standing, "perspective-standing"),
            (Perspective::Remote, "remote"),
        ] {
            let mut from = app.changes.perspective.unwrap_or(app.settings.perspective);
            if dialog::pick(ui, &mut from, this, app.i18n.t(id)) {
                app.changes.perspective = Some(from);
            }
        }
    });
    scale_row(app, ui);
    let high = f64::from(app.screen.canvas()[1]) * app.screen.mm_per_px();
    let was = [app.settings.floor, app.settings.ceiling];
    let was = app.changes.edges.unwrap_or(was);
    let mut edges = was;
    for (i, id) in ["floor", "ceiling"].into_iter().enumerate() {
        // The two never pass each other.
        let most = (high - edges[1 - i]).max(0.0);
        dialog::choice(ui, app.i18n.t(id), |ui| {
            length(ui, &mut edges[i], unit, most, &app.i18n);
        });
    }
    if edges != was {
        app.changes.edges = Some(edges);
    }
    grid_row(app, ui, unit);
    map_row(app, ui);
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(4.0);
    let is_release = app.updates.is_release();
    let App {
        i18n,
        settings,
        changes,
        ..
    } = app;
    for (id, change, was, is_shown) in [
        ("sounds", &mut changes.sounds, settings.sounds, true),
        ("calm", &mut changes.calm, settings.calm, true),
        (
            "check-at-start",
            &mut changes.check_updates,
            settings.check_updates,
            is_release,
        ),
    ] {
        let mut on = change.unwrap_or(was);
        if is_shown && dialog::check(ui, &mut on, i18n.t(id)) {
            *change = Some(on);
        }
    }
    Buttons::new(i18n.t("close"), Press::Close)
        .main(i18n.t("save"), Press::Save, true)
        .then(i18n.t("cancel"), Press::Close)
}

fn scale_row(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let picked = app.changes.scale.map(|s| format!("1:{s}"));
    let scale_now = picked.unwrap_or_else(|| app.view.scale_text());
    let scales = SCALES.map(|s| (s, format!("1:{s}")));
    dialog::choice(ui, app.i18n.t("scale"), |ui| {
        // All of them beside each other.
        ui.spacing_mut().button_padding.x = 5.0;
        ui.spacing_mut().item_spacing.x = 5.0;
        for (scale, text) in &scales {
            let mut picked = scale_now.clone();
            if dialog::pick(ui, &mut picked, text.clone(), text.clone()) {
                app.changes.scale = Some(*scale);
            }
        }
        // Another one, typed or zoomed to.
        let is_other = !scales.iter().any(|(_, text)| *text == scale_now);
        let other = if is_other { &*scale_now } else { "…" };
        let mut shown = is_other;
        if dialog::pick(ui, &mut shown, true, other) {
            // It's on to the box where it's typed.
            save(app, &ctx);
            close(app);
            app.run(&ctx, Command::TypeScale);
        }
    });
}

/// How large the map is, or that there's none.
fn map_row(app: &mut App, ui: &mut Ui) {
    let own = if app.settings.map {
        app.settings.map_size
    } else {
        0.0
    };
    let was = app.changes.map.unwrap_or(own);
    let mut size = was;
    dialog::choice(ui, app.i18n.t("map-size"), |ui| {
        let hidden = app.i18n.t("map-hidden");
        let field = egui::DragValue::new(&mut size)
            .range(0.0..=MAP_MOST)
            .speed(1.0)
            .update_while_editing(false)
            .custom_formatter(|size, _| {
                if size > 0.0 {
                    format!("{size:.0} %")
                } else {
                    hidden.to_string()
                }
            })
            .custom_parser(|text| text.trim().trim_end_matches('%').trim().parse().ok());
        ui.add_sized(vec2(SET_UP, ui.spacing().interact_size.y), field);
    });
    if size != was {
        // Smaller than the smallest is on the way to none.
        let least = MAP_LEAST;
        app.changes.map = Some(match size {
            s if s >= least => s.round(),
            _ if was >= least => 0.0,
            s if s > 0.0 => least,
            _ => 0.0,
        });
    }
}

/// How far apart the grid's dots are, or that there are none.
fn grid_row(app: &mut App, ui: &mut Ui, unit: Unit) {
    let was = app.changes.grid;
    let was = was.unwrap_or((app.board.grid, app.settings.grid));
    let (is_shown, mm) = was;
    dialog::choice(ui, app.i18n.t("grid"), |ui| {
        let mut now = is_shown.then_some(mm > 0.0);
        dialog::pick(ui, &mut now, None, app.i18n.t("grid-none"));
        dialog::pick(ui, &mut now, Some(false), app.i18n.t("grid-auto"));
        let own = if now == Some(false) { 0.0 } else { mm };
        let shown = if own > 0.0 {
            own
        } else {
            Board::automatic_step(app.view.px_per_mm())
        };
        let mut step = shown;
        length(ui, &mut step, unit, GRID_MOST, &app.i18n);
        let now = if step == shown {
            (now.is_some(), own)
        } else {
            (true, step.max(GRID_LEAST))
        };
        if now != was {
            app.changes.grid = Some(now);
        }
    });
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

/// A length to drag, or to click and type.
fn length(ui: &mut Ui, mm: &mut f64, unit: Unit, most: f64, i18n: &I18n) {
    let name = unit_name(unit, i18n);
    let field = egui::DragValue::new(mm)
        .range(0.0..=most)
        // One set on a larger wall is kept.
        .clamp_existing_to_range(false)
        .speed(DRAGGED)
        .update_while_editing(false)
        .custom_formatter(|mm, _| unit.text(mm) + &name)
        .custom_parser(|text| unit.parse_from_none(text));
    ui.add_sized(vec2(SET_UP, ui.spacing().interact_size.y), field);
}

/// The finest and widest grid, millimetres.
const GRID_LEAST: f64 = 10.0;
const GRID_MOST: f64 = 10_000.0;
/// How much a length changes with each point it's dragged, millimetres.
const DRAGGED: f64 = 5.0;
/// The width of the buttons beside each other's rows, points.
const SET_UP: f32 = 96.0;
