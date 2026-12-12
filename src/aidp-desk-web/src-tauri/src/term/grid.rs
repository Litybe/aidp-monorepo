//! Alacritty grid -> runs of styled text (what the webview draws).
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};
use serde::Serialize;

pub const BOLD: u8 = 1;
pub const ITALIC: u8 = 2;
pub const UNDERLINE: u8 = 4;
pub const STRIKE: u8 = 8;
pub const DIM: u8 = 16;

const BG: u32 = 0x0e0e0f;
const FG: u32 = 0xe4e4e4;
const SELECTION: u32 = 0x2b4a73;
const ANSI: [u32; 16] = [
    0x1c1c1f, 0xf0554d, 0x3fb950, 0xe5a13a, 0x5b9dff, 0xb48ef0, 0x4cc2c4, 0xc4c4c8, 0x5a5a60,
    0xff7b72, 0x56d364, 0xf0c060, 0x79b8ff, 0xd2a8ff, 0x76e3ea, 0xededed,
];

/// Consecutive cells of one line sharing a style. Default colours are omitted.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Run {
    pub t: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fg: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub f: u8,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Cursor {
    pub row: usize,
    pub col: usize,
    /// `block` | `beam` | `underline`
    pub shape: &'static str,
}

pub struct Grid {
    pub lines: Vec<Vec<Run>>,
    pub cursor: Option<Cursor>,
    pub offset: usize,
}

fn rgb(h: u32) -> String {
    format!("#{h:06x}")
}

fn scale(h: u32, k: f32) -> u32 {
    let ch = |s: u32| (((h >> s) & 0xff) as f32 * k) as u32;
    ch(16) << 16 | ch(8) << 8 | ch(0)
}

fn indexed(i: u8) -> u32 {
    match i {
        0..=15 => ANSI[i as usize],
        16..=231 => {
            let n = i - 16;
            let lv = |v: u8| if v == 0 { 0 } else { 55 + 40 * v as u32 };
            lv(n / 36) << 16 | lv(n / 6 % 6) << 8 | lv(n % 6)
        }
        _ => {
            let g = 8 + 10 * (i as u32 - 232);
            g << 16 | g << 8 | g
        }
    }
}

fn color(c: Color, fg: bool) -> u32 {
    match c {
        Color::Spec(r) => (r.r as u32) << 16 | (r.g as u32) << 8 | r.b as u32,
        Color::Indexed(i) => indexed(i),
        Color::Named(n) => match n {
            NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor => FG,
            NamedColor::Background => BG,
            NamedColor::DimForeground => scale(FG, 0.7),
            n => {
                let i = n as usize;
                if i < 16 {
                    ANSI[i]
                } else if let Some(&c) = i.checked_sub(259).and_then(|k| ANSI.get(k)) {
                    scale(c, 0.7)
                } else if fg {
                    FG
                } else {
                    BG
                }
            }
        },
    }
}

