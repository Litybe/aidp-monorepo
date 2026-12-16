/// Every `#[tauri::command]` of `main.rs` / `term/`: the page may be served by the daemon (a remote origin), where Tauri only runs commands a capability allows.
const COMMANDS: &[&str] = &[
    "desk_info",
    "open_window",
    "term_close_all",
    "term_open_local",
    "term_open_remote",
    "term_attach_remote",
    "term_input",
    "term_paste",
    "term_resize",
    "term_scroll",
    "term_select",
    "term_copy",
    "term_close",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri build");
}
