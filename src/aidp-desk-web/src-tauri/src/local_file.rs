//! `open_local_file`: opens a local document with its default application, else shows it in its folder.

use std::path::Path;
use tauri_plugin_opener::OpenerExt;

/// Documents, images, media and sources no default application runs; everything else is only revealed.
const OPENABLE_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "log", "csv", "tsv", "json", "jsonl", "yaml", "yml", "toml", "xml",
    "ini", "pdf", "html", "htm", "svg", "css", "scss", "rs", "cs", "ts", "tsx", "sql", "shader",
    "hlsl", "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "tif", "tiff", "avif", "mp3", "wav",
    "ogg", "m4a", "flac", "opus", "aac", "mp4", "mov", "webm", "mkv",
];

#[derive(Debug, PartialEq)]
enum OpenAction {
    Open,
    Reveal,
}

/// Judged on the given name and the real one (a link target, `x.bat.` run as `x.bat`), both must be allowed.
/// An error unless an absolute regular file.
fn open_action(path: &str) -> Result<OpenAction, &'static str> {
    let path = Path::new(path);
    if !path.is_absolute() {
        return Err("path must be absolute");
    }
    if !path.is_file() {
        return Err("not an existing regular file");
    }
    let real = path
        .canonicalize()
        .map_err(|_| "not an existing regular file")?;
    let openable = [path, real.as_path()].iter().all(|candidate| {
        candidate.extension().is_some_and(|extension| {
            OPENABLE_EXTENSIONS.contains(&extension.to_string_lossy().to_ascii_lowercase().as_str())
        })
    });
    Ok(if openable {
        OpenAction::Open
    } else {
        OpenAction::Reveal
    })
}

#[tauri::command]
pub fn open_local_file(app: tauri::AppHandle, path: String) -> Result<(), String> {
    match open_action(&path).map_err(str::to_string)? {
        OpenAction::Open => app
            .opener()
            .open_path(path, None::<&str>)
            .map_err(|error| error.to_string()),
        OpenAction::Reveal => reveal_in_explorer(path).map(|_| ()),
    }
}

/// Selects `path` in the system file manager (its folder for a directory on Linux).
#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<bool, String> {
    let target = Path::new(&path);
    if !target.is_absolute() || !target.exists() {
        return Err("path must be an existing absolute path".to_string());
    }
    let mut command = if cfg!(target_os = "windows") {
        let mut command = std::process::Command::new("explorer");
        let win_path = path.replace('/', "\\");
        command.arg(format!("/select,{win_path}"));
        command
    } else if cfg!(target_os = "macos") {
        let mut command = std::process::Command::new("open");
        command.args(["-R", &path]);
        command
    } else {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(target.parent().unwrap_or(target));
        command
    };
    command.spawn().map_err(|error| error.to_string())?;
    Ok(true)
}

#[cfg(test)]
#[path = "../tests/unit/local_file_tests.rs"]
mod tests;
