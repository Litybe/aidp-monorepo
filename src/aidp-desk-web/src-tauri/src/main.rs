// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod desk_error;
mod local_file;
mod nav_action;
mod term;

use aidp_daemon_client::{DEFAULT_GATEWAY_URL, HEALTH_PATH};
use desk_error::DeskError;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;

const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const FOLLOW_FIRST: Duration = Duration::from_secs(1);
const FOLLOW_MAX: Duration = Duration::from_secs(15);
const CONFIG_FILE: &str = "aidp-desk.json";

/// The daemon this Desk talks to, read once at startup.
struct DeskConfig {
    url: String,
    token: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeskInfo {
    version: &'static str,
    daemon_url: String,
    token: Option<String>,
}

/// `url` (default `DEFAULT_GATEWAY_URL`) and optional `token` from the text of `aidp-desk.json`.
fn parse_config(text: &str) -> (String, Option<String>) {
    let text = text.trim_start_matches('\u{feff}');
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
            .unwrap_or_else(|| DEFAULT_GATEWAY_URL.into()),
        get("token"),
    )
}

/// What is wrong with a non-blank `aidp-desk.json`; a usable `url` or `token` still applies.
fn config_problem(text: &str) -> Option<String> {
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return None;
    }
    let value = match serde_json::from_str::<serde_json::Value>(text) {
        Ok(value) => value,
        Err(error) => return Some(error.to_string()),
    };
    if !value.is_object() {
        return Some("un objet JSON est attendu".into());
    }
    ["url", "token"]
        .into_iter()
        .find(|key| {
            value
                .get(key)
                .is_some_and(|field| !field.is_string() && !field.is_null())
        })
        .map(|key| format!("`{key}` doit être une chaîne"))
}

/// The config of `dir`, with the message to show when the file exists but cannot be used.
fn read_config(dir: &Path) -> (DeskConfig, Option<String>) {
    let path = dir.join(CONFIG_FILE);
    let (text, problem) = match std::fs::read_to_string(&path) {
        Ok(text) => {
            let problem = config_problem(&text).map(|why| format!("invalide : {why}"));
            (text, problem)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (String::new(), None),
        Err(error) => (String::new(), Some(format!("illisible : {error}"))),
    };
    let (url, token) = parse_config(&text);
    let problem = problem.map(|why| format!("{} {why}", path.display()));
    (DeskConfig { url, token }, problem)
}

/// `$AIDP_DESK_DIR`, else the folder of the exe.
fn config_dir() -> PathBuf {
    std::env::var_os("AIDP_DESK_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(PathBuf::from))
        })
        .unwrap_or_default()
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
    let request = format!("GET {HEALTH_PATH} HTTP/1.0\r\nHost: {host}:{port}\r\n\r\n");
    let mut head = [0u8; 12];
    stream.write_all(request.as_bytes()).is_ok()
        && stream.read_exact(&mut head).is_ok()
        && head.starts_with(b"HTTP/1.")
        && matches!(head[9], b'1'..=b'4')
}

pub(crate) fn is_http(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

/// The daemon's origin when it answers: the window then loads the UI it serves, else the embedded build.
fn live_daemon(daemon_url: &str) -> Option<Url> {
    let url: Url = daemon_url.parse().ok()?;
    (is_http(&url) && daemon_answers(&url)).then_some(url)
}

/// First `Some` of `probe`, retried with a delay that starts at `first` and doubles up to `max`; never gives up.
fn poll_backoff<T>(first: Duration, max: Duration, mut probe: impl FnMut() -> Option<T>) -> T {
    let mut delay = first;
    loop {
        if let Some(found) = probe() {
            return found;
        }
        std::thread::sleep(delay);
        delay = (delay * 2).min(max);
    }
}

/// Embedded fallback: probes the daemon with backoff and navigates the window to its UI as soon as it answers, however late.
fn follow_daemon_when_up(window: tauri::WebviewWindow, daemon_url: String) {
    std::thread::spawn(move || {
        poll_backoff(FOLLOW_FIRST, FOLLOW_MAX, || {
            window.navigate(live_daemon(&daemon_url)?).ok()
        });
    });
}

/// The embedded capability (`capabilities/default.json`) re-targeted at the exact origin of `daemon`, remote only: no loopback wildcard, so no other local page (or iframe) reaches the IPC.
fn daemon_capability(daemon: &Url) -> String {
    let mut cap: serde_json::Value =
        serde_json::from_str(include_str!("../capabilities/default.json"))
            .expect("capabilities/default.json");
    cap["identifier"] = "daemon".into();
    cap["local"] = false.into();
    cap["remote"] = serde_json::json!({ "urls": [daemon.origin().ascii_serialization()] });
    cap.to_string()
}

#[tauri::command]
fn desk_info(config: tauri::State<'_, DeskConfig>) -> DeskInfo {
    DeskInfo {
        version: env!("CARGO_PKG_VERSION"),
        daemon_url: config.url.clone(),
        token: config.token.clone(),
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
        if is_http(url) {
            let _ = app.opener().open_url(url.as_str(), None::<&str>);
        }
        false
    }
}

/// The builder of a Desk window: own title bar, no native drop, guarded navigation.
fn desk_window_builder<'a>(
    app: &'a tauri::AppHandle,
    label: &str,
    url: WebviewUrl,
    daemon: Option<Url>,
) -> WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle> {
    WebviewWindowBuilder::new(app, label, url)
        .title("AIDP Desk")
        .decorations(false)
        .disable_drag_drop_handler()
        .on_navigation(nav_guard(app.clone(), daemon))
}

