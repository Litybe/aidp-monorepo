use crate::config::{data_dir, Config};
use crate::graceful::{self, Outcome};
use crate::jobs::{log, Msg, OpGuard, Tx};
use crate::launch_error::LaunchError;
use crate::pidfile::{self, Attach, PidEntry};
use crate::process_handle::{self, ProcHandle, TerminateResult, TreeJob, WaitResult};
use crate::send_error::SendError;
use crate::spec::{self, Spec};
use crate::startup;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How long a stopped process gets to disappear after `TerminateProcess`.
const STOP_TIMEOUT: Duration = Duration::from_secs(5);

/// Managed services.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Daemon,
    Web,
    Desk,
}

impl Kind {
    pub const COUNT: usize = 3;
    pub const ALL: [Kind; Self::COUNT] = [Kind::Daemon, Kind::Web, Kind::Desk];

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

    /// Name of the job object holding the tree of this service (`Spec::job`).
    fn job_name(self) -> Option<&'static str> {
        match self {
            Kind::Daemon => Some(spec::DAEMON_JOB),
            Kind::Web => Some(spec::WEB_JOB),
            Kind::Desk => None,
        }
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

type Slots = Arc<[Mutex<Slot>; Kind::COUNT]>;

/// Tracks the processes the launcher started (this session or a previous one).
#[derive(Default)]
pub struct Services {
    slots: Slots,
}

/// Lock that survives a poisoned mutex.
pub(crate) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn snapshot(slots: &Slots) -> [bool; Kind::COUNT] {
    Kind::ALL.map(|kind| {
        let s = lock(&slots[kind.idx()]);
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
            let [out, err] = spec::daemon_logs(cfg);
            (out, err)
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
fn launch(spec: &Spec, suspended: bool) -> Result<(Child, ProcHandle), LaunchError> {
    let mut child = spec
        .command(suspended)?
        .spawn()
        .map_err(|source| LaunchError::Spawn {
            program: spec.program.clone(),
            source,
        })?;
    // The Child is still alive here, so the PID cannot have been reused.
    match ProcHandle::open_spawned(child.id()) {
        Ok(h) => Ok((child, h)),
        Err(e) => {
            discard(&mut child);
            Err(LaunchError::OpenHandle(e))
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

/// Windows only path for a service with a job (web, daemon): create the process SUSPENDED, write its pid file, put
/// it in the job object, then resume it, so no child (`npm.cmd` -> cmd -> node) can be created
/// outside the job. The job is named and has no kill-on-close: closing the launcher never
/// stops the tree. The pid file exists BEFORE the resume: if the launcher dies in between,
/// the next launcher start re-attaches to the suspended process (shown running; Stop or
/// Restart kills it) instead of leaking it unknown. Any failure kills the suspended process,
/// removes the pid file and returns an error: the caller falls back to the plain
/// start-then-assign path. (Type-checked only, never run on Windows.)
fn launch_in_job(
    spec: &Spec,
    name: &str,
    pid: &Path,
    kind: Kind,
    tx: &Tx,
) -> Result<Launched, LaunchError> {
    let (mut child, handle) = launch(spec, true)?;
    write_pid(pid, &handle, kind, tx);
    let fail = |child: &mut Child, error: LaunchError| {
        discard(child);
        pidfile::remove(pid);
        Err(error)
    };
    let Some(job) = TreeJob::open_or_create(name) else {
        return fail(&mut child, LaunchError::JobUnavailable);
    };
    if !job.assign(&handle) {
        return fail(&mut child, LaunchError::Assign);
    }
    if let Err(e) = process_handle::resume_main_thread(handle.pid()) {
        return fail(&mut child, LaunchError::Resume(e));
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
    pub fn all_status(&self) -> [bool; Kind::COUNT] {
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
                let job = kind.job_name().and_then(TreeJob::open);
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
                        let _ = tx.send(Msg::SelfExit(kind));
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
        let op = OpGuard::begin(tx, kind);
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
        let spec = match self.build_spec(kind, cfg, tx) {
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

    fn build_spec(&self, kind: Kind, cfg: &Config, tx: &Tx) -> Result<Spec, LaunchError> {
        match kind {
            Kind::Daemon => {
                let token = if cfg.lan_access {
                    Some(
                        spec::ensure_token(std::path::Path::new(&cfg.ui_token_file)).map_err(
                            |source| LaunchError::Token {
                                path: cfg.ui_token_file.clone(),
                                source,
                            },
                        )?,
                    )
                } else {
                    None
                };
                let ui = spec::effective_ui_dir(cfg);
                if ui != cfg.ui_dir {
                    let note = format!(
                        "dossier ui {} absent : daemon démarré sur la sauvegarde {ui}",
                        cfg.ui_dir
                    );
                    log(tx, format!("[daemon] {note}"));
                    crate::update_watch::append_last_error(cfg, &note);
                }
                Ok(spec::daemon_spec(cfg, token.as_deref()))
            }
            Kind::Web => spec::web_spec(cfg).ok_or(LaunchError::EmptyWebCmd),
            Kind::Desk => Ok(spec::desk_spec(cfg)),
        }
    }

    fn spawn(&self, kind: Kind, cfg: &Config, spec: &Spec, tx: &Tx) -> Result<(), LaunchError> {
        let path = pid_path(kind, cfg);
        // Previous run's logs aside first (once, before any spawn attempt). A log that cannot
        // be rotated (held by an orphan) never refuses the start: this run gets a fresh,
        // uniquely named file instead, and the tail follows it.
        let mut spec = spec.clone();
        for note in spec.rotate_logs() {
            log(tx, format!("[{}] {note}", kind.tag()));
        }
        let spec = &spec;
        let mut launched = None;
        if let (Some(name), true) = (spec.job, cfg!(windows)) {
            match launch_in_job(spec, name, &path, kind, tx) {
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
                let job = spec.job.and_then(|name| {
                    TreeJob::open_or_create(name).inspect(|j| {
                        if !j.assign(&handle) {
                            log(
                                tx,
                                format!(
                                    "[{}] could not assign the process to its job object",
                                    kind.tag()
                                ),
                            );
                        }
                    })
                });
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
        // The log files are fresh (rotated, or fallback names): tail the files actually used,
        // from offset 0.
        let _ = tx.send(Msg::TailTo(kind, spec.log_paths()));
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
        let _op = OpGuard::begin(tx, kind); // ends on return and on panic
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
        // The job goes back in the slot whenever the service stays running and managed.
        let keep = |job: Option<TreeJob>| {
            if let Some(j) = job {
                lock(&self.slots[kind.idx()]).job = Some(j);
            }
        };
        log(tx, format!("[{}] stopping", kind.label()));
        let job = job.or_else(|| kind.job_name().and_then(TreeJob::open));
        if kind == Kind::Daemon {
            let refused = stop_daemon_gracefully(&h, job.as_ref(), cfg, tx);
            if refused.is_some_and(is_refusal) {
                keep(job);
                return; // reported; the service stays shown running and monitored
            }
        } else {
            if let Some(j) = &job {
                j.terminate();
            }
            // Always also terminate the main process: terminating an empty job (the dev
            // server was never assigned) succeeds without killing anything.
            let r = h.terminate_group();
            if is_refusal(r) {
                log_refused(kind, r, tx);
                keep(job);
                return;
            }
            if r == TerminateResult::Survivors {
                log(
                    tx,
                    format!(
                        "[{}] des processus de l'arbre survivent à l'arrêt",
                        kind.tag()
                    ),
                );
            }
        }
        if !h.wait_timeout(Some(STOP_TIMEOUT)) {
            log(
                tx,
                format!("[{}] still alive after {STOP_TIMEOUT:?}", kind.tag()),
            );
            keep(job);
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

/// The kill did not happen and the service stays running and monitored.
fn is_refusal(r: TerminateResult) -> bool {
    matches!(r, TerminateResult::Denied | TerminateResult::Unverified)
}

fn log_refused(kind: Kind, r: TerminateResult, tx: &Tx) {
    let why = if r == TerminateResult::Unverified {
        "cannot terminate: identity of the process could not be verified (no creation time \
         and image path unreadable or different); refusing rather than risk killing a \
         recycled pid"
    } else {
        "cannot terminate: access denied (process of another integrity level or elevated)"
    };
    log(
        tx,
        format!(
            "[{}] {why}; it stays running and monitored, stop it by hand",
            kind.tag()
        ),
    );
}

/// How a forced stop of a process that has (or not) a job object is carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForcePlan {
    /// The process is a member of the job: terminate the job (whole tree).
    WholeJob,
    /// A job exists but membership is unknown: terminate the job and the process.
    JobAndProcess,
    /// Only the main process (no job, or not a member); the reason goes to the log.
    ProcessOnly(&'static str),
}

/// Decides the forced stop. `member`: the answer of `IsProcessInJob` (`None` = unknown). Pure.
pub fn force_plan(job_present: bool, member: Option<bool>) -> ForcePlan {
    match (job_present, member) {
        (true, Some(true)) => ForcePlan::WholeJob,
        (true, None) => ForcePlan::JobAndProcess,
        (true, Some(false)) => {
            ForcePlan::ProcessOnly("the process is not a member of the job (older launcher)")
        }
        (false, _) => ForcePlan::ProcessOnly("no job object (started by an older launcher)"),
    }
}

/// Carries the plan out. A job termination that succeeded counts as done: terminating the
/// already dead main process afterwards answers "access denied" on Windows. Pure given the
/// two closures.
pub fn force_terminate(
    plan: ForcePlan,
    job_terminate: impl FnOnce() -> bool,
    process_terminate: impl FnOnce() -> TerminateResult,
) -> TerminateResult {
    match plan {
        ForcePlan::WholeJob => {
            if job_terminate() {
                TerminateResult::Done
            } else {
                process_terminate()
            }
        }
        ForcePlan::JobAndProcess => {
            let job_done = job_terminate();
            let r = process_terminate();
            if job_done && r != TerminateResult::Unverified {
                TerminateResult::Done
            } else {
                r
            }
        }
        ForcePlan::ProcessOnly(_) => process_terminate(),
    }
}

/// The daemon as the graceful stop sees it: the hard kill takes its whole job when it has one.
struct DaemonStop<'a> {
    h: &'a ProcHandle,
    job: Option<&'a TreeJob>,
    tx: &'a Tx,
}

impl graceful::Stoppable for DaemonStop<'_> {
    fn wait_exit(&self, timeout: Duration) -> bool {
        self.h.wait_timeout(Some(timeout))
    }

    fn terminate(&self) -> TerminateResult {
        let member = self.job.and_then(|j| j.contains(self.h));
        let plan = force_plan(self.job.is_some(), member);
        match plan {
            ForcePlan::WholeJob | ForcePlan::JobAndProcess => log(
                self.tx,
                "[daemon] forced stop: terminating the whole job (the daemon and every \
                 descendant, agent sessions included)",
            ),
            ForcePlan::ProcessOnly(why) => log(
                self.tx,
                format!(
                    "[daemon] forced stop: {why}: only the main process is terminated, its \
                     descendants may survive"
                ),
            ),
        }
        force_terminate(
            plan,
            || self.job.is_some_and(TreeJob::terminate),
            || self.h.terminate_group(),
        )
    }
}

/// Asks the daemon to stop itself, then waits on its handle; terminates it (its whole job when
/// it has one) as a last resort. Returns the result of the forced kill, if there was one.
fn stop_daemon_gracefully(
    h: &Arc<ProcHandle>,
    job: Option<&TreeJob>,
    cfg: &Config,
    tx: &Tx,
) -> Option<TerminateResult> {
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
        &DaemonStop {
            h: h.as_ref(),
            job,
            tx,
        },
        || match &request {
            Some(r) => graceful::send(r),
            None => Err(SendError::BadUrl(cfg.daemon_url.clone())),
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
            if is_refusal(kill) {
                log(
                    tx,
                    format!(
                        "[daemon] arrêt propre sans effet après {} s ({reason})",
                        waited.as_secs()
                    ),
                );
                log_refused(Kind::Daemon, kill, tx);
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
            job: None,
        }
    }

    fn cfg_in(dir: &std::path::Path) -> Config {
        Config {
            daemon_pid_file: dir.join("daemon.pid").to_string_lossy().into_owned(),
            gateway_dir: dir.to_string_lossy().into_owned(),
            bin_dir: "/bin".into(),
            lan_access: false,
            ..Config::in_dir(dir)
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
    fn forced_stop_plan_with_job_without_job_and_unknown_membership() {
        assert_eq!(force_plan(true, Some(true)), ForcePlan::WholeJob);
        assert_eq!(force_plan(true, None), ForcePlan::JobAndProcess);
        assert!(matches!(
            force_plan(true, Some(false)),
            ForcePlan::ProcessOnly(_)
        ));
        assert!(matches!(force_plan(false, None), ForcePlan::ProcessOnly(_)));
        assert!(matches!(
            force_plan(false, Some(true)),
            ForcePlan::ProcessOnly(_)
        ));
    }

    #[test]
    fn forced_stop_terminates_the_job_not_just_the_process() {
        use std::cell::Cell;
        use TerminateResult::*;
        let (j, p) = (Cell::new(0), Cell::new(0));
        let run = |plan, job_ok: bool, proc_r| {
            j.set(0);
            p.set(0);
            let r = force_terminate(
                plan,
                || {
                    j.set(j.get() + 1);
                    job_ok
                },
                || {
                    p.set(p.get() + 1);
                    proc_r
                },
            );
            (r, j.get(), p.get())
        };
        // Member of the job: job only, process kill (which would say "denied") not attempted.
        assert_eq!(run(ForcePlan::WholeJob, true, Denied), (Done, 1, 0));
        // Job termination failed: fall back to the process.
        assert_eq!(run(ForcePlan::WholeJob, false, Done), (Done, 1, 1));
        // No job: process only, the job is never touched.
        assert_eq!(run(ForcePlan::ProcessOnly("x"), true, Done), (Done, 0, 1));
        assert_eq!(
            run(ForcePlan::ProcessOnly("x"), true, Denied),
            (Denied, 0, 1)
        );
        // Unknown membership: both; the dead process answering "denied" is not a failure.
        assert_eq!(run(ForcePlan::JobAndProcess, true, Denied), (Done, 1, 1));
        assert_eq!(run(ForcePlan::JobAndProcess, false, Denied), (Denied, 1, 1));
        // Unknown identity is refused and reported, whatever the job said.
        assert_eq!(
            run(ForcePlan::ProcessOnly("x"), true, Unverified),
            (Unverified, 0, 1)
        );
        assert!(is_refusal(Unverified) && is_refusal(Denied) && !is_refusal(Done));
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

#[cfg(test)]
#[path = "../tests/unit/launch_error_tests.rs"]
mod launch_error_tests;
