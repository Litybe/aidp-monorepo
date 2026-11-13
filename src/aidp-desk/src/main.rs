#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Foundation API: page agents use it progressively, so unused items are expected for now.
#![allow(dead_code, unused_imports)]
mod actions;
mod api;
mod app;
mod config;
mod cx;
mod format;
mod forms;
mod nav;
mod pages;
mod palette;
mod realtime;
mod run_dialog;
mod shell;
mod shortcuts;
mod store;
mod theme;
mod ui;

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
            .with_inner_size([1280.0, 800.0])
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
