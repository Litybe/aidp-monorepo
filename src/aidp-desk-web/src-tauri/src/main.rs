// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod term;

use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tauri::{Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

const DEFAULT_URL: &str = "http://127.0.0.1:3001";
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const FOLLOW_SECS: u64 = 10;
const FOLLOW_STEP: Duration = Duration::from_millis(500);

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

/// `--url <daemon>` (the launcher passes it) wins over `aidp-desk.json`.
fn arg_url() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = match arg.strip_prefix("--url=") {
            Some(v) => Some(v.to_string()),
            None if arg == "--url" => args.next(),
            None => continue,
        };
        return value
            .map(|v| v.trim().trim_end_matches('/').to_string())
            .filter(|v| !v.is_empty());
    }
    None
}

fn daemon_url() -> String {
    arg_url().unwrap_or_else(|| read_config().0)
}

/// True when the daemon at `url` answers `GET /api/health` within `PROBE_TIMEOUT` (any non-5xx reply: a token wall is still a daemon).
fn daemon_answers(url: &Url) -> bool {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};
    let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else {
        return false;
    };
    let Some(addr) = (host, port)
        .to_socket_addrs()
        .ok()
        .and_then(|mut a| a.next())
    else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, PROBE_TIMEOUT) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(PROBE_TIMEOUT));
    let _ = stream.set_write_timeout(Some(PROBE_TIMEOUT));
    let request = format!("GET /api/health HTTP/1.0\r\nHost: {host}:{port}\r\n\r\n");
    let mut head = [0u8; 12];
    stream.write_all(request.as_bytes()).is_ok()
        && stream.read_exact(&mut head).is_ok()
        && head.starts_with(b"HTTP/1.")
        && matches!(head[9], b'1'..=b'4')
}

/// The daemon's origin when it answers: the window then loads the UI it serves, else the embedded build.
fn live_daemon() -> Option<Url> {
    let url: Url = daemon_url().parse().ok()?;
    (matches!(url.scheme(), "http" | "https") && daemon_answers(&url)).then_some(url)
}

/// First `Some` of `probe`, retried every `step` until `limit` has passed.
fn poll_until<T>(
    limit: Duration,
    step: Duration,
    mut probe: impl FnMut() -> Option<T>,
) -> Option<T> {
    let deadline = std::time::Instant::now() + limit;
    loop {
        if let Some(found) = probe() {
            return Some(found);
        }
        if std::time::Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(step);
    }
}

/// Embedded fallback: probes the daemon for `FOLLOW_SECS` and navigates the window to its UI as soon as it answers.
fn follow_daemon_when_up(window: tauri::WebviewWindow) {
    std::thread::spawn(move || {
        if let Some(url) = poll_until(Duration::from_secs(FOLLOW_SECS), FOLLOW_STEP, live_daemon) {
            let _ = window.navigate(url);
        }
    });
}

#[tauri::command]
fn desk_info() -> DeskInfo {
    let (_, token) = read_config();
    let daemon_url = daemon_url();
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

/// The app's own origin: `tauri.localhost` (`tauri://localhost` off Windows), the Vite dev server in debug, the daemon the window loaded.
fn is_app_origin(url: &Url, daemon: Option<&Url>) -> bool {
    if daemon.is_some_and(|d| d.origin() == url.origin()) {
        return true;
    }
    match (url.scheme(), url.host_str()) {
        ("tauri", Some("localhost")) => true,
        ("http" | "https", Some("tauri.localhost")) => true,
        ("http", Some("127.0.0.1")) => cfg!(debug_assertions) && url.port() == Some(5183),
        _ => false,
    }
}

/// `on_navigation` guard: the app stays in its origin, http(s) elsewhere goes to the system browser, the rest is refused.
fn nav_guard(app: tauri::AppHandle, daemon: Option<Url>) -> impl Fn(&Url) -> bool + Send + 'static {
    move |url| {
        if is_app_origin(url, daemon.as_ref()) {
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
    let main = app
        .get_webview_window("main")
        .ok_or("fenêtre principale absente")?;
    let current = main.url().map_err(|e| e.to_string())?;
    let url = current.join(route).map_err(|e| e.to_string())?;
    let daemon = (current.scheme() != "tauri" && current.host_str() != Some("tauri.localhost"))
        .then_some(current);
    let label = format!("detached-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    WebviewWindowBuilder::new(&app, label, WebviewUrl::External(url))
        .title("AIDP Desk")
        .inner_size(1100.0, 800.0)
        .disable_drag_drop_handler()
        .on_navigation(nav_guard(app.clone(), daemon))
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
            // Built here (not in tauri.conf.json) to carry the navigation guard. The daemon's UI when it answers, else the embedded build.
            let daemon = live_daemon();
            let embedded = daemon.is_none();
            let target = daemon
                .clone()
                .map_or_else(WebviewUrl::default, WebviewUrl::External);
            let window = WebviewWindowBuilder::new(app, "main", target)
                .title("AIDP Desk")
                .inner_size(1400.0, 900.0)
                .disable_drag_drop_handler()
                // The guard also lets the embedded window follow the daemon once it comes up.
                .on_navigation(nav_guard(
                    app.handle().clone(),
                    daemon.or_else(|| daemon_url().parse().ok()),
                ))
                .build()?;
            if embedded {
                follow_daemon_when_up(window);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                window.state::<term::Terms>().close_owned(window.label());
            }
        })
        .invoke_handler(tauri::generate_handler![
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
        let ok = |u: &str| is_app_origin(&u.parse().unwrap(), None);
        assert!(ok("http://tauri.localhost/terminals"));
        assert!(ok("tauri://localhost/"));
        assert!(!ok("https://evil.com/"));
        assert!(!ok("http://tauri.localhost.evil.com/"));
        assert!(!ok("file:///c:/x"));
        assert!(!ok("http://127.0.0.1:3001/"));
    }

    #[test]
    fn navigation_follows_the_daemon_origin_only() {
        let daemon: super::Url = "http://127.0.0.1:3001".parse().unwrap();
        let ok = |u: &str| is_app_origin(&u.parse().unwrap(), Some(&daemon));
        assert!(ok("http://127.0.0.1:3001/sessions"));
        assert!(!ok("http://127.0.0.1:3002/"));
        assert!(!ok("http://localhost:3001/"));
        assert!(!ok("https://127.0.0.1:3001/"));
    }

    #[test]
    fn probe_needs_a_listening_daemon() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url: super::Url = format!("http://{}", listener.local_addr().unwrap())
            .parse()
            .unwrap();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let _ = s.read(&mut [0u8; 256]);
            s.write_all(b"HTTP/1.1 200 OK\r\n\r\n{}").unwrap();
        });
        assert!(super::daemon_answers(&url));
        server.join().unwrap();
        assert!(!super::daemon_answers(&url));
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
    fn poll_until_retries_then_gives_up() {
        let (step, mut calls) = (std::time::Duration::from_millis(1), 0);
        let found = super::poll_until(std::time::Duration::from_secs(5), step, || {
            calls += 1;
            (calls == 3).then_some(calls)
        });
        assert_eq!(found, Some(3));
        let never = super::poll_until(std::time::Duration::from_millis(20), step, || None::<u8>);
        assert_eq!(never, None);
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
