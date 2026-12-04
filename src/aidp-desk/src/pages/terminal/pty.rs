//! One PTY (ConPTY on Windows) + alacritty grid + a small egui renderer.
//! Not `egui_term`: it clones the whole grid (history included) each frame, hardcodes 10000 lines of
//! scrollback and panics when its channel closes.
use alacritty_terminal::event::{Event, EventListener, OnResize, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg, Notifier};
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{self, viewport_to_point, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{self, Color, NamedColor};
use alacritty_terminal::Term;
use base64::Engine as _;
use egui::{Color32, FontId, Key, Modifiers, Pos2, Rect, Sense, Vec2};
use std::borrow::Cow;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Default)]
pub struct Meta {
    pub exit: Option<i32>,
    pub title: Option<String>,
    pub dead: bool,
    /// First output of the child (timing log).
    pub first_out: Option<std::time::Instant>,
}

enum RemoteCmd {
    Input(Vec<u8>),
    Resize(u16, u16),
}

enum WriteSink {
    Local(EventLoopSender),
    Remote(std::sync::mpsc::Sender<RemoteCmd>),
}

enum Backend {
    Local(EventLoopSender),
    Remote {
        tx: std::sync::mpsc::Sender<RemoteCmd>,
        stop: Arc<AtomicBool>,
    },
}

struct Proxy {
    meta: Arc<Mutex<Meta>>,
    ctx: egui::Context,
    /// Frame number of the last `draw`: output of a hidden terminal must not repaint forever.
    seen: Arc<AtomicU64>,
    tx: Arc<OnceLock<WriteSink>>,
}

impl EventListener for Proxy {
    fn send_event(&self, e: Event) {
        let Ok(mut meta) = self.meta.lock() else {
            return;
        };
        match e {
            Event::Wakeup => {
                meta.first_out.get_or_insert_with(std::time::Instant::now);
                if self.ctx.cumulative_pass_nr() <= self.seen.load(Ordering::Relaxed) + 1 {
                    self.ctx.request_repaint();
                }
                return;
            }
            Event::Title(t) => meta.title = Some(t),
            Event::ChildExit(c) => meta.exit = Some(c),
            Event::Exit => meta.dead = true,
            // Replies to terminal queries (cursor position...) go back to the child.
            Event::PtyWrite(s) => {
                if let Some(sink) = self.tx.get() {
                    match sink {
                        WriteSink::Local(tx) => {
                            let _ = tx.send(Msg::Input(Cow::Owned(s.into_bytes())));
                        }
                        WriteSink::Remote(tx) => {
                            let _ = tx.send(RemoteCmd::Input(s.into_bytes()));
                        }
                    }
                }
                return;
            }
            _ => return,
        }
        self.ctx.request_repaint();
    }
}

pub struct Pty {
    term: Arc<FairMutex<Term<Proxy>>>,
    backend: Backend,
    pub meta: Arc<Mutex<Meta>>,
    seen: Arc<AtomicU64>,
    size: (u16, u16, u16, u16), // cols, lines, cell w, cell h
    scroll_px: f32,
    was_focused: bool,
}

impl Drop for Pty {
    fn drop(&mut self) {
        match &self.backend {
            Backend::Local(tx) => {
                let _ = tx.send(Msg::Shutdown);
            }
            Backend::Remote { stop, .. } => {
                // Only detach the SSE reader: the daemon keeps the PTY alive.
                stop.store(true, Ordering::Relaxed);
            }
        }
    }
}

const FONT: f32 = 13.0;

/// Colour capabilities announced to the child (ConPTY sets none): a provider value still wins.
const COLOR_ENV: [(&str, &str); 3] = [
    ("TERM", "xterm-256color"),
    ("COLORTERM", "truecolor"),
    ("FORCE_COLOR", "3"),
];
/// Auth of a host Claude Code session the desk may have been started from: blanked, otherwise
/// it overrides a provider's own `ANTHROPIC_*` endpoint and credentials (free would run on Max).
const HOST_AUTH_ENV: [&str; 8] = [
    "CLAUDECODE",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH",
    "CLAUDE_CODE_ACCOUNT_UUID",
    "CLAUDE_CODE_ORGANIZATION_UUID",
    "CLAUDE_CODE_USER_EMAIL",
    "CLAUDE_CODE_ENTRYPOINT",
    "NO_COLOR",
];

