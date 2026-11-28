//! The `claude remote-control` servers the daemon spawned: in memory, never persisted.

use crate::models::constants::remote_sessions::{
    ERROR_LINE_SEPARATOR, KEPT_OUTPUT_LINES, NAME_FLAG, REMOTE_CONTROL_ARG, SPAWN_ERROR_PREFIX,
    URL_HOST_MARKER, URL_SCHEME,
};
use crate::models::enums::remote_session_status::RemoteSessionStatus;
use crate::models::remote_session::RemoteSession;
use crate::projects::Project;
use crate::sync::lock;
use crate::time::now_iso;
use aidp_core::process_runner::{kill_tree, wait_for_exit};
use aidp_provider_claude::claude_runner::claude_command;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

/// Builds the command for `(args, cwd)`; production resolves `claude`, tests use a fake program.
pub type CommandBuilder = Box<dyn Fn(&[String], &str) -> anyhow::Result<Command> + Send + Sync>;

struct Entry {
    session: RemoteSession,
    child: Option<Arc<Mutex<Child>>>,
    tail: VecDeque<String>,
    stopped: bool,
}

type Entries = Arc<Mutex<Vec<Entry>>>;

pub struct RemoteSessions {
    build: CommandBuilder,
    entries: Entries,
}

/// The first `https://` URL on `https://claude.ai` hosts found in `line`.
pub fn extract_url(line: &str) -> Option<String> {
    let mut rest = line;
    while let Some(start) = rest.find(URL_SCHEME) {
        let candidate = &rest[start..];
        let end = candidate
            .find(|c: char| c.is_whitespace() || c.is_control() || c == '"' || c == '\'')
            .unwrap_or(candidate.len());
        let url = &candidate[..end];
        if url.contains(URL_HOST_MARKER) {
            return Some(url.to_string());
        }
        rest = &candidate[URL_SCHEME.len()..];
    }
    None
}

fn with_entry<R>(entries: &Entries, id: &str, apply: impl FnOnce(&mut Entry) -> R) -> Option<R> {
    lock(entries)
        .iter_mut()
        .find(|entry| entry.session.id == id)
        .map(apply)
}

fn read_lines(
    stream: Option<impl Read + Send + 'static>,
    entries: Entries,
    id: String,
) -> Option<thread::JoinHandle<()>> {
    let stream = stream?;
    Some(thread::spawn(move || {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            with_entry(&entries, &id, |entry| {
                if entry.session.url.is_none() {
                    if let Some(url) = extract_url(&line) {
                        entry.session.url = Some(url);
                        entry.session.status = RemoteSessionStatus::Running;
                    }
                }
                if !line.trim().is_empty() {
                    entry.tail.push_back(line.trim().to_string());
                    if entry.tail.len() > KEPT_OUTPUT_LINES {
                        entry.tail.pop_front();
                    }
                }
            });
        }
    }))
}

impl RemoteSessions {
    pub fn new(build: CommandBuilder) -> Self {
        Self {
            build,
            entries: Arc::default(),
        }
    }

    /// The production manager: spawns the configured `claude` binary.
    pub fn production() -> Self {
        Self::new(Box::new(|args, cwd| claude_command(args, cwd, &[])))
    }

    /// Every session, newest first.
    pub fn list(&self) -> Vec<RemoteSession> {
        lock(&self.entries)
            .iter()
            .rev()
            .map(|entry| entry.session.clone())
            .collect()
    }

    /// Spawns `claude remote-control --name <name>` in the project's directory.
    pub fn start(&self, project: &Project, name: Option<&str>) -> RemoteSession {
        let name = name
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(&project.name)
            .to_string();
        let mut session = RemoteSession {
            id: crate::ids::new_id(),
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            cwd: project.path.clone(),
            name: name.clone(),
            status: RemoteSessionStatus::Starting,
            url: None,
            started_at: now_iso(),
            ended_at: None,
            error: None,
        };
        let args = vec![REMOTE_CONTROL_ARG.to_string(), NAME_FLAG.to_string(), name];
        let spawned = (self.build)(&args, &project.path).and_then(|mut command| {
            command
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|error| anyhow::anyhow!("{SPAWN_ERROR_PREFIX}: {error}"))
        });
        let mut child = match spawned {
            Ok(child) => child,
            Err(error) => {
                session.status = RemoteSessionStatus::Failed;
                session.ended_at = Some(now_iso());
                session.error = Some(error.to_string());
                lock(&self.entries).push(Entry {
                    session: session.clone(),
                    child: None,
                    tail: VecDeque::new(),
                    stopped: false,
                });
                return session;
            }
        };
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let child = Arc::new(Mutex::new(child));
        lock(&self.entries).push(Entry {
            session: session.clone(),
            child: Some(Arc::clone(&child)),
            tail: VecDeque::new(),
            stopped: false,
        });
        let readers: Vec<_> = [
            read_lines(stdout, Arc::clone(&self.entries), session.id.clone()),
            read_lines(stderr, Arc::clone(&self.entries), session.id.clone()),
        ]
        .into_iter()
        .flatten()
        .collect();
        let entries = Arc::clone(&self.entries);
        let id = session.id.clone();
        thread::spawn(move || {
            let code = wait_for_exit(&child);
            for reader in readers {
                let _ = reader.join();
            }
            with_entry(&entries, &id, |entry| {
                entry.session.ended_at = Some(now_iso());
                if entry.stopped || code == Some(0) {
                    entry.session.status = RemoteSessionStatus::Exited;
                } else {
                    entry.session.status = RemoteSessionStatus::Failed;
                    let lines: Vec<&str> = entry.tail.iter().map(String::as_str).collect();
                    entry.session.error = Some(if lines.is_empty() {
                        format!("exited with code {}", code.unwrap_or(-1))
                    } else {
                        lines.join(ERROR_LINE_SEPARATOR)
                    });
                }
            });
        });
        session
    }

    /// Kills the server if alive and forgets it; `false` when the id is unknown.
    pub fn stop(&self, id: &str) -> bool {
        let removed = {
            let mut entries = lock(&self.entries);
            let Some(index) = entries.iter().position(|entry| entry.session.id == id) else {
                return false;
            };
            entries.remove(index)
        };
        kill_entry(&removed);
        true
    }

    /// Kills every live server (daemon shutdown).
    pub fn stop_all(&self) {
        for entry in lock(&self.entries).iter_mut() {
            entry.stopped = true;
            kill_entry(entry);
        }
    }
}

fn kill_entry(entry: &Entry) {
    if let Some(child) = &entry.child {
        kill_tree(&mut lock(child));
    }
}

#[cfg(test)]
#[path = "tests/units/remote_sessions_tests.rs"]
mod tests;
