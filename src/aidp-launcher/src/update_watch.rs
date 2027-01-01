//! Applies a downloaded update. The daemon only writes `<gateway_dir>/updates/apply.json`; this
//! watcher (poll every 2 s) waits for the right moment, swaps the files, restarts the services,
//! rolls back when the new daemon does not answer, and replaces the launcher itself last.

use crate::config::Config;
use crate::graceful;
use crate::jobs::{log, Msg, Tx};
use crate::proc_util::exe_name;
use crate::services::{lock, Kind, Services};
use crate::swap::{self, Undo};
use aidp_api_types::models::constants::update_package::{
    APPLY_FILE, LAST_ERROR_FILE, MANIFEST_FILE, UPDATES_DIR,
};
use aidp_api_types::models::enums::package_error::PackageError;
use aidp_api_types::models::update_last_error::UpdateLastError;
use aidp_api_types::update_package::{parse_manifest, verify_files};
use aidp_api_types::{UpdateApplyFile, UpdateWhen};
use aidp_daemon_client::{loopback_url, TOKEN_HEADER, UPDATE_PATH};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const AIDP_NAME: &str = "aidp";
const DESK_NAME: &str = "aidp-desk";
const LAUNCHER_NAME: &str = "aidp-launcher";
const BIN_DIR: &str = "bin";
const STUDIO_DIST: &str = "studio/dist";
const POLL: Duration = Duration::from_secs(2);
/// Polls spent removing the previous launcher, still running for a few seconds after a restart.
const CLEAN_ATTEMPTS: u32 = 30;
const HEALTH_BOUND: Duration = Duration::from_secs(30);
const HEALTH_STEP: Duration = Duration::from_secs(1);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);
const INTERRUPTED: &str =
    "mise à jour interrompue (le launcher s'est arrêté pendant l'installation)";
const OUTSIDE_UPDATES: &str = "le paquet est hors du dossier des mises à jour";
const VERSION_DIFFERS: &str = "version différente de la demande";
const UNSAFE_PATH: &str = "chemin du manifest hors du paquet";
const SIZE_DIFFERS: &str = "taille différente du manifest";
const SHA_DIFFERS: &str = "sha256 différent du manifest";
const UNREADABLE_APPLY: &str = "apply.json illisible";
const LAUNCHER_START_CHECK: Duration = Duration::from_secs(3);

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
pub fn ready_to_apply(
    when: UpdateWhen,
    daemon: Option<&DaemonUpdate>,
    daemon_running: bool,
) -> bool {
    when == UpdateWhen::Now || daemon.map_or(!daemon_running, |status| status.idle)
}

pub fn updates_dir(cfg: &Config) -> PathBuf {
    Path::new(&cfg.gateway_dir).join(UPDATES_DIR)
}

pub fn read_apply(updates: &Path) -> Option<UpdateApplyFile> {
    let text = std::fs::read_to_string(updates.join(APPLY_FILE)).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn package_error(error: PackageError) -> String {
    match error {
        PackageError::Manifest(error) => format!("{MANIFEST_FILE}: {error}"),
        PackageError::UnsafePath(path) => format!("{UNSAFE_PATH}: {path}"),
        PackageError::Unreadable { path, source } => format!("{path}: {source}"),
        PackageError::Size { path, .. } => format!("{path}: {SIZE_DIFFERS}"),
        PackageError::Sha(path) => format!("{path}: {SHA_DIFFERS}"),
    }
}

/// The package folder of `apply`, only when it lies under `updates` and its manifest (version,
/// safe relative paths, size and sha256 of every file) holds.
pub fn checked_package(updates: &Path, apply: &UpdateApplyFile) -> Result<PathBuf, String> {
    let root = updates.canonicalize().map_err(|error| error.to_string())?;
    let package = Path::new(&apply.dir)
        .canonicalize()
        .map_err(|error| format!("{}: {error}", apply.dir))?;
    if !package.starts_with(&root) {
        return Err(format!("{OUTSIDE_UPDATES}: {}", apply.dir));
    }
    let text = std::fs::read_to_string(package.join(MANIFEST_FILE))
        .map_err(|error| format!("{MANIFEST_FILE}: {error}"))?;
    let manifest = parse_manifest(&text).map_err(package_error)?;
    if manifest.version != apply.version {
        return Err(format!("{MANIFEST_FILE}: {VERSION_DIFFERS}"));
    }
    verify_files(&package, &manifest).map_err(package_error)?;
    Ok(package)
}

/// Drops an `apply.json` that cannot be used, and says why.
fn reject_apply(updates: &Path, version: &str, error: &str, tx: &Tx) {
    log(tx, format!("[update] {version} refusée : {error}"));
    write_last_error(updates, version, error);
    remove_apply(updates, tx);
}

/// Removes `apply.json`; one that stays would be taken up again at the next tick.
fn remove_apply(updates: &Path, tx: &Tx) {
    match std::fs::remove_file(updates.join(APPLY_FILE)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            log(tx, format!("[update] {APPLY_FILE} non supprimé : {error}"));
        }
        _ => {}
    }
}