/// Opens Studio at `route` in a new window (`detached-N`, allowed by the capability), at the screen point `at` when given.
fn spawn_window(
    app: &tauri::AppHandle,
    route: &str,
    at: Option<(f64, f64)>,
) -> Result<(), DeskError> {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let route = safe_route(route).ok_or(DeskError::InvalidRoute)?;
    // `main` may have been closed (its last tab moved away): any other Desk window gives the app origin.
    let main = app
        .get_webview_window("main")
        .or_else(|| {
            app.webview_windows()
                .into_iter()
                .find_map(|(label, w)| is_desk_label(&label).then_some(w))
        })
        .ok_or(DeskError::NoMainWindow)?;
    let current = main.url()?;
    let url = current
        .join(route)
        .map_err(|e| DeskError::Url(Box::new(e)))?;
    let daemon = (!is_app_origin(&current, None)).then_some(current);
    let label = format!("detached-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let window = desk_window_builder(app, &label, WebviewUrl::External(url), daemon)
        .inner_size(1100.0, 800.0)
        .build()?;
    if let Some((x, y)) = at {
        let _ = window.set_position(tauri::PhysicalPosition::new(x as i32 - 120, y as i32 - 16));
    }
    Ok(())
}

#[tauri::command]
async fn open_window(app: tauri::AppHandle, route: String) -> Result<(), DeskError> {
    spawn_window(&app, &route, None)
}

/// Event a Desk window receives when a tab is moved into it (`{ path, title }`).
const TAB_ATTACH: &str = "aidp://tab-attach";

#[derive(Serialize, Clone)]
struct TabPayload {
    path: String,
    title: String,
}

#[derive(Serialize)]
struct DeskWindow {
    label: String,
    title: String,
}

fn is_desk_label(label: &str) -> bool {
    label == "main" || label.starts_with("detached-")
}

/// The other Desk windows, `main` first.
#[tauri::command]
fn list_desk_windows(app: tauri::AppHandle, window: tauri::WebviewWindow) -> Vec<DeskWindow> {
    let mut found: Vec<DeskWindow> = app
        .webview_windows()
        .into_iter()
        .filter(|(label, _)| is_desk_label(label) && label != window.label())
        .map(|(label, w)| DeskWindow {
            title: w.title().unwrap_or_default(),
            label,
        })
        .collect();
    found.sort_by(|a, b| {
        a.label
            .len()
            .cmp(&b.label.len())
            .then(a.label.cmp(&b.label))
    });
    found
}

fn send_tab(
    app: &tauri::AppHandle,
    target: &str,
    path: &str,
    title: &str,
) -> Result<(), DeskError> {
    use tauri::Emitter;
    let path = safe_route(path).ok_or(DeskError::InvalidRoute)?;
    if !is_desk_label(target) {
        return Err(DeskError::InvalidTarget);
    }
    let window = app
        .get_webview_window(target)
        .ok_or(DeskError::NoTargetWindow)?;
    let title: String = title.chars().take(120).collect();
    app.emit_to(
        target,
        TAB_ATTACH,
        TabPayload {
            path: path.to_string(),
            title,
        },
    )?;
    let _ = window.unminimize();
    let _ = window.set_focus();
    Ok(())
}

/// Moves a tab into the Desk window `target_label`: it receives `aidp://tab-attach` and takes focus.
#[tauri::command]
fn transfer_tab(
    app: tauri::AppHandle,
    target_label: String,
    path: String,
    title: String,
) -> Result<(), DeskError> {
    send_tab(&app, &target_label, &path, &title)
}

/// A window's outer rectangle `(x, y, width, height)` in screen pixels.
type Rect = (i32, i32, u32, u32);

/// Label of the first window whose rectangle holds the screen point `cursor`.
fn window_under(cursor: (f64, f64), rects: &[(String, Rect)]) -> Option<&str> {
    rects
        .iter()
        .find(|(_, (x, y, w, h))| {
            cursor.0 >= f64::from(*x)
                && cursor.0 < f64::from(*x) + f64::from(*w)
                && cursor.1 >= f64::from(*y)
                && cursor.1 < f64::from(*y) + f64::from(*h)
        })
        .map(|(label, _)| label.as_str())
}

/// Visible, unminimised Desk windows other than `skip`, with their screen rectangles.
fn desk_rects(app: &tauri::AppHandle, skip: &str) -> Vec<(String, Rect)> {
    app.webview_windows()
        .into_iter()
        .filter(|(label, w)| {
            is_desk_label(label)
                && label != skip
                && w.is_visible().unwrap_or(false)
                && !w.is_minimized().unwrap_or(false)
        })
        .filter_map(|(label, w)| {
            let (p, s) = (w.outer_position().ok()?, w.outer_size().ok()?);
            Some((label, (p.x, p.y, s.width, s.height)))
        })
        .collect()
}

/// What a tab drag does when released.
#[derive(Debug, PartialEq)]
enum DropTarget {
    /// Nothing: the tab stays in its window.
    Stay,
    /// Moved into this other Desk window.
    Window(String),
    /// Opened in a new window at the cursor.
    New,
}

/// What Studio reads: the receiving window's label, `""` for a new one, `"-"` when the tab stays.
impl Serialize for DropTarget {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            DropTarget::Stay => "-",
            DropTarget::Window(label) => label,
            DropTarget::New => "",
        })
    }
}

