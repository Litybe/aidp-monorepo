//! PID files and identity validation (PIDs are reused by Windows).
//!
//! Format: first line the pid, optional second line the process creation time
//! (ticks, see `ProcHandle::creation_time`). The daemon's `daemon.pid` stays a
//! single line so `start-daemon.ps1` can still read it; it is then validated
//! by image path.

use crate::process_handle::ProcHandle;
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

fn norm(p: &str) -> String {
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

/// Re-attaches to the process of a pid file. A stale, unreadable or
/// mismatching file means "not running" and is deleted.
pub fn attach(path: &Path, expected_image: Option<&str>) -> Option<ProcHandle> {
    let entry = read(path)?;
    let ok = ProcHandle::open(entry.pid).ok().filter(|h| {
        h.is_alive()
            && identity_matches(
                &entry,
                h.creation_time(),
                h.image_path().as_deref(),
                expected_image,
            )
    });
    if ok.is_none() {
        remove(path);
    }
    ok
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
        assert!(attach(&p, None).is_none());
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
        assert!(attach(&p, None).is_none());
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
        let h = attach(&p, None).expect("attach");
        assert!(h.is_alive());
        assert!(p.exists());
        remove(&p);
    }
}
