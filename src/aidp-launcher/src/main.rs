#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

mod app;
mod auto_update;
mod branch;
mod builder;
mod config;
mod exit_plan;
mod git;
mod git_error;
mod git_info;
mod graceful;
mod jobs;
mod kind;
mod last_error;
mod launch_error;
mod log_line;
mod logtail;
mod logview;
mod pidfile;
mod proc_util;
mod process_handle;
mod rotate_error;
mod send_error;
mod services;
mod spec;
mod startup;
mod swap;
mod sync;
mod tail_gate;
mod theme;
mod update_watch;
mod write_private;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(theme::APP_TITLE)
            .with_icon(std::sync::Arc::new(egui::IconData {
                rgba: include_bytes!("../../assets/logo/aidp-64.rgba").to_vec(),
                width: 64,
                height: 64,
            }))
            .with_inner_size([980.0, 640.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        theme::APP_TITLE,
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
