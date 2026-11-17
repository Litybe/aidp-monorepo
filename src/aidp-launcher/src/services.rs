use crate::config::{data_dir, Config};
use crate::graceful::{self, Outcome};
use crate::jobs::{log, pump, Msg, Tx};
use crate::pidfile::{self, PidEntry};
use crate::process_handle::{ProcHandle, TreeJob};
use crate::spec::{self, Spec};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How long a stopped process gets to disappear after `TerminateProcess`.
const STOP_TIMEOUT: Duration = Duration::from_secs(5);
/// Name of the job object that holds the web dev server tree.
const WEB_JOB: &str = "aidp-launcher-web";

/// Managed services.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Daemon,
    Web,
    Desk,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Daemon, Kind::Web, Kind::Desk];

    /// Display name.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Daemon => "Daemon",
            Kind::Web => "Web",
            Kind::Desk => "Desk",
        }
    }

    /// Index in status arrays.
    pub fn idx(self) -> usize {
        self as usize
    }

    fn tag(self) -> &'static str {
        match self {
            Kind::Daemon => "daemon",
            Kind::Web => "web",
            Kind::Desk => "desk",
        }
    }
}

/// Live state of one service: present handle == running.
#[derive(Default)]
struct Slot {
    handle: Option<Arc<ProcHandle>>,
    job: Option<TreeJob>,
}

type Slots = Arc<[Mutex<Slot>; 3]>;

/// Tracks the processes the launcher started (this session or a previous one).
#[derive(Default)]
pub struct Services {
    slots: Slots,
}

fn lock(m: &Mutex<Slot>) -> std::sync::MutexGuard<'_, Slot> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn snapshot(slots: &Slots) -> [bool; 3] {
    [0, 1, 2].map(|i| lock(&slots[i]).handle.is_some())
}

/// Pid file of a service.
pub fn pid_path(kind: Kind, cfg: &Config) -> PathBuf {
    match kind {
        Kind::Daemon => PathBuf::from(&cfg.daemon_pid_file),
        Kind::Web => data_dir().join("web.pid"),
        Kind::Desk => data_dir().join("desk.pid"),
    }
}

/// Image a re-attached pid must run (None: rely on the creation time).
fn expected_image(kind: Kind, cfg: &Config) -> Option<String> {
    match kind {
        Kind::Daemon => Some(spec::daemon_exe(cfg).to_string_lossy().into_owned()),
        Kind::Desk => Some(spec::desk_spec(cfg).program),
        Kind::Web => None,
    }
}

impl Services {
    /// Whether the service has a live process (no I/O, no process creation).
    pub fn status(&self, kind: Kind) -> bool {
        lock(&self.slots[kind.idx()]).handle.is_some()
    }

    /// Statuses of all services, in `Kind::ALL` order.
    pub fn all_status(&self) -> [bool; 3] {
        snapshot(&self.slots)
    }

    /// Re-attaches to services started by a previous launcher instance.
    pub fn attach_all(&self, cfg: &Config, tx: &Tx) {
        for kind in Kind::ALL {
            let path = pid_path(kind, cfg);
            if let Some(h) = pidfile::attach(&path, expected_image(kind, cfg).as_deref()) {
                log(
                    tx,
                    format!("[{}] re-attached to PID {}", kind.tag(), h.pid()),
                );
                let job = (kind == Kind::Web)
                    .then(|| TreeJob::open(WEB_JOB))
                    .flatten();
                self.install(kind, Arc::new(h), job, path, tx);
            }
        }
        let _ = tx.send(Msg::Status(self.all_status()));
    }

    /// Stores the handle and starts the waiter that notifies the UI on exit.
    fn install(&self, kind: Kind, h: Arc<ProcHandle>, job: Option<TreeJob>, pid: PathBuf, tx: &Tx) {
        {
            let mut s = lock(&self.slots[kind.idx()]);
            s.handle = Some(h.clone());
            s.job = job;
        }
        let (slots, tx) = (self.slots.clone(), tx.clone());
        thread::spawn(move || {
            h.wait_timeout(None);
            if clear(&slots, kind, &h, &pid) {
                log(&tx, format!("[{}] exited", kind.tag()));
            }
            let _ = tx.send(Msg::Status(snapshot(&slots)));
        });
    }

