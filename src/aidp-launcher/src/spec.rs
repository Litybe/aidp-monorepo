//! Pure description of how each service is started, so it can be asserted on
//! in tests and turned into a `std::process::Command` in one place.

use crate::config::Config;
use crate::rotate_error::RotateError;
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
    /// Redirect stdout / stderr to these files instead of pipes. `rotate_logs` moves the
    /// previous content aside first; `command` then opens them fresh.
    pub stdout_file: Option<PathBuf>,
    pub stderr_file: Option<PathBuf>,
    /// Name of the job object that holds the process tree (daemon, web dev server): the
    /// process spawns children that must be stopped with it on a forced stop. `None` for desk.
    pub job: Option<&'static str>,
}

/// Names the daemon reads; the launcher does not depend on `aidp-util`, which declares them too.
const GATEWAY_DIR_ENV: &str = "AIDP_GATEWAY_DIR";
const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
const VAULT_ENV: &str = "AIDP_VAULT";
const SOURCE_ROOT_ENV: &str = "AIDP_SOURCE_ROOT";
const UI_TOKEN_ENV: &str = "AIDP_UI_TOKEN";
const ALLOWED_ORIGINS_ENV: &str = "AIDP_ALLOWED_ORIGINS";

/// Job object of the daemon tree (agent sessions, their node / MCP servers, git...).
pub const DAEMON_JOB: &str = "aidp-launcher-daemon";
/// Job object of the web dev server tree.
pub const WEB_JOB: &str = "aidp-launcher-web";
/// At most this many fallback log files (`x.out.<UTC stamp>.log`) are kept per stream.
pub const MAX_FALLBACK_LOGS: usize = 5;

/// Stdout and stderr log files of the daemon, in `gateway_dir`.
pub fn daemon_logs(cfg: &Config) -> [PathBuf; 2] {
    let dir = Path::new(&cfg.gateway_dir);
    [dir.join("daemon.out.log"), dir.join("daemon.err.log")]
}

/// Name of the daemon executable.
pub fn daemon_exe(cfg: &Config) -> PathBuf {
    Path::new(&cfg.bin_dir).join(crate::proc_util::exe_name("aidp"))
}

/// Daemon: `aidp gateway serve --ui-dir <dist> [--bind 0.0.0.0]` with the
/// environment of `start-daemon.ps1`. `token` is only used with LAN access.
pub fn daemon_spec(cfg: &Config, token: Option<&str>) -> Spec {
    daemon_spec_with(cfg, token, std::env::var_os(ALLOWED_ORIGINS_ENV).is_some())
}

/// Folder the daemon serves: `ui_dir`, or its `.old` backup when only that one exists (a swap
/// that failed and could not restore): the daemon must never stay down for lack of a UI.
pub fn effective_ui_dir(cfg: &Config) -> String {
    let old = crate::swap::with_suffix(Path::new(&cfg.ui_dir), crate::swap::OLD_SUFFIX);
    if !Path::new(&cfg.ui_dir).exists() && old.exists() {
        old.display().to_string()
    } else {
        cfg.ui_dir.clone()
    }
}

