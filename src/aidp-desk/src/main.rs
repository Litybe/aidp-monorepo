#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod actions;
mod api;
mod app;
mod config;
mod cx;
mod format;
mod forms;
mod nav;
mod notify;
mod pages;
mod palette;
mod panes;
mod providers;
mod realtime;
mod run_dialog;
mod session_actions;
mod session_status;
mod settings_form;
mod shell;
mod shortcuts;
mod shots;
mod store;
mod text_menu;
mod theme;
mod tickets;
mod ui;
mod undo;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut cfg = config::Config::load();
    if let Some(u) = config::cli_value(&args, "--url") {
        cfg.url = u;
    }
    if let Some(t) = config::cli_value(&args, "--token") {
        cfg.token = Some(t);
        cfg.remember = false; // a CLI token is never written to disk
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AIDP Desk")
            .with_icon(std::sync::Arc::new(egui::IconData {
                rgba: include_bytes!("../../assets/logo/aidp-64.rgba").to_vec(),
                width: 64,
                height: 64,
            }))
            .with_inner_size(if std::env::var_os("AIDP_DESK_SHOTS").is_some() {
                // `AIDP_DESK_SHOTS_SIZE=1920x1080` overrides the capture size.
                std::env::var("AIDP_DESK_SHOTS_SIZE")
                    .ok()
                    .and_then(|s| {
                        let (w, h) = s.split_once('x')?;
                        Some([w.parse().ok()?, h.parse().ok()?])
                    })
                    .unwrap_or([1400.0, 900.0])
            } else {
                [1280.0, 800.0]
            })
            .with_min_inner_size([800.0, 500.0]),
        renderer: eframe::Renderer::Glow,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };
    eframe::run_native(
        "AIDP Desk",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc, cfg)))),
    )
}