    /// Starts a service unless it is already running.
    pub fn start(&self, kind: Kind, cfg: &Config, tx: &Tx) {
        if self.status(kind) {
            log(tx, format!("[{}] already running", kind.label()));
            return;
        }
        log(tx, format!("[{}] starting", kind.label()));
        let spec = match self.build_spec(kind, cfg) {
            Ok(s) => s,
            Err(e) => {
                log(tx, format!("[{}] cannot start: {e}", kind.tag()));
                return;
            }
        };
        if let Err(e) = self.spawn(kind, cfg, &spec, tx) {
            log(tx, format!("[{}] cannot start: {e}", kind.tag()));
        }
        let _ = tx.send(Msg::Status(self.all_status()));
    }

    fn build_spec(&self, kind: Kind, cfg: &Config) -> Result<Spec, String> {
        match kind {
            Kind::Daemon => {
                let token = if cfg.lan_access {
                    Some(
                        spec::ensure_token(std::path::Path::new(&cfg.ui_token_file))
                            .map_err(|e| format!("token file {}: {e}", cfg.ui_token_file))?,
                    )
                } else {
                    None
                };
                Ok(spec::daemon_spec(cfg, token.as_deref()))
            }
            Kind::Web => spec::web_spec(cfg).ok_or_else(|| "web_cmd is empty".to_string()),
            Kind::Desk => Ok(spec::desk_spec(cfg)),
        }
    }

    fn spawn(&self, kind: Kind, cfg: &Config, spec: &Spec, tx: &Tx) -> Result<(), String> {
        let mut child = spec
            .command()
            .map_err(|e| e.to_string())?
            .spawn()
            .map_err(|e| format!("{}: {e}", spec.program))?;
        // The Child is still alive here, so the PID cannot have been reused.
        let handle = ProcHandle::open(child.id()).map_err(|e| format!("open handle: {e}"))?;
        if let Some(o) = child.stdout.take() {
            pump(o, kind.tag(), tx.clone(), None);
        }
        if let Some(e) = child.stderr.take() {
            pump(e, kind.tag(), tx.clone(), None);
        }
        #[cfg(windows)]
        drop(child); // closes our copy of the handle; never kills the process
        #[cfg(not(windows))]
        thread::spawn(move || {
            let _ = child.wait();
        });
        let job = if spec.tree {
            TreeJob::open_or_create(WEB_JOB).inspect(|j| {
                if !j.assign(&handle) {
                    log(
                        tx,
                        "[web] could not assign the dev server to its job object",
                    );
                }
            })
        } else {
            None
        };
        let path = pid_path(kind, cfg);
        let entry = PidEntry {
            pid: handle.pid(),
            created: handle.creation_time(),
        };
        if let Err(e) = pidfile::write(&path, &entry) {
            log(
                tx,
                format!("[{}] pid file {}: {e}", kind.tag(), path.display()),
            );
        }
        log(tx, format!("[{}] started (PID {})", kind.tag(), entry.pid));
        self.install(kind, Arc::new(handle), job, path, tx);
        Ok(())
    }

    /// Stops a service through its handle. The daemon is asked to shut down over HTTP and
    /// waited on through the handle; `TerminateProcess` only follows a failure or a timeout.
    /// Web stops its whole job object / process group, desk is terminated.
    pub fn stop(&self, kind: Kind, cfg: &Config, tx: &Tx) {
        let (handle, job) = {
            let mut s = lock(&self.slots[kind.idx()]);
            (s.handle.clone(), s.job.take())
        };
        let Some(h) = handle else {
            log(tx, format!("[{}] not running", kind.label()));
            return;
        };
        log(tx, format!("[{}] stopping", kind.label()));
        if kind == Kind::Daemon {
            stop_daemon_gracefully(&h, cfg, tx);
        } else {
            let job = job.or_else(|| {
                (kind == Kind::Web)
                    .then(|| TreeJob::open(WEB_JOB))
                    .flatten()
            });
            let tree_killed = job.as_ref().is_some_and(|j| j.terminate());
            if !tree_killed {
                h.terminate_group();
            }
        }
        if !h.wait_timeout(Some(STOP_TIMEOUT)) {
            log(
                tx,
                format!("[{}] still alive after {STOP_TIMEOUT:?}", kind.tag()),
            );
            return;
        }
        clear(&self.slots, kind, &h, &pid_path(kind, cfg));
        let _ = tx.send(Msg::Status(self.all_status()));
    }

