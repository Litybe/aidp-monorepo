//! PID files and identity validation (PIDs are reused by Windows).
//!
//! Format: first line the pid, second line the process creation time (FILETIME ticks, see
//! `ProcHandle::creation_time`). The launcher always writes BOTH lines, daemon included:
//! `daemon.pid` has two lines. Other tools must read only the FIRST line as the pid
//! (`start-daemon.ps1` does; so does the `aidp vault archive-legacy` daemon check). The
//! second line is optional when reading: a one-line file written by the old script is
//! validated by image path instead.

use crate::process_handle::{open_failure, OpenFailure, ProcHandle};
use std::path::Path;

/// Content of a pid file.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct PidEntry {
    pub pid: u32,
    pub created: Option<u64>,
}

/// Parses a pid file (BOM and blank lines tolerated).
pub fn parse(text: &str) -> Option<PidEntry> {
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty());
    let pid: u32 = lines.next()?.parse().ok()?;
    if pid == 0 {
        return None;
    }
    let created = lines.next().and_then(|l| l.parse().ok());
    Some(PidEntry { pid, created })
}

/// Serialises an entry; the creation time line is omitted when `None`.
pub fn format(e: &PidEntry) -> String {
    match e.created {
        Some(c) => format!("{}\n{}\n", e.pid, c),
        None => format!("{}\n", e.pid),
    }
}

pub(crate) fn norm(p: &str) -> String {
    p.replace('/', "\\").to_lowercase()
}

/// Decides whether the live process is the one the pid file talks about.
/// With a stored creation time it must match exactly. Without one (file
/// written by the script) the image path must equal `expected_image`.
pub fn identity_matches(
    e: &PidEntry,
    live_created: Option<u64>,
    live_image: Option<&str>,
    expected_image: Option<&str>,
) -> bool {
    match e.created {
        Some(c) => live_created == Some(c),
        None => match (live_image, expected_image) {
            (Some(l), Some(x)) => norm(l) == norm(x),
            _ => false,
        },
    }
}

/// Reads a pid file.
pub fn read(path: &Path) -> Option<PidEntry> {
    parse(&std::fs::read_to_string(path).ok()?)
}

/// Writes a pid file, creating the parent directory.
pub fn write(path: &Path, e: &PidEntry) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, format(e))
}

/// Removes a pid file, ignoring errors.
pub fn remove(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// Outcome of a re-attach attempt.
pub enum Attach {
    /// No pid file, or it was stale / unreadable / for another process (deleted).
    Stopped,
    /// Re-attached to the live process.
    Attached(ProcHandle),
    /// The pid exists but cannot be opened (access denied: elevated process, ...). The file
    /// is KEPT; the service must be reported as running but unmanageable, and never started
    /// a second time.
    Unmanageable { pid: u32, error: std::io::Error },
}

/// Re-attaches to the process of a pid file. A stale, unreadable or mismatching file means
/// "not running" and is deleted. An open error other than "no such process" keeps the file.
pub fn attach(path: &Path, expected_image: Option<&str>) -> Attach {
    let Some(entry) = read(path) else {
        return Attach::Stopped;
    };
    let handle = match ProcHandle::open(entry.pid) {
        Ok(h) => h,
        Err(error) => {
            return match open_failure(&error) {
                OpenFailure::NoSuchProcess => {
                    remove(path);
                    Attach::Stopped
                }
                OpenFailure::Other => Attach::Unmanageable {
                    pid: entry.pid,
                    error,
                },
            };
        }
    };
    let ok = handle.is_alive()
        && identity_matches(
            &entry,
            handle.creation_time(),
            handle.image_path().as_deref(),
            expected_image,
        );
    if ok {
        Attach::Attached(handle)
    } else {
        remove(path);
        Attach::Stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_variants() {
        assert_eq!(
            parse("\u{feff}1234\r\n"),
            Some(PidEntry {
                pid: 1234,
                created: None
            })
        );
        assert_eq!(
            parse("42\n99\n"),
            Some(PidEntry {
                pid: 42,
                created: Some(99)
            })
        );
        assert_eq!(parse(""), None);
        assert_eq!(parse("abc"), None);
        assert_eq!(parse("0"), None);
    }

    #[test]
    fn format_roundtrip() {
        for e in [
            PidEntry {
                pid: 7,
                created: None,
            },
            PidEntry {
                pid: 7,
                created: Some(133_000_000_000_000_000),
            },
        ] {
            assert_eq!(parse(&format(&e)), Some(e));
        }
        assert_eq!(
            format(&PidEntry {
                pid: 5,
                created: None
            }),
            "5\n"
        );
    }

    #[test]
    fn identity_with_creation_time() {
        let e = PidEntry {
            pid: 1,
            created: Some(10),
        };
        assert!(identity_matches(&e, Some(10), None, None));
        assert!(!identity_matches(&e, Some(11), None, None));
        assert!(!identity_matches(&e, None, None, None));
    }

    #[test]
    fn identity_by_image_path() {
        let e = PidEntry {
            pid: 1,
            created: None,
        };
        let exp = "D:\\AIDP\\bin\\aidp.exe";
        assert!(identity_matches(
            &e,
            None,
            Some("d:/aidp/BIN/AIDP.exe"),
            Some(exp)
        ));
        assert!(!identity_matches(
            &e,
            None,
            Some("C:\\Windows\\notepad.exe"),
            Some(exp)
        ));
        assert!(!identity_matches(&e, None, None, Some(exp)));
        assert!(!identity_matches(&e, None, Some(exp), None));
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("aidp-launcher-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }

    #[test]
    fn stale_pid_file_is_cleaned() {
        let p = tmp("stale.pid");
        // pid far above any real pid limit: not running.
        write(
            &p,
            &PidEntry {
                pid: 4_000_000_000,
                created: Some(1),
            },
        )
        .unwrap();
        assert!(matches!(attach(&p, None), Attach::Stopped));
        assert!(!p.exists());
    }

    #[test]
    fn mismatching_creation_time_is_cleaned() {
        let p = tmp("mismatch.pid");
        let me = ProcHandle::open(std::process::id()).unwrap();
        let real = me.creation_time();
        write(
            &p,
            &PidEntry {
                pid: std::process::id(),
                created: Some(real.unwrap_or(0).wrapping_add(1)),
            },
        )
        .unwrap();
        assert!(matches!(attach(&p, None), Attach::Stopped));
        assert!(!p.exists());
    }

    #[test]
    fn matching_creation_time_attaches() {
        let p = tmp("match.pid");
        let me = ProcHandle::open(std::process::id()).unwrap();
        write(
            &p,
            &PidEntry {
                pid: std::process::id(),
                created: me.creation_time(),
            },
        )
        .unwrap();
        let Attach::Attached(h) = attach(&p, None) else {
            panic!("attach")
        };
        assert!(h.is_alive());
        assert!(p.exists());
        remove(&p);
    }
}
