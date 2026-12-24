use crate::config::Config;
use crate::jobs::{log, run_streamed, step, Tx};
use crate::proc_util;
use crate::services::{Kind, Services};
use std::path::Path;
use std::thread;
use std::time::{Duration, SystemTime};

/// What must be rebuilt.
#[derive(Clone, Copy, Default)]
pub struct Targets {
    pub daemon: bool,
    pub desk: bool,
    pub web: bool,
    pub npm_ci: bool,
}

impl Targets {
    /// Everything.
    pub fn all() -> Self {
        Self {
            daemon: true,
            desk: true,
            web: true,
            npm_ci: false,
        }
    }

    /// Derives targets from changed repository paths.
    pub fn from_paths(paths: &[String]) -> Self {
        let mut t = Targets::default();
        for p in paths {
            let p = p.replace('\\', "/");
            if p.starts_with("src/aidp/") {
                t.daemon = true;
            } else if p.starts_with("src/aidp-desk-web/") {
                t.desk = true;
            } else if p.starts_with("src/aidp-studio/") {
                t.web = true;
                t.desk = true; // the desk embeds the Studio build
                if p.ends_with("package.json") || p.ends_with("package-lock.json") {
                    t.npm_ci = true;
                }
            }
        }
        t
    }

    /// True when nothing needs rebuilding.
    pub fn is_empty(&self) -> bool {
        !(self.daemon || self.desk || self.web)
    }
}

fn cargo_build(dir: &Path, args: &[&str], tag: &'static str, tx: &Tx) -> bool {
    let mut c = proc_util::command("cargo");
    c.args(args).current_dir(dir);
    run_streamed(&mut c, tag, tx)
}

fn install(src: &Path, dst_dir: &str, name: &str, tx: &Tx) -> bool {
    let dst = Path::new(dst_dir).join(name);
    if let Err(e) = std::fs::create_dir_all(dst_dir) {
        log(tx, format!("[build] mkdir failed: {e}"));
        return false;
    }
    match std::fs::copy(src, &dst) {
        Ok(_) => {
            log(tx, format!("[build] installed {}", dst.display()));
            true
        }
        Err(e) => {
            log(tx, format!("[build] copy to {} failed: {e}", dst.display()));
            false
        }
    }
}

/// `npm ci` runs once for web and desk: forced by a manifest change, or when the last install is
/// missing or older than the lock file, as after a `git pull` made outside the launcher.
fn needs_npm_ci(t: Targets, installed: Option<SystemTime>, lock: Option<SystemTime>) -> bool {
    t.npm_ci || installed.is_none() || installed < lock
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Stops affected services, rebuilds the targets, then restarts what was running.
pub fn rebuild(t: Targets, cfg: &Config, svc: &Services, tx: &Tx) {
    let before = svc.all_status();
    let affected = [
        (Kind::Daemon, t.daemon),
        (Kind::Web, t.web),
        (Kind::Desk, t.desk),
    ];
    let mut stopped_any = false;
    for (k, on) in affected {
        if on && before[k.idx()] {
            step(tx, format!("Stopping {}", k.label()));
            svc.stop(k, cfg, tx);
            stopped_any = true;
        }
    }
    if stopped_any {
        // One-shot pause so the OS releases the files of the stopped binaries before the build.
        thread::sleep(Duration::from_millis(800));
    }
    let root = Path::new(&cfg.repo_root);
    let mut ok = true;
    if t.daemon && ok {
        step(tx, "Building daemon (cargo build --release -p aidp-cli)");
        let dir = root.join("src").join("aidp");
        ok = cargo_build(&dir, &["build", "--release", "-p", "aidp-cli"], "build", tx)
            && install(
                &dir.join("target")
                    .join("release")
                    .join(proc_util::exe_name("aidp")),
                &cfg.bin_dir,
                &proc_util::exe_name("aidp"),
                tx,
            );
    }
    let studio = root.join("src").join("aidp-studio");
    let installed = modified(&studio.join("node_modules").join(".package-lock.json"));
    let lock = modified(&studio.join("package-lock.json"));
    if (t.desk || t.web) && ok && needs_npm_ci(t, installed, lock) {
        step(tx, "npm ci");
        ok = run_streamed(
            proc_util::command(&proc_util::tool("npm"))
                .arg("ci")
                .current_dir(&studio),
            "build",
            tx,
        );
    }
    if t.desk && ok {
        if ok {
            step(
                tx,
                "Building Studio (npm run build -- --mode desk --outDir dist-desk)",
            );
            ok = run_streamed(
                proc_util::command(&proc_util::tool("npm"))
                    .args([
                        "run",
                        "build",
                        "--",
                        "--mode",
                        "desk",
                        "--outDir",
                        "dist-desk",
                    ])
                    .current_dir(&studio),
                "build",
                tx,
            );
        }
        if ok {
            step(
                tx,
                "Building desk (cargo build --release --features custom-protocol)",
            );
            let dir = root.join("src").join("aidp-desk-web").join("src-tauri");
            ok = cargo_build(
                &dir,
                &["build", "--release", "--features", "custom-protocol"],
                "build",
                tx,
            ) && install(
                &dir.join("target")
                    .join("release")
                    .join(proc_util::exe_name("aidp-desk")),
                &cfg.bin_dir,
                &proc_util::exe_name("aidp-desk"),
                tx,
            );
        }
    }
    if t.web && ok {
        step(tx, "npm run build");
        ok = run_streamed(
            proc_util::command(&proc_util::tool("npm"))
                .args(["run", "build"])
                .current_dir(&studio),
            "build",
            tx,
        );
    }
    if ok {
        log(tx, "[build] success");
    } else {
        log(tx, "[build] FAILED");
    }
    for k in Kind::ALL {
        let was_stopped_by_us = affected.iter().any(|(a, on)| *a == k && *on) && before[k.idx()];
        if was_stopped_by_us {
            step(tx, format!("Restarting {}", k.label()));
            svc.start(k, cfg, tx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{needs_npm_ci, Targets};
    use std::time::{Duration, SystemTime};

    #[test]
    fn npm_ci_when_forced_missing_or_older_than_the_lock() {
        let old = Some(SystemTime::UNIX_EPOCH);
        let new = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1));
        let t = Targets::from_paths(&["src/aidp-studio/src/a.ts".into()]);
        assert!(!needs_npm_ci(t, new, old));
        assert!(needs_npm_ci(t, None, old));
        assert!(needs_npm_ci(t, old, new));
        let t = Targets::from_paths(&["src/aidp-studio/package-lock.json".into()]);
        assert!(needs_npm_ci(t, new, old));
    }

    #[test]
    fn studio_change_rebuilds_desk_too() {
        let t = Targets::from_paths(&["src\\aidp-studio\\src\\a.ts".into()]);
        assert!(t.web && t.desk && !t.daemon);
        let t = Targets::from_paths(&["src/aidp-desk-web/src-tauri/src/main.rs".into()]);
        assert!(t.desk && !t.web);
    }
}