/// Environment of a terminal child: the provider's, colour defaults, host auth blanked.
/// ConPTY inherits the desk's environment for every name not listed here.
pub fn child_env(
    mut env: std::collections::HashMap<String, String>,
) -> std::collections::HashMap<String, String> {
    for (name, value) in COLOR_ENV {
        env.entry(name.into()).or_insert_with(|| value.into());
    }
    for name in HOST_AUTH_ENV {
        env.entry(name.into()).or_default();
    }
    env
}

impl Pty {
    pub fn spawn(
        ctx: &egui::Context,
        cwd: &str,
        program: String,
        args: Vec<String>,
        env: std::collections::HashMap<String, String>,
        scrollback: usize,
    ) -> std::io::Result<Self> {
        let size = TermSize::new(100, 30);
        let win = WindowSize {
            num_lines: 30,
            num_cols: 100,
            cell_width: 8,
            cell_height: 16,
        };
        let opts = tty::Options {
            shell: Some(tty::Shell::new(program, args)),
            working_directory: Some(Path::new(cwd).to_path_buf()).filter(|p| p.is_dir()),
            env: child_env(env),
            ..Default::default()
        };
        let pty = tty::new(&opts, win, 0)?;
        let meta = Arc::new(Mutex::new(Meta::default()));
        let seen = Arc::new(AtomicU64::new(0));
        let tx_cell = Arc::new(OnceLock::new());
        let proxy = || Proxy {
            meta: meta.clone(),
            ctx: ctx.clone(),
            seen: seen.clone(),
            tx: tx_cell.clone(),
        };
        let config = term::Config {
            scrolling_history: scrollback,
            ..Default::default()
        };
        let term = Arc::new(FairMutex::new(Term::new(config, &size, proxy())));
        let el = EventLoop::new(term.clone(), proxy(), pty, false, false)?;
        let tx = el.channel();
        let _ = tx_cell.set(WriteSink::Local(tx.clone()));
        el.spawn();
        Ok(Pty {
            term,
            backend: Backend::Local(tx),
            meta,
            seen,
            size: (100, 30, 8, 16),
            scroll_px: 0.0,
            was_focused: false,
        })
    }

