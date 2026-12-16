//! Applies a downloaded update. The daemon only writes `<gateway_dir>/updates/apply.json`; this
//! watcher (poll every 2 s) waits for the right moment, swaps the files, restarts the services,
//! rolls back when the new daemon does not answer, and replaces the launcher itself last.

use crate::config::Config;
use crate::graceful;
use crate::jobs::{log, Msg, Tx};
use crate::services::{Kind, Services};
use crate::swap::{self, Undo};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const UPDATES_DIR: &str = "updates";
const APPLY_FILE: &str = "apply.json";
const LAST_ERROR_FILE: &str = "last-error.json";
const AIDP_EXE: &str = "aidp.exe";
const DESK_EXE: &str = "aidp-desk.exe";
const LAUNCHER_EXE: &str = "aidp-launcher.exe";
const BIN_DIR: &str = "bin";
const STUDIO_DIST: &str = "studio/dist";
const POLL: Duration = Duration::from_secs(2);
const HEALTH_BOUND: Duration = Duration::from_secs(30);
const HEALTH_STEP: Duration = Duration::from_secs(1);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);
const INTERRUPTED: &str =
    "mise à jour interrompue (le launcher s'est arrêté pendant l'installation)";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    Idle,
    Now,
}

/// `updates/apply.json`, written by the daemon; `applying` is set here once the swap starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApplyFile {
    pub version: String,
    pub dir: String,
    pub when: When,
    #[serde(default)]
    pub applying: bool,
}

#[derive(Serialize)]
struct LastError<'a> {
    version: &'a str,
    error: &'a str,
}

/// What the daemon says on `GET /api/update`.
#[derive(Debug, Deserialize)]
pub struct DaemonUpdate {
    pub current: String,
    #[serde(default)]
    pub idle: bool,
}

/// Which parts of the package differ from what is installed.
#[derive(Debug, PartialEq, Eq)]
pub struct Changes {
    pub aidp: bool,
    pub desk: bool,
    pub studio: bool,
}

impl Changes {
    /// The daemon runs `aidp.exe` and serves the studio.
    pub fn restart_daemon(&self) -> bool {
        self.aidp || self.studio
    }

    pub fn restart_desk(&self) -> bool {
        self.desk || self.restart_daemon()
    }
}

/// A `now` request goes at once; an `idle` one waits for the daemon to say idle (a daemon
/// that does not answer runs nothing).
pub fn ready_to_apply(when: When, daemon: Option<&DaemonUpdate>) -> bool {
    when == When::Now || daemon.is_none_or(|status| status.idle)
}

pub fn updates_dir(cfg: &Config) -> PathBuf {
    Path::new(&cfg.gateway_dir).join(UPDATES_DIR)
}

pub fn read_apply(updates: &Path) -> Option<ApplyFile> {
    let text = std::fs::read_to_string(updates.join(APPLY_FILE)).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn write_apply(updates: &Path, apply: &ApplyFile) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(apply).map_err(std::io::Error::other)?;
    let temp = updates.join(format!("{APPLY_FILE}.tmp"));
    std::fs::write(&temp, text)?;
    std::fs::rename(temp, updates.join(APPLY_FILE))
}

fn write_last_error(updates: &Path, version: &str, error: &str) {
    if let Ok(text) = serde_json::to_string_pretty(&LastError { version, error }) {
        let _ = std::fs::write(updates.join(LAST_ERROR_FILE), text);
    }
}

pub fn changes(package: &Path, cfg: &Config) -> Changes {
    let bin = Path::new(&cfg.bin_dir);
    let package_bin = package.join(BIN_DIR);
    Changes {
        aidp: swap::file_differs(&package_bin.join(AIDP_EXE), &bin.join(AIDP_EXE)),
        desk: swap::file_differs(&package_bin.join(DESK_EXE), &bin.join(DESK_EXE)),
        studio: swap::dir_differs(&package.join(STUDIO_DIST), Path::new(&cfg.ui_dir)),
    }
}