fn daemon_spec_with(cfg: &Config, token: Option<&str>, origins_inherited: bool) -> Spec {
    let mut env: Vec<(String, String)> = vec![
        (GATEWAY_DIR_ENV.into(), cfg.gateway_dir.clone()),
        (SKILL_ROOT_ENV.into(), cfg.skill_root.clone()),
        (VAULT_ENV.into(), cfg.vault.clone()),
        (SOURCE_ROOT_ENV.into(), cfg.source_root.clone()),
    ];
    let mut args: Vec<String> = ["gateway", "serve", "--ui-dir"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    args.push(effective_ui_dir(cfg));
    if cfg.lan_access {
        if let Some(t) = token {
            env.push((UI_TOKEN_ENV.into(), t.to_string()));
        }
        args.push("--bind".into());
        args.push("0.0.0.0".into());
        // Origin of the Android app's webview (src/aidp-android); an inherited value wins.
        if !origins_inherited {
            env.push((ALLOWED_ORIGINS_ENV.into(), "http://tauri.localhost".into()));
        }
    }
    let [out_log, err_log] = daemon_logs(cfg);
    Spec {
        program: daemon_exe(cfg).to_string_lossy().into_owned(),
        args,
        cwd: None,
        env,
        stdout_file: Some(out_log),
        stderr_file: Some(err_log),
        job: Some(DAEMON_JOB),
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

/// Log file of web / desk output: `<data dir>/<name>.{out,err}.log`, rotated to `.prev.log` at
/// each start (so each is bounded by one run of the service, plus one previous run; only the
/// daemon's own files live in `gateway_dir`). A file, not a pipe: the services outlive the launcher and must never get
/// a broken pipe when it exits.
pub fn data_log(name: &str, err: bool) -> PathBuf {
    crate::config::data_dir().join(format!("{name}.{}.log", if err { "err" } else { "out" }))
}

/// Where the previous run's log goes: `web.out.log` becomes `web.out.prev.log` (one
/// generation, the older one is replaced).
pub fn prev_log_path(p: &Path) -> PathBuf {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
    let name = name.unwrap_or_default();
    let prev = match name.strip_suffix(".log") {
        Some(stem) => format!("{stem}.prev.log"),
        None => format!("{name}.prev"),
    };
    p.with_file_name(prev)
}

/// Share mode of the log files the launcher opens FOR THE CHILD (its stdout / stderr, inherited
/// by the process AND, on Windows, by every descendant that inherits handles). `FILE_SHARE_READ`
/// only (1): everybody may read (tailing, an editor opened read-only) but nobody may write,
/// delete or rename the file while a process holds it. Choice: it is the mode that cannot
/// corrupt anything. With `FILE_SHARE_DELETE` the rename would succeed under a live writer, an
/// orphan would keep appending to what is now `x.prev.log` (previous run mixed with a
/// straggler, and the next replacement of `.prev.log` would fail anyway); with
/// `FILE_SHARE_WRITE` a second writer could interleave. With READ only, an orphan still
/// holding the log makes the rename fail, which is no longer fatal: `rotate_logs` then gives
/// the new run a fresh, uniquely named file (`choose_log`), so a start can never be refused
/// because of logs and the old file is left untouched. (`std`'s default is READ | WRITE |
/// DELETE.) The launcher's own tail opens the files with
/// `std::fs::File::open`, i.e. read access and the default share mode R|W|D: it asks nothing
/// that conflicts with the child's handle and does not restrict the child, so tailing can
/// never block the child.
#[cfg(windows)]
pub const CHILD_LOG_SHARE: u32 = 1;

/// Moves the log of the previous run to `<name>.prev.log` (rename, no copy; an older
/// `.prev.log` is replaced); an empty log is removed instead, so it never replaces a real one.
/// A missing log is fine. Errors are explicit: a held log cannot be renamed nor removed.
pub fn rotate_log(p: &Path) -> Result<(), RotateError> {
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|source| RotateError::CreateDir {
            dir: dir.to_path_buf(),
            source,
        })?;
    }
    if !p.exists() {
        return Ok(());
    }
    if p.metadata().is_ok_and(|meta| meta.len() == 0) {
        return std::fs::remove_file(p).map_err(|source| RotateError::RemoveEmpty {
            log: p.to_path_buf(),
            source,
        });
    }
    let prev = prev_log_path(p);
    std::fs::rename(p, &prev).map_err(|source| RotateError::Move {
        log: p.to_path_buf(),
        previous: prev.clone(),
        source,
    })
}

/// UTC `YYYYMMDDTHHMMSSZ` of a unix time (civil-from-days, no dependency).
pub fn utc_stamp(secs: u64) -> String {
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Fallback name of a log: `web.out.log` -> `web.out.<stamp>.log`, with `-2`, `-3`... appended
/// to the stamp while `exists` says the name is taken.
pub fn fallback_log_path(p: &Path, stamp: &str, exists: &dyn Fn(&Path) -> bool) -> PathBuf {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
    let name = name.unwrap_or_default();
    let stem = name.strip_suffix(".log").unwrap_or(&name);
    let mut n = 1;
    loop {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!("-{n}")
        };
        let cand = p.with_file_name(format!("{stem}.{stamp}{suffix}.log"));
        if !exists(&cand) {
            return cand;
        }
        n += 1;
    }
}

/// `Some((stamp, n))` when `middle` is `YYYYMMDDTHHMMSSZ` optionally followed by `-n`.
fn parse_stamp(middle: &str) -> Option<(String, u32)> {
    let (stamp, n) = match middle.split_once('-') {
        Some((s, n)) => (s, n.parse::<u32>().ok()?),
        None => (middle, 1),
    };
    let b = stamp.as_bytes();
    let ok = b.len() == 16
        && b[8] == b'T'
        && b[15] == b'Z'
        && b[..8].iter().chain(&b[9..15]).all(u8::is_ascii_digit);
    ok.then(|| (stamp.to_string(), n))
}

/// Among `names` (file names of a directory), the fallback logs of `base` (`x.out.log`) to
/// delete so that only the `keep` newest remain. Pure.
pub fn fallbacks_to_delete(names: &[String], base: &str, keep: usize) -> Vec<String> {
    let stem = base.strip_suffix(".log").unwrap_or(base);
    let mut found: Vec<((String, u32), &String)> = names
        .iter()
        .filter_map(|n| {
            let mid = n
                .strip_prefix(stem)?
                .strip_prefix('.')?
                .strip_suffix(".log")?;
            Some((parse_stamp(mid)?, n))
        })
        .collect();
    found.sort();
    let excess = found.len().saturating_sub(keep);
    found
        .into_iter()
        .take(excess)
        .map(|(_, n)| n.clone())
        .collect()
}

/// Deletes the oldest fallback logs of `p` beyond `keep`. Best effort, never fatal (a file an
/// orphan still holds cannot be deleted and is simply skipped). One bounded directory listing
/// (at most `LISTING_CAP` entries), done at service start only, which is an operation.
pub fn prune_fallbacks(p: &Path, keep: usize) {
    const LISTING_CAP: usize = 20_000;
    let (Some(dir), Some(base)) = (p.parent(), p.file_name()) else {
        return;
    };
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let names: Vec<String> = rd
        .take(LISTING_CAP)
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    for n in fallbacks_to_delete(&names, &base.to_string_lossy(), keep) {
        let _ = std::fs::remove_file(dir.join(n));
    }
}

/// Decides the file a run logs to. Normal case: rotate the previous log to `.prev.log` and use
/// `p` again. If the rotation fails (typically an orphaned descendant of the previous run still
/// holds the log), never refuse the start: use a fresh uniquely named file and say why.
/// Returns the file to use and the explanation when it is a fallback.
pub fn choose_log(
    p: &Path,
    stamp: &str,
    exists: &dyn Fn(&Path) -> bool,
) -> (PathBuf, Option<String>) {
    match rotate_log(p) {
        Ok(()) => (p.to_path_buf(), None),
        Err(why) => {
            let alt = fallback_log_path(p, stamp, exists);
            let note = format!(
                "log {} cannot be rotated ({why}); this run logs to {} instead",
                p.display(),
                alt.display()
            );
            (alt, Some(note))
        }
    }
}

/// Creates a fresh, empty log file for the child, with `CHILD_LOG_SHARE` on Windows. Never
/// truncates an existing file: after `rotate_logs` it does not exist (a second attempt of the
/// same start, after a failed suspended launch, reuses the file the first one created).
fn open_log(p: &Path) -> std::io::Result<std::fs::File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.share_mode(CHILD_LOG_SHARE);
    }
    o.open(p)
}

