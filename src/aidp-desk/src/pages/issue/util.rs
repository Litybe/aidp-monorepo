//! Small shared helpers of the issue page: URL encoding, markdown limits, status dots, OS browser.
use super::flow::IconStatus;
use crate::theme;
use egui::{Color32, Sense, Ui};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

/// Percent-encodes one URL component (`encodeURIComponent`).
pub fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A `/`-separated path, each segment encoded.
pub fn enc_path(p: &str) -> String {
    p.split('/').map(enc).collect::<Vec<_>>().join("/")
}

/// `s` when `n` is plural (French: more than one).
pub fn plural(n: usize) -> &'static str {
    if n > 1 {
        "s"
    } else {
        ""
    }
}

/// At most `max` chars, `…` appended when cut.
pub fn clip_chars(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        let mut t: String = s.chars().take(max).collect();
        t.push('…');
        t
    } else {
        s.to_string()
    }
}

/// Artefacts above this size are shown as plain text: a light renderer is for notes, not megabytes.
pub const MARKDOWN_MAX_CHARS: usize = 200_000;

#[derive(Debug, PartialEq, Eq)]
pub enum MdMode<'a> {
    Rich(&'a str),
    /// Too big: the first `MARKDOWN_MAX_CHARS` chars as plain text.
    Plain(&'a str),
}

pub fn md_mode(src: &str) -> MdMode<'_> {
    if src.len() <= MARKDOWN_MAX_CHARS {
        return MdMode::Rich(src);
    }
    match src.char_indices().nth(MARKDOWN_MAX_CHARS) {
        Some((cut, _)) => MdMode::Plain(&src[..cut]),
        None => MdMode::Rich(src),
    }
}

/// Label that wraps at the available width, also inside unbroken tokens (URLs, paths).
pub fn wrapped_label(ui: &mut Ui, text: &str, font: egui::FontId, color: Color32) {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, color),
    );
    job.wrap.break_anywhere = true;
    ui.label(job);
}

pub fn markdown(ui: &mut Ui, cache: &mut CommonMarkCache, src: &str) {
    match md_mode(src) {
        MdMode::Rich(s) => {
            // Text wraps at card width (`set_max_width`); wide tables/code overflow into a horizontal scroll.
            let w = ui.available_width();
            egui::ScrollArea::horizontal()
                .id_salt("md-scroll")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.set_max_width(w);
                    CommonMarkViewer::new().show(ui, cache, s);
                });
        }
        MdMode::Plain(s) => {
            let font = egui::TextStyle::Monospace.resolve(ui.style());
            wrapped_label(
                ui,
                s,
                egui::FontId::new(font.size * 0.85, font.family),
                theme::get().ink_soft,
            );
        }
    }
}

/// Only http(s) URLs reach the OS.
pub fn is_http(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Opens `url` in the OS browser (no shell involved).
pub fn open_in_browser(url: &str) {
    if !is_http(url) {
        return;
    }
    #[cfg(windows)]
    let cmd = "explorer";
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let cmd = "xdg-open";
    let _ = std::process::Command::new(cmd).arg(url).spawn();
}

/// Small coloured status mark (no glyph font needed).
pub fn status_dot(ui: &mut Ui, status: IconStatus) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
    let c = status.tone().color();
    let p = ui.painter();
    let (ctr, r) = (rect.center(), 5.0);
    match status {
        IconStatus::Pending | IconStatus::Skipped => {
            p.circle_stroke(ctr, r - 0.5, egui::Stroke::new(1.5, c));
            if status == IconStatus::Skipped {
                p.line_segment(
                    [ctr - egui::vec2(3.0, 0.0), ctr + egui::vec2(3.0, 0.0)],
                    egui::Stroke::new(1.5, c),
                );
            }
        }
        _ => {
            p.circle_filled(ctr, r, c);
            if status == IconStatus::Success {
                let s = egui::Stroke::new(1.6, Color32::BLACK);
                p.line_segment(
                    [ctr + egui::vec2(-2.5, 0.0), ctr + egui::vec2(-0.7, 2.0)],
                    s,
                );
                p.line_segment(
                    [ctr + egui::vec2(-0.7, 2.0), ctr + egui::vec2(2.8, -2.2)],
                    s,
                );
            }
        }
    }
}

/// Bar of a horizontal `ScrollArea`: hidden when the area starts below the visible region (egui would
/// otherwise pull its bar into the clip rect and let it steal the viewport-bottom bar).
pub fn hbar(ui: &Ui) -> egui::scroll_area::ScrollBarVisibility {
    if ui.cursor().top() >= ui.clip_rect().bottom() {
        egui::scroll_area::ScrollBarVisibility::AlwaysHidden
    } else {
        egui::scroll_area::ScrollBarVisibility::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding() {
        assert_eq!(enc("GH-1"), "GH-1");
        assert_eq!(enc("a b/é"), "a%20b%2F%C3%A9");
        assert_eq!(enc_path("review/a b.md"), "review/a%20b.md");
    }

    #[test]
    fn clip() {
        assert_eq!(clip_chars("abc", 3), "abc");
        assert_eq!(clip_chars("abcd", 3), "abc…");
    }

    #[test]
    fn markdown_limit_keeps_small_documents_rich() {
        assert_eq!(md_mode("# titre"), MdMode::Rich("# titre"));
        let big = "é".repeat(MARKDOWN_MAX_CHARS + 5);
        let MdMode::Plain(p) = md_mode(&big) else {
            panic!("plain expected")
        };
        assert_eq!(p.chars().count(), MARKDOWN_MAX_CHARS);
        // Many bytes, few chars: still rich.
        let wide = "é".repeat(MARKDOWN_MAX_CHARS);
        assert!(matches!(md_mode(&wide), MdMode::Rich(_)));
    }

    #[test]
    fn only_http_urls_open() {
        assert!(is_http("https://github.com/o/r/issues/1"));
        assert!(!is_http("file:///C:/x"));
        assert!(!is_http("calc.exe"));
    }

    /// egui already breaks unbroken tokens (epaint `RowBreakCandidates` falls back to `any`):
    /// a 300-char URL, link text or path must not widen a 300 px wide card.
    #[test]
    fn markdown_wraps_unbroken_tokens() {
        let u = "a".repeat(300);
        for src in [
            format!("hello {u}"),
            format!("<https://x.io/{u}>"),
            format!("[https://x.io/{u}](https://x.io)"),
            format!("see `{u}` ok"),
            "C:/dir/sub/".repeat(30),
        ] {
            let ctx = egui::Context::default();
            let mut cache = CommonMarkCache::default();
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 600.0),
                )),
                ..Default::default()
            };
            let mut used = 0.0;
            for _ in 0..2 {
                let _ = ctx.run(raw.clone(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        markdown(ui, &mut cache, &src);
                        used = ui.min_rect().width();
                    });
                });
            }
            assert!(used <= 300.0, "{used} px for {src:.40}");
        }
    }
}
