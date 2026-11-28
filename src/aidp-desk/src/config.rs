//! Config: small JSON in `$AIDP_DESK_DIR`, else next to the exe. CLI `--url` / `--token` override it (not saved).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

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
    /// Page preferences (`Cx::prefs`).
    pub prefs: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            url: DEFAULT_URL.into(),
            token: None,
            remember: false,
            project: None,
            prefs: BTreeMap::new(),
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
            if let Err(error) = write_private(&p, &s) {
                eprintln!("desk config not saved to {}: {error}", p.display());
            }
        }
    }
}

/// Mode of the config file on unix: owner read/write only (it may hold the daemon token).
#[cfg(unix)]
const CONFIG_FILE_MODE: u32 = 0o600;

/// Writes `text` to `path` atomically on every platform: a sibling temp file with a unique name is
/// written, then renamed over the target, so a failed write leaves the previous content intact.
/// On unix the temp file is created with mode 0600. On Windows no ACL is changed: the file
/// inherits the ACL of its directory (the per-user profile or install directory).
fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let tmp = path.with_file_name(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(CONFIG_FILE_MODE);
    }
    let result = opts.open(&tmp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        rename_with_retry(&tmp, path)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Renames attempts made before giving up, and the pause between two attempts.
const RENAME_ATTEMPTS: u32 = 5;
const RENAME_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(50);

/// `rename`, retried briefly: on Windows it fails while another process (an antivirus scan, a
/// second desk) holds the target open without delete sharing.
fn rename_with_retry(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    let mut attempt = 1;
    loop {
        match std::fs::rename(from, to) {
            Err(_) if attempt < RENAME_ATTEMPTS => {
                attempt += 1;
                std::thread::sleep(RENAME_RETRY_DELAY);
            }
            result => return result,
        }
    }
}

/// Typed-ish key/value section of the config for pages. `set` marks it dirty; the app saves it once,
/// `SAVE_DELAY` after the last change (never per frame). Bounded: `MAX_KEYS` keys, `MAX_VALUE` bytes each.
pub struct Prefs {
    map: BTreeMap<String, String>,
    dirty_since: Option<Instant>,
}

pub const SAVE_DELAY: Duration = Duration::from_millis(800);
const MAX_KEYS: usize = 64;
const MAX_VALUE: usize = 4096;

impl Prefs {
    pub fn new(map: BTreeMap<String, String>) -> Self {
        Prefs {
            map,
            dirty_since: None,
        }
    }
    pub fn get(&self, key: &str) -> Option<&str> {
        self.map.get(key).map(String::as_str)
    }
    /// `get` parsed (`bool`, numbers...).
    pub fn parse<T: std::str::FromStr>(&self, key: &str) -> Option<T> {
        self.get(key)?.parse().ok()
    }
    /// No-op when unchanged or over the bounds.
    pub fn set(&mut self, key: &str, value: &str) {
        if value.len() > MAX_VALUE
            || self.get(key) == Some(value)
            || (self.map.len() >= MAX_KEYS && !self.map.contains_key(key))
        {
            return;
        }
        self.map.insert(key.into(), value.into());
        self.dirty_since = Some(Instant::now());
    }
    /// `Some(map)` once the debounce elapsed (caller saves); `Err(left)` while waiting (caller schedules one repaint).
    pub fn flush(&mut self) -> Result<Option<&BTreeMap<String, String>>, Duration> {
        match self.dirty_since {
            None => Ok(None),
            Some(t) if t.elapsed() < SAVE_DELAY => Err(SAVE_DELAY - t.elapsed()),
            Some(_) => {
                self.dirty_since = None;
                Ok(Some(&self.map))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_write_creates_nothing() {
        let d = std::env::temp_dir().join(format!("aidp-desk-wp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("missing").join("f.json");
        assert!(write_private(&p, "x").is_err());
        assert!(!d.exists());
    }

    #[test]
    fn write_replaces_content_without_leftovers() {
        let d = std::env::temp_dir().join(format!("aidp-desk-wp-ok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("f.json");
        write_private(&p, "old").unwrap();
        write_private(&p, "new").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "new");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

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
    fn prefs_debounce_and_bounds() {
        let mut p = Prefs::new(BTreeMap::new());
        assert!(matches!(p.flush(), Ok(None)));
        p.set("a", "1");
        assert_eq!(p.parse::<u32>("a"), Some(1));
        assert!(p.flush().is_err(), "waits");
        p.dirty_since = Some(Instant::now() - SAVE_DELAY);
        assert_eq!(p.flush().unwrap().unwrap()["a"], "1");
        assert!(matches!(p.flush(), Ok(None)), "saved once");
        p.set("a", "1");
        assert!(matches!(p.flush(), Ok(None)), "unchanged is not dirty");
        p.set("big", &"x".repeat(MAX_VALUE + 1));
        assert_eq!(p.get("big"), None);
        for i in 0..MAX_KEYS + 5 {
            p.set(&format!("k{i}"), "v");
        }
        assert_eq!(p.map.len(), MAX_KEYS);
    }

    #[test]
    fn partial_json() {
        let c: Config = serde_json::from_str(r#"{"remember":true}"#).unwrap();
        assert_eq!((c.url.as_str(), c.remember), (DEFAULT_URL, true));
    }
}