    /// Attaches to an existing daemon-hosted PTY via SSE + HTTP input/resize.
    pub fn attach_remote(
        ctx: &egui::Context,
        client: crate::api::client::Client,
        remote_id: String,
        scrollback: usize,
    ) -> Self {
        let size = TermSize::new(100, 30);
        let meta = Arc::new(Mutex::new(Meta::default()));
        let seen = Arc::new(AtomicU64::new(0));
        let tx_cell = Arc::new(OnceLock::new());
        let proxy = Proxy {
            meta: meta.clone(),
            ctx: ctx.clone(),
            seen: seen.clone(),
            tx: tx_cell.clone(),
        };
        let config = term::Config {
            scrolling_history: scrollback,
            ..Default::default()
        };
        let term = Arc::new(FairMutex::new(Term::new(config, &size, proxy)));
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<RemoteCmd>();
        let _ = tx_cell.set(WriteSink::Remote(cmd_tx.clone()));
        let stop = Arc::new(AtomicBool::new(false));

        // Writer thread: coalesces consecutive keystrokes into a single POST.
        {
            let client = client.clone();
            let id = remote_id.clone();
            std::thread::spawn(move || {
                while let Ok(first) = cmd_rx.recv() {
                    let mut buf = Vec::new();
                    let mut last_resize = None;
                    match first {
                        RemoteCmd::Input(b) => buf.extend_from_slice(&b),
                        RemoteCmd::Resize(c, r) => last_resize = Some((c, r)),
                    }
                    while let Ok(next) = cmd_rx.try_recv() {
                        match next {
                            RemoteCmd::Input(b) => buf.extend_from_slice(&b),
                            RemoteCmd::Resize(c, r) => last_resize = Some((c, r)),
                        }
                    }
                    if !buf.is_empty() {
                        let b64 = base64::engine::general_purpose::STANDARD.encode(&buf);
                        let _ = client.send::<serde_json::Value>(
                            crate::api::client::Method::Post,
                            &format!("/terminals/{id}/input"),
                            Some(&serde_json::json!({ "b64": b64 })),
                        );
                    }
                    if let Some((cols, rows)) = last_resize {
                        let _ = client.send::<serde_json::Value>(
                            crate::api::client::Method::Post,
                            &format!("/terminals/{id}/resize"),
                            Some(&serde_json::json!({ "cols": cols, "rows": rows })),
                        );
                    }
                }
            });
        }

        // Reader thread: decodes SSE chunks into alacritty's ANSI processor.
        {
            let term = Arc::clone(&term);
            let meta = Arc::clone(&meta);
            let seen = Arc::clone(&seen);
            let stop = Arc::clone(&stop);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let mut parser = crate::realtime::SseParser::default();
                let mut proc: ansi::Processor = ansi::Processor::new();
                while !stop.load(Ordering::Relaxed) {
                    let Ok(stream) = client.open_stream(&format!("/terminals/{remote_id}/stream"))
                    else {
                        std::thread::sleep(std::time::Duration::from_secs(1));
                        continue;
                    };
                    let mut reader = BufReader::new(stream);
                    let mut line = String::new();
                    loop {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        line.clear();
                        match reader.read_line(&mut line) {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {
                                if let Some(payload) = parser.push_line(&line) {
                                    if let Ok(v) =
                                        serde_json::from_str::<serde_json::Value>(&payload)
                                    {
                                        match v["type"].as_str() {
                                            Some("data") => {
                                                if let Some(b64) = v["b64"].as_str() {
                                                    if let Ok(bytes) =
                                                        base64::engine::general_purpose::STANDARD
                                                            .decode(b64)
                                                    {
                                                        {
                                                            let mut t = term.lock();
                                                            proc.advance(&mut *t, &bytes);
                                                        }
                                                        if let Ok(mut m) = meta.lock() {
                                                            m.first_out.get_or_insert_with(
                                                                std::time::Instant::now,
                                                            );
                                                        }
                                                        if ctx.cumulative_pass_nr()
                                                            <= seen.load(Ordering::Relaxed) + 1
                                                        {
                                                            ctx.request_repaint();
                                                        }
                                                    }
                                                }
                                            }
                                            Some("exit") => {
                                                if let Ok(mut m) = meta.lock() {
                                                    m.exit = v["code"].as_i64().map(|c| c as i32);
                                                    m.dead = true;
                                                }
                                                ctx.request_repaint();
                                                return;
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            });
        }

        Pty {
            term,
            backend: Backend::Remote { tx: cmd_tx, stop },
            meta,
            seen,
            size: (100, 30, 8, 16),
            scroll_px: 0.0,
            was_focused: false,
        }
    }

    pub fn write(&self, bytes: Vec<u8>) {
        match &self.backend {
            Backend::Local(tx) => {
                let _ = tx.send(Msg::Input(Cow::Owned(bytes)));
            }
            Backend::Remote { tx, .. } => {
                let _ = tx.send(RemoteCmd::Input(bytes));
            }
        }
    }

    fn resize(&mut self, cols: u16, lines: u16, cw: u16, ch: u16) {
        if (cols, lines, cw, ch) == self.size || cols < 2 || lines < 1 {
            return;
        }
        self.size = (cols, lines, cw, ch);
        match &self.backend {
            Backend::Local(tx) => {
                Notifier(tx.clone()).on_resize(WindowSize {
                    num_lines: lines,
                    num_cols: cols,
                    cell_width: cw,
                    cell_height: ch,
                });
            }
            Backend::Remote { tx, .. } => {
                let _ = tx.send(RemoteCmd::Resize(cols, lines));
            }
        }
        self.term
            .lock()
            .resize(TermSize::new(cols as usize, lines as usize));
    }

    /// Draws the grid in `rect` and handles keyboard / mouse when `focused`. True when clicked.
    pub fn show(&mut self, ui: &mut egui::Ui, rect: Rect, focused: bool, grab: bool) -> bool {
        let ctx = ui.ctx().clone();
        self.seen.store(ctx.cumulative_pass_nr(), Ordering::Relaxed);
        let font = FontId::monospace(FONT);
        let ppp = ctx.pixels_per_point();
        let snap = |v: f32| (v * ppp).round().max(1.0) / ppp;
        let (cw, ch) = ui.fonts(|f| (snap(f.glyph_width(&font, 'M')), snap(f.row_height(&font))));
        self.resize(
            (rect.width() / cw) as u16,
            (rect.height() / ch) as u16,
            cw as u16,
            ch as u16,
        );
        let id = ui.id().with(("pty", Arc::as_ptr(&self.term) as usize));
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        if resp.clicked() || resp.drag_started() {
            resp.request_focus();
        }
        if grab {
            resp.request_focus();
        }
        if resp.has_focus() {
            ctx.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    egui::EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                )
            });
        }
        let has_focus = resp.has_focus();
        let mode = *self.term.lock().mode();
        if mode.contains(TermMode::FOCUS_IN_OUT) && has_focus != self.was_focused {
            self.write(if has_focus {
                b"[I".to_vec()
            } else {
                b"[O".to_vec()
            });
        }
        self.was_focused = has_focus;
        let reporting = mode.intersects(TermMode::MOUSE_MODE) && !ctx.input(|i| i.modifiers.shift);
        if reporting && resp.hovered() {
            self.report_mouse(&ctx, rect, cw, ch);
        }
        if has_focus {
            self.input(&ctx);
        }
        if resp.hovered() && !reporting {
            self.scroll_px += ctx.input(|i| i.smooth_scroll_delta.y);
            let n = (self.scroll_px / ch).trunc();
            if n != 0.0 {
                self.scroll_px -= n * ch;
                let mut t = self.term.lock();
                if t.mode()
                    .contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL)
                {
                    let k = if n > 0.0 { b'A' } else { b'B' };
                    let seq: Vec<u8> = (0..n.abs() as usize)
                        .flat_map(|_| [0x1b, b'O', k])
                        .collect();
                    drop(t);
                    self.write(seq);
                } else {
                    t.scroll_display(Scroll::Delta(n as i32));
                }
            }
        }
        if !reporting {
            self.mouse(&resp, rect, cw, ch);
        }
        self.paint(ui, rect, cw, ch, has_focus || focused);
        resp.clicked() || resp.drag_started()
    }

    fn report_mouse(&mut self, ctx: &egui::Context, rect: Rect, cw: f32, ch: f32) {
        let mode = *self.term.lock().mode();
        let drag = mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION);
        let (cols, lines, ..) = self.size;
        let cell = |p: Pos2| {
            let x = (((p.x - rect.min.x).max(0.0) / cw) as usize).min(cols as usize - 1) + 1;
            let y = (((p.y - rect.min.y).max(0.0) / ch) as usize).min(lines as usize - 1) + 1;
            (x, y)
        };
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            let (b, pos, press) = match e {
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } if rect.contains(pos) => {
                    let b = match button {
                        egui::PointerButton::Primary => 0,
                        egui::PointerButton::Middle => 1,
                        egui::PointerButton::Secondary => 2,
                        _ => continue,
                    };
                    (b, pos, pressed)
                }
                egui::Event::PointerMoved(pos)
                    if drag && rect.contains(pos) && ctx.input(|i| i.pointer.any_down()) =>
                {
                    (32, pos, true)
                }
                egui::Event::MouseWheel { delta, .. } if delta.y != 0.0 => {
                    let Some(pos) = ctx.pointer_hover_pos().filter(|p| rect.contains(*p)) else {
                        continue;
                    };
                    (if delta.y > 0.0 { 64 } else { 65 }, pos, true)
                }
                _ => continue,
            };
            let (x, y) = cell(pos);
            let seq = if mode.contains(TermMode::SGR_MOUSE) {
                format!("\x1b[<{b};{x};{y}{}", if press { 'M' } else { 'm' }).into_bytes()
            } else {
                let b = if press { b } else { 3 };
                vec![
                    0x1b,
                    b'[',
                    b'M',
                    32 + b as u8,
                    32 + x.min(223) as u8,
                    32 + y.min(223) as u8,
                ]
            };
            self.write(seq);
        }
    }

    fn point(&self, p: Pos2, rect: Rect, cw: f32, ch: f32) -> (Point, Side) {
        let (cols, lines, ..) = self.size;
        let x = (p.x - rect.min.x).max(0.0);
        let col = ((x / cw) as usize).min(cols as usize - 1);
        let line = (((p.y - rect.min.y).max(0.0) / ch) as usize).min(lines as usize - 1);
        let off = self.term.lock().grid().display_offset();
        let side = if x % cw > cw / 2.0 {
            Side::Right
        } else {
            Side::Left
        };
        (viewport_to_point(off, Point::new(line, Column(col))), side)
    }

    fn mouse(&mut self, resp: &egui::Response, rect: Rect, cw: f32, ch: f32) {
        let Some(p) = resp.interact_pointer_pos() else {
            return;
        };
        let kind = if resp.triple_clicked() {
            Some(SelectionType::Lines)
        } else if resp.double_clicked() {
            Some(SelectionType::Semantic)
        } else if resp.drag_started() {
            Some(SelectionType::Simple)
        } else {
            None
        };
        let (pt, side) = self.point(p, rect, cw, ch);
        let mut t = self.term.lock();
        if let Some(k) = kind {
            t.selection = Some(Selection::new(k, pt, side));
        } else if resp.dragged() {
            if let Some(s) = t.selection.as_mut() {
                s.update(pt, side);
            }
        } else if resp.clicked() {
            t.selection = None;
        }
    }

    fn input(&mut self, ctx: &egui::Context) {
        let app_cursor = self.term.lock().mode().contains(TermMode::APP_CURSOR);
        let bracketed = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            match e {
                egui::Event::Text(t) => self.write(t.into_bytes()),
                egui::Event::Paste(t) if !t.is_empty() => {
                    let t = t.replace("\r\n", "\r").replace('\n', "\r");
                    let b = if bracketed {
                        format!("\x1b[200~{t}\x1b[201~")
                    } else {
                        t
                    };
                    self.write(b.into_bytes());
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if modifiers.ctrl && modifiers.shift && key == Key::C {
                        if let Some(s) = self.term.lock().selection_to_string() {
                            ctx.copy_text(s);
                        }
                    } else if !(modifiers.ctrl && modifiers.shift && key == Key::V) {
                        if let Some(b) = key_bytes(key, modifiers, app_cursor) {
                            self.write(b);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn paint(&self, ui: &egui::Ui, rect: Rect, cw: f32, ch: f32, focused: bool) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, BG);
        let font = FontId::monospace(FONT);
        let t = self.term.lock();
        let c = t.renderable_content();
        let off = c.display_offset as i32;
        let sel_bg = crate::theme::alpha(crate::theme::get().accent, 70);
        let mut run: Option<(f32, f32, f32, Color32)> = None;
        let mut glyphs = Vec::new();
        let flush = |run: &mut Option<(f32, f32, f32, Color32)>| {
            if let Some((x0, x1, y, col)) = run.take() {
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1, y + ch)),
                    0.0,
                    col,
                );
            }
        };
        for cell in c.display_iter {
            let f = cell.flags;
            if f.contains(Flags::WIDE_CHAR_SPACER) || f.contains(Flags::HIDDEN) {
                continue;
            }
            let (mut fg, mut bg) = (color(cell.fg, true), color(cell.bg, false));
            if f.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            if c.selection.is_some_and(|s| s.contains(cell.point)) {
                bg = sel_bg;
            }
            if f.intersects(Flags::DIM | Flags::DIM_BOLD) {
                fg = fg.linear_multiply(0.7);
            }
            let pos = Pos2::new(
                rect.min.x + cw * cell.point.column.0 as f32,
                rect.min.y + ch * (cell.point.line.0 + off) as f32,
            );
            let w = if f.contains(Flags::WIDE_CHAR) {
                cw * 2.0
            } else {
                cw
            };
            match &mut run {
                Some((_, x1, y, col))
                    if *y == pos.y && *col == bg && (*x1 - pos.x).abs() < 0.01 =>
                {
                    *x1 = pos.x + w;
                }
                _ => {
                    flush(&mut run);
                    if bg != BG {
                        run = Some((pos.x, pos.x + w, pos.y, bg));
                    }
                }
            }
            glyphs.push((pos, w, cell.c, fg, f));
        }
        flush(&mut run);
        for (pos, w, c, fg, f) in glyphs {
            if c != ' ' && c != '\0' && !draw_block(&painter, c, pos, w, ch, fg) {
                painter.text(pos, egui::Align2::LEFT_TOP, c, font.clone(), fg);
            }
            if f.intersects(Flags::UNDERLINE | Flags::DOUBLE_UNDERLINE) {
                let y = pos.y + ch - 1.0;
                painter.line_segment([Pos2::new(pos.x, y), Pos2::new(pos.x + w, y)], (1.0, fg));
            }
        }
        if c.mode.contains(TermMode::SHOW_CURSOR) && off == 0 {
            let p = c.cursor.point;
            let r = Rect::from_min_size(
                Pos2::new(
                    rect.min.x + cw * p.column.0 as f32,
                    rect.min.y + ch * p.line.0 as f32,
                ),
                Vec2::new(cw, ch),
            );
            let (bar, under) = (
                c.cursor.shape == alacritty_terminal::vte::ansi::CursorShape::Beam,
                c.cursor.shape == alacritty_terminal::vte::ansi::CursorShape::Underline,
            );
            if !focused {
                painter.rect_stroke(r, 0.0, (1.0, FG), egui::StrokeKind::Inside);
            } else if bar {
                painter.rect_filled(Rect::from_min_size(r.min, Vec2::new(2.0, ch)), 0.0, FG);
            } else if under {
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(r.min.x, r.max.y - 2.0), r.max),
                    0.0,
                    FG,
                );
            } else {
                painter.rect_filled(r, 0.0, FG.linear_multiply(0.6));
            }
        }
    }
}

