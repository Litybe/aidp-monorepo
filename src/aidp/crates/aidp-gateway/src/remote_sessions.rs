//! The remote-control servers the daemon spawned through a provider: in memory, never persisted.

use crate::models::constants::remote_sessions::{
    ERROR_LINE_SEPARATOR, KEPT_OUTPUT_LINES, SPAWN_ERROR_PREFIX,
};
use crate::models::enums::remote_session_status::RemoteSessionStatus;
use crate::models::remote_session::RemoteSession;
use crate::projects::Project;
use crate::time::now_iso;
use aidp_agents::{AgentError, AgentProvider};
use aidp_core::process_runner::{for_each_line, ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_util::sync::lock;
use std::collections::VecDeque;
use std::io::Read;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

struct Entry {
    session: RemoteSession,
    child: Option<Arc<Mutex<Box<dyn SpawnedChild>>>>,
    tail: VecDeque<String>,
    stopped: bool,
}

type Entries = Arc<Mutex<Vec<Entry>>>;

pub struct RemoteSessions {
    entries: Entries,
    runner: Arc<dyn ProcessRunner>,
}

impl Default for RemoteSessions {
    fn default() -> Self {
        Self {
            entries: Entries::default(),
            runner: aidp_core::host_runner::current(),
        }
    }
}

impl RemoteSessions {
    /// Uses `runner` to spawn remote-control servers (tests inject a scripted runner).
    #[cfg(test)]
    pub(crate) fn with_runner(runner: Arc<dyn ProcessRunner>) -> Self {
        Self {
            entries: Entries::default(),
            runner,
        }
    }
}

fn with_entry<R>(entries: &Entries, id: &str, apply: impl FnOnce(&mut Entry) -> R) -> Option<R> {
    lock(entries)
        .iter_mut()
        .find(|entry| entry.session.id == id)
        .map(apply)
}

fn read_lines(
    stream: Option<impl Read + Send + 'static>,
    provider: Arc<dyn AgentProvider>,
    entries: Entries,
    id: String,
) -> Option<thread::JoinHandle<()>> {
    let stream = stream?;
    Some(thread::spawn(move || {
        for_each_line(stream, |line| {
            with_entry(&entries, &id, |entry| {
                if entry.session.url.is_none() {
                    if let Some(url) = provider.remote_control_url(line) {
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
            ControlFlow::Continue(())
        });
    }))
}

impl RemoteSessions {
    /// Every session, newest first.
    pub fn list(&self) -> Vec<RemoteSession> {
        lock(&self.entries)
            .iter()
            .rev()
            .map(|entry| entry.session.clone())
            .collect()
    }

    /// Spawns the provider's remote-control server named `name` in the project's directory.
    pub fn start(
        &self,
        provider: &Arc<dyn AgentProvider>,
        project: &Project,
        name: Option<&str>,
    ) -> RemoteSession {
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
        let spawned = provider
            .remote_control_command(&name, &project.path)
            .map_err(|error| match error {
                AgentError::Spawn(message) => anyhow::anyhow!(message),
                other => anyhow::anyhow!(other),
            })
            .and_then(|command| {
                let mut spec = ProcessSpec::new(command.get_program().to_string_lossy()).args(
                    command
                        .get_args()
                        .map(|arg| arg.to_string_lossy().into_owned()),
                );
                if let Some(dir) = command.get_current_dir() {
                    spec.cwd = Some(PathBuf::from(dir));
                }
                for (name, value) in command.get_envs() {
                    let name = name.to_string_lossy().into_owned();
                    match value {
                        Some(value) => {
                            spec.envs.insert(name, value.to_string_lossy().into_owned());
                        }
                        None => spec.env_remove.push(name),
                    }
                }
                spec.piped_stdin = true;
                spec.piped_stdout = true;
                spec.piped_stderr = true;
                spec.owned_process_group = true;
                self.runner
                    .spawn(&spec)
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
        // The server reads an empty input, never the daemon's own.
        drop(child.take_stdin());
        let stdout = child.take_stdout();
        let stderr = child.take_stderr();
        let child = Arc::new(Mutex::new(child));
        lock(&self.entries).push(Entry {
            session: session.clone(),
            child: Some(Arc::clone(&child)),
            tail: VecDeque::new(),
            stopped: false,
        });
        let readers: Vec<_> = [
            read_lines(
                stdout,
                Arc::clone(provider),
                Arc::clone(&self.entries),
                session.id.clone(),
            ),
            read_lines(
                stderr,
                Arc::clone(provider),
                Arc::clone(&self.entries),
                session.id.clone(),
            ),
        ]
        .into_iter()
        .flatten()
        .collect();
        let entries = Arc::clone(&self.entries);
        let id = session.id.clone();
        thread::spawn(move || {
            let code = loop {
                match lock(&child).try_wait() {
                    Ok(Some(code)) => break Some(code),
                    Ok(None) => thread::sleep(std::time::Duration::from_millis(15)),
                    Err(_) => break None,
                }
            };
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
        let mut child = lock(child);
        if child.kill_tree().is_err() {
            let _ = child.kill();
        }
    }
}

#[cfg(test)]
#[path = "tests/units/remote_sessions_tests.rs"]
mod tests;
