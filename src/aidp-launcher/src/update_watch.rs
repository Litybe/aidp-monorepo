//! Applies a downloaded update. The daemon only writes `<gateway_dir>/updates/apply.json`; this
//! watcher (poll every 2 s) waits for the right moment, swaps the files, restarts the services,
//! rolls back when the new daemon does not answer, and replaces the launcher itself last.

use crate::config::Config;
use crate::graceful;
use crate::jobs::{log, Msg, Tx};
use crate::services::{Kind, Services};
use crate::swap::{self, Undo};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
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
const MANIFEST_FILE: &str = "manifest.json";
const OUTSIDE_UPDATES: &str = "le paquet est hors du dossier des mises à jour";
const VERSION_DIFFERS: &str = "version différente de la demande";
const UNSAFE_PATH: &str = "chemin du manifest hors du paquet";
const SIZE_DIFFERS: &str = "taille différente du manifest";
const SHA_DIFFERS: &str = "sha256 différent du manifest";
const UNREADABLE_APPLY: &str = "apply.json illisible";
const LAUNCHER_START_CHECK: Duration = Duration::from_secs(3);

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

    /// The desk shell loads the UI the daemon serves: a new studio or a restarted daemon only reloads its page (see `reloadIfStale` in Studio).
    pub fn restart_desk(&self) -> bool {
        self.desk
    }
}

/// A `now` request goes at once; an `idle` one waits for the daemon to say idle, or for the
/// daemon process to be gone. A daemon that runs but does not answer is not idle: keep waiting.
pub fn ready_to_apply(when: When, daemon: Option<&DaemonUpdate>, daemon_running: bool) -> bool {
    when == When::Now || daemon.map_or(!daemon_running, |status| status.idle)
}

pub fn updates_dir(cfg: &Config) -> PathBuf {
    Path::new(&cfg.gateway_dir).join(UPDATES_DIR)
}

pub fn read_apply(updates: &Path) -> Option<ApplyFile> {
    let text = std::fs::read_to_string(updates.join(APPLY_FILE)).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    files: Vec<ManifestFile>,
}

#[derive(Deserialize)]
struct ManifestFile {
    path: String,
    sha256: String,
    size: u64,
}

/// The package folder of `apply`, only when it lies under `updates` and its manifest (version,
/// safe relative paths, size and sha256 of every file) holds.
pub fn checked_package(updates: &Path, apply: &ApplyFile) -> Result<PathBuf, String> {
    let root = updates.canonicalize().map_err(|error| error.to_string())?;
    let package = Path::new(&apply.dir)
        .canonicalize()
        .map_err(|error| format!("{}: {error}", apply.dir))?;
    if !package.starts_with(&root) {
        return Err(format!("{OUTSIDE_UPDATES}: {}", apply.dir));
    }
    let text = std::fs::read_to_string(package.join(MANIFEST_FILE))
        .map_err(|error| format!("{MANIFEST_FILE}: {error}"))?;
    let manifest: Manifest = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("{MANIFEST_FILE}: {error}"))?;
    if manifest.version != apply.version {
        return Err(format!("{MANIFEST_FILE}: {VERSION_DIFFERS}"));
    }
    for file in &manifest.files {
        let relative = Path::new(&file.path);
        if !relative
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            return Err(format!("{UNSAFE_PATH}: {}", file.path));
        }
        let bytes = std::fs::read(package.join(relative))
            .map_err(|error| format!("{}: {error}", file.path))?;
        if bytes.len() as u64 != file.size {
            return Err(format!("{}: {SIZE_DIFFERS}", file.path));
        }
        if !format!("{:x}", Sha256::digest(&bytes)).eq_ignore_ascii_case(&file.sha256) {
            return Err(format!("{}: {SHA_DIFFERS}", file.path));
        }
    }
    Ok(package)
}

