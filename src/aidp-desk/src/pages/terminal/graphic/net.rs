//! Daemon I/O of a graphical session: every call runs on its own thread and answers through the inbox.
use super::model::{self, SlashItem, StartArgs};
use super::GraphicStart;
use crate::api::client::{Client, Method};
use crate::api::types::{List, Project};
use crate::realtime::SseParser;
use serde_json::Value;
use std::io::{BufRead, BufReader, ErrorKind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What to redo when the user presses "Réessayer".
#[derive(Clone, Debug)]
pub enum Retry {
    History,
    Send(String),
    Body(Value),
}

/// The PR of the session branch (`GET /sessions/{id}/pr`), as the header shows it.
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionPr {
    pub number: u64,
    pub url: Option<String>,
    pub title: Option<String>,
    pub state: String,
    pub is_draft: bool,
    pub checks: SessionPrChecks,
    pub blocked: bool,
    pub blocked_reason: Option<String>,
    pub mergeable: String,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct SessionPrChecks {
    pub verdict: String,
    pub failed: Vec<String>,
    pub pending: u32,
}

/// Git context of the session `cwd` (`GET /sessions/{id}/git`): branch, worktree, CI and PR of the header.
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionGit {
    pub branch: Option<String>,
    pub is_worktree: bool,
    pub worktree_root: Option<String>,
    pub ci: Option<SessionCi>,
    pub pr: Option<SessionPr>,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct SessionCi {
    pub verdict: String,
    pub failed: Vec<String>,
    pub pending: u32,
    pub url: Option<String>,
}

/// What runs inside the session (`GET /sessions/{id}/activity`).
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionActivity {
    pub subagents: Vec<ActivitySubagent>,
    pub background: Vec<ActivityBackground>,
    pub total: u32,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActivitySubagent {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub started_at: Option<u64>,
    pub parent_id: Option<String>,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActivityBackground {
    pub run_id: String,
    pub label: String,
    pub status: String,
    pub progress: Option<String>,
}

/// Files the session changed (`GET /sessions/{id}/changes?pr=0`), for the side panel.
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct SessionChanges {
    pub files: Vec<ChangedFile>,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct ChangedFile {
    pub path: String,
    pub status: String,
    pub insertions: Option<u32>,
    pub deletions: Option<u32>,
}

pub enum Msg {
    /// A decoded chat image (`None`: unreadable).
    Image(String, Option<egui::ColorImage>),
    Changes(SessionChanges),
    Activity(SessionActivity),
    Context(Option<crate::api::types::ContextUsage>),
    Git(Option<Box<SessionGit>>),
    History(Vec<Value>),
    Event(Value),
    Started(String),
    Commands(Vec<SlashItem>),
    /// Models (id, label) the provider offers.
    Models(Vec<(String, String)>),
    Done(String),
    Failed(String, Retry),
}

#[derive(Clone)]
pub struct Net {
    client: Client,
    ctx: egui::Context,
    inbox: Arc<Mutex<Vec<Msg>>>,
    stream_stop: Arc<Mutex<Arc<AtomicBool>>>,
    /// Set by `stop`: a start still in flight cancels the session it just created.
    closed: Arc<AtomicBool>,
    /// Daemon session this view owns (set before `Msg::Started`, kept across stream drops).
    live: Arc<Mutex<Option<String>>>,
    /// Start threads still before the end of their `POST /sessions`.
    starting: Arc<AtomicUsize>,
    /// Teardown of another process of the same provider session: nothing starts or ends before it is done.
    gate: Option<Arc<AtomicBool>>,
    /// A `/git` fetch is running.
    git_in_flight: Arc<AtomicBool>,
    /// An `/activity` fetch is running.
    activity_in_flight: Arc<AtomicBool>,
    /// A `/changes` fetch is running.
    changes_in_flight: Arc<AtomicBool>,
    /// A session (context usage) fetch is running.
    context_in_flight: Arc<AtomicBool>,
}

/// Waits (bounded) for a flag another thread raises.
fn wait_flag(f: &AtomicBool) {
    for _ in 0..200 {
        if f.load(Ordering::Acquire) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// True for the events of a replayed stream not delivered yet: the daemon replays the whole log on each connect.
fn is_fresh(delivered: &mut usize, index: usize) -> bool {
    if index < *delivered {
        return false;
    }
    *delivered = index + 1;
    true
}

impl Net {
    pub fn new(client: Client, ctx: egui::Context, gate: Option<Arc<AtomicBool>>) -> Self {
        Self {
            client,
            ctx,
            inbox: Arc::default(),
            stream_stop: Arc::new(Mutex::new(Arc::new(AtomicBool::new(false)))),
            closed: Arc::default(),
            live: Arc::default(),
            starting: Arc::default(),
            git_in_flight: Arc::default(),
            activity_in_flight: Arc::default(),
            changes_in_flight: Arc::default(),
            context_in_flight: Arc::default(),
            gate,
        }
    }

    pub fn drain(&self) -> Vec<Msg> {
        std::mem::take(&mut *self.inbox.lock().unwrap())
    }

    fn post(&self, m: Msg) {
        self.inbox.lock().unwrap().push(m);
        self.ctx.request_repaint();
    }

    fn spawn(&self, f: impl FnOnce(Net) + Send + 'static) {
        let me = self.clone();
        std::thread::spawn(move || f(me));
    }

    /// `GET /provider-sessions/{provider}/{id}/history?cwd=`; a 404 is an empty history.
    pub fn load_history(&self, provider: &str, id: &str, cwd: &str) {
        let provider = if provider.is_empty() {
            "claude"
        } else {
            provider
        };
        let path = format!(
            "/provider-sessions/{provider}/{id}/history?cwd={}",
            model::url_encode(cwd)
        );
        self.spawn(move |n| match n.client.get::<Value>(&path) {
            Ok(v) => {
                let evs = v
                    .get("events")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                n.post(Msg::History(evs));
            }
            Err(e) if e.is_not_found() => n.post(Msg::History(vec![])),
            Err(e) => n.post(Msg::Failed(
                format!("Historique indisponible : {e}"),
                Retry::History,
            )),
        });
    }

    /// Replays then follows daemon session `id` that this view did not start: closing the view never cancels it.
    pub fn watch(&self, id: &str) {
        let id = id.to_string();
        self.spawn(move |n| {
            n.commands(&id);
            n.follow(&id)
        });
    }

    /// `GET /sessions/{id}/files?path=` on its own thread, decoded there.
    pub fn fetch_image(&self, session: &str, path: &str) {
        let (url, path) = (
            format!("/sessions/{session}/files?path={}", model::url_encode(path)),
            path.to_string(),
        );
        self.spawn(move |n| {
            let image = n
                .client
                .get_bytes(&url)
                .ok()
                .and_then(|bytes| crate::ui::images::decode(&bytes).ok());
            n.post(Msg::Image(path, image));
        });
    }

    /// `GET /sessions/{id}/git` on its own thread; errors are ignored (the last badges stay).
    pub fn fetch_git(&self, id: &str) {
        let path = format!("/sessions/{id}/git");
        if self.git_in_flight.swap(true, Ordering::AcqRel) {
            return;
        }
        self.spawn(move |n| {
            if let Ok(git) = n.client.get::<Option<SessionGit>>(&path) {
                n.post(Msg::Git(git.map(Box::new)));
            }
            n.git_in_flight.store(false, Ordering::Release);
        });
    }

    /// `GET /sessions/{id}/activity` on its own thread; an error posts an empty activity.
    pub fn fetch_activity(&self, id: &str) {
        let path = format!("/sessions/{id}/activity");
        if self.activity_in_flight.swap(true, Ordering::AcqRel) {
            return;
        }
        self.spawn(move |n| {
            let activity = n.client.get::<SessionActivity>(&path).unwrap_or_default();
            n.post(Msg::Activity(activity));
            n.activity_in_flight.store(false, Ordering::Release);
        });
    }

    /// `GET /sessions/{id}` on its own thread for its `context`; errors are ignored (the last gauge stays).
    pub fn fetch_context(&self, id: &str) {
        let path = format!("/sessions/{id}");
        if self.context_in_flight.swap(true, Ordering::AcqRel) {
            return;
        }
        self.spawn(move |n| {
            if let Ok(row) = n.client.get::<crate::api::types::SessionRow>(&path) {
                n.post(Msg::Context(row.context));
            }
            n.context_in_flight.store(false, Ordering::Release);
        });
    }

    /// `GET /sessions/{id}/changes?pr=0` on its own thread; errors are ignored (the last list stays).
    pub fn fetch_changes(&self, id: &str) {
        let path = format!("/sessions/{id}/changes?pr=0");
        if self.changes_in_flight.swap(true, Ordering::AcqRel) {
            return;
        }
        self.spawn(move |n| {
            if let Ok(c) = n.client.get::<SessionChanges>(&path) {
                n.post(Msg::Changes(c));
            }
            n.changes_in_flight.store(false, Ordering::Release);
        });
    }

    /// `GET /sessions/{id}/commands` on its own thread; errors (404 included) are ignored.
    pub fn fetch_commands(&self, id: &str) {
        let id = id.to_string();
        self.spawn(move |n| n.commands(&id));
    }

    /// `GET /sessions/launch-defaults?provider=` on its own thread; errors are ignored.
    pub fn fetch_models(&self, provider: &str) {
        let path = format!(
            "/sessions/launch-defaults?provider={}",
            model::url_encode(provider)
        );
        self.spawn(move |n| {
            let Ok(v) = n.client.get::<Value>(&path) else {
                return;
            };
            let models = v["models"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| {
                    let id = m["id"].as_str()?;
                    Some((
                        id.to_string(),
                        m["label"].as_str().unwrap_or(id).to_string(),
                    ))
                });
            n.post(Msg::Models(models.collect()));
        });
    }

    /// `GET /sessions/commands?cwd=` on its own thread: skills/commands before any session exists.
    pub fn fetch_commands_for_cwd(&self, cwd: &str) {
        let path = format!("/sessions/commands?cwd={}", model::url_encode(cwd));
        self.spawn(move |n| n.commands_at(&path));
    }

    fn commands(&self, id: &str) {
        self.commands_at(&format!("/sessions/{id}/commands"));
    }

    fn commands_at(&self, path: &str) {
        #[derive(serde::Deserialize)]
        struct Items {
            items: Vec<SlashItem>,
        }
        if let Ok(r) = self.client.get::<Items>(path) {
            self.post(Msg::Commands(r.items));
        }
    }

    /// Starts a daemon session with `text` as prompt (resuming the provider session when known), then follows it.
    pub fn start(
        &self,
        st: &GraphicStart,
        resume: Option<String>,
        model: Option<String>,
        text: String,
    ) {
        let (cwd, provider, effort, title) = (
            st.cwd.clone(),
            st.provider.clone(),
            st.effort.clone(),
            st.title.clone(),
        );
        self.starting.fetch_add(1, Ordering::AcqRel);
        self.spawn(move |n| {
            let id = n.create(&cwd, &provider, &effort, &title, resume, model, &text);
            n.starting.fetch_sub(1, Ordering::AcqRel);
            if let Some(id) = id {
                n.follow(&id);
            }
        });
    }

    /// `POST /sessions`; `Some(id)` once this view owns the new daemon session.
    #[allow(clippy::too_many_arguments)]
    fn create(
        &self,
        cwd: &str,
        provider: &str,
        effort: &Option<String>,
        title: &str,
        resume: Option<String>,
        model: Option<String>,
        text: &str,
    ) -> Option<String> {
        let fail = |e: String| {
            self.post(Msg::Failed(e, Retry::Send(text.to_string())));
            None
        };
        if let Some(g) = &self.gate {
            wait_flag(g);
        }
        if self.closed.load(Ordering::Acquire) {
            return None;
        }
        // Never two processes on one session: the previous daemon session of this view ends first.
        let old = self.live.lock().unwrap().take();
        if let Some(old) = old {
            self.cancel_now(&old);
        }
        let projects = match self.client.get::<List<Project>>("/projects") {
            Ok(p) => p.0.into_iter().map(|p| (p.id, p.path)).collect::<Vec<_>>(),
            Err(_) => Vec::new(),
        };
        let pid = model::project_for(&projects, cwd).unwrap_or("");
        let permission_mode = self
            .client
            .get::<Value>(&format!(
                "/sessions/launch-defaults?provider={}",
                model::url_encode(provider)
            ))
            .ok()
            .and_then(|defaults| defaults["permissionMode"].as_str().map(str::to_string))
            .unwrap_or_else(|| "default".to_string());
        let body = model::start_body(&StartArgs {
            project_id: pid,
            prompt: text,
            cwd,
            provider,
            model: model.as_deref(),
            effort: effort.as_deref(),
            permission_mode: &permission_mode,
            resume: resume.as_deref(),
            title,
        });
        let id = match self
            .client
            .send::<Value>(Method::Post, "/sessions", Some(&body))
        {
            Ok(v) => match v.get("id").and_then(Value::as_str) {
                Some(id) => id.to_string(),
                None => return fail("Démarrage impossible : réponse sans id".into()),
            },
            Err(e) => return fail(format!("Démarrage impossible : {e}")),
        };
        // `stop` sets `closed` before reading `live`: one of the two sides cancels this session.
        let mut live = self.live.lock().unwrap();
        if self.closed.load(Ordering::Acquire) {
            drop(live);
            self.cancel_now(&id);
            return None;
        }
        *live = Some(id.clone());
        drop(live);
        self.post(Msg::Started(id.clone()));
        Some(id)
    }

    /// `POST /sessions/:id/reply`; a gone session ends the local one so the retry starts a fresh one.
    pub fn reply(&self, id: &str, body: Value, retry: Retry) {
        let path = format!("/sessions/{id}/reply");
        self.spawn(move |n| {
            if let Err(e) = n.client.send::<Value>(Method::Post, &path, Some(&body)) {
                if e.is_not_found() || e.status() == Some(409) {
                    n.post(Msg::Done("gone".into()));
                }
                n.post(Msg::Failed(format!("Envoi impossible : {e}"), retry));
            }
        });
    }

    pub fn interrupt(&self, id: &str) {
        self.fire(format!("/sessions/{id}/interrupt"));
    }

    fn cancel_now(&self, id: &str) {
        let _ = self
            .client
            .send::<Value>(Method::Post, &format!("/sessions/{id}/cancel"), None);
    }

    /// Ends this view: cancels the daemon session (also one still being created) and stops the stream.
    /// The flag rises once no process of this view is left, so the caller can resume the session elsewhere.
    pub fn stop(&self) -> Arc<AtomicBool> {
        self.closed.store(true, Ordering::Release);
        self.stop_stream();
        let done = Arc::new(AtomicBool::new(false));
        let d = done.clone();
        self.spawn(move |n| {
            if let Some(g) = &n.gate {
                wait_flag(g);
            }
            let id = n.live.lock().unwrap().take();
            if let Some(id) = id {
                n.cancel_now(&id);
            }
            while n.starting.load(Ordering::Acquire) > 0 {
                std::thread::sleep(Duration::from_millis(50));
            }
            d.store(true, Ordering::Release);
            n.ctx.request_repaint();
        });
        done
    }

    fn fire(&self, path: String) {
        self.spawn(move |n| {
            let _ = n.client.send::<Value>(Method::Post, &path, None);
        });
    }

    pub fn stop_stream(&self) {
        self.stream_stop
            .lock()
            .unwrap()
            .store(true, Ordering::Relaxed);
    }

    /// Follows `GET /sessions/:id/stream` until `done`, the session is gone or `stop_stream`. A transport error
    /// reconnects with a backoff (the session may still run); only `done` or a 404 ends it.
    fn follow(&self, id: &str) {
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut g = self.stream_stop.lock().unwrap();
            g.store(true, Ordering::Relaxed);
            *g = stop.clone();
        }
        let (mut delivered, mut attempts) = (0usize, 0u32);
        while !stop.load(Ordering::Relaxed) {
            let end = match self.client.open_stream(&format!("/sessions/{id}/stream")) {
                Ok(r) => self.read_stream(r, &stop, &mut delivered),
                Err(e) if e.is_not_found() => Some("closed".to_string()),
                Err(_) => None,
            };
            let gone = || {
                let r = self.client.get::<Value>(&format!("/sessions/{id}"));
                r.is_err_and(|e| e.is_not_found())
            };
            if let Some(st) = end.or_else(|| gone().then(|| "closed".to_string())) {
                if !stop.load(Ordering::Relaxed) {
                    let mut live = self.live.lock().unwrap();
                    if live.as_deref() == Some(id) {
                        *live = None;
                    }
                    drop(live);
                    self.post(Msg::Done(st));
                }
                return;
            }
            attempts += 1;
            let until = std::time::Instant::now() + crate::realtime::backoff_delay(attempts);
            while std::time::Instant::now() < until && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    /// Reads one connection: `Some(status)` on `done`, `None` when it dropped (or `stop` was raised).
    fn read_stream(
        &self,
        reader: Box<dyn std::io::Read + Send>,
        stop: &AtomicBool,
        delivered: &mut usize,
    ) -> Option<String> {
        let mut reader = BufReader::new(reader);
        let (mut parser, mut buf, mut index) = (SseParser::default(), Vec::new(), 0usize);
        while !stop.load(Ordering::Relaxed) {
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) => return None,
                Ok(_) if buf.ends_with(b"\n") => {
                    let line = String::from_utf8_lossy(&buf).into_owned();
                    buf.clear();
                    let Some(v) = parser
                        .push_line(&line)
                        .and_then(|d| serde_json::from_str::<Value>(&d).ok())
                    else {
                        continue;
                    };
                    match v.get("type").and_then(Value::as_str) {
                        Some("event") => {
                            index += 1;
                            if let Some(e) = v.get("event") {
                                if is_fresh(delivered, index - 1) {
                                    self.post(Msg::Event(e.clone()));
                                }
                            }
                        }
                        Some("done") => {
                            let st = v.get("status").and_then(Value::as_str).unwrap_or("done");
                            return Some(st.to_string());
                        }
                        _ => {}
                    }
                }
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                    ) => {}
                Err(_) => return None,
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::is_fresh;

    #[test]
    fn replay_skips_delivered_events() {
        let mut d = 0;
        assert!(is_fresh(&mut d, 0) && is_fresh(&mut d, 1));
        // Reconnect: the log replays from the start.
        assert!(!is_fresh(&mut d, 0) && !is_fresh(&mut d, 1));
        assert!(is_fresh(&mut d, 2));
        assert_eq!(d, 3);
    }
}
