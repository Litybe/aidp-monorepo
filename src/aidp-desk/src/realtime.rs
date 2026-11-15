//! SSE: the daemon event stream (one thread) + per-session streams (one thread each, only while read).
use crate::api::client::Client;
use crate::api::keys::{self as k};
use crate::api::types::{BusEvent, GatewayStatus};
use crate::store::Store;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, ErrorKind};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const RECENT_CAPACITY: usize = 50;
pub const STREAM_CAPACITY: usize = 300;
pub const LINE_MAX_CHARS: usize = 600;
const BACKOFF_INITIAL: Duration = Duration::from_secs(1);
const BACKOFF_MAX: Duration = Duration::from_secs(30);
/// A single SSE line longer than this is a protocol error: reconnect.
const MAX_LINE: usize = 1 << 20;

/// Fixed-capacity ring: the oldest item leaves first.
#[derive(Debug, Clone)]
pub struct Ring<T> {
    cap: usize,
    q: VecDeque<T>,
}

impl<T> Ring<T> {
    pub fn new(cap: usize) -> Self {
        Ring {
            cap,
            q: VecDeque::with_capacity(cap.min(64)),
        }
    }
    pub fn push(&mut self, v: T) {
        if self.q.len() == self.cap {
            self.q.pop_front();
        }
        self.q.push_back(v);
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &T> {
        self.q.iter()
    }
}

// ---------- SSE framing ----------

/// Line-by-line SSE parser. The daemon sends `data:` lines only (no `id:`).
#[derive(Default)]
pub struct SseParser {
    data: String,
    has_data: bool,
}

impl SseParser {
    /// Feeds one line (with or without its newline); returns the event data when a blank line ends one.
    pub fn push_line(&mut self, line: &str) -> Option<String> {
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            let had = std::mem::take(&mut self.has_data);
            let data = std::mem::take(&mut self.data);
            return had.then_some(data);
        }
        if line.starts_with(':') {
            return None;
        }
        if let Some(rest) = line.strip_prefix("data") {
            let rest = rest.strip_prefix(':')?;
            if self.has_data {
                self.data.push('\n');
            }
            self.data.push_str(rest.strip_prefix(' ').unwrap_or(rest));
            self.has_data = true;
        }
        None
    }
}

/// Parses an event payload; `None` when `id`/`type` are missing or wrong.
pub fn parse_event(raw: &str) -> Option<BusEvent> {
    let v: Value = serde_json::from_str(raw).ok()?;
    let id = v.get("id")?.as_u64()?;
    let kind = v.get("type")?.as_str()?.to_string();
    Some(BusEvent {
        id,
        kind,
        ts: v.get("ts").and_then(Value::as_f64).unwrap_or(0.0),
        data: v.get("data").cloned().unwrap_or(Value::Null),
    })
}

/// Gap / replay logic of the stream: the daemon replays its ring after `?since=<last id>`.
pub struct GapTracker {
    pub last_id: u64,
    booted_ms: f64,
    ever_opened: bool,
    awaiting_first: bool,
}

pub struct Seen {
    /// The replay did not cover what was missed: refetch everything.
    pub gap: bool,
    /// Replayed events older than the app predate its first fetches: they change nothing.
    pub deliver: bool,
}

impl GapTracker {
    pub fn new(booted_ms: f64) -> Self {
        GapTracker {
            last_id: 0,
            booted_ms,
            ever_opened: false,
            awaiting_first: false,
        }
    }
    /// Daemon restarted: ids restart too.
    pub fn reset(&mut self) {
        self.last_id = 0;
    }
    /// A connection opened. After the first one, the first event must follow `last_id` directly.
    pub fn opened(&mut self, restarted: bool) {
        self.awaiting_first = self.ever_opened && !restarted;
        self.ever_opened = true;
    }
    /// `None` for an already seen id.
    pub fn on_event(&mut self, id: u64, ts: f64) -> Option<Seen> {
        if id <= self.last_id {
            return None;
        }
        let mut gap = false;
        if self.awaiting_first {
            self.awaiting_first = false;
            gap = id > self.last_id + 1;
        }
        self.last_id = id;
        Some(Seen {
            gap,
            deliver: ts == 0.0 || ts >= self.booted_ms,
        })
    }
}