fn write_apply(updates: &Path, apply: &UpdateApplyFile) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(apply).map_err(std::io::Error::other)?;
    let temp = updates.join(format!("{APPLY_FILE}.tmp"));
    std::fs::write(&temp, text)?;
    std::fs::rename(temp, updates.join(APPLY_FILE))
}

fn write_last_error(updates: &Path, version: &str, error: &str) {
    if let Ok(text) = serde_json::to_string_pretty(&UpdateLastError {
        version: version.into(),
        error: error.into(),
    }) {
        let _ = std::fs::write(updates.join(LAST_ERROR_FILE), text);
    }
}

/// Adds `note` to the `error` of `last-error.json` (created, version `?`, when missing).
pub fn append_last_error(cfg: &Config, note: &str) {
    let updates = updates_dir(cfg);
    let _ = std::fs::create_dir_all(&updates);
    let previous = std::fs::read_to_string(updates.join(LAST_ERROR_FILE))
        .ok()
        .and_then(|t| {
            serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()
        });
    let field = |key: &str| {
        previous
            .as_ref()
            .and_then(|v| v.get(key)?.as_str())
            .map(str::to_owned)
    };
    let version = field("version").unwrap_or_else(|| "?".into());
    let error = match field("error") {
        Some(e) => format!("{e} ; {note}"),
        None => note.to_owned(),
    };
    write_last_error(&updates, &version, &error);
}

pub fn changes(package: &Path, cfg: &Config) -> Changes {
    let bin = Path::new(&cfg.bin_dir);
    let package_bin = package.join(BIN_DIR);
    let (aidp, desk) = (exe_name(AIDP_NAME), exe_name(DESK_NAME));
    Changes {
        aidp: swap::file_differs(&package_bin.join(&aidp), &bin.join(&aidp)),
        desk: swap::file_differs(&package_bin.join(&desk), &bin.join(&desk)),
        studio: swap::dir_differs(&package.join(STUDIO_DIST), Path::new(&cfg.ui_dir)),
    }
}

fn daemon_update(cfg: &Config) -> Option<DaemonUpdate> {
    let port = graceful::port_of(&cfg.daemon_url)?;
    let mut call = ureq::get(&loopback_url(port, UPDATE_PATH)).timeout(REQUEST_TIMEOUT);
    let token = cfg
        .lan_access
        .then(|| {
            crate::spec::read_token(Path::new(&cfg.ui_token_file))
                .ok()
                .flatten()
        })
        .flatten();
    if let Some(token) = &token {
        call = call.set(TOKEN_HEADER, token);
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

/// The dist goes first: a failure there leaves the executables untouched.
fn swap_all(
    package: &Path,
    cfg: &Config,
    changed: &Changes,
    undos: &mut Vec<Undo>,
) -> Result<(), String> {
    let bin = Path::new(&cfg.bin_dir);
    let package_bin = package.join(BIN_DIR);
    let mut push = |result: std::io::Result<Undo>, what: &str| -> Result<(), String> {
        undos.push(result.map_err(|error| format!("swap {what}: {error}"))?);
        Ok(())
    };
    if changed.studio {
        push(
            swap::swap_dir(&package.join(STUDIO_DIST), Path::new(&cfg.ui_dir)),
            STUDIO_DIST,
        )?;
    }
    if changed.aidp {
        let aidp = exe_name(AIDP_NAME);
        push(
            swap::replace_file(&package_bin.join(&aidp), &bin.join(&aidp)),
            &aidp,
        )?;
    }
    if changed.desk {
        let desk = exe_name(DESK_NAME);
        push(
            swap::replace_file(&package_bin.join(&desk), &bin.join(&desk)),
            &desk,
        )?;
    }
    Ok(())
}

/// What the update needs from the services; faked in tests.
trait Control {
    fn running(&self, kind: Kind) -> bool;
    fn stop(&self, kind: Kind);
    fn start(&self, kind: Kind);
}

struct Real<'a>(&'a Services, &'a Config, &'a Tx);

impl Control for Real<'_> {
    fn running(&self, kind: Kind) -> bool {
        self.0.status(kind)
    }
    fn stop(&self, kind: Kind) {
        self.0.stop(kind, self.1, self.2);
    }
    fn start(&self, kind: Kind) {
        self.0.start(kind, self.1, self.2);
    }
}

