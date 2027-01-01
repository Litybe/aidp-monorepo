use super::child_env::child_env;
use super::dim::{Dim, DEFAULT_SIZE};
use super::dirty::Dirty;
use super::frame::Frame;
use super::meta::Meta;
use super::proxy::Proxy;
use super::remote_cmd::RemoteCmd;
use super::remote_feed::{spawn_reader, spawn_writer};
use super::select_kind::SelectKind;
use super::select_phase::SelectPhase;
use super::writer::{window_size, Writer};
use super::{grid, keys, remote};
use alacritty_terminal::event_loop::{EventLoop, Msg};
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{self, viewport_to_point, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::Term;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::ipc::Channel;

const SCROLLBACK: usize = 10_000;
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

pub struct Inst {
    pub(super) term: Arc<FairMutex<Term<Proxy>>>,
    writer: Writer,
    pub(super) meta: Arc<Mutex<Meta>>,
    dirty: Arc<Dirty>,
    stop: Arc<AtomicBool>,
    /// Daemon id and client of a remote terminal.
    pub(super) remote: Option<(String, remote::Api)>,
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
    pub(super) fn new_local(
        cwd: &str,
        program: String,
        args: Vec<String>,
    ) -> std::io::Result<Arc<Inst>> {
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
    pub(super) fn new_remote(api: remote::Api, id: String) -> Arc<Inst> {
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

        spawn_writer(rx, api.clone(), id.clone(), meta.clone(), dirty.clone());
        spawn_reader(
            api.clone(),
            id.clone(),
            term.clone(),
            meta.clone(),
            dirty.clone(),
            stop.clone(),
        );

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
    pub(super) fn shutdown(&self) {
        if !self.stop.swap(true, Ordering::Relaxed) {
            if let Writer::Local(tx) = &self.writer {
                let _ = tx.send(Msg::Shutdown);
            }
            self.dirty.set();
        }
    }

    pub(super) fn frame(&self) -> Frame {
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
    pub(super) fn pump(self: &Arc<Self>, ch: Channel<Frame>) {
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

    pub(super) fn resize(&self, cols: u16, rows: u16) {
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
    pub(super) fn input(&self, data: Option<String>, key: Option<keys::KeyEv>) -> bool {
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

    pub(super) fn paste(&self, text: &str) {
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

    pub(super) fn scroll(&self, delta: i32) {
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

    pub(super) fn select(
        &self,
        phase: SelectPhase,
        row: usize,
        col: usize,
        right: bool,
        kind: SelectKind,
    ) {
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