pub fn backoff_delay(attempts: u32) -> Duration {
    let ms = BACKOFF_INITIAL.as_millis() as u64
        * 2u64.saturating_pow(attempts.saturating_sub(1).min(16));
    Duration::from_millis(ms).min(BACKOFF_MAX)
}

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}

// ---------- invalidation rules (port of realtime/invalidation.ts) ----------

pub struct Rule {
    /// Exact type (`ticket.status`) or prefix pattern (`ticket.*`); every matching rule applies.
    pub pattern: &'static str,
    pub keys: fn(&BusEvent) -> Vec<String>,
}

fn data_key(e: &BusEvent) -> Option<&str> {
    e.data
        .get("key")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}
fn flow_of(e: &BusEvent) -> Vec<String> {
    data_key(e)
        .map(|key| vec![k::flow(key)])
        .unwrap_or_default()
}
fn ticket_of(e: &BusEvent) -> Vec<String> {
    match data_key(e) {
        Some(key) => {
            let mut v = vec![k::TICKET_LIST.to_string()];
            v.extend(k::ticket_keys(key));
            v
        }
        None => vec![k::TICKETS.into()],
    }
}
macro_rules! always {
    ($($k:expr),+) => { |_: &BusEvent| vec![$($k.to_string()),+] };
}

pub const RULES: &[Rule] = &[
    Rule {
        pattern: "flow.*",
        keys: always!(k::FLOWS),
    },
    Rule {
        pattern: "flow.*",
        keys: flow_of,
    },
    Rule {
        pattern: "flow.*",
        keys: ticket_of,
    },
    Rule {
        pattern: "flow.waiting_you",
        keys: always!(k::INBOX),
    },
    Rule {
        pattern: "flow.ended",
        keys: always!(k::INBOX),
    },
    Rule {
        pattern: "doctor.incident",
        keys: flow_of,
    },
    Rule {
        pattern: "ticket.*",
        keys: ticket_of,
    },
    Rule {
        pattern: "ticket.status",
        keys: flow_of,
    },
    Rule {
        pattern: "gateway.rate_limit",
        keys: always!(k::BUDGET, k::GATEWAY_STATUS),
    },
    Rule {
        pattern: "dispatcher.*",
        keys: always!(k::DISPATCHER, k::BUDGET),
    },
    Rule {
        pattern: "session.*",
        keys: always!(k::SESSIONS, k::GATEWAY_STATUS),
    },
    Rule {
        pattern: "session.started",
        keys: always!(k::INBOX),
    },
    Rule {
        pattern: "session.question",
        keys: always!(k::INBOX),
    },
    Rule {
        pattern: "session.answered",
        keys: always!(k::INBOX),
    },
    Rule {
        pattern: "session.ended",
        keys: always!(k::INBOX, k::BUDGET, k::USAGE, k::TICKETS),
    },
    Rule {
        pattern: "session.queued",
        keys: always!(k::QUEUE),
    },
    Rule {
        pattern: "session.dequeued",
        keys: always!(k::QUEUE),
    },
    Rule {
        pattern: "sessions.purged",
        keys: always!(k::SESSIONS, k::INBOX),
    },
    Rule {
        pattern: "pr.*",
        keys: always!(k::PRS, k::TICKET_PR),
    },
    Rule {
        pattern: "pr.attention",
        keys: always!(k::INBOX),
    },
    Rule {
        pattern: "pr.attention_read",
        keys: always!(k::INBOX),
    },
    Rule {
        pattern: "pr.inbox_changed",
        keys: always!(k::INBOX),
    },
    Rule {
        pattern: "pr.merged",
        keys: always!(k::TICKETS),
    },
    Rule {
        pattern: "automation.*",
        keys: always!(k::AUTOMATIONS, k::INBOX),
    },
    Rule {
        pattern: "run.*",
        keys: always!(k::RUNS),
    },
    Rule {
        pattern: "run.waiting_gate",
        keys: always!(k::INBOX),
    },
    Rule {
        pattern: "worktree.*",
        keys: always!(k::WORKTREES),
    },
    Rule {
        pattern: "unity.*",
        keys: always!(k::UNITY),
    },
    Rule {
        pattern: "memory.*",
        keys: |e| {
            if e.kind == "memory.model" {
                vec![]
            } else {
                vec![k::MEMORY.to_string()]
            }
        },
    },
    Rule {
        pattern: "settings.changed",
        keys: always!(k::SETTINGS, k::BUDGET, k::DISPATCHER),
    },
    Rule {
        pattern: "preset.saved",
        keys: always!(k::PRESETS),
    },
];

