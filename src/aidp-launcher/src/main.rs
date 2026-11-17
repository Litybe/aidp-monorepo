#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

mod app;
mod builder;
mod config;
mod exit_plan;
mod git;
mod graceful;
mod jobs;
mod logtail;
mod pidfile;
mod proc_util;
mod process_handle;
mod services;
mod spec;
mod startup;
mod tail_gate;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AIDP Launcher")
            .with_icon(std::sync::Arc::new(egui::IconData {
                rgba: include_bytes!("../../assets/logo/aidp-64.rgba").to_vec(),
                width: 64,
                height: 64,
            }))
            .with_inner_size([900.0, 650.0]),
        ..Default::default()
    };
    eframe::run_native(
        "AIDP Launcher",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
