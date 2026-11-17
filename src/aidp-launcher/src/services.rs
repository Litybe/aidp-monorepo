use crate::config::{data_dir, Config};
use crate::graceful::{self, Outcome};
use crate::jobs::{log, Msg, OpGuard, Tx};
use crate::pidfile::{self, Attach, PidEntry};
use crate::process_handle::{self, ProcHandle, TerminateResult, TreeJob, WaitResult};
use crate::spec::{self, Spec};
use crate::startup;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How long a stopped process gets to disappear after `TerminateProcess`.
const STOP_TIMEOUT: Duration = Duration::from_secs(5);
/// Name of the job object that holds the web dev server tree.
const WEB_JOB: &str = "aidp-launcher-web";

/// Managed services.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// Live state of one service: present handle == running and managed.
#[derive(Default)]
struct Slot {
    handle: Option<Arc<ProcHandle>>,
    job: Option<TreeJob>,
    /// Pid of a process that exists (pid file kept) but cannot be opened or waited on
    /// (elevated daemon, failed wait): shown as running, never stopped nor started twice.
    unmanaged: Option<u32>,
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
    [0, 1, 2].map(|i| {
        let s = lock(&slots[i]);
        s.handle.is_some() || s.unmanaged.is_some()
    })
}

/// Pid file of a service.
pub fn pid_path(kind: Kind, cfg: &Config) -> PathBuf {
    match kind {
        Kind::Daemon => PathBuf::from(&cfg.daemon_pid_file),
        Kind::Web => data_dir().join("web.pid"),
        Kind::Desk => data_dir().join("desk.pid"),
    }
}

/// Stdout and stderr log files of a service, with the log tag of each. The daemon writes in
/// `gateway_dir`; web and desk in the launcher data dir. All are rotated to `.prev.log` at each
/// start (`Spec::rotate_logs`).
pub fn log_files(kind: Kind, cfg: &Config) -> [(PathBuf, String); 2] {
    let (out, err) = match kind {
        Kind::Daemon => {
            let d = std::path::Path::new(&cfg.gateway_dir);
            (d.join("daemon.out.log"), d.join("daemon.err.log"))
        }
        Kind::Web => (spec::data_log("web", false), spec::data_log("web", true)),
        Kind::Desk => (spec::data_log("desk", false), spec::data_log("desk", true)),
    };
    let t = kind.tag();
    [(out, format!("[{t}]")), (err, format!("[{t}:err]"))]
}

/// Image a re-attached pid must run (None: rely on the creation time).
fn expected_image(kind: Kind, cfg: &Config) -> Option<String> {
    match kind {
        Kind::Daemon => Some(spec::daemon_exe(cfg).to_string_lossy().into_owned()),
        Kind::Desk => Some(spec::desk_spec(cfg).program),
        Kind::Web => None,
    }
}

/// A started process: the std child (to drop), our handle and the web job.
type Launched = (Child, ProcHandle, Option<TreeJob>);

/// Spawns the process and opens our own handle on it. A process we cannot open is killed
/// rather than left running untracked.
fn launch(spec: &Spec, suspended: bool) -> Result<(Child, ProcHandle), String> {
    let mut child = spec
        .command(suspended)
        .map_err(|e| e.to_string())?
        .spawn()
        .map_err(|e| format!("{}: {e}", spec.program))?;
    // The Child is still alive here, so the PID cannot have been reused.
    match ProcHandle::open_spawned(child.id()) {
        Ok(h) => Ok((child, h)),
        Err(e) => {
            discard(&mut child);
            Err(format!("open handle: {e}"))
        }
    }
}

