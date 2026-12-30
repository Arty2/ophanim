//! Ophanim: draw at real size on a projected wall or floor.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod aiming;
mod app;
mod beyond;
mod burning;
mod calibrate;
mod canvas;
mod chrome;
mod controls;
mod cutting;
mod data;
mod debug;
mod dialog;
mod errors;
mod exporting;
mod files;
mod forces;
mod graphics;
mod happening;
mod helper;
mod i18n;
mod icons;
mod keeper;
mod keyboard;
mod labels;
mod laser;
mod link;
mod lit;
mod menu;
mod minimap;
mod monitors;
mod notes;
mod outlines;
mod pad;
mod panels;
mod pictures;
mod plans;
mod playing;
mod preferences;
mod puck;
mod real;
mod remote;
mod render;
mod screen;
mod sizes;
mod sweeping;
mod theme;
mod tray;
mod typing;
mod updater;
mod video;
mod wordbox;

use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew, wgpu};

/// ◎, for the window. The exe's comes from `ophanim.ico` (build.rs).
const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/icon/ophanim-256.png");

/// The window's size before it's made full screen, points.
const WINDOW: [f32; 2] = [1280.0, 800.0];
/// Small enough for a corner of a laptop, large enough for the dial.
const WINDOW_MIN: [f32; 2] = [480.0, 360.0];

fn main() -> anyhow::Result<()> {
    let mut arguments = std::env::args_os().skip(1);
    let first = arguments.next();
    if first.as_deref() == Some(helper::ARGUMENT.as_ref()) {
        return helper::run(arguments.next().as_deref().and_then(|a| a.to_str()));
    }
    errors::start_logging();
    let folder = data::folder();
    if let Some(folder) = &folder {
        errors::report_crashes(data::logs(folder));
    }
    let (running, last_run) = folder.as_deref().and_then(data::Running::start).unzip();
    // A drawing given on the command line, as Windows does for "Open with".
    let open = first.map(Into::into);
    let mut start = app::Start {
        open,
        folder,
        running,
        last_run: last_run.unwrap_or_default(),
        graphics: String::new(),
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("ophanim")
        // The canvas is all of it: `chrome.rs` has the buttons and edges.
        .with_decorations(false)
        .with_inner_size(WINDOW)
        .with_min_inner_size(WINDOW_MIN);
    match eframe::icon_data::from_png_bytes(APP_ICON_PNG) {
        Ok(icon) => viewport = viewport.with_icon(icon),
        Err(e) => tracing::warn!("app icon: {e}"),
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: gpu_options(),
        ..Default::default()
    };
    eframe::run_native(
        "Ophanim",
        options,
        Box::new(move |cc| {
            if let Some(render) = &cc.wgpu_render_state {
                let card = render.adapter.get_info();
                start.graphics = format!(
                    "{} ({}, {} {})",
                    card.name, card.backend, card.driver, card.driver_info
                );
            }
            let mut app = app::App::new(&cc.egui_ctx, start);
            app.lit.start(cc.wgpu_render_state.as_ref());
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("the window couldn't be opened: {e}"))
}

/// The renderer: DirectX 12 only on Windows, which every Windows 11 PC has. Trying the
/// others first loads every graphics driver's Vulkan for nothing. `WGPU_BACKEND`
/// overrides it, for troubleshooting.
fn gpu_options() -> WgpuConfiguration {
    let default = if cfg!(windows) {
        wgpu::Backends::DX12
    } else {
        wgpu::Backends::PRIMARY
    };
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = wgpu::Backends::from_env().unwrap_or(default);
    // Its own clock, if it has one, for the report.
    let usual = std::sync::Arc::clone(&setup.device_descriptor);
    setup.device_descriptor = std::sync::Arc::new(move |adapter| {
        let mut device = usual(adapter);
        device.required_features |= adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        device
    });
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}