/// Where a released tab goes. `trusted`: the page's own coordinates said the drag left the bar; otherwise (a `none` drop
/// effect at 0,0 on WebView2) only a cursor outside the source window counts. A lone tab never opens a new window.
fn drop_target(
    cursor: (f64, f64),
    others: &[(String, Rect)],
    source: Option<Rect>,
    trusted: bool,
    solo: bool,
) -> DropTarget {
    if let Some(label) = window_under(cursor, others) {
        return DropTarget::Window(label.to_string());
    }
    let in_source = source.is_some_and(|r| window_under(cursor, &[(String::new(), r)]).is_some());
    if solo || (!trusted && in_source) {
        DropTarget::Stay
    } else {
        DropTarget::New
    }
}

/// A tab dropped at the cursor: moved into the other Desk window under it, else opened in a new window there.
#[tauri::command]
async fn drop_tab_at_cursor(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    path: String,
    title: String,
    trusted: bool,
    solo: bool,
) -> Result<DropTarget, DeskError> {
    let cursor = app.cursor_position()?;
    let cursor = (cursor.x, cursor.y);
    let source = match (window.outer_position(), window.outer_size()) {
        (Ok(p), Ok(s)) => Some((p.x, p.y, s.width, s.height)),
        _ => None,
    };
    let target = drop_target(
        cursor,
        &desk_rects(&app, window.label()),
        source,
        trusted,
        solo,
    );
    match &target {
        DropTarget::Window(label) => send_tab(&app, label, &path, &title)?,
        DropTarget::New => {
            spawn_window(&app, &path, Some(cursor))?;
        }
        DropTarget::Stay => {}
    }
    Ok(target)
}

/// Event the Desk window under a dragged tab receives (`{ active, title }`), to show a ghost tab.
const TAB_DRAG_HOVER: &str = "aidp://tab-drag-hover";
/// Safety stop of the hover watcher.
const DRAG_WATCH_MAX: Duration = Duration::from_secs(30);
const DRAG_WATCH_TICK: Duration = Duration::from_millis(60);