/// Visible lines of `term` (scrollback offset applied) as runs, plus the cursor.
pub fn snapshot<L: EventListener>(term: &Term<L>) -> Grid {
    let c = term.renderable_content();
    let off = c.display_offset;
    let rows = term.screen_lines();
    let mut lines: Vec<Vec<Run>> = vec![Vec::new(); rows];
    let mut style = vec![(0u32, 0u32, 0u8); rows];
    for cell in c.display_iter {
        let f = cell.flags;
        if f.contains(Flags::WIDE_CHAR_SPACER) {
            continue;
        }
        let row = cell.point.line.0 + off as i32;
        let Some(line) = usize::try_from(row)
            .ok()
            .filter(|r| *r < rows)
            .map(|r| (r, &mut lines[r]))
        else {
            continue;
        };
        let (mut fg, mut bg) = (color(cell.fg, true), color(cell.bg, false));
        if f.contains(Flags::INVERSE) {
            std::mem::swap(&mut fg, &mut bg);
        }
        if c.selection.is_some_and(|s| s.contains(cell.point)) {
            bg = SELECTION;
        }
        let mut fl = 0;
        for (flag, bit) in [
            (Flags::BOLD, BOLD),
            (Flags::ITALIC, ITALIC),
            (Flags::ALL_UNDERLINES, UNDERLINE),
            (Flags::STRIKEOUT, STRIKE),
            (Flags::DIM, DIM),
        ] {
            if f.intersects(flag) {
                fl |= bit;
            }
        }
        let ch = if f.contains(Flags::HIDDEN) || cell.c == '\0' {
            ' '
        } else {
            cell.c
        };
        let (idx, runs) = line;
        let key = (fg, bg, fl);
        match runs.last_mut() {
            Some(r) if style[idx] == key => r.t.push(ch),
            _ => {
                style[idx] = key;
                runs.push(Run {
                    t: ch.to_string(),
                    fg: (fg != FG).then(|| rgb(fg)),
                    bg: (bg != BG).then(|| rgb(bg)),
                    f: fl,
                });
            }
        }
        if let (Some(z), Some(r)) = (cell.zerowidth(), runs.last_mut()) {
            r.t.extend(z);
        }
    }
    for runs in &mut lines {
        // Trailing blanks on the default background carry no information.
        while let Some(r) = runs.last_mut() {
            if r.bg.is_some() {
                break;
            }
            let n = r.t.trim_end_matches(' ').len();
            r.t.truncate(n);
            if !r.t.is_empty() {
                break;
            }
            runs.pop();
        }
    }
    let cur = c.cursor;
    let cursor =
        (c.mode.contains(TermMode::SHOW_CURSOR) && off == 0 && cur.shape != CursorShape::Hidden)
            .then(|| Cursor {
                row: cur.point.line.0.max(0) as usize,
                col: cur.point.column.0,
                shape: match cur.shape {
                    CursorShape::Beam => "beam",
                    CursorShape::Underline => "underline",
                    _ => "block",
                },
            });
    Grid {
        lines,
        cursor,
        offset: off,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::test::TermSize;
    use alacritty_terminal::term::Config;
    use alacritty_terminal::vte::ansi::Processor;

    fn feed(cols: usize, rows: usize, bytes: &[u8]) -> Term<VoidListener> {
        let mut t = Term::new(Config::default(), &TermSize::new(cols, rows), VoidListener);
        Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new().advance(&mut t, bytes);
        t
    }

    #[test]
    fn runs_group_by_style_and_trim() {
        let t = feed(20, 3, b"ab\x1b[1;31mcd\x1b[0m e\x1b[44m  ");
        let g = snapshot(&t);
        let l = &g.lines[0];
        assert_eq!(
            l[0],
            Run {
                t: "ab".into(),
                fg: None,
                bg: None,
                f: 0
            }
        );
        assert_eq!(
            l[1],
            Run {
                t: "cd".into(),
                fg: Some("#f0554d".into()),
                bg: None,
                f: BOLD
            }
        );
        assert_eq!(l[2].t, " e");
        assert_eq!(
            l[3],
            Run {
                t: "  ".into(),
                fg: None,
                bg: Some("#5b9dff".into()),
                f: 0
            }
        );
        assert!(g.lines[1].is_empty());
        assert_eq!(
            g.cursor,
            Some(Cursor {
                row: 0,
                col: 8,
                shape: "block"
            })
        );
    }

    #[test]
    fn palette() {
        assert_eq!(indexed(16), 0);
        assert_eq!(indexed(231), 0xffffff);
        assert_eq!(indexed(232), 0x080808);
    }

    #[test]
    fn frame_size_is_small() {
        let mut s = Vec::new();
        for i in 0..30 {
            s.extend(
                format!(
                    "\x1b[3{}mline {i} lorem ipsum dolor sit amet consectetur\x1b[0m\r\n",
                    i % 7
                )
                .bytes(),
            );
        }
        let g = snapshot(&feed(100, 30, &s));
        let n = serde_json::to_string(&g.lines).unwrap().len();
        eprintln!("frame 100x30 json bytes: {n}");
        assert!(n < 8000, "{n}");
    }
}