/// Splits a command line into arguments: whitespace separated, double quotes group
/// (`"C:\Program Files\nodejs\npm.cmd" run dev`), no escapes (backslashes are literal, as in
/// Windows paths). An unterminated quote runs to the end.
pub fn split_args(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut quoted, mut started) = (false, false);
    for ch in line.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            c => {
                cur.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(cur);
    }
    out
}

/// Inverse of `split_args` for display in the settings (quotes arguments with whitespace).
pub fn join_args(args: &[String]) -> String {
    args.iter()
        .map(|a| {
            if a.is_empty() || a.contains(char::is_whitespace) {
                format!("\"{a}\"")
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Web front: `web_cmd` (see `split_args`), run in `src/aidp-studio`, output to
/// `web.out.log` / `web.err.log` in the launcher data dir.
pub fn web_spec(cfg: &Config) -> Option<Spec> {
    let mut parts = split_args(&cfg.web_cmd).into_iter();
    let prog = parts.next()?;
    let prog = prog.as_str();
    let program = if cfg!(windows) {
        windows_program(prog)
    } else {
        prog.to_string()
    };
    Some(Spec {
        program,
        args: parts.collect(),
        cwd: Some(cfg.studio_dir()),
        env: Vec::new(),
        stdout_file: Some(data_log("web", false)),
        stderr_file: Some(data_log("web", true)),
        job: Some(WEB_JOB),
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
        stdout_file: Some(data_log("desk", false)),
        stderr_file: Some(data_log("desk", true)),
        // No job on purpose: desk spawns the user's PTY shells, toast helpers and the URL
        // opener (the browser would land in the job and be killed with it).
        job: None,
    }
}

/// Hex encoding (lowercase), as `ToString('x2')` in the script.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Decodes the content of a token file: UTF-8 (BOM tolerated) or UTF-16LE/BE with BOM (what
/// Windows PowerShell writes), whitespace and newlines trimmed. `None` when undecodable.
pub fn decode_token(bytes: &[u8]) -> Option<String> {
    let text = if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        utf16(rest, u16::from_le_bytes)?
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        utf16(rest, u16::from_be_bytes)?
    } else {
        let b = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        String::from_utf8(b.to_vec()).ok()?
    };
    Some(
        text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
            .to_string(),
    )
}

fn utf16(b: &[u8], f: fn([u8; 2]) -> u16) -> Option<String> {
    if b.len() & 1 == 1 {
        return None;
    }
    let units: Vec<u16> = b.chunks_exact(2).map(|c| f([c[0], c[1]])).collect();
    String::from_utf16(&units).ok()
}

/// Reads an existing token file (`None` when missing or blank). A non-empty file that cannot
/// be decoded is an error: it must never be overwritten (that would rotate the token).
pub fn read_token(path: &Path) -> std::io::Result<Option<String>> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    match decode_token(&bytes) {
        Some(t) if !t.is_empty() => Ok(Some(t)),
        Some(_) => Ok(None),
        None => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "token file is not valid UTF-8/UTF-16 text",
        )),
    }
}

/// Reads the UI token, creating a 32-byte hex token file when missing.
pub fn ensure_token(path: &Path) -> std::io::Result<String> {
    if let Some(t) = read_token(path)? {
        return Ok(t);
    }
    let mut b = [0u8; 32];
    crate::process_handle::random_bytes(&mut b)?;
    let t = hex(&b);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    write_private(path, &t)?;
    Ok(t)
}

/// Mode of the token file on unix: owner read/write only.
#[cfg(unix)]
const TOKEN_FILE_MODE: u32 = 0o600;

/// Writes `text` to `path` atomically on every platform: a sibling temp file with a unique name is
/// written, then renamed over the target, so a failed write leaves the previous content intact.
/// On unix the temp file is created with mode 0600. On Windows no ACL is changed: the file
/// inherits the ACL of its directory (the per-user profile or install directory).
pub(crate) fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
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
        opts.mode(TOKEN_FILE_MODE);
    }
    let result = opts.open(&tmp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

impl Spec {
    /// Rotates the log files of the previous run (once per start, BEFORE the first spawn
    /// attempt: `command` may be called twice by the suspended-start fallback). Never fails:
    /// a log that cannot be rotated is replaced in this spec by a fresh uniquely named file
    /// (see `choose_log`) and the oldest fallback files beyond `MAX_FALLBACK_LOGS` are
    /// deleted. Returns one explanation line per fallback.
    pub fn rotate_logs(&mut self) -> Vec<String> {
        let stamp = utc_stamp(now_secs());
        let mut notes = Vec::new();
        for f in [&mut self.stdout_file, &mut self.stderr_file]
            .into_iter()
            .flatten()
        {
            let base = f.clone();
            let (used, note) = choose_log(&base, &stamp, &|c| c.exists());
            // A new fallback counts as one of the kept files.
            prune_fallbacks(&base, MAX_FALLBACK_LOGS - usize::from(note.is_some()));
            *f = used;
            notes.extend(note);
        }
        notes
    }

    /// Files the process will write to (stdout then stderr): what the log tail must follow.
    pub fn log_paths(&self) -> Vec<PathBuf> {
        [&self.stdout_file, &self.stderr_file]
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    }

    /// Builds the command (no shell). Creates the (fresh) log files for redirections.
    /// With `suspended` (Windows only) the process is created suspended and must be resumed.
    ///
    /// Handle inheritance (Windows): `std` calls `CreateProcessW` with `bInheritHandles=TRUE`
    /// but only handles flagged inheritable are passed. `std` opens its files and pipes
    /// non-inheritable and duplicates exactly the three stdio handles (null stdin, the two
    /// log files) as inheritable for the child; the job object, process handles and sockets
    /// of the launcher are created non-inheritable. Handles created by third-party code
    /// (windowing, GL) are not under our control; none of them is known to be inheritable.
    pub fn command(&self, suspended: bool) -> std::io::Result<Command> {
        use std::process::Stdio;
        let mut c = crate::proc_util::command(&self.program);
        c.args(&self.args).stdin(Stdio::null());
        if let Some(d) = &self.cwd {
            c.current_dir(d);
        }
        for (k, v) in &self.env {
            c.env(k, v);
        }
        for (f, is_out) in [(&self.stdout_file, true), (&self.stderr_file, false)] {
            let s = match f {
                Some(p) => {
                    if let Some(dir) = p.parent() {
                        std::fs::create_dir_all(dir)?;
                    }
                    Stdio::from(open_log(p)?)
                }
                None => Stdio::null(),
            };
            if is_out {
                c.stdout(s);
            } else {
                c.stderr(s);
            }
        }
        if suspended {
            crate::proc_util::suspended(&mut c);
        }
        #[cfg(unix)]
        if self.job.is_some() {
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
        let s = daemon_spec_with(&cfg, Some("tok"), false);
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
        assert_eq!(
            env_of(&s, "AIDP_ALLOWED_ORIGINS"),
            Some("http://tauri.localhost")
        );
        assert_eq!(env_of(&s, "AIDP_GATEWAY_DIR"), Some("D:\\AIDP\\gateway"));
        assert_eq!(env_of(&s, "AIDP_SKILL_ROOT"), Some("D:\\AIDP\\skill"));
        assert_eq!(env_of(&s, "AIDP_VAULT"), Some("D:\\AIDP\\Vault"));
        assert_eq!(env_of(&s, "AIDP_SOURCE_ROOT"), Some("D:\\AIDP\\src\\aidp"));
        assert_eq!(s.job, Some(DAEMON_JOB));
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
        let s = daemon_spec_with(&cfg, Some("tok"), false);
        assert_eq!(s.args, ["gateway", "serve", "--ui-dir", &cfg.ui_dir]);
        assert_eq!(env_of(&s, "AIDP_UI_TOKEN"), None);
        assert_eq!(env_of(&s, "AIDP_ALLOWED_ORIGINS"), None);
    }

    #[test]
    fn web_spec_splits_command() {
        let s = web_spec(&Config::default()).unwrap();
        assert_eq!(s.args, ["run", "dev"]);
        assert_eq!(s.job, Some(WEB_JOB));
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
    fn web_and_desk_log_to_files_not_pipes() {
        for s in [
            web_spec(&Config::default()).unwrap(),
            desk_spec(&Config::default()),
        ] {
            let (o, e) = (s.stdout_file.unwrap(), s.stderr_file.unwrap());
            assert!(o.to_string_lossy().ends_with(".out.log"));
            assert!(e.to_string_lossy().ends_with(".err.log"));
            assert_eq!(o.parent(), Some(crate::config::data_dir().as_path()));
        }
    }

    #[test]
    fn split_and_join_args_handle_quotes() {
        assert_eq!(split_args("npm run dev"), ["npm", "run", "dev"]);
        assert_eq!(
            split_args(r#""C:\Program Files\nodejs\npm.cmd" run "my dir" x"#),
            [r"C:\Program Files\nodejs\npm.cmd", "run", "my dir", "x"]
        );
        assert_eq!(split_args(r#"a "" b"#), ["a", "", "b"]);
        assert_eq!(split_args("  "), Vec::<String>::new());
        assert_eq!(
            split_args(r#"open "unterminated x"#),
            ["open", "unterminated x"]
        );
        let args = vec!["--url".to_string(), "a b".to_string()];
        assert_eq!(split_args(&join_args(&args)), args);
        let w = web_spec(&Config {
            web_cmd: r#""C:\Program Files\nodejs\npm" run dev"#.into(),
            ..Config::default()
        })
        .unwrap();
        assert_eq!(w.args, ["run", "dev"]);
    }

    #[test]
    fn token_decoding_handles_bom_and_utf16() {
        assert_eq!(decode_token(b"\xEF\xBB\xBFabc\r\n").as_deref(), Some("abc"));
        assert_eq!(decode_token(b"  abc \n").as_deref(), Some("abc"));
        assert_eq!(
            decode_token(&[0xFF, 0xFE, b'a', 0, b'b', 0, b'\r', 0, b'\n', 0]).as_deref(),
            Some("ab")
        );
        assert_eq!(
            decode_token(&[0xFE, 0xFF, 0, b'a', 0, b'b']).as_deref(),
            Some("ab")
        );
        assert_eq!(decode_token(&[0xC3, 0x28]), None);
    }

    #[test]
    fn undecodable_token_file_is_never_overwritten() {
        let d = std::env::temp_dir().join(format!("aidp-launcher-tok2-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("bad.txt");
        std::fs::write(&p, [0xC3, 0x28, 0x41]).unwrap();
        assert!(ensure_token(&p).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), [0xC3, 0x28, 0x41]);
        std::fs::write(&p, "  \n").unwrap(); // blank: regenerated
        assert_eq!(ensure_token(&p).unwrap().len(), 64);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn desk_spec_uses_bin_dir_and_args() {
        let s = desk_spec(&Config::default());
        assert_eq!(s.args, ["--url", "http://127.0.0.1:3001"]);
        assert_eq!(s.job, None);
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

    #[cfg(unix)]
    #[test]
    fn token_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("aidp-launcher-mode-{}", std::process::id()));
        let p = d.join("ui-token.txt");
        let _ = std::fs::remove_dir_all(&d);
        ensure_token(&p).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&p), 0o600);
        std::fs::write(&p, "").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        ensure_token(&p).unwrap();
        assert_eq!(mode(&p), 0o600);
    }

    #[test]
    fn failed_write_creates_nothing() {
        let d = std::env::temp_dir().join(format!("aidp-launcher-wp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("missing").join("f.json");
        assert!(write_private(&p, "x").is_err());
        assert!(!d.exists());
    }

    #[test]
    fn write_replaces_content_without_leftovers() {
        let d = std::env::temp_dir().join(format!("aidp-launcher-wp-ok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("f.json");
        write_private(&p, "old").unwrap();
        write_private(&p, "new").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "new");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn tmpdir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("aidp-launcher-spec-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn prev_log_names() {
        assert_eq!(
            prev_log_path(Path::new("/d/web.out.log")),
            Path::new("/d/web.out.prev.log")
        );
        assert_eq!(
            prev_log_path(Path::new("/d/daemon.err.log")),
            Path::new("/d/daemon.err.prev.log")
        );
        assert_eq!(prev_log_path(Path::new("/d/x")), Path::new("/d/x.prev"));
    }

    #[test]
    fn rotation_keeps_one_generation_and_starts_fresh() {
        let d = tmpdir("rot");
        let mut sp = Spec {
            program: "x".into(),
            args: vec![],
            cwd: None,
            env: vec![],
            stdout_file: Some(d.join("a.out.log")),
            stderr_file: Some(d.join("a.err.log")),
            job: None,
        };
        assert!(sp.rotate_logs().is_empty()); // nothing to rotate yet
        std::fs::write(d.join("a.out.log"), "run1 crash").unwrap();
        std::fs::write(d.join("a.err.log"), "run1 err").unwrap();
        assert!(sp.rotate_logs().is_empty());
        assert!(!d.join("a.out.log").exists());
        assert_eq!(
            std::fs::read_to_string(d.join("a.out.prev.log")).unwrap(),
            "run1 crash"
        );
        let _ = sp.command(false).unwrap(); // creates the fresh files
        assert_eq!(std::fs::read_to_string(d.join("a.out.log")).unwrap(), "");
        std::fs::write(d.join("a.out.log"), "run2").unwrap();
        assert!(sp.rotate_logs().is_empty());
        // The older generation is replaced, not accumulated.
        assert_eq!(
            std::fs::read_to_string(d.join("a.out.prev.log")).unwrap(),
            "run2"
        );
        assert_eq!(
            std::fs::read_to_string(d.join("a.err.prev.log")).unwrap(),
            "run1 err"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_empty_log_never_replaces_the_previous_one() {
        let d = tmpdir("rotempty");
        let log = d.join("e.err.log");
        std::fs::write(d.join("e.err.prev.log"), "real crash").unwrap();
        std::fs::write(&log, "").unwrap();
        rotate_log(&log).unwrap();
        assert!(!log.exists());
        assert_eq!(
            std::fs::read_to_string(d.join("e.err.prev.log")).unwrap(),
            "real crash"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rotation_failure_is_explicit_and_keeps_the_log() {
        let d = tmpdir("rotfail");
        let log = d.join("b.out.log");
        std::fs::write(&log, "keep me").unwrap();
        // A directory in the way of the previous-log name makes the rename fail.
        std::fs::create_dir_all(d.join("b.out.prev.log").join("x")).unwrap();
        let err = rotate_log(&log).unwrap_err();
        assert!(matches!(err, RotateError::Move { .. }));
        assert!(
            err.to_string().contains("cannot move the previous log"),
            "{err}"
        );
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "keep me");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn utc_stamp_is_civil_time() {
        assert_eq!(utc_stamp(0), "19700101T000000Z");
        assert_eq!(utc_stamp(951_782_400 + 86_399), "20000229T235959Z");
        assert_eq!(utc_stamp(1_700_000_000), "20231114T221320Z");
    }

    #[test]
    fn fallback_names_are_unique_and_keep_the_stream() {
        let none = |_: &Path| false;
        let p = Path::new("/d/daemon.out.log");
        assert_eq!(
            fallback_log_path(p, "20260101T000000Z", &none),
            Path::new("/d/daemon.out.20260101T000000Z.log")
        );
        let taken = |c: &Path| c.ends_with("daemon.out.20260101T000000Z.log");
        assert_eq!(
            fallback_log_path(p, "20260101T000000Z", &taken),
            Path::new("/d/daemon.out.20260101T000000Z-2.log")
        );
    }

    #[test]
    fn pruning_keeps_the_newest_of_this_stream_only() {
        let names: Vec<String> = [
            "daemon.out.log",
            "daemon.out.prev.log",
            "daemon.out.20260101T000000Z.log",
            "daemon.out.20260101T000000Z-2.log",
            "daemon.out.20260102T000000Z.log",
            "daemon.out.20260103T000000Z.log",
            "daemon.err.20260101T000000Z.log",
            "daemon.out.notes.log",
            "other.out.20260101T000000Z.log",
        ]
        .map(String::from)
        .into();
        assert_eq!(
            fallbacks_to_delete(&names, "daemon.out.log", 2),
            [
                "daemon.out.20260101T000000Z.log",
                "daemon.out.20260101T000000Z-2.log"
            ]
        );
        assert!(fallbacks_to_delete(&names, "daemon.out.log", 4).is_empty());
        assert_eq!(fallbacks_to_delete(&names, "daemon.out.log", 0).len(), 4);
    }

    #[test]
    fn blocked_rotation_falls_back_to_a_fresh_file_that_is_the_one_used() {
        let d = tmpdir("fallback");
        let mut sp = Spec {
            program: "x".into(),
            args: vec![],
            cwd: None,
            env: vec![],
            stdout_file: Some(d.join("c.out.log")),
            stderr_file: Some(d.join("c.err.log")),
            job: None,
        };
        std::fs::write(d.join("c.out.log"), "held by an orphan").unwrap();
        // A directory in the way of c.out.prev.log makes only the stdout rotation fail.
        std::fs::create_dir_all(d.join("c.out.prev.log").join("x")).unwrap();
        // Old fallbacks beyond the bound are removed.
        for day in 1..=7 {
            std::fs::write(d.join(format!("c.out.2026010{day}T000000Z.log")), "").unwrap();
        }
        let notes = sp.rotate_logs();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("cannot be rotated"), "{notes:?}");
        let used = sp.stdout_file.clone().unwrap();
        assert_ne!(used, d.join("c.out.log"));
        assert!(notes[0].contains(&used.display().to_string()));
        assert_eq!(sp.stderr_file, Some(d.join("c.err.log"))); // this stream rotated normally
        assert_eq!(sp.log_paths(), vec![used.clone(), d.join("c.err.log")]);
        // The held log is untouched; the run writes to the new file.
        let _ = sp.command(false).unwrap();
        assert_eq!(
            std::fs::read_to_string(d.join("c.out.log")).unwrap(),
            "held by an orphan"
        );
        assert!(used.exists());
        let n = std::fs::read_dir(&d)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.starts_with("c.out.2026") || n.starts_with("c.out.20"))
            .count();
        assert_eq!(n, MAX_FALLBACK_LOGS, "old fallbacks pruned, new one kept");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn daemon_serves_the_old_folder_when_ui_dir_is_missing() {
        let dir = std::env::temp_dir().join(format!("aidp-ui-old-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = Config::in_dir(&dir);
        let old = format!("{}.old", cfg.ui_dir);
        let ui_arg =
            |s: &Spec| s.args[s.args.iter().position(|a| a == "--ui-dir").unwrap() + 1].clone();
        // Nothing at all: configured path, untouched.
        assert_eq!(ui_arg(&daemon_spec(&cfg, None)), cfg.ui_dir);
        // Only the backup exists: it is served.
        std::fs::create_dir_all(&old).unwrap();
        assert_eq!(ui_arg(&daemon_spec(&cfg, None)), old);
        // Both exist: the configured one wins.
        std::fs::create_dir_all(&cfg.ui_dir).unwrap();
        assert_eq!(ui_arg(&daemon_spec(&cfg, None)), cfg.ui_dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
