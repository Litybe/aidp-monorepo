use crate::config::Config;
use crate::jobs::{log, pump, Tx};
use crate::proc_util;
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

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
}

/// Tracks child processes spawned by the launcher.
#[derive(Default)]
pub struct Services {
    web: Mutex<Option<Child>>,
    desk: Mutex<Option<Child>>,
}

fn alive(slot: &Mutex<Option<Child>>) -> bool {
    let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
    match g.as_mut() {
        Some(c) => match c.try_wait() {
            Ok(None) => true,
            _ => {
                *g = None;
                false
            }
        },
        None => false,
    }
}

fn http_up(url: &str) -> bool {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_millis(800))
        .build();
    match agent.get(url).call() {
        Ok(_) | Err(ureq::Error::Status(..)) => true,
        Err(_) => false,
    }
}

fn read_pid(cfg: &Config) -> Option<u32> {
    std::fs::read_to_string(&cfg.daemon_pid_file)
        .ok()
        .and_then(|s| s.trim().trim_start_matches('\u{feff}').parse().ok())
}

impl Services {
    /// Returns whether a service is currently running.
    pub fn status(&self, kind: Kind, cfg: &Config) -> bool {
        match kind {
            Kind::Daemon => {
                read_pid(cfg).is_some_and(proc_util::pid_alive) || http_up(&cfg.daemon_url)
            }
            Kind::Web => alive(&self.web) || http_up(&cfg.web_url),
            Kind::Desk => alive(&self.desk) || proc_util::name_running("aidp-desk"),
        }
    }

    /// Statuses of all services, in `Kind::ALL` order.
    pub fn all_status(&self, cfg: &Config) -> [bool; 3] {
        [
            self.status(Kind::Daemon, cfg),
            self.status(Kind::Web, cfg),
            self.status(Kind::Desk, cfg),
        ]
    }

    /// Starts a service unless it is already running.
    pub fn start(&self, kind: Kind, cfg: &Config, tx: &Tx) {
        if self.status(kind, cfg) {
            log(tx, format!("[{}] already running", kind.label()));
            return;
        }
        log(tx, format!("[{}] starting", kind.label()));
        match kind {
            Kind::Daemon => self.start_daemon(cfg, tx),
            Kind::Web => {
                let dir = Path::new(&cfg.repo_root).join("src").join("aidp-studio");
                let mut cmd = proc_util::shell(&cfg.web_cmd);
                cmd.current_dir(dir);
                self.spawn_tracked(&self.web, cmd, "web", tx);
            }
            Kind::Desk => {
                let exe = Path::new(&cfg.bin_dir).join(proc_util::exe_name("aidp-desk"));
                let mut cmd = proc_util::command(&exe.to_string_lossy());
                cmd.args(&cfg.desk_args);
                self.spawn_tracked(&self.desk, cmd, "desk", tx);
            }
        }
    }

    fn spawn_tracked(
        &self,
        slot: &Mutex<Option<Child>>,
        mut cmd: std::process::Command,
        tag: &'static str,
        tx: &Tx,
    ) {
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        match cmd.spawn() {
            Ok(mut child) => {
                if let Some(o) = child.stdout.take() {
                    pump(o, tag, tx.clone(), None);
                }
                if let Some(e) = child.stderr.take() {
                    pump(e, tag, tx.clone(), None);
                }
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);
            }
            Err(e) => log(tx, format!("[{tag}] cannot start: {e}")),
        }
    }

    #[cfg(windows)]
    fn start_daemon(&self, cfg: &Config, tx: &Tx) {
        let mut cmd = proc_util::command("powershell");
        cmd.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &cfg.daemon_script,
        ]);
        crate::jobs::run_streamed(&mut cmd, "daemon", tx);
    }

    #[cfg(not(windows))]
    fn start_daemon(&self, cfg: &Config, tx: &Tx) {
        let exe = Path::new(&cfg.bin_dir).join(proc_util::exe_name("aidp"));
        let mut cmd = proc_util::command(&exe.to_string_lossy());
        cmd.args(["gateway", "serve"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match cmd.spawn() {
            Ok(mut child) => {
                if let Some(parent) = Path::new(&cfg.daemon_pid_file).parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&cfg.daemon_pid_file, child.id().to_string());
                thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(e) => log(tx, format!("[daemon] cannot start: {e}")),
        }
    }

    /// Stops a service.
    pub fn stop(&self, kind: Kind, cfg: &Config, tx: &Tx) {
        log(tx, format!("[{}] stopping", kind.label()));
        match kind {
            Kind::Daemon => {
                if let Some(pid) = read_pid(cfg) {
                    proc_util::kill_tree(pid);
                }
                let _ = std::fs::remove_file(&cfg.daemon_pid_file);
            }
            Kind::Web => {
                self.kill_slot(&self.web);
            }
            Kind::Desk => {
                if !self.kill_slot(&self.desk) {
                    proc_util::kill_by_name("aidp-desk");
                }
            }
        }
        thread::sleep(Duration::from_millis(500));
    }

    fn kill_slot(&self, slot: &Mutex<Option<Child>>) -> bool {
        let taken = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
        match taken {
            Some(mut c) => {
                proc_util::kill_tree(c.id());
                let _ = c.kill();
                let _ = c.wait();
                true
            }
            None => false,
        }
    }

    /// Restarts a service.
    pub fn restart(&self, kind: Kind, cfg: &Config, tx: &Tx) {
        self.stop(kind, cfg, tx);
        self.start(kind, cfg, tx);
    }
}
