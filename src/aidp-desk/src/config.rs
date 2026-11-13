//! Config: small JSON in `$AIDP_DESK_DIR`, else next to the exe. CLI `--url` / `--token` override it (not saved).
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_URL: &str = "http://127.0.0.1:3001";
const FILE: &str = "aidp-desk.json";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub url: String,
    /// Saved only when `remember` is on.
    pub token: Option<String>,
    pub remember: bool,
    pub project: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            url: DEFAULT_URL.into(),
            token: None,
            remember: false,
            project: None,
        }
    }
}

pub fn sibling(name: &str) -> PathBuf {
    path().with_file_name(name)
}

fn path() -> PathBuf {
    let dir = std::env::var_os("AIDP_DESK_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(PathBuf::from))
        })
        .unwrap_or_default();
    dir.join(FILE)
}

/// `--url X` / `--url=X`, `--token X` / `--token=X`.
pub fn cli_value(args: &[String], name: &str) -> Option<String> {
    let eq = format!("{name}=");
    args.iter().enumerate().find_map(|(i, a)| {
        a.strip_prefix(&eq)
            .map(str::to_string)
            .or_else(|| (a == name).then(|| args.get(i + 1).cloned()).flatten())
    })
}

impl Config {
    pub fn load() -> Self {
        std::fs::read_to_string(path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Writes the file; the token only if `remember`.
    pub fn save(&self) {
        let mut c = self.clone();
        if !c.remember {
            c.token = None;
        }
        let p = path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(&c) {
            let _ = std::fs::write(p, s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli() {
        let a: Vec<String> = ["x", "--url", "http://h:1", "--token=abc"]
            .map(String::from)
            .into();
        assert_eq!(cli_value(&a, "--url").as_deref(), Some("http://h:1"));
        assert_eq!(cli_value(&a, "--token").as_deref(), Some("abc"));
        assert_eq!(cli_value(&a, "--nope"), None);
    }

    #[test]
    fn partial_json() {
        let c: Config = serde_json::from_str(r#"{"remember":true}"#).unwrap();
        assert_eq!((c.url.as_str(), c.remember), (DEFAULT_URL, true));
    }
}
