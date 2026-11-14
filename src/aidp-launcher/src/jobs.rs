use crate::git::{Branch, GitInfo};
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;

/// Messages sent from background threads to the UI.
pub enum Msg {
    Log(String),
    Step(String),
    Done,
    Status([bool; 3]),
    Git(GitInfo),
    Branches(Vec<Branch>),
}

/// Sender handed to every background task.
pub type Tx = Sender<Msg>;

/// Sends a log line to the UI.
pub fn log(tx: &Tx, line: impl Into<String>) {
    let _ = tx.send(Msg::Log(line.into()));
}

/// Sends the current job step to the UI.
pub fn step(tx: &Tx, line: impl Into<String>) {
    let line = line.into();
    log(tx, format!("== {line}"));
    let _ = tx.send(Msg::Step(line));
}

/// Forwards every line of a reader to the log, prefixed by a tag.
pub fn pump<R: Read + Send + 'static>(
    reader: R,
    tag: &'static str,
    tx: Tx,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut r = BufReader::new(reader);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match r.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let s = String::from_utf8_lossy(&buf);
                    log(&tx, format!("[{tag}] {}", s.trim_end()));
                }
            }
        }
    })
}

/// Runs a command to completion, streaming its output to the log. Returns true on success.
pub fn run_streamed(cmd: &mut Command, tag: &'static str, tx: &Tx) -> bool {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            log(tx, format!("[{tag}] cannot start: {e}"));
            return false;
        }
    };
    let mut handles = Vec::new();
    if let Some(o) = child.stdout.take() {
        handles.push(pump(o, tag, tx.clone()));
    }
    if let Some(e) = child.stderr.take() {
        handles.push(pump(e, tag, tx.clone()));
    }
    let ok = match child.wait() {
        Ok(s) => {
            if !s.success() {
                log(tx, format!("[{tag}] exited with {s}"));
            }
            s.success()
        }
        Err(e) => {
            log(tx, format!("[{tag}] wait failed: {e}"));
            false
        }
    };
    for h in handles {
        let _ = h.join();
    }
    ok
}