#[derive(Serialize, Clone)]
struct HoverPayload {
    active: bool,
    title: String,
}

/// Stop flag of the running hover watcher, if any.
#[derive(Default)]
struct TabDrag(Mutex<Option<Arc<AtomicBool>>>);

fn stop_tab_drag(app: &tauri::AppHandle) {
    if let Some(flag) = app
        .state::<TabDrag>()
        .0
        .lock()
        .ok()
        .and_then(|mut g| g.take())
    {
        flag.store(true, Ordering::Relaxed);
    }
}

/// A tab drag starts: tells the Desk window under the cursor (not the source) to show a ghost tab until `tab_drag_end`.
#[tauri::command]
fn tab_drag_start(app: tauri::AppHandle, window: tauri::WebviewWindow, title: String) {
    use tauri::Emitter;
    stop_tab_drag(&app);
    let stop = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = app.state::<TabDrag>().0.lock() {
        *guard = Some(stop.clone());
    }
    let (source, title) = (
        window.label().to_string(),
        title.chars().take(120).collect::<String>(),
    );
    std::thread::spawn(move || {
        let emit = |label: &str, active: bool| {
            let _ = app.emit_to(
                label,
                TAB_DRAG_HOVER,
                HoverPayload {
                    active,
                    title: title.clone(),
                },
            );
        };
        let mut last: Option<String> = None;
        let started = std::time::Instant::now();
        while !stop.load(Ordering::Relaxed) && started.elapsed() < DRAG_WATCH_MAX {
            if let Ok(c) = app.cursor_position() {
                let now = window_under((c.x, c.y), &desk_rects(&app, &source)).map(str::to_string);
                if now != last {
                    if let Some(old) = &last {
                        emit(old, false);
                    }
                    if let Some(new) = &now {
                        emit(new, true);
                    }
                    last = now;
                }
            }
            std::thread::sleep(DRAG_WATCH_TICK);
        }
        if let Some(old) = &last {
            emit(old, false);
        }
    });
}

/// The tab drag is over: stops the hover watcher (which clears the ghost tab).
#[tauri::command]
fn tab_drag_end(app: tauri::AppHandle) {
    stop_tab_drag(&app);
}

