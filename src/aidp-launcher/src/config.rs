use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Services started automatically at launch.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Autostart {
    pub daemon: bool,
    pub web: bool,
    pub desk: bool,
}

impl Default for Autostart {
    fn default() -> Self {
        Self {
            daemon: true,
            web: true,
            desk: true,
        }
    }
}

/// Launcher configuration persisted next to the executable.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub repo_root: String,
    pub daemon_script: String,
    pub daemon_pid_file: String,
    pub bin_dir: String,
    pub daemon_url: String,
    pub web_cmd: String,
    pub web_url: String,
    pub desk_args: Vec<String>,
    pub autostart: Autostart,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            repo_root: "D:\\AIDP".into(),
            daemon_script: "D:\\AIDP\\start-daemon.ps1".into(),
            daemon_pid_file: "D:\\AIDP\\gateway\\daemon.pid".into(),
            bin_dir: "D:\\AIDP\\bin".into(),
            daemon_url: "http://127.0.0.1:3001".into(),
            web_cmd: "npm run dev".into(),
            web_url: "http://127.0.0.1:5173".into(),
            desk_args: vec!["--url".into(), "http://127.0.0.1:3001".into()],
            autostart: Autostart::default(),
        }
    }
}

/// Path of the JSON config file (next to the executable).
pub fn config_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("aidp-launcher.json")))
        .unwrap_or_else(|| PathBuf::from("aidp-launcher.json"))
}

impl Config {
    /// Loads the config, creating the file with defaults when missing or invalid.
    pub fn load() -> Self {
        let path = config_path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<Config>(&text) {
                return cfg;
            }
        }
        let cfg = Config::default();
        let _ = cfg.save();
        cfg
    }

    /// Writes the config as pretty JSON.
    pub fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(config_path(), text).map_err(|e| e.to_string())
    }
}