fn matches(pattern: &str, kind: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => kind.starts_with(prefix),
        None => pattern == kind,
    }
}

/// Deduplicated keys an event invalidates (empty for an unknown type, `overflow` included).
pub fn keys_for_event(e: &BusEvent) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in RULES.iter().filter(|r| matches(r.pattern, &e.kind)) {
        for key in (r.keys)(e) {
            if !out.contains(&key) {
                out.push(key);
            }
        }
    }
    out
}

// ---------- daemon event stream ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Connecting,
    Open,
    Reconnecting,
    Unreachable,
}

enum Msg {
    Phase(Phase, u32),
    Event(BusEvent),
    Resync,
}

#[derive(Default)]
struct Ctl {
    stop: AtomicBool,
    /// Bumped on token change: the running connection is dropped.
    generation: AtomicU32,
    kick: Mutex<bool>,
    cv: Condvar,
}

impl Ctl {
    fn wake(&self) {
        *self.kick.lock().unwrap() = true;
        self.cv.notify_all();
    }
    /// Sleeps up to `d`, or until woken. True when woken early by a kick.
    fn sleep(&self, d: Duration) -> bool {
        let g = self.kick.lock().unwrap();
        let (mut g, _) = self
            .cv
            .wait_timeout_while(g, d, |kicked| {
                !*kicked && !self.stop.load(Ordering::Relaxed)
            })
            .unwrap();
        std::mem::take(&mut *g)
    }
}

/// Keys to invalidate for a drained batch of events, each once.
fn batch_keys(events: &[BusEvent]) -> std::collections::BTreeSet<String> {
    events.iter().flat_map(keys_for_event).collect()
}

pub struct Realtime {
    rx: Receiver<Msg>,
    ctl: Arc<Ctl>,
    pub phase: Phase,
    pub attempts: u32,
    /// Last events, for diagnostics (bounded).
    pub recent: Ring<BusEvent>,
    /// Events delivered since the last `take_fresh` (the app turns some into notifications).
    fresh: Vec<BusEvent>,
}

impl Realtime {
    pub fn take_fresh(&mut self) -> Vec<BusEvent> {
        std::mem::take(&mut self.fresh)
    }

    pub fn start(client: Client, ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        let ctl = Arc::new(Ctl::default());
        let c2 = ctl.clone();
        std::thread::spawn(move || run_stream(client, ctx, tx, c2));
        Realtime {
            rx,
            ctl,
            phase: Phase::Connecting,
            attempts: 0,
            recent: Ring::new(RECENT_CAPACITY),
            fresh: Vec::new(),
        }
    }

    /// Applies what the stream thread reported to the store (UI thread, once per frame).
    pub fn poll(&mut self, store: &mut Store) {
        let mut batch = Vec::new();
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Phase(p, attempts) => {
                    if p == Phase::Open && self.phase != Phase::Open {
                        store.invalidate_errors();
                    }
                    self.phase = p;
                    self.attempts = attempts;
                }
                Msg::Event(e) => {
                    batch.push(e.clone());
                    self.fresh.push(e.clone());
                    self.recent.push(e);
                }
                Msg::Resync => store.invalidate_all(),
            }
        }
        for key in batch_keys(&batch) {
            store.invalidate(&key);
        }
    }

    /// Skips the remaining backoff ("Réessayer").
    pub fn retry_now(&self) {
        self.ctl.wake();
    }

    /// Token or URL changed: drop the connection and start again.
    pub fn restart(&self) {
        self.ctl.generation.fetch_add(1, Ordering::Relaxed);
        self.ctl.wake();
    }
}

impl Drop for Realtime {
    fn drop(&mut self) {
        self.ctl.stop.store(true, Ordering::Relaxed);
        self.ctl.wake();
    }
}