    /// Restarts a service.
    pub fn restart(&self, kind: Kind, cfg: &Config, tx: &Tx) {
        self.stop(kind, cfg, tx);
        self.start(kind, cfg, tx);
    }
}

/// Asks the daemon to stop itself, then waits on its handle; terminates it as a last resort.
fn stop_daemon_gracefully(h: &Arc<ProcHandle>, cfg: &Config, tx: &Tx) {
    let token = cfg
        .lan_access
        .then(|| std::fs::read_to_string(&cfg.ui_token_file).ok())
        .flatten();
    let request = graceful::build_request(&cfg.daemon_url, cfg.lan_access, token.as_deref());
    log(tx, "[daemon] arrêt propre demandé");
    let start = Instant::now();
    let outcome = graceful::stop_sequence(
        h.as_ref(),
        || match &request {
            Some(r) => graceful::send(r),
            None => Err(format!("daemon_url illisible: {}", cfg.daemon_url)),
        },
        &|| start.elapsed(),
    );
    match outcome {
        Outcome::Graceful { waited } => log(
            tx,
            format!("[daemon] arrêté proprement ({} s)", waited.as_secs()),
        ),
        Outcome::Forced { waited, reason } => log(
            tx,
            format!(
                "[daemon] arrêt forcé après {} s ({reason})",
                waited.as_secs()
            ),
        ),
    }
}

/// Empties the slot if it still holds `h`; returns whether it did.
fn clear(slots: &Slots, kind: Kind, h: &Arc<ProcHandle>, pid: &std::path::Path) -> bool {
    let mut s = lock(&slots[kind.idx()]);
    if s.handle.as_ref().is_some_and(|c| Arc::ptr_eq(c, h)) {
        s.handle = None;
        s.job = None;
        pidfile::remove(pid);
        true
    } else {
        false
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn mk_tx() -> (Tx, std::sync::mpsc::Receiver<Msg>) {
        let (tx, rx) = channel();
        (Tx::new(tx), rx)
    }

    #[test]
    fn start_notify_exit_and_stop() {
        let dir = std::env::temp_dir().join(format!("aidp-launcher-svc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = Config {
            daemon_pid_file: dir.join("daemon.pid").to_string_lossy().into_owned(),
            gateway_dir: dir.to_string_lossy().into_owned(),
            bin_dir: "/bin".into(),
            lan_access: false,
            ..Config::default()
        };
        let s = Services::default();
        let (tx, rx) = mk_tx();
        // `sleep` stands in for the process; use a Spec directly.
        let spec = Spec {
            program: "sleep".into(),
            args: vec!["30".into()],
            cwd: None,
            env: vec![],
            stdout_file: None,
            stderr_file: None,
            piped: false,
            tree: false,
        };
        s.spawn(Kind::Daemon, &cfg, &spec, &tx).unwrap();
        assert!(s.status(Kind::Daemon));
        assert!(pid_path(Kind::Daemon, &cfg).exists());
        // A second Services (new launcher instance) re-attaches by pid file
        // only when the image matches; here /bin/aidp is not `sleep`.
        let s2 = Services::default();
        s2.attach_all(&cfg, &tx);
        // Creation time is stored, so it does re-attach.
        assert!(s2.status(Kind::Daemon));
        s.stop(Kind::Daemon, &cfg, &tx);
        assert!(!s.status(Kind::Daemon));
        assert!(!pid_path(Kind::Daemon, &cfg).exists());
        // The waiter of the second instance notices the exit.
        thread::sleep(Duration::from_millis(500));
        assert!(!s2.status(Kind::Daemon));
        drop(rx);
    }
}
