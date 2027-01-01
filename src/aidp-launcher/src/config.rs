use crate::write_private::write_private;
use aidp_api_types::models::constants::update_package::UPDATES_DIR;
use aidp_daemon_client::DEFAULT_GATEWAY_URL;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const BYTE_ORDER_MARK: char = '\u{feff}';
/// Checkout the defaults point at, as `start-daemon.ps1` does.
const DEFAULT_ROOT: &str = "D:\\AIDP";

/// Why the config file on disk cannot be used; the file is then left as it is.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{path} illisible : {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path} invalide : {source}")]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("{0}")]
    Serialize(#[from] serde_json::Error),
    #[error("{0}")]
    Write(#[from] std::io::Error),
}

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

/// UI theme (dark by default).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

/// Launcher configuration persisted next to the executable.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub repo_root: String,
    pub daemon_pid_file: String,
    /// `AIDP_GATEWAY_DIR`; also holds `daemon.out.log` / `daemon.err.log`.
    pub gateway_dir: String,
    /// `AIDP_SKILL_ROOT`.
    pub skill_root: String,
    /// `AIDP_VAULT`.
    pub vault: String,
    /// `AIDP_SOURCE_ROOT`.
    pub source_root: String,
    /// `--ui-dir` of `gateway serve`.
    pub ui_dir: String,
    /// LAN access: `--bind 0.0.0.0` plus `AIDP_UI_TOKEN` from `ui_token_file`.
    pub lan_access: bool,
    pub ui_token_file: String,
    pub bin_dir: String,
    pub daemon_url: String,
    pub web_cmd: String,
    pub web_url: String,
    pub desk_args: Vec<String>,
    pub autostart: Autostart,
    /// Checks for, downloads and queues an update once per launch.
    pub auto_update_on_start: bool,
    pub theme: Theme,
}

