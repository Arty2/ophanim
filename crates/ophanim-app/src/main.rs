//! Ophanim: draw at real size on a projected wall or floor.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod files;
mod i18n;
mod icons;
mod labels;
mod puck;
mod theme;

use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew, wgpu};

/// The window's size before it's made full screen, points.
const WINDOW: [f32; 2] = [1280.0, 800.0];
/// Small enough for a corner of a laptop, large enough for the dial.
const WINDOW_MIN: [f32; 2] = [480.0, 360.0];

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn,ophanim=info".into()),
        )
        .with_writer(std::io::stderr)
        .init();
    // A drawing given on the command line, as Windows does for "Open with".
    let open = std::env::args_os().nth(1).map(Into::into);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("ophanim")
            .with_inner_size(WINDOW)
            .with_min_inner_size(WINDOW_MIN),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: gpu_options(),
        ..Default::default()
    };
    eframe::run_native(
        "Ophanim",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(&cc.egui_ctx, open)))),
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
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}
