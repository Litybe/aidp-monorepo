//! Pure description of how each service is started, so it can be asserted on
//! in tests and turned into a `std::process::Command` in one place.

use crate::config::Config;
use std::path::{Path, PathBuf};
use std::process::Command;

/// How to start a process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    /// Variables added to the inherited environment.
    pub env: Vec<(String, String)>,
    /// Redirect stdout / stderr to these files (truncated) instead of pipes.
    pub stdout_file: Option<PathBuf>,
    pub stderr_file: Option<PathBuf>,
    /// The launcher reads stdout/stderr through pipes and shows them in its log.
    pub piped: bool,
    /// The process spawns children that must stop with it (web dev server).
    pub tree: bool,
}

/// Name of the daemon executable.
pub fn daemon_exe(cfg: &Config) -> PathBuf {
    Path::new(&cfg.bin_dir).join(crate::proc_util::exe_name("aidp"))
}

/// Daemon: `aidp gateway serve --ui-dir <dist> [--bind 0.0.0.0]` with the
/// environment of `start-daemon.ps1`. `token` is only used with LAN access.
pub fn daemon_spec(cfg: &Config, token: Option<&str>) -> Spec {
    let mut env: Vec<(String, String)> = vec![
        ("AIDP_GATEWAY_DIR".into(), cfg.gateway_dir.clone()),
        ("AIDP_SKILL_ROOT".into(), cfg.skill_root.clone()),
        ("AIDP_VAULT".into(), cfg.vault.clone()),
        ("AIDP_SOURCE_ROOT".into(), cfg.source_root.clone()),
        ("AIDP_ALLOWED_ROOTS".into(), cfg.allowed_roots.clone()),
    ];
    let mut args: Vec<String> = ["gateway", "serve", "--ui-dir"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    args.push(cfg.ui_dir.clone());
    if cfg.lan_access {
        if let Some(t) = token {
            env.push(("AIDP_UI_TOKEN".into(), t.to_string()));
        }
        args.push("--bind".into());
        args.push("0.0.0.0".into());
    }
    let dir = Path::new(&cfg.gateway_dir);
    Spec {
        program: daemon_exe(cfg).to_string_lossy().into_owned(),
        args,
        cwd: None,
        env,
        stdout_file: Some(dir.join("daemon.out.log")),
        stderr_file: Some(dir.join("daemon.err.log")),
        piped: false,
        tree: false,
    }
}

/// On Windows `npm` & co are `.cmd` shims that `CreateProcess` cannot find
/// without the extension; resolve them explicitly instead of using `cmd /C`.
pub fn windows_program(prog: &str) -> String {
    const SHIMS: [&str; 4] = ["npm", "npx", "pnpm", "yarn"];
    if SHIMS.iter().any(|s| s.eq_ignore_ascii_case(prog)) {
        format!("{prog}.cmd")
    } else {
        prog.to_string()
    }
}

/// Web front: `web_cmd` split on whitespace, run in `src/aidp-studio`.
pub fn web_spec(cfg: &Config) -> Option<Spec> {
    let mut parts = cfg.web_cmd.split_whitespace();
    let prog = parts.next()?;
    let program = if cfg!(windows) {
        windows_program(prog)
    } else {
        prog.to_string()
    };
    Some(Spec {
        program,
        args: parts.map(String::from).collect(),
        cwd: Some(Path::new(&cfg.repo_root).join("src").join("aidp-studio")),
        env: Vec::new(),
        stdout_file: None,
        stderr_file: None,
        piped: true,
        tree: true,
    })
}

/// Desk: `<bin_dir>/aidp-desk.exe <desk_args>`.
pub fn desk_spec(cfg: &Config) -> Spec {
    Spec {
        program: Path::new(&cfg.bin_dir)
            .join(crate::proc_util::exe_name("aidp-desk"))
            .to_string_lossy()
            .into_owned(),
        args: cfg.desk_args.clone(),
        cwd: None,
        env: Vec::new(),
        stdout_file: None,
        stderr_file: None,
        piped: true,
        tree: false,
    }
}

/// Hex encoding (lowercase), as `ToString('x2')` in the script.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Reads the UI token, creating a 32-byte hex token file when missing.
pub fn ensure_token(path: &Path) -> std::io::Result<String> {
    if let Ok(t) = std::fs::read_to_string(path) {
        let t = t.trim();
        if !t.is_empty() {
            return Ok(t.to_string());
        }
    }
    let mut b = [0u8; 32];
    crate::process_handle::random_bytes(&mut b)?;
    let t = hex(&b);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, &t)?;
    Ok(t)
}