fn run_stream(client: Client, ctx: egui::Context, tx: Sender<Msg>, ctl: Arc<Ctl>) {
    let send = |m: Msg| {
        let _ = tx.send(m);
        ctx.request_repaint();
    };
    let mut tracker = GapTracker::new(now_ms());
    let mut started_at: Option<String> = None;
    let mut attempts = 0u32;
    while !ctl.stop.load(Ordering::Relaxed) {
        let generation = ctl.generation.load(Ordering::Relaxed);
        let failure = (|| {
            // The probe proves the daemon answers; its startedAt reveals a restart.
            let status = client
                .get::<GatewayStatus>("/gateway/status")
                .map_err(|e| {
                    if e.is_unreachable() {
                        Phase::Unreachable
                    } else {
                        Phase::Reconnecting
                    }
                })?;
            let restarted = started_at
                .as_deref()
                .is_some_and(|s| s != status.started_at);
            started_at = Some(status.started_at);
            if restarted {
                tracker.reset();
                send(Msg::Resync);
            }
            let es = if client.has_token() {
                let v: Value = client
                    .send(crate::api::client::Method::Post, "/events/token", None)
                    .map_err(|_| Phase::Reconnecting)?;
                v.get("token")
                    .and_then(Value::as_str)
                    .map(|t| format!("&es={t}"))
            } else {
                None
            };
            let reader = client
                .open_stream(&format!(
                    "/events?since={}{}",
                    tracker.last_id,
                    es.unwrap_or_default()
                ))
                .map_err(|_| Phase::Reconnecting)?;
            tracker.opened(restarted);
            attempts = 0;
            send(Msg::Phase(Phase::Open, 0));
            read_events(reader, &mut tracker, &send, &ctl, generation);
            Err(Phase::Reconnecting)
        })();
        let Err(phase): Result<(), Phase> = failure else {
            continue;
        };
        if ctl.stop.load(Ordering::Relaxed) {
            return;
        }
        if ctl.generation.load(Ordering::Relaxed) != generation {
            attempts = 0; // token changed: reconnect now
            continue;
        }
        attempts += 1;
        send(Msg::Phase(phase, attempts));
        ctl.sleep(backoff_delay(attempts));
    }
}

fn read_events(
    reader: Box<dyn std::io::Read + Send>,
    tracker: &mut GapTracker,
    send: &impl Fn(Msg),
    ctl: &Ctl,
    generation: u32,
) {
    let mut reader = BufReader::new(reader);
    let mut parser = SseParser::default();
    let mut buf = Vec::new();
    let superseded =
        || ctl.stop.load(Ordering::Relaxed) || ctl.generation.load(Ordering::Relaxed) != generation;
    loop {
        if superseded() {
            return;
        }
        let read = reader.read_until(b'\n', &mut buf);
        // A blocked read may return after stop/restart: drop what it brought.
        if superseded() {
            return;
        }
        match read {
            Ok(0) => return,
            Ok(_) if buf.ends_with(b"\n") => {
                let line = String::from_utf8_lossy(&buf).into_owned();
                buf.clear();
                let Some(data) = parser.push_line(&line) else {
                    continue;
                };
                let Some(ev) = parse_event(&data) else {
                    continue;
                };
                let Some(seen) = tracker.on_event(ev.id, ev.ts) else {
                    continue;
                };
                if seen.gap {
                    send(Msg::Resync);
                }
                if seen.deliver {
                    send(Msg::Event(ev));
                }
            }
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) => {}
            Err(_) => return,
        }
        if buf.len() > MAX_LINE {
            return;
        }
    }
}

// ---------- per-session stream ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Text,
    Tool,
    Question,
    Result,
    Done,
}

