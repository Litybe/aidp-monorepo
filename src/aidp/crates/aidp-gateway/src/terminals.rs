//! Daemon-hosted interactive PTY terminals: survive desk restarts, stream raw bytes over SSE with
//! a bounded scrollback ring for instant reattach.
use crate::sync::lock;
use crate::time::now_iso;
use base64::Engine as _;
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;

/// Scrollback replay, alive flag, exit code and the live chunk receiver of one terminal.
pub type Subscription = (Vec<u8>, bool, Option<i32>, Receiver<TermChunk>);

const SCROLLBACK_CAP: usize = 256 * 1024;
const SUB_CAP: usize = 128;
const READ_BUF: usize = 4096;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalInfo {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub kind: String,
    pub provider: String,
    pub provider_session_id: Option<String>,
    /// The same id as `provider_session_id`, kept for clients that predate it.
    pub claude_session_id: Option<String>,
    pub alive: bool,
    pub exit_code: Option<i32>,
    pub cols: u16,
    pub rows: u16,
    pub started_at: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StartTerminalRequest {
    pub cwd: String,
    pub title: String,
    pub kind: String,
    pub provider: String,
    /// The session to open: resumed when `resume`, else the id of the new one.
    pub provider_session_id: Option<String>,
    /// Legacy name of `provider_session_id`; still read.
    pub claude_session_id: Option<String>,
    pub resume: bool,
    /// The model a provider session opens on, from that provider's catalog.
    pub model: Option<String>,
    /// The effort for that model, from the same catalog.
    pub effort: Option<String>,
    pub program: String,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
    /// Inherited variables to drop, set by the daemon from the provider; `env` still wins.
    #[serde(skip)]
    pub env_remove: Vec<String>,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
}

#[derive(Debug, Clone)]
pub enum TermChunk {
    Data(Vec<u8>),
    Exit(Option<i32>),
}

struct TermEntry {
    info: Mutex<TerminalInfo>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    stream: Mutex<TermStream>,
}

/// Scrollback, exit state and subscribers, under one lock so a subscriber misses nothing.
#[derive(Default)]
struct TermStream {
    ring: VecDeque<u8>,
    exit: Option<Option<i32>>,
    subs: Vec<SyncSender<TermChunk>>,
}

impl TermStream {
    fn push(&mut self, chunk: &[u8]) {
        for &byte in chunk {
            if self.ring.len() == SCROLLBACK_CAP {
                self.ring.pop_front();
            }
            self.ring.push_back(byte);
        }
        let msg = TermChunk::Data(chunk.to_vec());
        self.subs
            .retain(|tx| !matches!(tx.try_send(msg.clone()), Err(TrySendError::Disconnected(_))));
    }

    fn finish(&mut self, exit_code: Option<i32>) {
        self.exit = Some(exit_code);
        for tx in self.subs.drain(..) {
            let _ = tx.try_send(TermChunk::Exit(exit_code));
        }
    }

    fn subscribe(&mut self) -> Subscription {
        let replay = self.ring.iter().copied().collect();
        let (tx, rx) = sync_channel(SUB_CAP);
        if self.exit.is_none() {
            self.subs.push(tx);
        }
        (replay, self.exit.is_none(), self.exit.flatten(), rx)
    }
}

#[derive(Default)]
pub struct TerminalManager {
    entries: Arc<Mutex<HashMap<String, Arc<TermEntry>>>>,
}

impl TerminalManager {
    /// Lists every known terminal (live and exited), newest first.
    pub fn list(&self) -> Vec<TerminalInfo> {
        let map = lock(&self.entries);
        let mut out: Vec<TerminalInfo> = map.values().map(|e| lock(&e.info).clone()).collect();
        out.sort_by(|a, b| {
            b.started_at
                .cmp(&a.started_at)
                .then_with(|| b.id.cmp(&a.id))
        });
        out
    }

    pub fn get(&self, id: &str) -> Option<TerminalInfo> {
        let e = lock(&self.entries).get(id).cloned()?;
        let info = lock(&e.info).clone();
        Some(info)
    }

    /// Spawns a new daemon-hosted PTY and begins capturing its output into the scrollback ring.
    pub fn start(&self, req: StartTerminalRequest) -> anyhow::Result<TerminalInfo> {
        anyhow::ensure!(!req.program.trim().is_empty(), "program is required");
        let cols = req.cols.unwrap_or(100).clamp(2, 500);
        let rows = req.rows.unwrap_or(30).clamp(1, 200);
        let pair = native_pty_system().openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;
        let mut cmd = CommandBuilder::new(req.program.trim());
        cmd.args(&req.args);
        if !req.cwd.trim().is_empty() && Path::new(&req.cwd).is_dir() {
            cmd.cwd(&req.cwd);
        }
        for name in &req.env_remove {
            cmd.env_remove(name);
        }
        for (k, v) in &req.env {
            if v.is_empty() {
                cmd.env_remove(k);
            } else {
                cmd.env(k, v);
            }
        }
        let mut child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);
        let killer = child.clone_killer();
        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;

        let session_id = req.provider_session_id.or(req.claude_session_id);
        let id = format!("term-{}", uuid::Uuid::new_v4());
        let info = TerminalInfo {
            id: id.clone(),
            title: if req.title.trim().is_empty() {
                req.program.clone()
            } else {
                req.title.clone()
            },
            cwd: req.cwd,
            kind: if req.kind.is_empty() {
                "shell".into()
            } else {
                req.kind
            },
            provider: req.provider,
            provider_session_id: session_id.clone(),
            claude_session_id: session_id,
            alive: true,
            exit_code: None,
            cols,
            rows,
            started_at: now_iso(),
        };
        let entry = Arc::new(TermEntry {
            info: Mutex::new(info.clone()),
            master: Mutex::new(pair.master),
            writer: Mutex::new(writer),
            killer: Mutex::new(killer),
            stream: Mutex::new(TermStream::default()),
        });
        lock(&self.entries).insert(id.clone(), Arc::clone(&entry));

        let weak = Arc::downgrade(&entry);
        thread::spawn(move || {
            let mut buf = [0u8; READ_BUF];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let Some(e) = weak.upgrade() else { break };
                        lock(&e.stream).push(&buf[..n]);
                    }
                }
            }
            let exit_code = child.wait().ok().map(|s| s.exit_code() as i32);
            if let Some(e) = weak.upgrade() {
                {
                    let mut info = lock(&e.info);
                    info.alive = false;
                    info.exit_code = exit_code;
                }
                lock(&e.stream).finish(exit_code);
            }
        });

        Ok(info)
    }

    /// Atomically snapshots the scrollback ring and subscribes to future chunks.
    pub fn subscribe(&self, id: &str) -> Option<Subscription> {
        let e = lock(&self.entries).get(id).cloned()?;
        let subscription = lock(&e.stream).subscribe();
        Some(subscription)
    }

    pub fn write_input(&self, id: &str, bytes: &[u8]) -> Result<(), &'static str> {
        let e = lock(&self.entries)
            .get(id)
            .cloned()
            .ok_or("terminal not found")?;
        let mut w = lock(&e.writer);
        w.write_all(bytes).map_err(|_| "write failed")?;
        let _ = w.flush();
        Ok(())
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(), &'static str> {
        let e = lock(&self.entries)
            .get(id)
            .cloned()
            .ok_or("terminal not found")?;
        let cols = cols.clamp(2, 500);
        let rows = rows.clamp(1, 200);
        lock(&e.master)
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|_| "resize failed")?;
        let mut info = lock(&e.info);
        info.cols = cols;
        info.rows = rows;
        Ok(())
    }

    /// Terminates and removes terminal `id`.
    pub fn close(&self, id: &str) -> bool {
        let Some(e) = lock(&self.entries).remove(id) else {
            return false;
        };
        let _ = lock(&e.killer).kill();
        true
    }

    /// Kills every hosted terminal on daemon shutdown.
    pub fn stop_all(&self) {
        let entries: Vec<_> = lock(&self.entries).drain().map(|(_, e)| e).collect();
        for e in entries {
            let _ = lock(&e.killer).kill();
        }
    }
}

