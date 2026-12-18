//! `open_local_file`: opens a regular, non-executable local file with its default application.

use std::path::Path;
use tauri_plugin_opener::OpenerExt;

const REFUSED_EXTENSIONS: &[&str] = &[
    "exe", "bat", "cmd", "com", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "msi",
    "msp", "scr", "lnk", "url", "hta", "cpl", "reg", "jar",
];

/// Why `path` must not be opened; `None` when it is an absolute, existing, regular, non-executable file.
fn refusal(path: &str) -> Option<&'static str> {
    let path = Path::new(path);
    if !path.is_absolute() {
        return Some("path must be absolute");
    }
    if !path.is_file() {
        return Some("not an existing regular file");
    }
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase());
    match extension {
        Some(extension) if REFUSED_EXTENSIONS.contains(&extension.as_str()) => {
            Some("executable file types are never opened")
        }
        _ => None,
    }
}

#[tauri::command]
pub fn open_local_file(app: tauri::AppHandle, path: String) -> Result<(), String> {
    if let Some(reason) = refusal(&path) {
        return Err(reason.to_string());
    }
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|error| error.to_string())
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
mod tests {
    use super::refusal;

    #[test]
    fn only_absolute_regular_non_executable_files_pass() {
        let dir = std::env::temp_dir().join("aidp-desk-local-file-test");
        std::fs::create_dir_all(&dir).unwrap();
        let note = dir.join("note.TXT");
        let script = dir.join("run.PS1");
        std::fs::write(&note, "x").unwrap();
        std::fs::write(&script, "x").unwrap();
        assert_eq!(refusal(note.to_str().unwrap()), None);
        assert!(refusal(script.to_str().unwrap()).is_some());
        assert!(refusal(dir.to_str().unwrap()).is_some());
        assert!(refusal("note.txt").is_some());
        assert!(refusal(dir.join("missing.txt").to_str().unwrap()).is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