fn discard(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Writes the pid file of a freshly spawned process.
fn write_pid(path: &Path, handle: &ProcHandle, kind: Kind, tx: &Tx) {
    let entry = PidEntry {
        pid: handle.pid(),
        created: handle.creation_time(),
    };
    if let Err(e) = pidfile::write(path, &entry) {
        log(
            tx,
            format!("[{}] pid file {}: {e}", kind.tag(), path.display()),
        );
    }
}

/// Windows only path for the web tree: create the process SUSPENDED, write its pid file, put
/// it in the job object, then resume it, so no child (`npm.cmd` -> cmd -> node) can be created
/// outside the job. The pid file exists BEFORE the resume: if the launcher dies in between,
/// the next launcher start re-attaches to the suspended process (shown running; Stop or
/// Restart kills it) instead of leaking it unknown. Any failure kills the suspended process,
/// removes the pid file and returns an error: the caller falls back to the plain
/// start-then-assign path. (Type-checked only, never run on Windows.)
fn launch_in_job(spec: &Spec, pid: &Path, kind: Kind, tx: &Tx) -> Result<Launched, String> {
    let (mut child, handle) = launch(spec, true)?;
    write_pid(pid, &handle, kind, tx);
    let fail = |child: &mut Child, msg: String| {
        discard(child);
        pidfile::remove(pid);
        Err(msg)
    };
    let Some(job) = TreeJob::open_or_create(WEB_JOB) else {
        return fail(&mut child, "job object unavailable".into());
    };
    if !job.assign(&handle) {
        return fail(&mut child, "AssignProcessToJobObject failed".into());
    }
    if let Err(e) = process_handle::resume_main_thread(handle.pid()) {
        return fail(&mut child, format!("resume failed: {e}"));
    }
    Ok((child, handle, Some(job)))
}

impl Services {
    /// Whether the service has a live process (no I/O, no process creation).
    pub fn status(&self, kind: Kind) -> bool {
        let s = lock(&self.slots[kind.idx()]);
        s.handle.is_some() || s.unmanaged.is_some()
    }

    /// Statuses of all services, in `Kind::ALL` order.
    pub fn all_status(&self) -> [bool; 3] {
        snapshot(&self.slots)
    }

    /// Re-attaches to services started by a previous launcher instance.
    pub fn attach_all(&self, cfg: &Config, tx: &Tx) {
        for kind in Kind::ALL {
            self.try_attach(kind, cfg, tx);
        }
        let _ = tx.send(Msg::Status(self.all_status()));
    }

    /// Re-attaches one service from its pid file. An open error other than "no such process"
    /// keeps the pid file and marks the service running-but-unmanageable.
    fn try_attach(&self, kind: Kind, cfg: &Config, tx: &Tx) {
        let path = pid_path(kind, cfg);
        match pidfile::attach(&path, expected_image(kind, cfg).as_deref()) {
            Attach::Attached(h) => {
                log(
                    tx,
                    format!("[{}] re-attached to PID {}", kind.tag(), h.pid()),
                );
                let job = (kind == Kind::Web)
                    .then(|| TreeJob::open(WEB_JOB))
                    .flatten();
                self.install(kind, Arc::new(h), job, path, tx);
            }
            Attach::Stopped => lock(&self.slots[kind.idx()]).unmanaged = None,
            Attach::Unmanageable { pid, error } => {
                let first = {
                    let mut s = lock(&self.slots[kind.idx()]);
                    let first = s.unmanaged != Some(pid);
                    s.unmanaged = Some(pid);
                    first
                };
                if first {
                    log(
                        tx,
                        format!(
                            "[{}] PID {pid} from {} exists but cannot be opened ({error}): shown as \
                             running but unmanageable (elevated process?); stop it by hand, the \
                             launcher will not start a second instance",
                            kind.tag(),
                            path.display()
                        ),
                    );
                }
            }
        }
    }

    /// Stores the handle and starts the waiter that notifies the UI on exit.
    fn install(&self, kind: Kind, h: Arc<ProcHandle>, job: Option<TreeJob>, pid: PathBuf, tx: &Tx) {
        {
            let mut s = lock(&self.slots[kind.idx()]);
            s.handle = Some(h.clone());
            s.job = job;
            s.unmanaged = None;
        }
        let (slots, tx) = (self.slots.clone(), tx.clone());
        thread::spawn(move || {
            match h.wait(None) {
                WaitResult::Exited => {
                    if clear(&slots, kind, &h, &pid) {
                        log(&tx, format!("[{}] exited", kind.tag()));
                        let _ = tx.send(Msg::SelfExit(kind.idx()));
                    }
                }
                other => {
                    // The wait itself failed: the state is unknown. Logged once, no retry
                    // loop; the pid file stays and the service is unmanageable.
                    let mut s = lock(&slots[kind.idx()]);
                    if s.handle.as_ref().is_some_and(|c| Arc::ptr_eq(c, &h)) {
                        s.handle = None;
                        s.job = None;
                        s.unmanaged = Some(h.pid());
                        drop(s);
                        log(
                            &tx,
                            format!(
                                "[{}] waiting on PID {} failed ({other:?}): state unknown, shown \
                                 as running but unmanageable",
                                kind.tag(),
                                h.pid()
                            ),
                        );
                    }
                }
            }
            let _ = tx.send(Msg::Status(snapshot(&slots)));
        });
    }

    /// Starts a service unless it is already running.
    pub fn start(&self, kind: Kind, cfg: &Config, tx: &Tx) {
        // The guard ends the operation on every path, panics included: it is dropped here, or
        // moved into the readiness thread (which drops it when that thread ends or dies).
        let op = OpGuard::begin(tx, kind.idx());
        let handle = self
            .start_inner(kind, cfg, tx)
            .then(|| lock(&self.slots[kind.idx()]).handle.clone())
            .flatten();
        if let Some(h) = handle {
            // Spawned: the operation lasts until the service is up (or exited, or the bound).
            let cfg = cfg.clone();
            thread::spawn(move || {
                let _op = op;
                let mut probe = startup::real(kind, h, &cfg);
                let _ = startup::wait(&mut probe, startup::BOUND, startup::STEP);
            });
        }
    }

    /// Returns true when a process was spawned.
    fn start_inner(&self, kind: Kind, cfg: &Config, tx: &Tx) -> bool {
        if lock(&self.slots[kind.idx()]).unmanaged.is_some() {
            // Maybe it has exited since: look again, otherwise refuse a second instance.
            self.try_attach(kind, cfg, tx);
            if lock(&self.slots[kind.idx()]).unmanaged.is_some() {
                log(
                    tx,
                    format!(
                        "[{}] a process of the pid file is running but cannot be managed: \
                         not starting a second instance",
                        kind.label()
                    ),
                );
                let _ = tx.send(Msg::Status(self.all_status()));
                return false;
            }
        }
        if self.status(kind) {
            log(tx, format!("[{}] already running", kind.label()));
            return false;
        }
        log(tx, format!("[{}] starting", kind.label()));
        let spec = match self.build_spec(kind, cfg) {
            Ok(s) => s,
            Err(e) => {
                log(tx, format!("[{}] cannot start: {e}", kind.tag()));
                return false;
            }
        };
        let ok = match self.spawn(kind, cfg, &spec, tx) {
            Ok(()) => true,
            Err(e) => {
                log(tx, format!("[{}] cannot start: {e}", kind.tag()));
                false
            }
        };
        let _ = tx.send(Msg::Status(self.all_status()));
        ok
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
        let path = pid_path(kind, cfg);
        // Previous run's logs aside first (once, before any spawn attempt). On failure the
        // start is refused and nothing is truncated.
        spec.rotate_logs()?;
        let mut launched = None;
        if spec.tree && cfg!(windows) {
            match launch_in_job(spec, &path, kind, tx) {
                Ok(l) => launched = Some(l),
                Err(e) => log(
                    tx,
                    format!(
                        "[{}] suspended start failed ({e}); falling back to start then assign",
                        kind.tag()
                    ),
                ),
            }
        }
        let (child, handle, job) = match launched {
            Some(l) => l,
            None => {
                let (child, handle) = launch(spec, false)?;
                write_pid(&path, &handle, kind, tx);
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
                (child, handle, job)
            }
        };
        #[cfg(windows)]
        drop(child); // closes our copy of the handle; never kills the process
        #[cfg(not(windows))]
        {
            let mut child = child;
            thread::spawn(move || {
                let _ = child.wait();
            });
        }
        // The log files are fresh (previous ones rotated): restart their tails at offset 0.
        let _ = tx.send(Msg::TailReset(kind.idx()));
        log(
            tx,
            format!("[{}] started (PID {})", kind.tag(), handle.pid()),
        );
        self.install(kind, Arc::new(handle), job, path, tx);
        Ok(())
    }

    /// Stops a service through its handle. The daemon is asked to shut down over HTTP and
    /// waited on through the handle; `TerminateProcess` only follows a failure or a timeout.
    /// Web stops its whole job object / process group, desk is terminated.
    pub fn stop(&self, kind: Kind, cfg: &Config, tx: &Tx) {
        let _op = OpGuard::begin(tx, kind.idx()); // ends on return and on panic
        self.stop_inner(kind, cfg, tx);
    }

    fn stop_inner(&self, kind: Kind, cfg: &Config, tx: &Tx) {
        let (handle, job, unmanaged) = {
            let mut s = lock(&self.slots[kind.idx()]);
            (s.handle.clone(), s.job.take(), s.unmanaged)
        };
        let Some(h) = handle else {
            match unmanaged {
                Some(pid) => log(
                    tx,
                    format!(
                        "[{}] PID {pid} cannot be managed by the launcher: stop it by hand",
                        kind.label()
                    ),
                ),
                None => log(tx, format!("[{}] not running", kind.label())),
            }
            return;
        };
        log(tx, format!("[{}] stopping", kind.label()));
        if kind == Kind::Daemon {
            if stop_daemon_gracefully(&h, cfg, tx) == Some(TerminateResult::Denied) {
                return; // reported; the service stays shown running and monitored
            }
        } else {
            let job = job.or_else(|| {
                (kind == Kind::Web)
                    .then(|| TreeJob::open(WEB_JOB))
                    .flatten()
            });
            if let Some(j) = &job {
                j.terminate();
            }
            // Always also terminate the main process: terminating an empty job (the dev
            // server was never assigned) succeeds without killing anything.
            if h.terminate_group() == TerminateResult::Denied {
                log_denied(kind, tx);
                if let Some(j) = job {
                    lock(&self.slots[kind.idx()]).job = Some(j); // still managed
                }
                return;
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

    /// Stops several services in parallel: the total wait is that of the slowest one (the
    /// daemon's graceful timeout), not the sum.
    pub fn stop_many(&self, kinds: &[Kind], cfg: &Config, tx: &Tx) {
        thread::scope(|scope| {
            for &k in kinds {
                scope.spawn(move || self.stop(k, cfg, tx));
            }
        });
    }

    /// Restarts a service.
    pub fn restart(&self, kind: Kind, cfg: &Config, tx: &Tx) {
        self.stop(kind, cfg, tx);
        self.start(kind, cfg, tx);
    }
}

fn log_denied(kind: Kind, tx: &Tx) {
    log(
        tx,
        format!(
            "[{}] cannot terminate: access denied (process of another integrity level or \
             elevated); it stays running and monitored, stop it by hand",
            kind.tag()
        ),
    );
}

/// Asks the daemon to stop itself, then waits on its handle; terminates it as a last resort.
/// Returns the result of the forced kill, if there was one.
fn stop_daemon_gracefully(h: &Arc<ProcHandle>, cfg: &Config, tx: &Tx) -> Option<TerminateResult> {
    let token = cfg
        .lan_access
        .then(|| {
            spec::read_token(std::path::Path::new(&cfg.ui_token_file))
                .ok()
                .flatten()
        })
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
        Outcome::Graceful { waited } => {
            log(
                tx,
                format!("[daemon] arrêté proprement ({} s)", waited.as_secs()),
            );
            None
        }
        Outcome::Forced {
            waited,
            reason,
            kill,
        } => {
            if kill == TerminateResult::Denied {
                log(
                    tx,
                    format!(
                        "[daemon] arrêt propre sans effet après {} s ({reason})",
                        waited.as_secs()
                    ),
                );
                log_denied(Kind::Daemon, tx);
            } else {
                log(
                    tx,
                    format!(
                        "[daemon] arrêt forcé après {} s ({reason})",
                        waited.as_secs()
                    ),
                );
            }
            Some(kill)
        }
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

    fn sleeper() -> Spec {
        Spec {
            program: "sleep".into(),
            args: vec!["30".into()],
            cwd: None,
            env: vec![],
            stdout_file: None,
            stderr_file: None,
            tree: false,
        }
    }

    fn cfg_in(dir: &std::path::Path) -> Config {
        Config {
            daemon_pid_file: dir.join("daemon.pid").to_string_lossy().into_owned(),
            gateway_dir: dir.to_string_lossy().into_owned(),
            bin_dir: "/bin".into(),
            lan_access: false,
            ..Config::default()
        }
    }

    #[test]
    fn start_notify_exit_and_stop() {
        let dir = std::env::temp_dir().join(format!("aidp-launcher-svc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = cfg_in(&dir);
        let s = Services::default();
        let (tx, rx) = mk_tx();
        // `sleep` stands in for the process; use a Spec directly.
        s.spawn(Kind::Daemon, &cfg, &sleeper(), &tx).unwrap();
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

    #[test]
    fn stop_many_runs_in_parallel() {
        let dir = std::env::temp_dir().join(format!("aidp-launcher-par-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = cfg_in(&dir);
        let s = Services::default();
        let (tx, _rx) = mk_tx();
        s.spawn(Kind::Web, &cfg, &sleeper(), &tx).unwrap();
        s.spawn(Kind::Desk, &cfg, &sleeper(), &tx).unwrap();
        assert_eq!(s.all_status(), [false, true, true]);
        s.stop_many(&[Kind::Web, Kind::Desk], &cfg, &tx);
        assert_eq!(s.all_status(), [false; 3]);
    }

    #[test]
    fn log_files_follow_the_config() {
        let cfg = Config::default();
        let [(o, ot), (e, et)] = log_files(Kind::Daemon, &cfg);
        assert!(o.ends_with("daemon.out.log") && e.ends_with("daemon.err.log"));
        assert_eq!((ot.as_str(), et.as_str()), ("[daemon]", "[daemon:err]"));
        let [(o, _), _] = log_files(Kind::Web, &cfg);
        assert!(o.ends_with("web.out.log"));
    }
}
