//! The panels, one at a time: the tray, the remote, exporting, the background, the settings and
//! the keyboard shortcuts.

use egui::{Context, Frame, RichText, Slider, Stroke, Ui, vec2};
use ophanim_core::file::{Fit, TILES};
use ophanim_core::units::Unit;
use ophanim_win::pairing::Failed;

use crate::app::{App, Command};
use crate::dialog::{self, Buttons};
use crate::remote::{self, State};
use crate::{aiming, exporting, theme, tray};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Tray,
    Remote,
    Export,
    Background,
    Settings,
    /// The keyboard shortcuts.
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
        Panel::Tray | Panel::Keys => dialog::WIDE,
        _ => dialog::MEDIUM,
    };
    let title = app.i18n.t(title);
    let answer = dialog::show(ctx, "panel", &title, width, |ui| match panel {
        Panel::Tray => tray::panel(app, ui),
        Panel::Remote => remote_panel(app, ui),
        Panel::Export => exporting::panel(app, ui),
        Panel::Background => background(app, ui),
        Panel::Settings => settings(app, ui),
        Panel::Keys => keys(app, ui),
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
    sounds: Option<bool>,
    calm: Option<bool>,
    check_updates: Option<bool>,
}

fn save(app: &mut App, ctx: &Context) {
    let changes = std::mem::take(&mut app.changes);
    app.board.unit = changes.unit.unwrap_or(app.board.unit);
    app.settings.sounds = changes.sounds.unwrap_or(app.settings.sounds);
    app.settings.calm = changes.calm.unwrap_or(app.settings.calm);
    if let Some(on) = changes.check_updates {
        app.run(ctx, Command::CheckAtStart(on));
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

/// The width of the buttons beside each other's rows, points.
const SET_UP: f32 = 96.0;
/// Room for the keys, before what they do.
const KEYS_WIDE: f32 = 116.0;
/// The most of the window's height that the shortcuts take.
const KEYS_PART: f32 = 0.7;

/// The keyboard shortcuts, in two columns of groups.
fn keys(app: &App, ui: &mut Ui) -> Buttons<Press> {
    let high = ui.ctx().content_rect().height() * KEYS_PART;
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .max_height(high)
        .show(ui, |ui| {
            dialog::halves(ui, |left, right| {
                for (ui, groups) in [(left, LEFT), (right, RIGHT)] {
                    for (title, rows) in groups {
                        let title = RichText::new(app.i18n.t(title)).color(theme::ACCENT);
                        ui.label(title);
                        for (keys, id) in *rows {
                            shortcut(ui, keys, app.i18n.t(id));
                        }
                        ui.add_space(8.0);
                    }
                }
            });
        });
    Buttons::new(app.i18n.t("close"), Press::Close)
}

/// A row: each key in an outline of its own, then what they do.
fn shortcut(ui: &mut Ui, keys: &str, does: String) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let start = ui.cursor().min.x;
        for key in keys.split(' ') {
            if key == "–" {
                ui.colored_label(theme::TEXT2, key);
                continue;
            }
            Frame::new()
                .stroke(Stroke::new(1.0, theme::LINE))
                .corner_radius(3)
                .inner_margin(egui::Margin::symmetric(5, 0))
                .show(ui, |ui| ui.label(RichText::new(key).size(12.0)));
        }
        ui.add_space((start + KEYS_WIDE - ui.cursor().min.x).max(0.0));
        ui.colored_label(theme::TEXT2, does);
    });
}

/// Groups of shortcuts: the keys of each, and what they do.
type Groups = &'static [(&'static str, &'static [(&'static str, &'static str)])];

const LEFT: Groups = &[
    (
        "keys-tools",
        &[
            ("V", "tool-select"),
            ("P", "tool-pen"),
            ("L", "tool-line"),
            ("R", "tool-rect"),
            ("I", "tool-text"),
            ("Y", "tool-measure"),
            ("E", "tool-eraser"),
            ("F", "tool-person"),
            ("Z", "key-laser"),
            ("Home", "key-puck"),
        ],
    ),
    (
        "keys-edit",
        &[
            ("Ctrl Z", "undo"),
            ("Ctrl Y", "redo"),
            ("Ctrl D", "duplicate"),
            ("Del", "delete"),
            ("Shift L", "lock"),
            ("Shift F", "fade"),
            ("C", "add-version"),
        ],
    ),
];

const RIGHT: Groups = &[
    (
        "keys-size",
        &[
            ("Ctrl K", "calibrate"),
            ("K", "key-card"),
            ("1 – 6", "key-scales"),
            ("0", "key-scale"),
            ("U", "units"),
        ],
    ),
    (
        "keys-view",
        &[
            ("G", "grid"),
            ("N", "snap"),
            ("M", "sizes"),
            ("Shift G", "plan"),
            ("Shift T", "turn-view"),
            ("F11", "full-screen"),
            ("H", "key-hide"),
        ],
    ),
    (
        "keys-open",
        &[
            ("Ctrl Shift P", "words"),
            ("O", "tray"),
            ("F5", "play"),
            ("Ctrl E", "export"),
            ("Ctrl ,", "settings"),
        ],
    ),
];