/// One install: stop what changes (the web dev server watches `dist` and locks its name), swap,
/// restart, check the daemon, roll back on failure. Whatever ran before is restarted on every path.
fn run_apply(
    cfg: &Config,
    svc: &impl Control,
    tx: &Tx,
    apply: &UpdateApplyFile,
    package: &Path,
    healthy: impl Fn() -> bool,
) {
    let updates = updates_dir(cfg);
    let changed = changes(package, cfg);
    log(tx, format!("[update] {} : {changed:?}", apply.version));
    let mut marked = apply.clone();
    marked.applying = true;
    if let Err(error) = write_apply(&updates, &marked) {
        let error = format!("{APPLY_FILE} non marqué : {error}");
        reject_apply(&updates, &apply.version, &error, tx);
        return;
    }
    let stopped: Vec<Kind> = [
        (Kind::Desk, changed.restart_desk()),
        (Kind::Web, changed.studio),
        (Kind::Daemon, changed.restart_daemon()),
    ]
    .into_iter()
    .filter(|&(kind, wanted)| wanted && svc.running(kind))
    .map(|(kind, _)| kind)
    .collect();
    for &kind in &stopped {
        svc.stop(kind);
    }
    let restart_all = |svc: &dyn Control| {
        for kind in Kind::ALL {
            if stopped.contains(&kind) {
                svc.start(kind);
            }
        }
    };
    let mut undos = Vec::new();
    let mut outcome = swap_all(package, cfg, &changed, &mut undos);
    if outcome.is_ok() && stopped.contains(&Kind::Daemon) {
        svc.start(Kind::Daemon);
        if !healthy() {
            outcome = Err(format!(
                "le nouveau daemon ne répond pas en {} s",
                HEALTH_BOUND.as_secs()
            ));
        }
    }
    match outcome {
        Ok(()) => {
            restart_all(svc);
            remove_apply(&updates, tx);
            log(tx, format!("[update] {} installée", apply.version));
            replace_launcher(package, tx);
        }
        Err(mut error) => {
            log(tx, format!("[update] échec : {error} : retour arrière"));
            if stopped.contains(&Kind::Daemon) {
                svc.stop(Kind::Daemon);
            }
            for undo in undos.iter().rev() {
                if let Err(failure) = undo.apply() {
                    log(tx, format!("[update] retour arrière incomplet : {failure}"));
                    error = format!("{error} ; retour arrière incomplet : {failure}");
                }
            }
            // Written before the restart: a daemon started on the `.old` folder appends to it.
            write_last_error(&updates, &apply.version, &error);
            restart_all(svc);
            remove_apply(&updates, tx);
        }
    }
}

/// Swaps in the new launcher, starts it (it re-attaches the services from their pid files) and
/// exits without stopping them: the job objects carry no kill-on-close limit.
fn replace_launcher(package: &Path, tx: &Tx) {
    let Ok(current) = std::env::current_exe() else {
        return;
    };
    let new = package.join(BIN_DIR).join(exe_name(LAUNCHER_NAME));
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
            if let Err(failure) = undo.apply() {
                log(tx, format!("[update] retour arrière incomplet : {failure}"));
            }
        }
    }
}