/// Drops an `apply.json` that cannot be used, and says why.
fn reject_apply(updates: &Path, version: &str, error: &str, tx: &Tx) {
    log(tx, format!("[update] {version} refusée : {error}"));
    write_last_error(updates, version, error);
    let _ = std::fs::remove_file(updates.join(APPLY_FILE));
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
        undos.extend(result.map_err(|error| format!("swap {what}: {error}"))?);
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
fn run_apply(cfg: &Config, svc: &Services, tx: &Tx, apply: &ApplyFile, package: &Path) {
    let updates = updates_dir(cfg);
    let changed = changes(package, cfg);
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
    let mut outcome = swap_all(package, cfg, &changed, &mut undos);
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
            replace_launcher(package, tx);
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
    let spawned = std::process::Command::new(&current)
        .args(std::env::args_os().skip(1))
        .spawn();
    match spawned {
        Ok(mut child) => {
            thread::sleep(LAUNCHER_START_CHECK);
            match child.try_wait() {
                Ok(None) => std::process::exit(0),
                other => {
                    log(
                        tx,
                        format!("[update] le nouveau launcher s'est arrêté ({other:?}) : retour arrière"),
                    );
                    if let Err(failure) = undo.apply() {
                        log(tx, format!("[update] retour arrière incomplet : {failure}"));
                    }
                }
            }
        }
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
        if updates.join(APPLY_FILE).exists() {
            reject_apply(&updates, "?", UNREADABLE_APPLY, tx);
        }
        return;
    };
    if apply.applying {
        write_last_error(&updates, &apply.version, INTERRUPTED);
        let _ = std::fs::remove_file(updates.join(APPLY_FILE));
        return;
    }
    let daemon = daemon_update(&cfg);
    if !ready_to_apply(apply.when, daemon.as_ref(), svc.status(Kind::Daemon)) {
        return;
    }
    let package = match checked_package(&updates, &apply) {
        Ok(package) => package,
        Err(error) => {
            reject_apply(&updates, &apply.version, &error, tx);
            return;
        }
    };
    let _ = tx.send(Msg::Step(format!("Mise à jour {}", apply.version)));
    run_apply(&cfg, svc, tx, &apply, &package);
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
        assert!(ready_to_apply(When::Now, Some(&daemon(false)), true));
        assert!(!ready_to_apply(When::Idle, Some(&daemon(false)), true));
        assert!(ready_to_apply(When::Idle, Some(&daemon(true)), true));
        assert!(ready_to_apply(When::Idle, None, false));
    }

    #[test]
    fn idle_keeps_waiting_for_a_running_daemon_that_does_not_answer() {
        assert!(!ready_to_apply(When::Idle, None, true));
    }

    const FILE_BODY: &[u8] = b"binary";

    fn package(updates: &Path, version: &str, sha: &str) -> PathBuf {
        let dir = updates.join(version);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("bin/aidp.exe"), FILE_BODY).unwrap();
        let manifest = format!(
            r#"{{"version":"{version}","files":[{{"path":"bin/aidp.exe","sha256":"{sha}","size":{}}}]}}"#,
            FILE_BODY.len()
        );
        std::fs::write(dir.join(MANIFEST_FILE), manifest).unwrap();
        dir
    }

    fn request(dir: &Path, version: &str) -> ApplyFile {
        ApplyFile {
            version: version.into(),
            dir: dir.display().to_string(),
            when: When::Now,
            applying: false,
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aidp-pkg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn good_sha() -> String {
        format!("{:x}", Sha256::digest(FILE_BODY))
    }

    #[test]
    fn a_package_under_updates_with_a_true_manifest_is_accepted() {
        let updates = scratch("ok");
        let dir = package(&updates, "9.9.9", &good_sha());
        assert!(checked_package(&updates, &request(&dir, "9.9.9")).is_ok());
        std::fs::remove_dir_all(updates).unwrap();
    }

    #[test]
    fn a_package_outside_updates_is_refused() {
        let (updates, elsewhere) = (scratch("in"), scratch("out"));
        let dir = package(&elsewhere, "9.9.9", &good_sha());
        let error = checked_package(&updates, &request(&dir, "9.9.9")).unwrap_err();
        assert!(error.contains(OUTSIDE_UPDATES));
        let dotted = updates
            .join("..")
            .join(elsewhere.file_name().unwrap())
            .join("9.9.9");
        assert!(checked_package(&updates, &request(&dotted, "9.9.9")).is_err());
        std::fs::remove_dir_all(updates).unwrap();
        std::fs::remove_dir_all(elsewhere).unwrap();
    }

    #[test]
    fn a_tampered_or_mismatched_package_is_refused() {
        let updates = scratch("bad");
        let dir = package(&updates, "9.9.9", "00");
        let error = checked_package(&updates, &request(&dir, "9.9.9")).unwrap_err();
        assert!(error.contains(SHA_DIFFERS));
        let dir = package(&updates, "9.9.8", &good_sha());
        let error = checked_package(&updates, &request(&dir, "9.9.9")).unwrap_err();
        assert!(error.contains(VERSION_DIFFERS));
        std::fs::write(dir.join("bin/aidp.exe"), b"longer binary").unwrap();
        let error = checked_package(&updates, &request(&dir, "9.9.8")).unwrap_err();
        assert!(error.contains(SIZE_DIFFERS));
        let manifest = r#"{"version":"9.9.7","files":[{"path":"../x","sha256":"00","size":0}]}"#;
        let dir = updates.join("9.9.7");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MANIFEST_FILE), manifest).unwrap();
        let error = checked_package(&updates, &request(&dir, "9.9.7")).unwrap_err();
        assert!(error.contains(UNSAFE_PATH));
        std::fs::remove_dir_all(updates).unwrap();
    }

    #[test]
    fn an_unreadable_apply_file_is_dropped_with_a_last_error() {
        let updates = scratch("junk");
        std::fs::write(updates.join(APPLY_FILE), "{not json").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let tx = Tx::new(tx);
        reject_apply(&updates, "?", UNREADABLE_APPLY, &tx);
        assert!(!updates.join(APPLY_FILE).exists());
        assert!(updates.join(LAST_ERROR_FILE).is_file());
        std::fs::remove_dir_all(updates).unwrap();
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
        assert!(studio.restart_daemon() && !studio.restart_desk());
        let daemon = Changes {
            aidp: true,
            desk: false,
            studio: false,
        };
        assert!(daemon.restart_daemon() && !daemon.restart_desk());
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
