//! Incremental tail of a log file: remembers an offset, reads only what was appended since
//! the last poll. No directory listing, no full re-read. The splitting and the offset
//! arithmetic are pure so they are unit tested; only `Tail::poll` touches the disk.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Most bytes read by one poll; a larger backlog is skipped (the oldest part is dropped).
pub const MAX_READ: u64 = 64 * 1024;
/// A line longer than this without a newline is flushed as is.
const MAX_PARTIAL: usize = 16 * 1024;

/// What a poll must do given the stored offset and the current file length.
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    /// Nothing new.
    Idle,
    /// File truncated or replaced: restart, reading from `from` (0 unless capped).
    Restart { from: u64 },
    /// Read from `from` to the end.
    Read { from: u64 },
}

/// Decides what to read. `len < offset` means the file was truncated (service restarted).
pub fn plan(offset: u64, len: u64) -> Plan {
    let restart = len < offset;
    let start = if restart { 0 } else { offset };
    if len == start && !restart {
        return Plan::Idle;
    }
    let from = if len - start > MAX_READ {
        len - MAX_READ
    } else {
        start
    };
    if restart {
        Plan::Restart { from }
    } else {
        Plan::Read { from }
    }
}

/// Appends `chunk` to the `partial` line start and returns the complete lines (without
/// `\r\n`); the unfinished tail stays in `partial`.
pub fn split_lines(partial: &mut Vec<u8>, chunk: &[u8]) -> Vec<String> {
    partial.extend_from_slice(chunk);
    let mut out = Vec::new();
    let mut start = 0;
    while let Some(i) = partial[start..].iter().position(|&b| b == b'\n') {
        out.push(line(&partial[start..start + i]));
        start += i + 1;
    }
    partial.drain(..start);
    if partial.len() > MAX_PARTIAL {
        out.push(line(partial));
        partial.clear();
    }
    out
}

fn line(b: &[u8]) -> String {
    String::from_utf8_lossy(b)
        .trim_end_matches('\r')
        .to_string()
}

/// Tail state of one file.
pub struct Tail {
    path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
}

impl Tail {
    /// Starts at the current end of the file (only new output is shown).
    pub fn at_end(path: &Path) -> Self {
        let offset = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        Self {
            path: path.to_path_buf(),
            offset,
            partial: Vec::new(),
        }
    }

    /// Follow `path` (the file a new run writes to) from its start. Forgets the old file.
    pub fn retarget(&mut self, path: &Path) {
        self.path = path.to_path_buf();
        self.offset = 0;
        self.partial.clear();
    }

    /// The file followed.
    #[cfg(test)]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Forget everything: the next poll reads from the start (the file was just truncated).
    #[cfg(test)]
    pub fn reset(&mut self) {
        self.offset = 0;
        self.partial.clear();
    }

    /// Returns the lines appended since the last poll. One `metadata` call when idle.
    pub fn poll(&mut self) -> Vec<String> {
        let Ok(meta) = std::fs::metadata(&self.path) else {
            return Vec::new();
        };
        let len = meta.len();
        let from = match plan(self.offset, len) {
            Plan::Idle => return Vec::new(),
            Plan::Restart { from } => {
                self.partial.clear();
                from
            }
            Plan::Read { from } => {
                if from != self.offset {
                    self.partial.clear(); // backlog skipped: the stored fragment is stale
                }
                from
            }
        };
        let mut buf = Vec::new();
        // `File::open` = read access with std's default share mode (read | write | delete): it
        // never conflicts with the child's handle (see `spec::CHILD_LOG_SHARE`) and never
        // restricts it, so tailing cannot block the child.
        let read = std::fs::File::open(&self.path)
            .and_then(|mut f| {
                f.seek(SeekFrom::Start(from))?;
                f.take(len - from).read_to_end(&mut buf)
            })
            .is_ok();
        if !read {
            return Vec::new();
        }
        self.offset = from + buf.len() as u64;
        split_lines(&mut self.partial, &buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn plan_cases() {
        assert_eq!(plan(10, 10), Plan::Idle);
        assert_eq!(plan(0, 0), Plan::Idle);
        assert_eq!(plan(10, 25), Plan::Read { from: 10 });
        assert_eq!(plan(30, 5), Plan::Restart { from: 0 });
        assert_eq!(plan(0, MAX_READ + 100), Plan::Read { from: 100 });
        assert_eq!(plan(MAX_READ * 3, MAX_READ + 7), Plan::Restart { from: 7 });
    }

    #[test]
    fn split_keeps_partial_and_strips_cr() {
        let mut p = Vec::new();
        assert_eq!(split_lines(&mut p, b"a\r\nb"), vec!["a"]);
        assert_eq!(p, b"b");
        assert_eq!(split_lines(&mut p, b"c\n\nd\n"), vec!["bc", "", "d"]);
        assert!(p.is_empty());
        let big = vec![b'x'; MAX_PARTIAL + 1];
        assert_eq!(split_lines(&mut p, &big).len(), 1);
        assert!(p.is_empty());
    }

    #[test]
    fn tail_follows_appends_and_truncation() {
        let d = std::env::temp_dir().join(format!("aidp-launcher-tail-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("t.log");
        std::fs::write(&p, "old\n").unwrap();
        let mut t = Tail::at_end(&p);
        assert!(t.poll().is_empty());
        let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"one\ntw").unwrap();
        assert_eq!(t.poll(), vec!["one"]);
        f.write_all(b"o\n").unwrap();
        assert_eq!(t.poll(), vec!["two"]);
        assert!(t.poll().is_empty());
        std::fs::write(&p, "new\n").unwrap(); // truncated and rewritten
        assert_eq!(t.poll(), vec!["new"]);
        std::fs::write(&p, "a\nb\n").unwrap();
        t.reset();
        assert_eq!(t.poll(), vec!["a", "b"]);
        let mut missing = Tail::at_end(&d.join("nope.log"));
        assert!(missing.poll().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn retarget_follows_the_file_actually_used() {
        let d = std::env::temp_dir().join(format!("aidp-launcher-tail3-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (old, alt) = (d.join("x.out.log"), d.join("x.out.20260101T000000Z.log"));
        std::fs::write(&old, "held by an orphan\n").unwrap();
        let mut t = Tail::at_end(&old);
        t.retarget(&alt); // the start fell back to a fresh file (not created yet)
        assert_eq!(t.path(), alt.as_path());
        assert!(t.poll().is_empty());
        std::fs::write(&alt, "new run\n").unwrap();
        std::fs::write(&old, "held by an orphan\nmore orphan noise\n").unwrap();
        assert_eq!(t.poll(), vec!["new run"]); // only the file actually used
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn large_backlog_is_capped() {
        let d = std::env::temp_dir().join(format!("aidp-launcher-tail2-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("big.log");
        let mut t = Tail::at_end(&p);
        std::fs::write(&p, "x\n".repeat(MAX_READ as usize)).unwrap();
        let lines = t.poll();
        assert!(lines.len() <= MAX_READ as usize / 2 + 1);
        assert!(t.poll().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