impl Spec {
    /// Builds the command (no shell). Creates log files for redirections.
    pub fn command(&self) -> std::io::Result<Command> {
        use std::process::Stdio;
        let mut c = crate::proc_util::command(&self.program);
        c.args(&self.args).stdin(Stdio::null());
        if let Some(d) = &self.cwd {
            c.current_dir(d);
        }
        for (k, v) in &self.env {
            c.env(k, v);
        }
        if self.piped {
            c.stdout(Stdio::piped()).stderr(Stdio::piped());
        } else {
            for (f, is_out) in [(&self.stdout_file, true), (&self.stderr_file, false)] {
                let s = match f {
                    Some(p) => {
                        if let Some(dir) = p.parent() {
                            std::fs::create_dir_all(dir)?;
                        }
                        Stdio::from(std::fs::File::create(p)?)
                    }
                    None => Stdio::null(),
                };
                if is_out {
                    c.stdout(s);
                } else {
                    c.stderr(s);
                }
            }
        }
        #[cfg(unix)]
        if self.tree {
            use std::os::unix::process::CommandExt;
            c.process_group(0);
        }
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of<'a>(s: &'a Spec, k: &str) -> Option<&'a str> {
        s.env.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }

    #[test]
    fn daemon_lan_on() {
        let cfg = Config::default();
        let s = daemon_spec(&cfg, Some("tok"));
        assert_eq!(
            s.args,
            [
                "gateway",
                "serve",
                "--ui-dir",
                "D:\\AIDP\\src\\aidp-studio\\dist",
                "--bind",
                "0.0.0.0"
            ]
        );
        assert_eq!(env_of(&s, "AIDP_UI_TOKEN"), Some("tok"));
        assert_eq!(env_of(&s, "AIDP_GATEWAY_DIR"), Some("D:\\AIDP\\gateway"));
        assert_eq!(env_of(&s, "AIDP_SKILL_ROOT"), Some("D:\\AIDP\\skill"));
        assert_eq!(env_of(&s, "AIDP_VAULT"), Some("D:\\AIDP\\Vault"));
        assert_eq!(env_of(&s, "AIDP_SOURCE_ROOT"), Some("D:\\AIDP\\src\\aidp"));
        assert_eq!(
            env_of(&s, "AIDP_ALLOWED_ROOTS"),
            Some(cfg.allowed_roots.as_str())
        );
        assert!(!s.piped && !s.tree);
        assert_eq!(
            s.stdout_file,
            Some(Path::new("D:\\AIDP\\gateway").join("daemon.out.log"))
        );
        assert_eq!(
            s.stderr_file,
            Some(Path::new("D:\\AIDP\\gateway").join("daemon.err.log"))
        );
        assert!(s.program.ends_with(&crate::proc_util::exe_name("aidp")));
    }

    #[test]
    fn daemon_local_only() {
        let cfg = Config {
            lan_access: false,
            ..Config::default()
        };
        let s = daemon_spec(&cfg, Some("tok"));
        assert_eq!(s.args, ["gateway", "serve", "--ui-dir", &cfg.ui_dir]);
        assert_eq!(env_of(&s, "AIDP_UI_TOKEN"), None);
    }

    #[test]
    fn web_spec_splits_command() {
        let s = web_spec(&Config::default()).unwrap();
        assert_eq!(s.args, ["run", "dev"]);
        assert!(s.piped && s.tree);
        assert!(s.cwd.unwrap().ends_with("aidp-studio"));
        assert!(web_spec(&Config {
            web_cmd: "  ".into(),
            ..Config::default()
        })
        .is_none());
    }

    #[test]
    fn npm_resolves_to_cmd_on_windows() {
        assert_eq!(windows_program("npm"), "npm.cmd");
        assert_eq!(windows_program("NPM"), "NPM.cmd");
        assert_eq!(windows_program("node"), "node");
        assert_eq!(windows_program("npm.cmd"), "npm.cmd");
    }

    #[test]
    fn desk_spec_uses_bin_dir_and_args() {
        let s = desk_spec(&Config::default());
        assert_eq!(s.args, ["--url", "http://127.0.0.1:3001"]);
        assert!(s.piped && !s.tree);
        assert!(s.program.contains("aidp-desk"));
    }

    #[test]
    fn hex_and_token_file() {
        assert_eq!(hex(&[0, 15, 255]), "000fff");
        let d = std::env::temp_dir().join(format!("aidp-launcher-tok-{}", std::process::id()));
        let p = d.join("ui-token.txt");
        let _ = std::fs::remove_dir_all(&d);
        let t = ensure_token(&p).unwrap();
        assert_eq!(t.len(), 64);
        assert!(t.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(ensure_token(&p).unwrap(), t);
        std::fs::write(&p, "abc\n").unwrap();
        assert_eq!(ensure_token(&p).unwrap(), "abc");
    }
}
