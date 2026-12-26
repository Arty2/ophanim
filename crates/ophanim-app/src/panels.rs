//! The panels, one at a time: the tray, the remote, exporting, the background and the guide.

use egui::{Context, Slider, Ui, vec2};
use ophanim_core::file::{Fit, TILES};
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
    Guide,
}

/// As much of the window's height as the camera's picture may take: a low window still
/// shows all of the box.
const CAMERA_PART: f32 = 0.25;

/// What a panel's button asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Close,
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
    let Some(panel) = app.panel else {
        return;
    };
    let title = match panel {
        Panel::Tray => "tray",
        Panel::Remote => "remote",
        Panel::Export => "export",
        Panel::Background => "background",
        Panel::Guide => "guide",
    };
    let width = match panel {
        Panel::Tray => dialog::WIDE,
        _ => dialog::MEDIUM,
    };
    let title = app.i18n.t(title);
    let answer = dialog::show(ctx, "panel", &title, width, |ui| match panel {
        Panel::Tray => tray::panel(app, ui),
        Panel::Remote => remote_panel(app, ui),
        Panel::Export => exporting::panel(app, ui),
        Panel::Background => background(app, ui),
        Panel::Guide => guide(app, ui),
    });
    match answer {
        None => {}
        Some(Press::Close) => close(app),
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
    if app.panel.take() == Some(Panel::Guide) && !app.settings.guide_seen {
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
        return Buttons::new()
            .main(t("remote-pair"), Press::Pair, is_free)
            .then(t("close"), Press::Close);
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
    Buttons::new()
        .apart(t(record), Press::Record)
        .main(t("remote-aim"), Press::Align, true)
        .then(t("close"), Press::Close)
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
        return Buttons::new().then(app.i18n.t("close"), Press::Close);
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
    Buttons::new()
        .apart(app.i18n.t("remove"), Press::RemoveBackground)
        .then(app.i18n.t("close"), Press::Close)
}

/// How to start, and the keys.
fn guide(app: &mut App, ui: &mut Ui) -> Buttons<Press> {
    let ctx = ui.ctx().clone();
    // In columns, the buttons as wide as each other.
    egui::Grid::new("start").num_columns(2).show(ui, |ui| {
        for (id, button, command) in [
            ("guide-calibrate", "calibrate", Command::Calibrate),
            ("guide-remote", "remote", Command::Panel(Panel::Remote)),
            ("guide-draw", "tray", Command::Panel(Panel::Tray)),
        ] {
            let name = egui::Button::new(app.i18n.t(button)).min_size(vec2(96.0, 0.0));
            if ui.add(name).clicked() {
                close(app);
                app.run(&ctx, command);
            }
            ui.label(app.i18n.t(id));
            ui.end_row();
        }
    });
    ui.add_space(8.0);
    let high = ctx.content_rect().height() * 0.45;
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .max_height(high)
        .show(ui, |ui| {
            egui::Grid::new("keys").num_columns(2).show(ui, |ui| {
                for (keys, id) in KEYS {
                    ui.colored_label(theme::TEXT, *keys);
                    ui.colored_label(theme::TEXT2, app.i18n.t(id));
                    ui.end_row();
                }
            });
        });
    ui.add_space(8.0);
    let mut calm = app.settings.calm;
    if dialog::check(ui, &mut calm, app.i18n.t("calm")) {
        app.settings.calm = calm;
        app.save_settings();
    }
    let mut sounds = app.settings.sounds;
    if dialog::check(ui, &mut sounds, app.i18n.t("sounds")) {
        app.settings.sounds = sounds;
        app.save_settings();
    }
    Buttons::new().then(app.i18n.t("close"), Press::Close)
}

/// The keys, the ones most needed first.
const KEYS: &[(&str, &str)] = &[
    ("Home", "key-puck"),
    ("P  L  R  E  V", "key-tools"),
    ("I  Y  F  T", "key-more-tools"),
    ("Ctrl Z  Ctrl Y", "key-undo"),
    ("Ctrl K  K", "key-calibrate"),
    ("1 – 6  0", "key-scales"),
    ("G  N  M  Q  Shift M", "key-guides"),
    ("U", "units"),
    ("Shift G  Shift T", "key-plan"),
    ("Z", "key-laser"),
    ("O", "tray"),
    ("Ctrl Shift P", "key-words"),
    ("F5", "key-play"),
    ("Shift L  Shift F", "key-lock"),
    ("Ctrl E", "export"),
    ("F11  Shift F11", "key-full"),
    ("H", "key-hide"),
];
