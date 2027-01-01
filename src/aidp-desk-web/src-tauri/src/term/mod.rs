//! Desk terminals: one alacritty grid per instance, fed by a local PTY (ConPTY) or a daemon-hosted
//! PTY (SSE). The webview only draws the frames pushed through a `Channel` (<= 60/s, only when dirty).
mod grid;
mod input_body;
mod keys;
pub(crate) mod remote;
mod resize_body;
mod select_kind;
mod select_phase;
mod wire_event;

use self::input_body::InputBody;
use self::resize_body::ResizeBody;
use self::select_kind::SelectKind;
use self::select_phase::SelectPhase;
use crate::desk_error::DeskError;
use crate::DeskConfig;
use aidp_api_types::models::constants::host_auth::HOST_AUTH_ENV;
use alacritty_terminal::event::{Event, EventListener, OnResize, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg, Notifier};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{self, viewport_to_point, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi;
use alacritty_terminal::Term;
use serde::Serialize;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::State;

const SCROLLBACK: usize = 10_000;
/// (cols, rows) of a terminal before its page reports its size.
const DEFAULT_SIZE: (u16, u16) = (100, 30);
const FRAME_INTERVAL: Duration = Duration::from_millis(16);
/// Consecutive 5 s read timeouts (~30 s) after which a remote stream is reopened.
const STREAM_SILENCE_READS: u32 = 6;

/// Colour capabilities announced to the child (ConPTY sets none): a provider value still wins.
const COLOR_ENV: [(&str, &str); 3] = [
    ("TERM", "xterm-256color"),
    ("COLORTERM", "truecolor"),
    ("FORCE_COLOR", "3"),
];
/// Blanked with the host login variables: the nested-session marker and the colour opt-out.
const BLANKED_EXTRA: [&str; 2] = ["CLAUDECODE", "NO_COLOR"];

/// Environment of a terminal child: the given one, colour defaults, host auth blanked.
pub fn child_env(mut env: HashMap<String, String>) -> HashMap<String, String> {
    for (name, value) in COLOR_ENV {
        env.entry(name.into()).or_insert_with(|| value.into());
    }
    for name in HOST_AUTH_ENV.into_iter().chain(BLANKED_EXTRA) {
        env.entry(name.into()).or_default();
    }
    env
}

enum RemoteCmd {
    Input(Vec<u8>),
    Resize(u16, u16),
}

#[derive(Clone)]
enum Writer {
    Local(EventLoopSender),
    Remote(mpsc::Sender<RemoteCmd>),
}

impl Writer {
    fn write(&self, bytes: Vec<u8>) {
        match self {
            Writer::Local(tx) => {
                let _ = tx.send(Msg::Input(Cow::Owned(bytes)));
            }
            Writer::Remote(tx) => {
                let _ = tx.send(RemoteCmd::Input(bytes));
            }
        }
    }

    fn resize(&self, cols: u16, rows: u16) {
        match self {
            Writer::Local(tx) => Notifier(tx.clone()).on_resize(window_size(cols, rows)),
            Writer::Remote(tx) => {
                let _ = tx.send(RemoteCmd::Resize(cols, rows));
            }
        }
    }
}

/// The PTY size of a grid, with the nominal cell of 8x16 pixels.
fn window_size(cols: u16, rows: u16) -> WindowSize {
    WindowSize {
        num_lines: rows,
        num_cols: cols,
        cell_width: 8,
        cell_height: 16,
    }
}

/// Grid size in cells (what `Term` needs from a size).
struct Dim {
    cols: usize,
    rows: usize,
}

impl Dimensions for Dim {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

struct Meta {
    exit: Option<i32>,
    title: Option<String>,
    dead: bool,
    /// (cols, rows) of the grid.
    size: (u16, u16),
    /// Why the last keystrokes or resize did not reach a remote terminal.
    lost: Option<String>,
}

impl Default for Meta {
    fn default() -> Self {
        Meta {
            exit: None,
            title: None,
            dead: false,
            size: DEFAULT_SIZE,
            lost: None,
        }
    }
}

/// "Something changed" flag the frame pump sleeps on (no polling).
struct Dirty {
    flag: AtomicBool,
    lock: Mutex<()>,
    wake: Condvar,
}

impl Dirty {
    fn new() -> Arc<Dirty> {
        Arc::new(Dirty {
            flag: AtomicBool::new(true),
            lock: Mutex::new(()),
            wake: Condvar::new(),
        })
    }

    fn set(&self) {
        self.flag.store(true, Ordering::Release);
        drop(self.lock.lock());
        self.wake.notify_all();
    }

    /// True once flagged (flag cleared); false after `timeout` without a flag.
    fn wait(&self, timeout: Duration) -> bool {
        let Ok(g) = self.lock.lock() else {
            return false;
        };
        if !self.flag.load(Ordering::Acquire) {
            let _ = self.wake.wait_timeout(g, timeout);
        }
        self.flag.swap(false, Ordering::AcqRel)
    }
}

struct Proxy {
    meta: Arc<Mutex<Meta>>,
    dirty: Arc<Dirty>,
    writer: Arc<OnceLock<Writer>>,
}

impl EventListener for Proxy {
    fn send_event(&self, e: Event) {
        match e {
            Event::Title(t) => {
                if let Ok(mut m) = self.meta.lock() {
                    m.title = Some(t);
                }
            }
            Event::ChildExit(c) => {
                if let Ok(mut m) = self.meta.lock() {
                    m.exit = Some(c);
                }
            }
            Event::Exit => {
                if let Ok(mut m) = self.meta.lock() {
                    m.dead = true;
                }
            }
            // Replies to terminal queries (cursor position...) go back to the child.
            Event::PtyWrite(s) => {
                if let Some(w) = self.writer.get() {
                    w.write(s.into_bytes());
                }
                return;
            }
            Event::Wakeup => {}
            _ => return,
        }
        self.dirty.set();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    cols: u16,
    rows: u16,
    lines: Vec<Vec<grid::Run>>,
    cursor: Option<grid::Cursor>,
    /// Lines scrolled back from the bottom (0 = live).
    offset: usize,
    title: Option<String>,
    exit: Option<i32>,
    dead: bool,
    selected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    lost: Option<String>,
}

/// Posts the pending keystrokes and size; both are tried, the first failure is returned.
fn post_batch(
    api: &remote::Api,
    id: &str,
    input: &[u8],
    size: Option<(u16, u16)>,
) -> Result<(), DeskError> {
    let mut sent = Ok(());
    if !input.is_empty() {
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD.encode(input);
        let body = serde_json::to_value(InputBody { b64 })?;
        sent = api
            .call("POST", &format!("/terminals/{id}/input"), Some(&body))
            .map(drop);
    }
    if let Some((cols, rows)) = size {
        let body = serde_json::to_value(ResizeBody { cols, rows })?;
        let resized = api
            .call("POST", &format!("/terminals/{id}/resize"), Some(&body))
            .map(drop);
        sent = sent.and(resized);
    }
    sent
}

/// Shows a failed send in the next frames; a later success clears it.
fn record_send(meta: &Mutex<Meta>, dirty: &Dirty, sent: Result<(), DeskError>) {
    let lost = sent.err().map(|error| error.to_string());
    if let Ok(mut m) = meta.lock() {
        if m.lost != lost {
            m.lost = lost;
            dirty.set();
        }
    }
}

pub struct Inst {
    term: Arc<FairMutex<Term<Proxy>>>,
    writer: Writer,
    meta: Arc<Mutex<Meta>>,
    dirty: Arc<Dirty>,
    stop: Arc<AtomicBool>,
    /// Daemon id and client of a remote terminal.
    remote: Option<(String, remote::Api)>,
}

impl Drop for Inst {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn new_term(proxy: Proxy) -> Arc<FairMutex<Term<Proxy>>> {
    let config = term::Config {
        scrolling_history: SCROLLBACK,
        ..Default::default()
    };
    Arc::new(FairMutex::new(Term::new(
        config,
        &Dim {
            cols: DEFAULT_SIZE.0.into(),
            rows: DEFAULT_SIZE.1.into(),
        },
        proxy,
    )))
}

impl Inst {
    /// Local shell in a ConPTY (a pty elsewhere); `cwd` ignored when it is not a directory.
    fn new_local(cwd: &str, program: String, args: Vec<String>) -> std::io::Result<Arc<Inst>> {
        let win = window_size(DEFAULT_SIZE.0, DEFAULT_SIZE.1);
        let opts = tty::Options {
            shell: Some(tty::Shell::new(program, args)),
            working_directory: Some(Path::new(cwd).to_path_buf()).filter(|p| p.is_dir()),
            env: child_env(HashMap::new()),
            ..Default::default()
        };
        let pty = tty::new(&opts, win, 0)?;
        let meta = Arc::new(Mutex::new(Meta::default()));
        let dirty = Dirty::new();
        let cell = Arc::new(OnceLock::new());
        let proxy = || Proxy {
            meta: meta.clone(),
            dirty: dirty.clone(),
            writer: cell.clone(),
        };
        let term = new_term(proxy());
        let el = EventLoop::new(term.clone(), proxy(), pty, false, false)?;
        let writer = Writer::Local(el.channel());
        let _ = cell.set(writer.clone());
        el.spawn();
        Ok(Arc::new(Inst {
            term,
            writer,
            meta,
            dirty,
            stop: Arc::new(AtomicBool::new(false)),
            remote: None,
        }))
    }

    /// Follows an existing daemon PTY: SSE reader + coalescing HTTP writer threads.
    fn new_remote(api: remote::Api, id: String) -> Arc<Inst> {
        let meta = Arc::new(Mutex::new(Meta::default()));
        let dirty = Dirty::new();
        let cell = Arc::new(OnceLock::new());
        let term = new_term(Proxy {
            meta: meta.clone(),
            dirty: dirty.clone(),
            writer: cell.clone(),
        });
        let (tx, rx) = mpsc::channel::<RemoteCmd>();
        let _ = cell.set(Writer::Remote(tx.clone()));
        let stop = Arc::new(AtomicBool::new(false));

        // Writer: consecutive keystrokes become a single POST.
        {
            let (api, id, meta, dirty) = (api.clone(), id.clone(), meta.clone(), dirty.clone());
            std::thread::spawn(move || {
                while let Ok(first) = rx.recv() {
                    let (mut buf, mut size) = (Vec::new(), None);
                    let mut take = |c: RemoteCmd| match c {
                        RemoteCmd::Input(b) => buf.extend_from_slice(&b),
                        RemoteCmd::Resize(c, r) => size = Some((c, r)),
                    };
                    take(first);
                    while let Ok(next) = rx.try_recv() {
                        take(next);
                    }
                    record_send(&meta, &dirty, post_batch(&api, &id, &buf, size));
                }
            });
        }

        // Reader: SSE chunks -> ANSI processor; reconnects until stopped or the child exits.
        {
            let (api, id, term, meta, dirty, stop) = (
                api.clone(),
                id.clone(),
                term.clone(),
                meta.clone(),
                dirty.clone(),
                stop.clone(),
            );
            std::thread::spawn(move || {
                let fatal = |meta: &Mutex<Meta>| {
                    if let Ok(mut m) = meta.lock() {
                        m.dead = true;
                    }
                    dirty.set();
                };
                // The daemon replays the scrollback on every subscription.
                while !stop.load(Ordering::Relaxed) {
                    let stream = match api.open_stream(&format!("/terminals/{id}/stream")) {
                        Ok(s) => s,
                        Err(remote::StreamErr::Fatal) => return fatal(&meta),
                        Err(remote::StreamErr::Retry) => {
                            std::thread::sleep(Duration::from_secs(1));
                            continue;
                        }
                    };
                    let mut proc: ansi::Processor = ansi::Processor::new();
                    ansi::Handler::reset_state(&mut *term.lock());
                    dirty.set();
                    let mut reader = BufReader::new(stream);
                    let (mut parser, mut line) = (remote::SseParser::default(), String::new());
                    let mut timeouts = 0u32;
                    while !stop.load(Ordering::Relaxed) {
                        match reader.read_line(&mut line) {
                            Ok(0) => break,
                            Err(e)
                                if matches!(
                                    e.kind(),
                                    ErrorKind::TimedOut | ErrorKind::WouldBlock
                                ) =>
                            {
                                // The daemon pings every <= 25 s: ~30 s of silence is a dead link.
                                timeouts += 1;
                                if timeouts >= STREAM_SILENCE_READS {
                                    break;
                                }
                                continue;
                            }
                            Err(_) => break,
                            Ok(_) => timeouts = 0,
                        }
                        let payload = parser.push_line(&line);
                        line.clear();
                        match payload.as_deref().and_then(remote::parse_event) {
                            Some(remote::Ev::Data(bytes)) => {
                                proc.advance(&mut *term.lock(), &bytes);
                                dirty.set();
                            }
                            Some(remote::Ev::Exit(code)) => {
                                if let Ok(mut m) = meta.lock() {
                                    m.exit = code;
                                    m.dead = true;
                                }
                                dirty.set();
                                return;
                            }
                            None => {}
                        }
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
            });
        }

        Arc::new(Inst {
            term,
            writer: Writer::Remote(tx),
            meta,
            dirty,
            stop,
            remote: Some((id, api)),
        })
    }

    /// Stops the frame pump; a local child is shut down, a remote one only detached.
    fn shutdown(&self) {
        if !self.stop.swap(true, Ordering::Relaxed) {
            if let Writer::Local(tx) = &self.writer {
                let _ = tx.send(Msg::Shutdown);
            }
            self.dirty.set();
        }
    }

    fn frame(&self) -> Frame {
        let g = grid::snapshot(&*self.term.lock());
        let selected = self.term.lock().selection.is_some();
        let m = self.meta.lock().unwrap();
        Frame {
            selected,
            cols: m.size.0,
            rows: m.size.1,
            lines: g.lines,
            cursor: g.cursor,
            offset: g.offset,
            title: m.title.clone(),
            exit: m.exit,
            dead: m.dead,
            lost: m.lost.clone(),
        }
    }

    /// Pushes a frame whenever something changed, at most every 16 ms; ends when the terminal is
    /// closed or the channel is. A dead terminal stays (its scrollback can still be scrolled).
    fn pump(self: &Arc<Self>, ch: Channel<Frame>) {
        let inst = self.clone();
        std::thread::spawn(move || {
            while !inst.stop.load(Ordering::Relaxed) {
                if !inst.dirty.wait(Duration::from_secs(1)) {
                    continue;
                }
                let frame = inst.frame();
                if ch.send(frame).is_err() {
                    break;
                }
                std::thread::sleep(FRAME_INTERVAL);
            }
        });
    }

    fn resize(&self, cols: u16, rows: u16) {
        let mut m = self.meta.lock().unwrap();
        if (cols, rows) == m.size || cols < 2 || rows < 1 {
            return;
        }
        m.size = (cols, rows);
        drop(m);
        self.writer.resize(cols, rows);
        self.term.lock().resize(Dim {
            cols: cols as usize,
            rows: rows as usize,
        });
        self.dirty.set();
    }

    /// False when `key` maps to nothing (the page then leaves the browser default alone).
    fn input(&self, data: Option<String>, key: Option<keys::KeyEv>) -> bool {
        let mut handled = data.is_some();
        if let Some(d) = data {
            self.writer.write(d.into_bytes());
        }
        if let Some(k) = key {
            let app = self.term.lock().mode().contains(TermMode::APP_CURSOR);
            if let Some(b) = keys::key_bytes(&k, app) {
                self.writer.write(b);
                handled = true;
            }
        }
        if handled {
            // Typing returns to the live screen.
            self.term.lock().scroll_display(Scroll::Bottom);
            self.dirty.set();
        }
        handled
    }

    fn paste(&self, text: &str) {
        let t = text.replace("\r\n", "\r").replace('\n', "\r");
        let bracketed = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        self.writer.write(
            if bracketed {
                format!("\x1b[200~{t}\x1b[201~")
            } else {
                t
            }
            .into_bytes(),
        );
    }

    fn scroll(&self, delta: i32) {
        let mut t = self.term.lock();
        if t.mode()
            .contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL)
        {
            let k = if delta > 0 { b'A' } else { b'B' };
            let seq: Vec<u8> = (0..delta.unsigned_abs())
                .flat_map(|_| [0x1b, b'O', k])
                .collect();
            drop(t);
            self.writer.write(seq);
        } else {
            t.scroll_display(Scroll::Delta(delta));
            drop(t);
            self.dirty.set();
        }
    }

    fn select(&self, phase: SelectPhase, row: usize, col: usize, right: bool, kind: SelectKind) {
        let (cols, rows) = self.meta.lock().unwrap().size;
        let mut t = self.term.lock();
        if phase == SelectPhase::Clear {
            t.selection = None;
        } else {
            let off = t.grid().display_offset();
            let pt = viewport_to_point(
                off,
                Point::new(
                    row.min(rows as usize - 1),
                    Column(col.min(cols as usize - 1)),
                ),
            );
            let side = if right { Side::Right } else { Side::Left };
            if phase == SelectPhase::Start {
                let k = match kind {
                    SelectKind::Lines => SelectionType::Lines,
                    SelectKind::Semantic => SelectionType::Semantic,
                    SelectKind::Simple => SelectionType::Simple,
                };
                t.selection = Some(Selection::new(k, pt, side));
            } else if let Some(s) = t.selection.as_mut() {
                s.update(pt, side);
            }
        }
        drop(t);
        self.dirty.set();
    }
}

#[derive(Default)]
pub struct Terms {
    map: Mutex<HashMap<u32, Arc<Inst>>>,
    /// Label of the window that opened each terminal (a reloaded webview drops its own, not another window's).
    owners: Mutex<HashMap<u32, String>>,
    next: AtomicU32,
}

impl Terms {
    fn add(&self, inst: Arc<Inst>, ch: Channel<Frame>, owner: &str) -> u32 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        inst.pump(ch);
        self.map.lock().unwrap().insert(id, inst);
        self.owners.lock().unwrap().insert(id, owner.to_string());
        id
    }

    /// Removes every terminal opened by window `owner`.
    fn take_owned(&self, owner: &str) -> Vec<Arc<Inst>> {
        let mut owners = self.owners.lock().unwrap();
        let ids: Vec<u32> = owners
            .iter()
            .filter(|(_, o)| o.as_str() == owner)
            .map(|(id, _)| *id)
            .collect();
        let mut map = self.map.lock().unwrap();
        ids.iter()
            .filter_map(|id| {
                owners.remove(id);
                map.remove(id)
            })
            .collect()
    }

    /// Shuts down every terminal opened by window `owner` (page reload, window closed).
    pub fn close_owned(&self, owner: &str) {
        for inst in self.take_owned(owner) {
            inst.shutdown();
        }
    }

    /// Forgets one terminal (map and owner).
    fn remove(&self, id: u32) -> Option<Arc<Inst>> {
        self.owners.lock().unwrap().remove(&id);
        self.map.lock().unwrap().remove(&id)
    }

    fn get(&self, id: u32) -> Result<Arc<Inst>, DeskError> {
        self.map
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or(DeskError::UnknownTerminal)
    }
}

fn default_shell() -> (String, Vec<String>) {
    if cfg!(windows) {
        ("powershell.exe".into(), vec!["-NoLogo".into()])
    } else {
        (
            std::env::var("SHELL").unwrap_or_else(|_| "sh".into()),
            vec![],
        )
    }
}

/// Local shell (the default one: the webview cannot choose a program); `cwd` optional.
#[tauri::command]
pub fn term_open_local(
    window: tauri::WebviewWindow,
    terms: State<'_, Terms>,
    on_frame: Channel<Frame>,
    cwd: Option<String>,
) -> Result<u32, DeskError> {
    let (p, a) = default_shell();
    let inst = Inst::new_local(&cwd.unwrap_or_default(), p, a)?;
    Ok(terms.add(inst, on_frame, window.label()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    id: u32,
    /// Daemon answer of `POST /terminals` (id, provider session id...).
    remote: Value,
}

/// `POST /terminals` with `body` (cols/rows/env filled in when missing), then follows the new PTY.
#[tauri::command]
pub async fn term_open_remote(
    window: tauri::WebviewWindow,
    terms: State<'_, Terms>,
    config: State<'_, DeskConfig>,
    on_frame: Channel<Frame>,
    mut body: Value,
    token: Option<String>,
) -> Result<Opened, DeskError> {
    let api = remote::Api::new(config.url.clone(), token);
    if let Some(o) = body.as_object_mut() {
        o.entry("cols").or_insert(DEFAULT_SIZE.0.into());
        o.entry("rows").or_insert(DEFAULT_SIZE.1.into());
        o.entry("env")
            .or_insert_with(|| serde_json::to_value(child_env(HashMap::new())).unwrap_or_default());
    }
    let remote = tauri::async_runtime::spawn_blocking({
        let api = api.clone();
        move || api.call("POST", "/terminals", Some(&body))
    })
    .await??;
    let rid = remote["id"]
        .as_str()
        .ok_or(DeskError::MissingId)?
        .to_string();
    let id = terms.add(Inst::new_remote(api, rid), on_frame, window.label());
    Ok(Opened { id, remote })
}

#[tauri::command]
pub fn term_attach_remote(
    window: tauri::WebviewWindow,
    terms: State<'_, Terms>,
    config: State<'_, DeskConfig>,
    on_frame: Channel<Frame>,
    remote_id: String,
    token: Option<String>,
) -> u32 {
    terms.add(
        Inst::new_remote(remote::Api::new(config.url.clone(), token), remote_id),
        on_frame,
        window.label(),
    )
}

/// Page (re)load: the calling window forgets terminals its previous page left behind. Daemon terminals keep running.
#[tauri::command]
pub fn term_close_all(window: tauri::WebviewWindow, terms: State<'_, Terms>) {
    terms.close_owned(window.label());
}

#[tauri::command]
pub async fn term_input(
    terms: State<'_, Terms>,
    id: u32,
    data: Option<String>,
    key: Option<keys::KeyEv>,
) -> Result<bool, DeskError> {
    Ok(terms.get(id)?.input(data, key))
}

#[tauri::command]
pub async fn term_paste(terms: State<'_, Terms>, id: u32, text: String) -> Result<(), DeskError> {
    terms.get(id)?.paste(&text);
    Ok(())
}

#[tauri::command]
pub async fn term_resize(
    terms: State<'_, Terms>,
    id: u32,
    cols: u16,
    rows: u16,
) -> Result<(), DeskError> {
    terms.get(id)?.resize(cols, rows);
    Ok(())
}

/// `delta` > 0 scrolls towards older lines.
#[tauri::command]
pub async fn term_scroll(terms: State<'_, Terms>, id: u32, delta: i32) -> Result<(), DeskError> {
    terms.get(id)?.scroll(delta);
    Ok(())
}

/// `phase`: start | update | clear; `kind` (start): simple | semantic | lines.
#[tauri::command]
pub async fn term_select(
    terms: State<'_, Terms>,
    id: u32,
    phase: SelectPhase,
    row: usize,
    col: usize,
    right: bool,
    kind: Option<SelectKind>,
) -> Result<(), DeskError> {
    terms
        .get(id)?
        .select(phase, row, col, right, kind.unwrap_or(SelectKind::Simple));
    Ok(())
}

#[tauri::command]
pub async fn term_copy(terms: State<'_, Terms>, id: u32) -> Result<Option<String>, DeskError> {
    Ok(terms.get(id)?.term.lock().selection_to_string())
}

/// Forgets the terminal; `kill` also ends a remote one on the daemon (else it keeps running).
#[tauri::command]
pub async fn term_close(terms: State<'_, Terms>, id: u32, kill: bool) -> Result<(), DeskError> {
    if let Some(inst) = terms.remove(id) {
        inst.shutdown();
        if let (true, Some((rid, api))) = (kill, inst.remote.clone()) {
            tauri::async_runtime::spawn_blocking(move || {
                api.call("DELETE", &format!("/terminals/{rid}"), None)
            })
            .await??;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/term_wire_tests.rs"]
mod wire_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_size_keeps_the_grid_and_the_nominal_cell() {
        let size = window_size(120, 40);
        assert_eq!((size.num_cols, size.num_lines), (120, 40));
        assert_eq!((size.cell_width, size.cell_height), (8, 16));
    }

    #[test]
    fn a_keystroke_that_cannot_be_sent_shows_in_the_meta_until_one_passes() {
        let api = remote::Api::new("https://h".into(), None);
        let (meta, dirty) = (Mutex::new(Meta::default()), Dirty::new());
        record_send(&meta, &dirty, post_batch(&api, "t1", b"a", None));
        assert_eq!(
            meta.lock().unwrap().lost.as_deref(),
            Some("https non pris en charge par le Desk : utiliser http:// dans aidp-desk.json")
        );
        record_send(&meta, &dirty, Ok(()));
        assert_eq!(meta.lock().unwrap().lost, None);
    }

    #[test]
    fn child_env_adds_colours_and_blanks_host_auth() {
        let mut given = HashMap::new();
        given.insert("TERM".to_string(), "mine".to_string());
        given.insert("ANTHROPIC_AUTH_TOKEN".to_string(), "t".to_string());
        let env = child_env(given);
        assert_eq!(env["TERM"], "mine");
        assert_eq!(env["COLORTERM"], "truecolor");
        assert_eq!(env["ANTHROPIC_AUTH_TOKEN"], "t");
        assert_eq!(env["CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH"], "");
        assert_eq!(env["CLAUDECODE"], "");
        assert_eq!(env["NO_COLOR"], "");
    }

    /// Real ConPTY round trip: `echo ok` reaches the grid, the exit code is reported, input reaches the child.
    #[cfg(windows)]
    #[test]
    fn powershell_echo() {
        let args = vec![
            "-NoLogo".into(),
            "-Command".into(),
            "echo okcheck; exit 3".into(),
        ];
        let p = Inst::new_local(".", "powershell.exe".into(), args).unwrap();
        let t0 = std::time::Instant::now();
        while p.meta.lock().unwrap().exit.is_none() && t0.elapsed().as_secs() < 20 {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(p.meta.lock().unwrap().exit, Some(3));
        let f = p.frame();
        let text: String = f.lines.iter().flatten().map(|r| r.t.as_str()).collect();
        assert!(text.contains("okcheck"), "{text}");
        assert!(f.exit == Some(3));
    }
}