fn daemon_update(cfg: &Config) -> Option<DaemonUpdate> {
    let port = graceful::port_of(&cfg.daemon_url)?;
    let mut call =
        ureq::get(&format!("http://127.0.0.1:{port}/api/update")).timeout(REQUEST_TIMEOUT);
    let token = cfg
        .lan_access
        .then(|| {
            crate::spec::read_token(Path::new(&cfg.ui_token_file))
                .ok()
                .flatten()
        })
        .flatten();
    if let Some(token) = &token {
        call = call.set(graceful::TOKEN_HEADER, token);
    }
    let text = call.call().ok()?.into_string().ok()?;
    serde_json::from_str(&text).ok()
}

fn wait_healthy(cfg: &Config, version: &str) -> bool {
    let started = Instant::now();
    while started.elapsed() < HEALTH_BOUND {
        if daemon_update(cfg).is_some_and(|status| status.current == version) {
            return true;
        }
        thread::sleep(HEALTH_STEP);
    }
    false
}

fn swap_all(
    package: &Path,
    cfg: &Config,
    changed: &Changes,
    undos: &mut Vec<Undo>,
) -> Result<(), String> {
    let bin = Path::new(&cfg.bin_dir);
    let package_bin = package.join(BIN_DIR);
    let mut push = |result: std::io::Result<Option<Undo>>, what: &str| -> Result<(), String> {
        undos.extend(result.map_err(|error| format!("{what}: {error}"))?);
        Ok(())
    };
    if changed.aidp {
        push(
            swap::swap_file(&package_bin.join(AIDP_EXE), &bin.join(AIDP_EXE)),
            AIDP_EXE,
        )?;
    }
    if changed.desk {
        push(
            swap::swap_file(&package_bin.join(DESK_EXE), &bin.join(DESK_EXE)),
            DESK_EXE,
        )?;
    }
    if changed.studio {
        push(
            swap::swap_dir(&package.join(STUDIO_DIST), Path::new(&cfg.ui_dir)),
            STUDIO_DIST,
        )?;
    }
    Ok(())
}

/// One install: stop what changes, swap, restart, check the daemon, roll back on failure.
fn run_apply(cfg: &Config, svc: &Services, tx: &Tx, apply: &ApplyFile) {
    let updates = updates_dir(cfg);
    let package = PathBuf::from(&apply.dir);
    let changed = changes(&package, cfg);
    log(tx, format!("[update] {} : {changed:?}", apply.version));
    let mut marked = apply.clone();
    marked.applying = true;
    let _ = write_apply(&updates, &marked);
    let (daemon_up, desk_up) = (svc.status(Kind::Daemon), svc.status(Kind::Desk));
    let (stop_daemon, stop_desk) = (
        changed.restart_daemon() && daemon_up,
        changed.restart_desk() && desk_up,
    );
    if stop_desk {
        svc.stop(Kind::Desk, cfg, tx);
    }
    if stop_daemon {
        svc.stop(Kind::Daemon, cfg, tx);
    }
    let mut undos = Vec::new();
    let mut outcome = swap_all(&package, cfg, &changed, &mut undos);
    if outcome.is_ok() && stop_daemon {
        svc.start(Kind::Daemon, cfg, tx);
        if !wait_healthy(cfg, &apply.version) {
            outcome = Err(format!(
                "le nouveau daemon ne répond pas en {} s",
                HEALTH_BOUND.as_secs()
            ));
        }
    }
    match outcome {
        Ok(()) => {
            if stop_desk {
                svc.start(Kind::Desk, cfg, tx);
            }
            let _ = std::fs::remove_file(updates.join(APPLY_FILE));
            log(tx, format!("[update] {} installée", apply.version));
            replace_launcher(&package, tx);
        }
        Err(error) => {
            log(tx, format!("[update] échec : {error} : retour arrière"));
            if stop_daemon {
                svc.stop(Kind::Daemon, cfg, tx);
            }
            for undo in undos.iter().rev() {
                if let Err(failure) = undo.apply() {
                    log(tx, format!("[update] retour arrière incomplet : {failure}"));
                }
            }
            if stop_daemon {
                svc.start(Kind::Daemon, cfg, tx);
            }
            if stop_desk {
                svc.start(Kind::Desk, cfg, tx);
            }
            write_last_error(&updates, &apply.version, &error);
            let _ = std::fs::remove_file(updates.join(APPLY_FILE));
        }
    }
}