fn main() {
    let (mut config, config_problem) = read_config(&config_dir());
    if let Some(url) = arg_url() {
        config.url = url;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::all()
                        .difference(tauri_plugin_window_state::StateFlags::DECORATIONS),
                )
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .manage(term::terms::Terms::default())
        .manage(config)
        .manage(TabDrag::default())
        .setup(move |app| {
            if let Some(problem) = config_problem {
                app.dialog()
                    .message(problem)
                    .title("AIDP Desk")
                    .kind(MessageDialogKind::Error)
                    .show(|_| {});
            }
            let daemon_url = app.state::<DeskConfig>().url.clone();
            // Built here (not in tauri.conf.json) to carry the navigation guard. The daemon's UI when it answers, else the embedded build.
            let daemon = live_daemon(&daemon_url);
            // IPC only for the exact daemon origin (set before any window loads it).
            if let Some(origin) = daemon_url.parse::<Url>().ok().filter(is_http) {
                app.add_capability(daemon_capability(&origin))?;
            }
            let embedded = daemon.is_none();
            let target = daemon
                .clone()
                .map_or_else(WebviewUrl::default, WebviewUrl::External);
            // The guard also lets the embedded window follow the daemon once it comes up.
            let allowed = daemon.or_else(|| daemon_url.parse().ok());
            let window = desk_window_builder(app.handle(), "main", target, allowed)
                .inner_size(1400.0, 900.0)
                .build()?;
            if embedded {
                follow_daemon_when_up(window, daemon_url);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                window
                    .state::<term::terms::Terms>()
                    .close_owned(window.label());
            }
        })
        .invoke_handler(tauri::generate_handler![
            browser::browser_close,
            browser::browser_navigate,
            browser::browser_open,
            browser::browser_resize,
            desk_info,
            open_window,
            local_file::open_local_file,
            local_file::reveal_in_explorer,
            list_desk_windows,
            transfer_tab,
            drop_tab_at_cursor,
            tab_drag_start,
            tab_drag_end,
            term::commands::term_close_all,
            term::commands::term_open_local,
            term::commands::term_open_remote,
            term::commands::term_attach_remote,
            term::commands::term_input,
            term::commands::term_paste,
            term::commands::term_resize,
            term::commands::term_scroll,
            term::commands::term_select,
            term::commands::term_copy,
            term::commands::term_close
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
    fn an_invalid_config_is_reported_and_an_absent_or_blank_one_is_not() {
        use super::config_problem;
        assert_eq!(config_problem(""), None);
        assert_eq!(config_problem(" \n"), None);
        assert_eq!(config_problem("\u{feff}{\"url\":\"http://h:1\"}"), None);
        assert_eq!(config_problem(r#"{"url":null,"other":1}"#), None);
        assert!(config_problem(r#"{"url":"http://h:1",}"#).is_some());
        assert_eq!(
            config_problem("[]").as_deref(),
            Some("un objet JSON est attendu")
        );
        assert_eq!(
            config_problem(r#"{"token":1}"#).as_deref(),
            Some("`token` doit être une chaîne")
        );
    }

    #[test]
    fn a_config_file_is_read_once_into_url_and_token() {
        let dir = std::env::temp_dir().join(format!("aidp-desk-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("aidp-desk.json");
        let _ = std::fs::remove_file(&file);
        let (config, problem) = super::read_config(&dir);
        assert_eq!(config.url, "http://127.0.0.1:3001");
        assert_eq!(problem, None);
        std::fs::write(&file, "{").unwrap();
        let (config, problem) = super::read_config(&dir);
        assert_eq!(config.url, "http://127.0.0.1:3001");
        assert!(problem.unwrap().contains("aidp-desk.json invalide : "));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn backoff_retries_then_returns() {
        let (step, mut calls) = (std::time::Duration::from_millis(1), 0);
        let found = super::poll_backoff(step, step * 4, || {
            calls += 1;
            (calls == 5).then_some(calls)
        });
        assert_eq!(found, 5);
    }

    #[test]
    fn capability_targets_exact_daemon_origin() {
        let daemon: super::Url = "http://127.0.0.1:5174/some/path?q=1".parse().unwrap();
        let cap: serde_json::Value =
            serde_json::from_str(&super::daemon_capability(&daemon)).unwrap();
        assert_eq!(
            cap["remote"]["urls"],
            serde_json::json!(["http://127.0.0.1:5174"])
        );
        assert_eq!(cap["local"], false);
        assert_eq!(cap["webviews"], serde_json::json!(["main", "detached-*"]));
        assert!(cap.get("windows").is_none());
        assert!(cap["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p == "allow-term-input"));
    }

    #[test]
    fn a_dropped_tab_goes_to_the_window_under_the_cursor() {
        let rects = vec![
            ("main".to_string(), (0, 0, 1000, 800)),
            ("detached-1".to_string(), (1100, 0, 500, 800)),
        ];
        assert_eq!(super::window_under((10.0, 10.0), &rects), Some("main"));
        assert_eq!(
            super::window_under((1100.0, 799.0), &rects),
            Some("detached-1")
        );
        assert_eq!(super::window_under((1050.0, 10.0), &rects), None);
        assert_eq!(super::window_under((1000.0, 0.0), &rects), None);
        assert!(super::is_desk_label("main") && super::is_desk_label("detached-3"));
        assert!(!super::is_desk_label("browser-1"));
    }

    #[test]
    fn a_released_tab_stays_moves_or_opens_a_window() {
        use super::DropTarget::{New, Stay, Window};
        let others = vec![("detached-1".to_string(), (1100, 0, 500, 800))];
        let source = Some((0, 0, 1000, 800));
        let go = |c, trusted, solo| super::drop_target(c, &others, source, trusted, solo);
        assert_eq!(
            go((1200.0, 10.0), false, false),
            Window("detached-1".into())
        );
        assert_eq!(go((1200.0, 10.0), false, true), Window("detached-1".into()));
        assert_eq!(go((500.0, 10.0), false, false), Stay);
        assert_eq!(go((500.0, 10.0), true, false), New);
        assert_eq!(go((3000.0, 10.0), false, false), New);
        assert_eq!(go((3000.0, 10.0), false, true), Stay);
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

#[cfg(test)]
#[path = "../tests/unit/commands_tests.rs"]
mod commands_tests;
