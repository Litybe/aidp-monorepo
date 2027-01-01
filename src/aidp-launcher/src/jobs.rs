use crate::branch::Branch;
use crate::git_info::GitInfo;
use crate::kind::Kind;
use crate::tail_gate::OpId;
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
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
    ServiceDone(Kind),
    /// A start of this service chose these log files (stdout, stderr; a fallback name
    /// when the rotation was blocked): tail exactly them, from offset 0.
    TailTo(Kind, Vec<std::path::PathBuf>),
    /// An operation (start / stop) concerning this service begins. Sent only by
    /// `OpGuard::begin`.
    OpBegin(Kind, OpId),
    /// The operation ended (stopped, start failed, service up / exited / bound, or the
    /// guard was dropped by a panic): one final read. Sent only by `OpGuard::drop`.
    OpEnd(Kind, OpId),
    /// The service exited by itself: one final read.
    SelfExit(Kind),
    /// The close sequence finished: every service is stopped.
    ExitReady,
    Status([bool; Kind::COUNT]),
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

/// An operation of the log tail gate. `begin` sends `OpBegin`; the end (`OpEnd`) is sent when
/// the guard is dropped, whatever the path: normal return, early return, `?`, or a panic
/// unwinding the stack. Move the guard into the thread that finishes the operation.
#[must_use = "dropping the guard ends the operation at once"]
pub struct OpGuard {
    tx: Tx,
    kind: Kind,
    id: OpId,
}

impl OpGuard {
    pub fn begin(tx: &Tx, kind: Kind) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let _ = tx.send(Msg::OpBegin(kind, id));
        Self {
            tx: tx.clone(),
            kind,
            id,
        }
    }
}

impl Drop for OpGuard {
    fn drop(&mut self) {
        // A closed channel (the app is gone) is fine: nobody reads any more.
        let _ = self.tx.send(Msg::OpEnd(self.kind, self.id));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tail_gate::Gate;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::mpsc::{channel, Receiver};
    use std::time::Instant;

    /// Feeds the gate like `App::drain` does and checks that the periodic reads stop.
    fn replay(rx: &Receiver<Msg>, g: &mut Gate, now: Instant) {
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::OpBegin(k, id) => g.begin(k.idx(), id, now),
                Msg::OpEnd(k, id) => g.end(k.idx(), id),
                _ => {}
            }
        }
    }

    fn assert_no_read_after_final(g: &mut Gate, t0: Instant) {
        let mut reads = 0;
        // First tick: the one final read; the following ones must read nothing.
        assert_eq!(g.tick(t0, &mut |_| reads += 1), None);
        assert_eq!(reads, 1);
        for s in 1..600 {
            let now = t0 + std::time::Duration::from_secs(s);
            assert_eq!(g.tick(now, &mut |_| reads += 1), None);
        }
        assert_eq!(reads, 1);
    }

    #[test]
    fn guard_ends_the_operation_on_normal_drop() {
        let (s, rx) = channel();
        let tx = Tx::new(s);
        let t0 = Instant::now();
        let mut g = Gate::default();
        {
            let _op = OpGuard::begin(&tx, Kind::Web);
            replay(&rx, &mut g, t0);
            assert!(g.tick(t0, &mut |_| {}).is_some());
        }
        replay(&rx, &mut g, t0);
        assert_no_read_after_final(&mut g, t0);
    }

    #[test]
    fn guard_ends_the_operation_when_the_code_panics() {
        let (s, rx) = channel();
        let tx = Tx::new(s);
        let t0 = Instant::now();
        let mut g = Gate::default();
        let r = catch_unwind(AssertUnwindSafe(|| {
            let _op = OpGuard::begin(&tx, Kind::Daemon);
            panic!("boom between OpBegin and OpEnd");
        }));
        assert!(r.is_err());
        replay(&rx, &mut g, t0);
        assert_no_read_after_final(&mut g, t0);
    }

    #[test]
    fn guard_moved_into_a_panicking_thread_still_ends() {
        let (s, rx) = channel();
        let tx = Tx::new(s);
        let t0 = Instant::now();
        let mut g = Gate::default();
        let op = OpGuard::begin(&tx, Kind::Desk);
        let h = thread::spawn(move || {
            let _op = op;
            panic!("probe thread died");
        });
        assert!(h.join().is_err());
        replay(&rx, &mut g, t0);
        assert_no_read_after_final(&mut g, t0);
    }
}
