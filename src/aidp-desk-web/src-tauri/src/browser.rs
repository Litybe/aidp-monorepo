//! Session browser: a child webview laid over the Studio page, so sites that forbid iframes
//! (`X-Frame-Options`) still load. The page owns the rectangle; Rust only mirrors it.

use crate::is_http;
use crate::nav_action::NavAction;
use tauri::webview::WebviewBuilder;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Url, WebviewUrl, Window};

/// One browser per host window: `browser-<window label>`.
fn label_of(window: &Window) -> String {
    format!("browser-{}", window.label())
}

/// Only http(s) pages open here: nothing else (file:, javascript:, tauri:) reaches the child webview.
pub(crate) fn browser_url(raw: &str) -> Result<Url, String> {
    let url: Url = raw
        .trim()
        .parse()
        .map_err(|_| "adresse invalide".to_string())?;
    if is_http(&url) {
        Ok(url)
    } else {
        Err("seules les adresses http(s) sont autorisées".into())
    }
}

/// Opens the browser at `url` in the rectangle (logical px, window coordinates), or moves and navigates the open one.
#[tauri::command]
pub async fn browser_open(
    app: AppHandle,
    window: Window,
    url: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> Result<(), String> {
    let url = browser_url(&url)?;
    let label = label_of(&window);
    if let Some(view) = app.get_webview(&label) {
        view.set_position(LogicalPosition::new(x, y))
            .map_err(|e| e.to_string())?;
        view.set_size(LogicalSize::new(w, h))
            .map_err(|e| e.to_string())?;
        if view.url().map_err(|e| e.to_string())? != url {
            view.navigate(url).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let builder = WebviewBuilder::new(&label, WebviewUrl::External(url)).on_navigation(is_http);
    window
        .add_child(builder, LogicalPosition::new(x, y), LogicalSize::new(w, h))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Follows the page's rectangle (scroll, resize, layout change).
#[tauri::command]
pub async fn browser_resize(
    app: AppHandle,
    window: Window,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> Result<(), String> {
    if let Some(view) = app.get_webview(&label_of(&window)) {
        view.set_position(LogicalPosition::new(x, y))
            .map_err(|e| e.to_string())?;
        view.set_size(LogicalSize::new(w, h))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// `back`, `reload`, or `url` (navigate to `url`).
#[tauri::command]
pub async fn browser_navigate(
    app: AppHandle,
    window: Window,
    action: NavAction,
    url: Option<String>,
) -> Result<(), String> {
    let view = app
        .get_webview(&label_of(&window))
        .ok_or("navigateur fermé")?;
    let done = match action {
        NavAction::Back => view.eval("history.back()"),
        NavAction::Reload => view.eval("location.reload()"),
        NavAction::Url => view.navigate(browser_url(&url.ok_or("adresse absente")?)?),
        NavAction::Unknown => return Err("action inconnue".into()),
    };
    done.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn browser_close(app: AppHandle, window: Window) -> Result<(), String> {
    if let Some(view) = app.get_webview(&label_of(&window)) {
        view.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::browser_url;

    #[test]
    fn only_http_pages_open() {
        assert!(browser_url(" https://www.google.com ").is_ok());
        assert!(browser_url("http://localhost:3000/x").is_ok());
        for bad in [
            "file:///c:/x",
            "javascript:alert(1)",
            "tauri://localhost",
            "google.com",
            "",
        ] {
            assert!(browser_url(bad).is_err(), "{bad}");
        }
    }
}