const BG: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x0f);
const FG: Color32 = Color32::from_rgb(0xe4, 0xe4, 0xe4);
const ANSI: [u32; 16] = [
    0x1c1c1f, 0xf0554d, 0x3fb950, 0xe5a13a, 0x5b9dff, 0xb48ef0, 0x4cc2c4, 0xc4c4c8, 0x5a5a60,
    0xff7b72, 0x56d364, 0xf0c060, 0x79b8ff, 0xd2a8ff, 0x76e3ea, 0xededed,
];

const HEAVY: &str =
    "\u{2501}\u{2503}\u{250f}\u{2513}\u{2517}\u{251b}\u{2523}\u{252b}\u{2533}\u{253b}\u{254b}";

/// Box-drawing and block characters drawn as rects so neighbouring cells join without gaps.
fn draw_block(p: &egui::Painter, c: char, pos: Pos2, w: f32, h: f32, fg: Color32) -> bool {
    let cx = pos.x + (w / 2.0).floor();
    let cy = pos.y + (h / 2.0).floor();
    let (x1, y1) = (pos.x + w, pos.y + h);
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, col: Color32| {
        p.rect_filled(
            Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1)),
            0.0,
            col,
        );
    };
    match c {
        '\u{2588}' => rect(pos.x, pos.y, x1, y1, fg),
        '\u{2580}' => rect(pos.x, pos.y, x1, cy, fg),
        '\u{2584}' => rect(pos.x, cy, x1, y1, fg),
        '\u{258c}' => rect(pos.x, pos.y, cx, y1, fg),
        '\u{2590}' => rect(cx, pos.y, x1, y1, fg),
        '\u{2591}'..='\u{2593}' => {
            let a = [60, 120, 180][c as usize - 0x2591];
            rect(pos.x, pos.y, x1, y1, crate::theme::alpha(fg, a));
        }
        '\u{2500}'..='\u{257f}' => {
            let (l, r, u, d) = match c {
                '\u{2500}' | '\u{2501}' | '\u{2550}' => (1, 1, 0, 0),
                '\u{2502}' | '\u{2503}' | '\u{2551}' => (0, 0, 1, 1),
                '\u{250c}' | '\u{256d}' | '\u{250f}' | '\u{2554}' => (0, 1, 0, 1),
                '\u{2510}' | '\u{256e}' | '\u{2513}' | '\u{2557}' => (1, 0, 0, 1),
                '\u{2514}' | '\u{2570}' | '\u{2517}' | '\u{255a}' => (0, 1, 1, 0),
                '\u{2518}' | '\u{256f}' | '\u{251b}' | '\u{255d}' => (1, 0, 1, 0),
                '\u{251c}' | '\u{2523}' | '\u{2560}' => (0, 1, 1, 1),
                '\u{2524}' | '\u{252b}' | '\u{2563}' => (1, 0, 1, 1),
                '\u{252c}' | '\u{2533}' | '\u{2566}' => (1, 1, 0, 1),
                '\u{2534}' | '\u{253b}' | '\u{2569}' => (1, 1, 1, 0),
                '\u{253c}' | '\u{254b}' | '\u{256c}' => (1, 1, 1, 1),
                _ => return false,
            };
            let t: f32 = if HEAVY.contains(c) { 2.0 } else { 1.0 };
            let (hx, hy) = (cx - (t / 2.0).floor(), cy - (t / 2.0).floor());
            if l == 1 {
                rect(pos.x, hy, hx + t, hy + t, fg);
            }
            if r == 1 {
                rect(hx, hy, x1, hy + t, fg);
            }
            if u == 1 {
                rect(hx, pos.y, hx + t, hy + t, fg);
            }
            if d == 1 {
                rect(hx, hy, hx + t, y1, fg);
            }
        }
        _ => return false,
    }
    true
}