impl Default for Config {
    fn default() -> Self {
        let under_root = |rest: &str| format!("{DEFAULT_ROOT}\\{rest}");
        Self {
            repo_root: DEFAULT_ROOT.into(),
            daemon_pid_file: under_root("gateway\\daemon.pid"),
            gateway_dir: under_root("gateway"),
            skill_root: under_root("skill"),
            vault: under_root("Vault"),
            source_root: under_root("src\\aidp"),
            ui_dir: under_root("src\\aidp-studio\\dist"),
            lan_access: true,
            ui_token_file: under_root("gateway\\ui-token.txt"),
            bin_dir: under_root("bin"),
            daemon_url: DEFAULT_GATEWAY_URL.into(),
            web_cmd: "npm run dev".into(),
            web_url: "http://127.0.0.1:5173".into(),
            desk_args: vec!["--url".into(), DEFAULT_GATEWAY_URL.into()],
            autostart: Autostart::default(),
            auto_update_on_start: true,
            theme: Theme::default(),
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

/// Where the daemon stages update packages for this launcher.
pub fn updates_dir(cfg: &Config) -> PathBuf {
    Path::new(&cfg.gateway_dir).join(UPDATES_DIR)
}

/// Directory for the launcher's own state (pid files of desk and web).
pub fn data_dir() -> PathBuf {
    config_path()
        .parent()
        .map(|d| d.join("aidp-launcher-data"))
        .unwrap_or_else(|| PathBuf::from("aidp-launcher-data"))
}

impl Config {
    /// The Studio front of the checkout.
    pub fn studio_dir(&self) -> PathBuf {
        self.sources().join("aidp-studio")
    }

    /// The Rust workspace of the daemon and CLI.
    pub fn crate_dir(&self) -> PathBuf {
        self.sources().join("aidp")
    }

    /// The desk shell crate.
    pub fn tauri_dir(&self) -> PathBuf {
        self.sources().join("aidp-desk-web").join("src-tauri")
    }

    fn sources(&self) -> PathBuf {
        Path::new(&self.repo_root).join("src")
    }

    /// Loads the config, creating the file with defaults only when it is missing.
    pub fn load() -> Result<Self, ConfigError> {
        Self::load_from(&config_path())
    }

    fn load_from(path: &Path) -> Result<Self, ConfigError> {
        if let Some(cfg) = Self::read(path)? {
            return Ok(cfg);
        }
        let cfg = Config::default();
        let _ = cfg.save_to(path);
        Ok(cfg)
    }

    /// The config of `path`, `None` when the file does not exist.
    fn read(path: &Path) -> Result<Option<Self>, ConfigError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => {
                return Err(ConfigError::Read {
                    path: path.to_path_buf(),
                    source,
                })
            }
        };
        serde_json::from_str(text.trim_start_matches(BYTE_ORDER_MARK))
            .map(Some)
            .map_err(|source| ConfigError::Parse {
                path: path.to_path_buf(),
                source,
            })
    }

    /// Test config: every path lives under `dir`, nothing points at the prod tree.
    #[cfg(test)]
    pub fn in_dir(dir: &std::path::Path) -> Self {
        let p = |s: &str| dir.join(s).to_string_lossy().into_owned();
        Self {
            repo_root: p("repo"),
            daemon_pid_file: p("gateway/daemon.pid"),
            gateway_dir: p("gateway"),
            skill_root: p("skill"),
            vault: p("Vault"),
            source_root: p("src"),
            ui_dir: p("dist"),
            ui_token_file: p("gateway/ui-token.txt"),
            bin_dir: p("bin"),
            ..Self::default()
        }
    }

    /// Writes the config as pretty JSON; an unusable file on disk is never replaced.
    pub fn save(&self) -> Result<(), ConfigError> {
        self.save_to(&config_path())
    }

    fn save_to(&self, path: &Path) -> Result<(), ConfigError> {
        Self::read(path)?;
        let text = serde_json::to_string_pretty(self)?;
        Ok(write_private(path, &text)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_start_daemon_script() {
        let c = Config::default();
        assert_eq!(c.gateway_dir, "D:\\AIDP\\gateway");
        assert_eq!(c.skill_root, "D:\\AIDP\\skill");
        assert_eq!(c.vault, "D:\\AIDP\\Vault");
        assert_eq!(c.source_root, "D:\\AIDP\\src\\aidp");
        assert_eq!(c.ui_dir, "D:\\AIDP\\src\\aidp-studio\\dist");
        assert_eq!(c.ui_token_file, "D:\\AIDP\\gateway\\ui-token.txt");
        assert!(c.lan_access);
    }

    #[test]
    fn test_config_ignores_env_and_prod_tree() {
        let dir = std::env::temp_dir().join("aidp-cfg-guard");
        let c = Config::in_dir(&dir);
        for p in [
            &c.repo_root,
            &c.daemon_pid_file,
            &c.gateway_dir,
            &c.skill_root,
            &c.vault,
            &c.source_root,
            &c.ui_dir,
            &c.ui_token_file,
            &c.bin_dir,
        ] {
            assert!(std::path::Path::new(p).starts_with(&dir), "{p}");
        }
    }

    #[test]
    fn old_config_without_new_fields_loads_with_defaults() {
        let c: Config =
            serde_json::from_str(r#"{"repo_root":"E:\\X","daemon_script":"old.ps1"}"#).unwrap();
        assert_eq!(c.repo_root, "E:\\X");
        assert_eq!(c.gateway_dir, Config::default().gateway_dir);
        assert_eq!(c.theme, Theme::Dark);
    }

    fn temp_config(name: &str) -> (PathBuf, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("aidp-launcher-cfg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("aidp-launcher.json");
        (dir, path)
    }

    #[test]
    fn an_invalid_file_is_reported_and_never_replaced() {
        let (dir, path) = temp_config("invalid");
        let broken = r#"{"repo_root":"E:\\X",}"#;
        std::fs::write(&path, broken).unwrap();
        assert!(matches!(
            Config::load_from(&path),
            Err(ConfigError::Parse { .. })
        ));
        assert!(Config::default().save_to(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_over_an_unreadable_file_says_it_was_not_read() {
        let (dir, path) = temp_config("unreadable");
        std::fs::create_dir_all(&path).unwrap();
        assert!(matches!(
            Config::default().save_to(&path),
            Err(ConfigError::Read { .. })
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_byte_order_mark_is_accepted_and_a_missing_file_is_created() {
        let (dir, path) = temp_config("bom");
        assert!(Config::load_from(&path).is_ok());
        assert!(path.is_file());
        std::fs::write(&path, "\u{feff}{\"repo_root\":\"E\"}").unwrap();
        assert_eq!(Config::load_from(&path).unwrap().repo_root, "E");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn theme_serde_is_lowercase_and_round_trips() {
        let c: Config = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(c.theme, Theme::Light);
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains(r#""theme":"light""#));
        assert_eq!(Theme::default(), Theme::Dark);
    }
}
