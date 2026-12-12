// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod term;

use serde::Serialize;
use std::path::PathBuf;

const DEFAULT_URL: &str = "http://127.0.0.1:3001";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeskInfo {
    version: &'static str,
    daemon_url: String,
}

/// Same lookup as the egui Desk (`aidp-desk/src/config.rs`): `aidp-desk.json` in `$AIDP_DESK_DIR`, else next to the exe.
fn daemon_url() -> String {
    let dir = std::env::var_os("AIDP_DESK_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)))
        .unwrap_or_default();
    std::fs::read_to_string(dir.join("aidp-desk.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("url")?.as_str().map(|u| u.trim_end_matches('/').to_string()))
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| DEFAULT_URL.into())
}

#[tauri::command]
fn desk_info() -> DeskInfo {
    DeskInfo { version: env!("CARGO_PKG_VERSION"), daemon_url: daemon_url() }
}

fn main() {
    tauri::Builder::default()
        .manage(term::Terms::default())
        .invoke_handler(tauri::generate_handler![
            desk_info,
            term::term_open_local,
            term::term_open_remote,
            term::term_attach_remote,
            term::term_input,
            term::term_paste,
            term::term_resize,
            term::term_scroll,
            term::term_select,
            term::term_copy,
            term::term_close
        ])
        .run(tauri::generate_context!())
        .expect("error while running AIDP Desk");
}
