// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod term;

use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::{Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

const DEFAULT_URL: &str = "http://127.0.0.1:3001";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeskInfo {
    version: &'static str,
    daemon_url: String,
    token: Option<String>,
}

/// `url` (default `DEFAULT_URL`) and optional `token` from the text of `aidp-desk.json`.
fn parse_config(text: &str) -> (String, Option<String>) {
    let v = serde_json::from_str::<serde_json::Value>(text).unwrap_or_default();
    let get = |k: &str| {
        v.get(k)
            .and_then(|s| s.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    (
        get("url")
            .map(|u| u.trim_end_matches('/').to_string())
            .unwrap_or_else(|| DEFAULT_URL.into()),
        get("token"),
    )
}

/// `aidp-desk.json` in `$AIDP_DESK_DIR`, else next to the exe.
fn read_config() -> (String, Option<String>) {
    let dir = std::env::var_os("AIDP_DESK_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(PathBuf::from))
        })
        .unwrap_or_default();
    parse_config(&std::fs::read_to_string(dir.join("aidp-desk.json")).unwrap_or_default())
}

fn daemon_url() -> String {
    read_config().0
}

#[tauri::command]
fn desk_info() -> DeskInfo {
    let (daemon_url, token) = read_config();
    DeskInfo {
        version: env!("CARGO_PKG_VERSION"),
        daemon_url,
        token,
    }
}

/// In-app route only (`/path?query`): never a URL, so a webview cannot be pointed elsewhere.
fn safe_route(route: &str) -> Option<&str> {
    (route.starts_with('/')
        && !route.starts_with("//")
        && !route.contains("//")
        && !route.contains([':', '\\'])
        && !route.chars().any(|c| c.is_control() || c.is_whitespace()))
    .then_some(route)
}

/// The app's own origin: `tauri.localhost` (`tauri://localhost` off Windows), the Vite dev server in debug.
fn is_app_origin(url: &Url) -> bool {
    match (url.scheme(), url.host_str()) {
        ("tauri", Some("localhost")) => true,
        ("http" | "https", Some("tauri.localhost")) => true,
        ("http", Some("127.0.0.1")) => cfg!(debug_assertions) && url.port() == Some(5183),
        _ => false,
    }
}

/// `on_navigation` guard: the app stays in its origin, http(s) elsewhere goes to the system browser, the rest is refused.
fn nav_guard(app: tauri::AppHandle) -> impl Fn(&Url) -> bool + Send + 'static {
    move |url| {
        if is_app_origin(url) {
            return true;
        }
        if matches!(url.scheme(), "http" | "https") {
            let _ = app.opener().open_url(url.as_str(), None::<&str>);
        }
        false
    }
}

/// Opens Studio at `route` in a new window (`detached-N`, allowed by the capability).
#[tauri::command]
async fn open_window(app: tauri::AppHandle, route: String) -> Result<(), String> {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let route = safe_route(&route).ok_or("route invalide")?;
    let url = app
        .get_webview_window("main")
        .ok_or("fenêtre principale absente")?
        .url()
        .map_err(|e| e.to_string())?
        .join(route)
        .map_err(|e| e.to_string())?;
    let label = format!("detached-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    WebviewWindowBuilder::new(&app, label, WebviewUrl::External(url))
        .title("AIDP Desk")
        .decorations(false)
        .inner_size(1100.0, 800.0)
        .disable_drag_drop_handler()
        .on_navigation(nav_guard(app.clone()))
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .manage(term::Terms::default())
        .setup(|app| {
            // Built here (not in tauri.conf.json) to carry the navigation guard.
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("AIDP Desk")
                .decorations(false)
                .inner_size(1400.0, 900.0)
                .disable_drag_drop_handler()
                .on_navigation(nav_guard(app.handle().clone()))
                .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                window.state::<term::Terms>().close_owned(window.label());
            }
        })
        .invoke_handler(tauri::generate_handler![
            browser::browser_close,
            browser::browser_navigate,
            browser::browser_open,
            browser::browser_resize,
            desk_info,
            open_window,
            term::term_close_all,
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

#[cfg(test)]
mod tests {
    use super::{is_app_origin, parse_config, safe_route};

    #[test]
    fn navigation_stays_in_app_origin() {
        let ok = |u: &str| is_app_origin(&u.parse().unwrap());
        assert!(ok("http://tauri.localhost/terminals"));
        assert!(ok("tauri://localhost/"));
        assert!(!ok("https://evil.com/"));
        assert!(!ok("http://tauri.localhost.evil.com/"));
        assert!(!ok("file:///c:/x"));
        assert!(!ok("http://127.0.0.1:3001/"));
    }

    #[test]
    fn config_url_and_token() {
        assert_eq!(
            parse_config(r#"{"url":"http://h:1/ ","token":" t "}"#),
            ("http://h:1".into(), Some("t".into()))
        );
        assert_eq!(parse_config("nope"), ("http://127.0.0.1:3001".into(), None));
        assert_eq!(
            parse_config(r#"{"url":"","token":""}"#),
            ("http://127.0.0.1:3001".into(), None)
        );
    }

    #[test]
    fn route_must_stay_in_app() {
        assert_eq!(
            safe_route("/terminals?attach=a"),
            Some("/terminals?attach=a")
        );
        for bad in [
            "terminals",
            "//evil.com",
            "/http://x",
            "/\\evil",
            "/\t/evil.com",
            "//x",
            "/a:b",
            "/a b",
            "/a\n",
            "/a//b",
        ] {
            assert_eq!(safe_route(bad), None, "{bad}");
        }
    }
}
