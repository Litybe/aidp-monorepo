use crate::git::{Branch, GitInfo};
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

/// Max time to wait for output pipes to close once the process has exited.
const PIPE_DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

/// Messages sent from background threads to the UI.
pub enum Msg {
    Log(String),
    Step(String),
    Done,
    ServiceDone(usize),
    /// The log files of this service (index) were truncated by a start: tail from 0.
    TailReset(usize),
    /// An operation (start / stop) concerning this service (index) begins.
    OpBegin(usize),
    /// The operation ended (stopped, start failed, or service up / exited / bound): one
    /// final read.
    OpEnd(usize),
    /// The service exited by itself: one final read.
    SelfExit(usize),
    /// The close sequence finished: every service is stopped.
    ExitReady,
    Status([bool; 3]),
    Git(GitInfo),
    Branches(Vec<Branch>),
}

/// Sender handed to every background task. Every message also wakes the UI,
/// so the window repaints on events instead of polling.
#[derive(Clone)]
pub struct Tx {
    inner: Sender<Msg>,
    ctx: Arc<OnceLock<egui::Context>>,
}

impl Tx {
    /// Wraps a channel sender; call `set_ctx` once the window exists.
    pub fn new(inner: Sender<Msg>) -> Self {
        Self {
            inner,
            ctx: Arc::new(OnceLock::new()),
        }
    }

    /// Registers the egui context used to request repaints.
    pub fn set_ctx(&self, ctx: egui::Context) {
        let _ = self.ctx.set(ctx);
    }

    /// Sends a message and requests a repaint.
    pub fn send(&self, m: Msg) -> Result<(), mpsc::SendError<Msg>> {
        let r = self.inner.send(m);
        if let Some(c) = self.ctx.get() {
            c.request_repaint();
        }
        r
    }
}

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
    done: Option<Sender<()>>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let _done = done;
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
    let (done_tx, done_rx) = mpsc::channel::<()>();
    if let Some(o) = child.stdout.take() {
        pump(o, tag, tx.clone(), Some(done_tx.clone()));
    }
    if let Some(e) = child.stderr.take() {
        pump(e, tag, tx.clone(), Some(done_tx.clone()));
    }
    drop(done_tx);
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
    let deadline = Instant::now() + PIPE_DRAIN_TIMEOUT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match done_rx.recv_timeout(left) {
            Err(mpsc::RecvTimeoutError::Disconnected) | Err(mpsc::RecvTimeoutError::Timeout) => {
                break
            }
            Ok(()) => {}
        }
    }
    ok
}