pub fn encode_b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

pub fn decode_b64(s: &str) -> Result<Vec<u8>, base64::DecodeError> {
    base64::engine::general_purpose::STANDARD.decode(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_subscribe_resize_and_close() {
        let mgr = TerminalManager::default();
        let (program, args) = if cfg!(windows) {
            (
                "cmd.exe".to_string(),
                vec!["/C".into(), "echo aidp_pty_ok".into()],
            )
        } else {
            (
                "sh".to_string(),
                vec!["-c".into(), "echo aidp_pty_ok".into()],
            )
        };
        let info = mgr
            .start(StartTerminalRequest {
                program,
                args,
                title: "Test".into(),
                ..Default::default()
            })
            .expect("spawn pty");
        assert!(mgr.list().iter().any(|t| t.id == info.id));
        assert!(mgr.resize(&info.id, 120, 40).is_ok());

        let (mut replay, alive, _, rx) = mgr.subscribe(&info.id).expect("subscribe");
        if alive {
            while let Ok(chunk) = rx.recv_timeout(std::time::Duration::from_secs(3)) {
                match chunk {
                    TermChunk::Data(d) => replay.extend_from_slice(&d),
                    TermChunk::Exit(_) => break,
                }
            }
        }
        let text = String::from_utf8_lossy(&replay);
        assert!(text.contains("aidp_pty_ok"), "output was: {text:?}");
        assert!(mgr.close(&info.id));
        assert!(!mgr.close(&info.id));
    }
}

#[cfg(test)]
#[path = "../tests/unit/terminals_tests.rs"]
mod stream_tests;