/// Swaps in the new launcher, starts it (it re-attaches the services from their pid files) and
/// exits without stopping them: the job objects carry no kill-on-close limit.
fn replace_launcher(package: &Path, tx: &Tx) {
    let Ok(current) = std::env::current_exe() else {
        return;
    };
    let new = package.join(BIN_DIR).join(LAUNCHER_EXE);
    let undo = match swap::swap_file(&new, &current) {
        Ok(Some(undo)) => undo,
        Ok(None) => return,
        Err(error) => {
            log(tx, format!("[update] launcher non remplacé : {error}"));
            return;
        }
    };
    log(tx, "[update] launcher remplacé : relance");
    match std::process::Command::new(&current).spawn() {
        Ok(_) => std::process::exit(0),
        Err(error) => {
            log(
                tx,
                format!("[update] relance du launcher impossible : {error}"),
            );
            let _ = undo.apply();
        }
    }
}

fn tick(shared: &Mutex<Config>, svc: &Services, tx: &Tx) {
    let cfg = shared.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Ok(current) = std::env::current_exe() {
        swap::clean_old(&current);
    }
    let updates = updates_dir(&cfg);
    let Some(apply) = read_apply(&updates) else {
        return;
    };
    if apply.applying {
        write_last_error(&updates, &apply.version, INTERRUPTED);
        let _ = std::fs::remove_file(updates.join(APPLY_FILE));
        return;
    }
    if !ready_to_apply(apply.when, daemon_update(&cfg).as_ref()) {
        return;
    }
    let _ = tx.send(Msg::Step(format!("Mise à jour {}", apply.version)));
    run_apply(&cfg, svc, tx, &apply);
    let _ = tx.send(Msg::Done);
}

/// Starts the watcher thread.
pub fn spawn(shared: Arc<Mutex<Config>>, svc: Arc<Services>, tx: Tx) {
    thread::spawn(move || loop {
        thread::sleep(POLL);
        tick(&shared, &svc, &tx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn daemon(idle: bool) -> DaemonUpdate {
        DaemonUpdate {
            current: "1.0.0".into(),
            idle,
        }
    }

    #[test]
    fn now_goes_at_once_idle_waits_for_an_idle_daemon() {
        assert!(ready_to_apply(When::Now, Some(&daemon(false))));
        assert!(!ready_to_apply(When::Idle, Some(&daemon(false))));
        assert!(ready_to_apply(When::Idle, Some(&daemon(true))));
        assert!(ready_to_apply(When::Idle, None));
    }

    #[test]
    fn apply_file_round_trips_the_daemon_format() {
        let text = r#"{"version":"9.9.9","dir":"D:\\x","when":"idle"}"#;
        let apply: ApplyFile = serde_json::from_str(text).unwrap();
        assert_eq!(apply.when, When::Idle);
        assert!(!apply.applying);
    }

    #[test]
    fn a_daemon_only_restart_leaves_the_desk_alone_when_it_is_unchanged() {
        let none = Changes {
            aidp: false,
            desk: false,
            studio: false,
        };
        assert!(!none.restart_daemon() && !none.restart_desk());
        let desk = Changes {
            aidp: false,
            desk: true,
            studio: false,
        };
        assert!(!desk.restart_daemon() && desk.restart_desk());
        let studio = Changes {
            aidp: false,
            desk: false,
            studio: true,
        };
        assert!(studio.restart_daemon() && studio.restart_desk());
    }

    #[test]
    fn apply_file_written_here_is_read_back() {
        let dir = std::env::temp_dir().join(format!("aidp-apply-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let apply = ApplyFile {
            version: "9.9.9".into(),
            dir: "x".into(),
            when: When::Now,
            applying: true,
        };
        write_apply(&dir, &apply).unwrap();
        assert_eq!(read_apply(&dir), Some(apply));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
