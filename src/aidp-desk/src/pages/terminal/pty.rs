//! One PTY (ConPTY on Windows) + alacritty grid + a small egui renderer.
//! Not `egui_term`: it clones the whole grid (history included) each frame, hardcodes 10000 lines of
//! scrollback and panics when its channel closes.
use alacritty_terminal::event::{Event, EventListener, Notify, OnResize, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg, Notifier};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{self, viewport_to_point, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use alacritty_terminal::Term;
use egui::{Color32, FontId, Key, Modifiers, Pos2, Rect, Sense, Vec2};
use std::borrow::Cow;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Default)]
pub struct Meta {
    pub exit: Option<i32>,
    pub title: Option<String>,
    pub dead: bool,
}

struct Proxy {
    meta: Arc<Mutex<Meta>>,
    ctx: egui::Context,
    /// Frame number of the last `draw`: output of a hidden terminal must not repaint forever.
    seen: Arc<AtomicU64>,
    tx: Arc<OnceLock<EventLoopSender>>,
}

impl EventListener for Proxy {
    fn send_event(&self, e: Event) {
        let mut meta = self.meta.lock().unwrap();
        match e {
            Event::Wakeup => {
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
                if let Some(tx) = self.tx.get() {
                    let _ = tx.send(Msg::Input(Cow::Owned(s.into_bytes())));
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
    tx: EventLoopSender,
    pub meta: Arc<Mutex<Meta>>,
    seen: Arc<AtomicU64>,
    size: (u16, u16, u16, u16), // cols, lines, cell w, cell h
    scroll_px: f32,
}

impl Drop for Pty {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Shutdown);
    }
}

const FONT: f32 = 14.0;

impl Pty {
    pub fn spawn(
        ctx: &egui::Context,
        cwd: &str,
        program: String,
        args: Vec<String>,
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
        let _ = tx_cell.set(tx.clone());
        el.spawn();
        Ok(Pty {
            term,
            tx,
            meta,
            seen,
            size: (100, 30, 8, 16),
            scroll_px: 0.0,
        })
    }

    pub fn write(&self, bytes: Vec<u8>) {
        let _ = self.tx.send(Msg::Input(Cow::Owned(bytes)));
    }

    fn resize(&mut self, cols: u16, lines: u16, cw: u16, ch: u16) {
        if (cols, lines, cw, ch) == self.size || cols < 2 || lines < 1 {
            return;
        }
        self.size = (cols, lines, cw, ch);
        Notifier(self.tx.clone()).on_resize(WindowSize {
            num_lines: lines,
            num_cols: cols,
            cell_width: cw,
            cell_height: ch,
        });
        self.term
            .lock()
            .resize(TermSize::new(cols as usize, lines as usize));
    }

    /// Draws the grid in `rect` and handles keyboard / mouse when `focused`. True when clicked.
    pub fn show(&mut self, ui: &mut egui::Ui, rect: Rect, focused: bool, grab: bool) -> bool {
        let ctx = ui.ctx().clone();
        self.seen.store(ctx.cumulative_pass_nr(), Ordering::Relaxed);
        let font = FontId::monospace(FONT);
        let (cw, ch) = ui.fonts(|f| {
            (
                f.glyph_width(&font, 'M').round().max(1.0),
                f.row_height(&font).round(),
            )
        });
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
        if has_focus {
            self.input(&ctx);
        }
        if resp.hovered() {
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
        self.mouse(&resp, rect, cw, ch);
        self.paint(ui, rect, cw, ch, has_focus || focused);
        resp.clicked() || resp.drag_started()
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
        for cell in c.display_iter {
            let f = cell.flags;
            if f.contains(Flags::WIDE_CHAR_SPACER) || f.contains(Flags::HIDDEN) {
                continue;
            }
            let (mut fg, mut bg) = (color(cell.fg, true), color(cell.bg, false));
            if f.contains(Flags::INVERSE) != c.selection.is_some_and(|s| s.contains(cell.point)) {
                std::mem::swap(&mut fg, &mut bg);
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
            if bg != BG {
                painter.rect_filled(
                    Rect::from_min_size(pos, Vec2::new(w + 0.5, ch + 0.5)),
                    0.0,
                    bg,
                );
            }
            if cell.c != ' ' && cell.c != '\0' {
                painter.text(pos, egui::Align2::LEFT_TOP, cell.c, font.clone(), fg);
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
            if focused {
                painter.rect_filled(r, 0.0, FG.linear_multiply(0.6));
            } else {
                painter.rect_stroke(r, 0.0, (1.0, FG), egui::StrokeKind::Inside);
            }
        }
    }

    /// Cells of history + screen currently held (tests / diagnostics).
    pub fn history(&self) -> usize {
        self.term.lock().grid().total_lines()
    }
}

const BG: Color32 = Color32::from_rgb(0x14, 0x14, 0x16);
const FG: Color32 = Color32::from_rgb(0xd8, 0xd8, 0xd8);
const ANSI: [u32; 16] = [
    0x181818, 0xcd3131, 0x0dbc79, 0xe5e510, 0x2472c8, 0xbc3fbc, 0x11a8cd, 0xe5e5e5, 0x666666,
    0xf14c4c, 0x23d18b, 0xf5f543, 0x3b8eea, 0xd670d6, 0x29b8db, 0xffffff,
];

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
                } else if i >= 259 {
                    hex(ANSI[i - 259]).linear_multiply(0.7)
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

#[cfg(test)]
mod tests {
    use super::*;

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
        let p = Pty::spawn(&ctx, ".", "powershell.exe".into(), args, 500).unwrap();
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