fn tick(shared: &Mutex<Config>, svc: &Services, tx: &Tx) {
    let cfg = lock(shared).clone();
    let updates = updates_dir(&cfg);
    let Some(apply) = read_apply(&updates) else {
        if updates.join(APPLY_FILE).exists() {
            reject_apply(&updates, "?", UNREADABLE_APPLY, tx);
        }
        return;
    };
    if apply.applying {
        write_last_error(&updates, &apply.version, INTERRUPTED);
        remove_apply(&updates, tx);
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
    let version = apply.version.clone();
    run_apply(&cfg, &Real(svc, &cfg, tx), tx, &apply, &package, || {
        wait_healthy(&cfg, &version)
    });
    let _ = tx.send(Msg::Done);
}

/// One try at removing what a launcher update left beside `current`; returns the tries left.
fn clean_leftovers(current: &Path, attempts_left: u32) -> u32 {
    if attempts_left == 0 || swap::clean_old(current) {
        0
    } else {
        attempts_left - 1
    }
}

/// Starts the watcher thread.
pub fn spawn(shared: Arc<Mutex<Config>>, svc: Arc<Services>, tx: Tx) {
    thread::spawn(move || {
        let current = std::env::current_exe().ok();
        let mut attempts = CLEAN_ATTEMPTS;
        loop {
            thread::sleep(POLL);
            if let Some(current) = &current {
                attempts = clean_leftovers(current, attempts);
            }
            tick(&shared, &svc, &tx);
        }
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
        assert!(ready_to_apply(UpdateWhen::Now, Some(&daemon(false)), true));
        assert!(!ready_to_apply(
            UpdateWhen::Idle,
            Some(&daemon(false)),
            true
        ));
        assert!(ready_to_apply(UpdateWhen::Idle, Some(&daemon(true)), true));
        assert!(ready_to_apply(UpdateWhen::Idle, None, false));
    }

    #[test]
    fn idle_keeps_waiting_for_a_running_daemon_that_does_not_answer() {
        assert!(!ready_to_apply(UpdateWhen::Idle, None, true));
    }

    use sha2::{Digest, Sha256};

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

    fn request(dir: &Path, version: &str) -> UpdateApplyFile {
        UpdateApplyFile {
            version: version.into(),
            dir: dir.display().to_string(),
            when: UpdateWhen::Now,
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
        let apply: UpdateApplyFile = serde_json::from_str(text).unwrap();
        assert_eq!(apply.when, UpdateWhen::Idle);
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
        let apply = UpdateApplyFile {
            version: "9.9.9".into(),
            dir: "x".into(),
            when: UpdateWhen::Now,
            applying: true,
        };
        write_apply(&dir, &apply).unwrap();
        assert_eq!(read_apply(&dir), Some(apply));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_apply_file_that_cannot_be_marked_stops_nothing() {
        let root = scratch("unmarked");
        let (bin, pkg) = (root.join("bin"), root.join("pkg"));
        let aidp = exe_name(AIDP_NAME);
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(pkg.join("bin")).unwrap();
        std::fs::write(bin.join(&aidp), "v1").unwrap();
        std::fs::write(pkg.join("bin").join(&aidp), "v2").unwrap();
        let cfg = Config {
            bin_dir: bin.display().to_string(),
            ..Config::in_dir(&root)
        };
        std::fs::create_dir_all(updates_dir(&cfg).join(format!("{APPLY_FILE}.tmp"))).unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let svc = Fake(Default::default(), vec![Kind::Daemon]);
        let apply = request(&pkg, "9.9.9");
        run_apply(&cfg, &svc, &Tx::new(tx), &apply, &pkg, || true);
        assert!(svc.0.lock().unwrap().is_empty());
        assert_eq!(std::fs::read_to_string(bin.join(&aidp)).unwrap(), "v1");
        let error = std::fs::read_to_string(updates_dir(&cfg).join(LAST_ERROR_FILE)).unwrap();
        assert!(error.contains("apply.json non marqué : "), "{error}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_apply_file_that_cannot_be_removed_is_logged() {
        let updates = scratch("stuck");
        std::fs::create_dir_all(updates.join(APPLY_FILE)).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        reject_apply(&updates, "9.9.9", UNREADABLE_APPLY, &Tx::new(tx));
        assert!(rx.try_iter().any(
            |msg| matches!(msg, Msg::Log(line) if line.contains("apply.json non supprimé : "))
        ));
        std::fs::remove_dir_all(updates).unwrap();
    }

    #[test]
    fn leftovers_are_cleaned_once_and_not_after_the_last_try() {
        let root = scratch("leftovers");
        let current = root.join("aidp-launcher.exe");
        let old = swap::with_suffix(&current, swap::OLD_SUFFIX);
        std::fs::write(&old, "x").unwrap();
        assert_eq!(clean_leftovers(&current, 0), 0);
        assert!(old.exists());
        assert_eq!(clean_leftovers(&current, CLEAN_ATTEMPTS), 0);
        assert!(!old.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_detected_change_is_swapped_without_comparing_again() {
        let root = scratch("once");
        let (bin, pkg) = (root.join("bin"), root.join("pkg"));
        let aidp = exe_name(AIDP_NAME);
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(pkg.join("bin")).unwrap();
        std::fs::write(bin.join(&aidp), "same").unwrap();
        std::fs::write(pkg.join("bin").join(&aidp), "same").unwrap();
        let cfg = Config {
            bin_dir: bin.display().to_string(),
            ..Config::in_dir(&root)
        };
        let changed = Changes {
            aidp: true,
            desk: false,
            studio: false,
        };
        let mut undos = Vec::new();
        swap_all(&pkg, &cfg, &changed, &mut undos).unwrap();
        assert_eq!(undos.len(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    struct Fake(std::sync::Mutex<Vec<String>>, Vec<Kind>);

    impl Control for Fake {
        fn running(&self, kind: Kind) -> bool {
            self.1.contains(&kind)
        }
        fn stop(&self, kind: Kind) {
            self.0.lock().unwrap().push(format!("stop {kind:?}"));
        }
        fn start(&self, kind: Kind) {
            self.0.lock().unwrap().push(format!("start {kind:?}"));
        }
    }

    #[test]
    fn a_failed_swap_restores_dist_and_restarts_everything_that_ran() {
        let root = scratch("fail");
        let (bin, ui, pkg) = (root.join("bin"), root.join("dist"), root.join("pkg"));
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(pkg.join("bin")).unwrap();
        std::fs::create_dir_all(pkg.join("studio/dist")).unwrap();
        std::fs::write(pkg.join("studio/dist/i.html"), "v2").unwrap();
        std::fs::create_dir_all(&ui).unwrap();
        std::fs::write(ui.join("i.html"), "v1").unwrap();
        std::fs::write(pkg.join("bin").join(exe_name(DESK_NAME)), "d2").unwrap();
        // a folder where the daemon exe should be: its copy fails after the dist swap
        std::fs::create_dir_all(pkg.join("bin").join(exe_name(AIDP_NAME))).unwrap();
        let cfg = Config {
            bin_dir: bin.display().to_string(),
            ui_dir: ui.display().to_string(),
            ..Config::in_dir(&root)
        };
        assert!(updates_dir(&cfg).starts_with(&root));
        std::fs::create_dir_all(updates_dir(&cfg)).unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let svc = Fake(
            Default::default(),
            vec![Kind::Daemon, Kind::Web, Kind::Desk],
        );
        run_apply(
            &cfg,
            &svc,
            &Tx::new(tx),
            &request(&pkg, "9.9.9"),
            &pkg,
            || true,
        );
        assert_eq!(std::fs::read_to_string(ui.join("i.html")).unwrap(), "v1");
        assert!(updates_dir(&cfg).join(LAST_ERROR_FILE).is_file());
        let calls = svc.0.lock().unwrap().join(",");
        assert!(
            calls.starts_with("stop Desk,stop Web,stop Daemon"),
            "{calls}"
        );
        assert!(
            calls.ends_with("start Daemon,start Web,start Desk"),
            "{calls}"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