#[derive(Clone, Debug)]
pub struct StreamLine {
    pub kind: LineKind,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamStatus {
    Open,
    Ended,
    Unavailable,
}

pub fn clip(text: &str) -> String {
    if text.chars().count() > LINE_MAX_CHARS {
        let mut s: String = text.chars().take(LINE_MAX_CHARS).collect();
        s.push('…');
        s
    } else {
        text.to_string()
    }
}

/// Longest tool summary on one feed line.
const TOOL_SUMMARY_CHARS: usize = 100;
const TOOL_ARG_KEYS: [&str; 8] = [
    "file_path",
    "command",
    "pattern",
    "path",
    "url",
    "description",
    "prompt",
    "query",
];

/// One line for a tool call: `Read · src/a.ts` (first known argument, whitespace folded, clipped).
pub fn summarise_tool(name: &str, input: Option<&Value>) -> String {
    let arg = input.and_then(|i| {
        TOOL_ARG_KEYS
            .iter()
            .find_map(|k| i.get(k).and_then(Value::as_str).filter(|v| !v.is_empty()))
    });
    let Some(arg) = arg else {
        return name.to_string();
    };
    let v = arg.split_whitespace().collect::<Vec<_>>().join(" ");
    if v.chars().count() > TOOL_SUMMARY_CHARS {
        let cut: String = v.chars().take(TOOL_SUMMARY_CHARS).collect();
        format!("{name} · {cut}…")
    } else {
        format!("{name} · {v}")
    }
}

/// Turns one session event (stream-json as the daemon forwards it) into display lines.
pub fn lines_of_event(data: &Value) -> Vec<(LineKind, String)> {
    let s = |v: &Value, f: &str| v.get(f).and_then(Value::as_str).map(str::to_string);
    match data.get("type").and_then(Value::as_str) {
        Some("done") => vec![(
            LineKind::Done,
            format!(
                "session terminée ({})",
                s(data, "status").unwrap_or("?".into())
            ),
        )],
        Some("result") => s(data, "result")
            .filter(|r| !r.is_empty())
            .map(|r| vec![(LineKind::Result, clip(&r))])
            .unwrap_or_default(),
        Some("assistant") => {
            let Some(blocks) = data.pointer("/message/content").and_then(Value::as_array) else {
                return vec![];
            };
            blocks
                .iter()
                .filter_map(|b| match b.get("type").and_then(Value::as_str) {
                    Some("text") => s(b, "text")
                        .filter(|t| !t.is_empty())
                        .map(|t| (LineKind::Text, clip(&t))),
                    Some("tool_use") => {
                        let name = s(b, "name").unwrap_or("outil".into());
                        if name == "AskUserQuestion" {
                            Some((LineKind::Question, name))
                        } else {
                            Some((LineKind::Tool, summarise_tool(&name, b.get("input"))))
                        }
                    }
                    _ => None,
                })
                .collect()
        }
        _ => s(data, "text")
            .filter(|t| !t.is_empty())
            .map(|t| vec![(LineKind::Text, clip(&t))])
            .unwrap_or_default(),
    }
}

struct StreamInner {
    ring: Ring<StreamLine>,
    next_id: u64,
    status: StreamStatus,
    /// UNIX ms of the newest event (the daemon `ts`, else the receive time).
    last_event_at: Option<f64>,
    /// Kind of the last line of the last event (`None`: it showed no line).
    last_kind: Option<LineKind>,
}

/// Follows `GET /api/sessions/{id}/stream`: last 300 lines of 600 chars. Dropping it stops the thread.
pub struct SessionStream {
    inner: Arc<Mutex<StreamInner>>,
    stop: Arc<AtomicBool>,
}

impl SessionStream {
    pub fn open(client: Client, ctx: egui::Context, session_id: &str) -> Self {
        let inner = Arc::new(Mutex::new(StreamInner {
            ring: Ring::new(STREAM_CAPACITY),
            next_id: 0,
            status: StreamStatus::Open,
            last_event_at: None,
            last_kind: None,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let (i2, s2, path) = (
            inner.clone(),
            stop.clone(),
            format!("/sessions/{session_id}/stream"),
        );
        std::thread::spawn(move || {
            let end = |status| {
                let mut g = i2.lock().unwrap();
                g.status = if status == StreamStatus::Unavailable && g.next_id > 0 {
                    StreamStatus::Ended
                } else {
                    status
                };
                ctx.request_repaint();
            };
            let Ok(reader) = client.open_stream(&path) else {
                return end(StreamStatus::Unavailable);
            };
            let mut reader = BufReader::new(reader);
            let (mut parser, mut buf) = (SseParser::default(), Vec::new());
            while !s2.load(Ordering::Relaxed) {
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) => return end(StreamStatus::Ended),
                    Ok(_) if buf.ends_with(b"\n") => {
                        let line = String::from_utf8_lossy(&buf).into_owned();
                        buf.clear();
                        let Some(v) = parser
                            .push_line(&line)
                            .and_then(|d| serde_json::from_str::<Value>(&d).ok())
                        else {
                            continue;
                        };
                        let lines = lines_of_event(&v);
                        let done = lines.iter().any(|l| l.0 == LineKind::Done);
                        let at = v
                            .get("ts")
                            .and_then(Value::as_f64)
                            .unwrap_or_else(crate::format::now_ms);
                        let mut g = i2.lock().unwrap();
                        g.last_event_at = Some(g.last_event_at.map_or(at, |p| p.max(at)));
                        g.last_kind = lines.last().map(|l| l.0);
                        for (kind, text) in lines {
                            g.ring.push(StreamLine { kind, text });
                        }
                        drop(g);
                        ctx.request_repaint_after(Duration::from_millis(300));
                        if done {
                            return end(StreamStatus::Ended);
                        }
                    }
                    Ok(_) => {}
                    Err(e)
                        if matches!(
                            e.kind(),
                            ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                        ) => {}
                    Err(_) => return end(StreamStatus::Unavailable),
                }
            }
        });
        SessionStream { inner, stop }
    }

    pub fn lines(&self) -> Vec<StreamLine> {
        self.inner.lock().unwrap().ring.iter().cloned().collect()
    }
    pub fn last_line(&self) -> Option<StreamLine> {
        self.inner.lock().unwrap().ring.iter().next_back().cloned()
    }
    pub fn status(&self) -> StreamStatus {
        self.inner.lock().unwrap().status
    }
    pub fn last_event_at(&self) -> Option<f64> {
        self.inner.lock().unwrap().last_event_at
    }
    pub fn last_kind(&self) -> Option<LineKind> {
        self.inner.lock().unwrap().last_kind
    }
}

impl Drop for SessionStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Streams of the sessions a page reads this frame; the others are closed at `sweep()`.
pub struct Streams {
    client: Client,
    ctx: egui::Context,
    map: HashMap<String, (SessionStream, bool)>,
}

impl Streams {
    pub fn new(client: Client, ctx: egui::Context) -> Self {
        Streams {
            client,
            ctx,
            map: HashMap::new(),
        }
    }
    /// Opens the stream on first use; reading it each frame keeps it alive.
    pub fn get(&mut self, session_id: &str) -> &SessionStream {
        let (client, ctx) = (&self.client, &self.ctx);
        let e = self.map.entry(session_id.to_string()).or_insert_with(|| {
            (
                SessionStream::open(client.clone(), ctx.clone(), session_id),
                true,
            )
        });
        e.1 = true;
        &e.0
    }
    /// End of frame: drops the streams nobody read.
    pub fn sweep(&mut self) {
        self.map.retain(|_, e| std::mem::take(&mut e.1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(kind: &str, data: Value) -> BusEvent {
        BusEvent {
            id: 1,
            kind: kind.into(),
            ts: 0.0,
            data,
        }
    }

    #[test]
    fn batch_dedupes_keys() {
        let e = ev("ticket.status", serde_json::json!({"key":"K-1"}));
        let one = batch_keys(std::slice::from_ref(&e));
        assert!(!one.is_empty());
        assert_eq!(batch_keys(&[e.clone(), e.clone(), e]), one);
    }

    #[test]
    fn superseded_reader_drops_events() {
        // The reader is superseded (restart) while its read is blocked, then delivers an event.
        struct RestartOnRead(Arc<Ctl>, &'static [u8]);
        impl std::io::Read for RestartOnRead {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                self.0.generation.fetch_add(1, Ordering::Relaxed);
                let n = self.1.len().min(out.len());
                out[..n].copy_from_slice(&self.1[..n]);
                self.1 = &self.1[n..];
                Ok(n)
            }
        }
        let ctl = Arc::new(Ctl::default());
        let line = b"data: {\"id\":4,\"type\":\"ticket.status\",\"ts\":12,\"data\":{}}\n\n";
        let got = std::cell::Cell::new(0);
        let mut t = GapTracker::new(0.0);
        t.opened(false);
        read_events(
            Box::new(RestartOnRead(ctl.clone(), line)),
            &mut t,
            &|_| got.set(got.get() + 1),
            &ctl,
            0,
        );
        assert_eq!(got.get(), 0);
    }

    #[test]
    fn sse_frames() {
        let mut p = SseParser::default();
        assert_eq!(p.push_line(": keepalive\n"), None);
        assert_eq!(p.push_line("data: {\"a\":1}\n"), None);
        assert_eq!(p.push_line("\r\n"), Some("{\"a\":1}".into()));
        assert_eq!(p.push_line("\n"), None, "blank line without data");
        p.push_line("event: x");
        p.push_line("data:one");
        p.push_line("data: two");
        assert_eq!(p.push_line(""), Some("one\ntwo".into()));
    }

    #[test]
    fn event_parsing() {
        let e =
            parse_event(r#"{"id":4,"type":"ticket.status","ts":12,"data":{"key":"K-1"}}"#).unwrap();
        assert_eq!((e.id, e.kind.as_str(), e.ts), (4, "ticket.status", 12.0));
        assert!(parse_event(r#"{"type":"x"}"#).is_none());
        assert!(parse_event("nope").is_none());
    }

    #[test]
    fn gap_detection() {
        let mut t = GapTracker::new(100.0);
        t.opened(false);
        assert!(
            !t.on_event(1, 0.0).unwrap().gap,
            "first connection: never a gap"
        );
        assert!(t.on_event(1, 0.0).is_none(), "duplicate");
        t.on_event(2, 500.0).unwrap();
        t.opened(false);
        let s = t.on_event(5, 500.0).unwrap();
        assert!(s.gap && s.deliver);
        t.opened(false);
        assert!(!t.on_event(6, 50.0).unwrap().gap, "contiguous after reopen");
        t.opened(false);
        t.on_event(7, 0.0);
        t.reset();
        t.opened(true);
        let s = t.on_event(1, 50.0).unwrap();
        assert!(
            !s.gap && !s.deliver,
            "restart: no gap, old event not delivered"
        );
    }

    #[test]
    fn backoff() {
        let s: Vec<u64> = (1..=7).map(|a| backoff_delay(a).as_secs()).collect();
        assert_eq!(s, vec![1, 2, 4, 8, 16, 30, 30]);
    }

    #[test]
    fn rules() {
        let mut ks = keys_for_event(&ev("ticket.status", serde_json::json!({"key":"K-1"})));
        ks.sort();
        assert_eq!(
            ks,
            vec![
                "flow/K-1",
                "tickets/cost/K-1",
                "tickets/list",
                "tickets/one/K-1",
                "tickets/pr/K-1"
            ]
        );
        assert_eq!(
            keys_for_event(&ev("ticket.created", Value::Null)),
            vec!["tickets"]
        );
        let ended = keys_for_event(&ev("session.ended", Value::Null));
        for want in [
            "sessions",
            "gateway/status",
            "inbox",
            "budget",
            "usage",
            "tickets",
        ] {
            assert!(ended.iter().any(|k| k == want), "{want}");
        }
        assert!(keys_for_event(&ev("memory.model", Value::Null)).is_empty());
        assert_eq!(
            keys_for_event(&ev("memory.added", Value::Null)),
            vec!["memory"]
        );
        assert!(keys_for_event(&ev("overflow", Value::Null)).is_empty());
        assert_eq!(
            keys_for_event(&ev("flow.ended", serde_json::json!({"key":"A"})))
                .iter()
                .filter(|k| *k == "inbox")
                .count(),
            1
        );
    }

    #[test]
    fn prefix_covers() {
        use crate::api::keys::covers;
        assert!(covers("budget", "budget/dispatcher") && covers("", "x") && covers("a/b", "a/b"));
        assert!(!covers("memory", "memory-model") && !covers("tickets/list", "tickets"));
    }

    #[test]
    fn stream_lines() {
        let long = "é".repeat(700);
        let v = serde_json::json!({"type":"assistant","message":{"content":[
            {"type":"text","text":long},{"type":"tool_use","name":"Bash"},{"type":"tool_use","name":"AskUserQuestion"}]}});
        let l = lines_of_event(&v);
        assert_eq!(l.len(), 3);
        assert_eq!(l[0].1.chars().count(), LINE_MAX_CHARS + 1);
        assert_eq!((l[1].0, l[2].0), (LineKind::Tool, LineKind::Question));
        assert_eq!(
            lines_of_event(&serde_json::json!({"type":"done","status":"ok"}))[0].0,
            LineKind::Done
        );
    }

    #[test]
    fn ring_is_bounded() {
        let mut r = Ring::new(3);
        (0..10).for_each(|i| r.push(i));
        assert_eq!(r.iter().copied().collect::<Vec<_>>(), vec![7, 8, 9]);
    }
}