fn hex(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

fn indexed(i: u8) -> Color32 {
    match i {
        0..=15 => hex(ANSI[i as usize]),
        16..=231 => {
            let n = i - 16;
            let lv = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            Color32::from_rgb(lv(n / 36), lv(n / 6 % 6), lv(n % 6))
        }
        _ => {
            let g = 8 + 10 * (i - 232);
            Color32::from_rgb(g, g, g)
        }
    }
}

fn color(c: Color, fg: bool) -> Color32 {
    match c {
        Color::Spec(r) => Color32::from_rgb(r.r, r.g, r.b),
        Color::Indexed(i) => indexed(i),
        Color::Named(n) => match n {
            NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor => FG,
            NamedColor::Background => BG,
            NamedColor::DimForeground => FG.linear_multiply(0.7),
            n => {
                let i = n as usize;
                if i < 16 {
                    hex(ANSI[i])
                } else if let Some(&c) = i.checked_sub(259).and_then(|k| ANSI.get(k)) {
                    hex(c).linear_multiply(0.7)
                } else if fg {
                    FG
                } else {
                    BG
                }
            }
        },
    }
}

/// xterm byte sequence of a key press (text keys come through `Event::Text`).
pub fn key_bytes(key: Key, m: Modifiers, app: bool) -> Option<Vec<u8>> {
    let csi = |c: char| -> Vec<u8> {
        let mod_code = 1 + m.shift as u8 + 2 * m.alt as u8 + 4 * m.ctrl as u8;
        if mod_code > 1 {
            format!("\x1b[1;{mod_code}{c}").into_bytes()
        } else if app {
            format!("\x1bO{c}").into_bytes()
        } else {
            format!("\x1b[{c}").into_bytes()
        }
    };
    let tilde = |n: u8| format!("\x1b[{n}~").into_bytes();
    Some(match key {
        Key::Enter => b"\r".to_vec(),
        Key::Backspace => vec![0x7f],
        Key::Tab if m.shift => b"\x1b[Z".to_vec(),
        Key::Tab => b"\t".to_vec(),
        Key::Escape => vec![0x1b],
        Key::ArrowUp => csi('A'),
        Key::ArrowDown => csi('B'),
        Key::ArrowRight => csi('C'),
        Key::ArrowLeft => csi('D'),
        Key::Home => csi('H'),
        Key::End => csi('F'),
        Key::PageUp => tilde(5),
        Key::PageDown => tilde(6),
        Key::Insert => tilde(2),
        Key::Delete => tilde(3),
        Key::F1 => b"\x1bOP".to_vec(),
        Key::F2 => b"\x1bOQ".to_vec(),
        Key::F3 => b"\x1bOR".to_vec(),
        Key::F4 => b"\x1bOS".to_vec(),
        Key::F5 => tilde(15),
        Key::F6 => tilde(17),
        Key::F7 => tilde(18),
        Key::F8 => tilde(19),
        Key::F9 => tilde(20),
        Key::F10 => tilde(21),
        Key::F11 => tilde(23),
        Key::F12 => tilde(24),
        // Ctrl+letter -> C0 control; Alt+letter -> ESC prefix (no Text event on Windows with Alt).
        k if m.alt && !m.ctrl => {
            let n = k.name();
            let c = n.chars().next().filter(|_| n.len() == 1)?;
            let c = if m.shift { c } else { c.to_ascii_lowercase() };
            format!("{c}").into_bytes()
        }
        k if m.ctrl && !m.alt => {
            let n = k.name();
            let c = n
                .chars()
                .next()
                .filter(|_| n.len() == 1)?
                .to_ascii_lowercase();
            match c {
                'a'..='z' => vec![c as u8 - b'a' + 1],
                '[' => vec![0x1b],
                '\\' => vec![0x1c],
                ']' => vec![0x1d],
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// Launches an independent OS terminal window (`wt.exe` or `powershell.exe`) that outlives AIDP Desk.
pub fn spawn_external(cwd: &str, command_line: Option<&str>) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        let dir = Path::new(cwd).is_dir().then_some(cwd);
        let has_wt = std::env::var_os("PATH").is_some_and(|p| {
            std::env::split_paths(&p).any(|d| d.join("wt.exe").is_file())
        });
        if has_wt {
            let mut cmd = std::process::Command::new("wt.exe");
            if let Some(d) = dir {
                cmd.args(["-d", d]);
            }
            cmd.args(["powershell.exe", "-NoLogo", "-NoExit"]);
            if let Some(line) = command_line.filter(|l| !l.trim().is_empty()) {
                cmd.args(["-Command", line]);
            }
            cmd.creation_flags(DETACHED_PROCESS);
            cmd.spawn()?;
            return Ok(());
        }
        let mut cmd = std::process::Command::new("powershell.exe");
        cmd.args(["-NoLogo", "-NoExit"]);
        if let Some(line) = command_line.filter(|l| !l.trim().is_empty()) {
            cmd.args(["-Command", line]);
        }
        if let Some(d) = dir {
            cmd.current_dir(d);
        }
        cmd.creation_flags(CREATE_NEW_CONSOLE);
        cmd.spawn()?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        let mut cmd = std::process::Command::new("sh");
        if Path::new(cwd).is_dir() {
            cmd.current_dir(cwd);
        }
        if let Some(line) = command_line.filter(|l| !l.trim().is_empty()) {
            cmd.args(["-c", line]);
        }
        cmd.spawn()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_env_adds_colours_and_blanks_host_auth() {
        let mut given = std::collections::HashMap::new();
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

    #[test]
    fn keys() {
        let n = Modifiers::NONE;
        assert_eq!(key_bytes(Key::Enter, n, false), Some(b"\r".to_vec()));
        assert_eq!(key_bytes(Key::ArrowUp, n, true), Some(b"\x1bOA".to_vec()));
        assert_eq!(key_bytes(Key::ArrowUp, n, false), Some(b"\x1b[A".to_vec()));
        assert_eq!(key_bytes(Key::C, Modifiers::CTRL, false), Some(vec![3]));
        assert_eq!(key_bytes(Key::C, n, false), None);
        assert_eq!(
            key_bytes(Key::ArrowLeft, Modifiers::CTRL, false),
            Some(b"\x1b[1;5D".to_vec())
        );
    }

    /// Real ConPTY round trip: `echo ok` reaches the grid and the exit code is reported.
    #[test]
    fn powershell_echo() {
        let ctx = egui::Context::default();
        let args = vec![
            "-NoLogo".into(),
            "-Command".into(),
            "echo okcheck; exit 3".into(),
        ];
        let p = Pty::spawn(
            &ctx,
            ".",
            "powershell.exe".into(),
            args,
            Default::default(),
            500,
        )
        .unwrap();
        let t0 = std::time::Instant::now();
        while p.meta.lock().unwrap().exit.is_none() && t0.elapsed().as_secs() < 20 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(p.meta.lock().unwrap().exit, Some(3));
        let t = p.term.lock();
        let text: String = t.renderable_content().display_iter.map(|c| c.c).collect();
        assert!(text.contains("okcheck"), "{text}");
    }

    #[test]
    fn palette() {
        assert_eq!(indexed(16), Color32::from_rgb(0, 0, 0));
        assert_eq!(indexed(231), Color32::from_rgb(255, 255, 255));
        assert_eq!(indexed(232), Color32::from_rgb(8, 8, 8));
    }
}
