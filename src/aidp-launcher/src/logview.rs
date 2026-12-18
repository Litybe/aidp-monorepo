//! Log line classification, filtering and syntax colouring (always on the dark terminal bg).
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId};

pub const ERR: Color32 = Color32::from_rgb(0xff, 0x8a, 0x7a);
pub const WARN: Color32 = Color32::from_rgb(0xe6, 0xc2, 0x7d);
pub const MUTED: Color32 = Color32::from_rgb(0xb0, 0xa4, 0x8c);
pub const SOFT: Color32 = Color32::from_rgb(0xd7, 0xcc, 0xb6);

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Level {
    Error,
    Warn,
    Info,
}

/// Byte length of a leading `[...]` tag or `HH:MM:SS` timestamp (0 if none).
pub fn prefix_len(line: &str) -> usize {
    if line.starts_with('[') {
        if let Some(i) = line.find(']') {
            return i + 1;
        }
    }
    let b = line.as_bytes();
    let ok = b.len() >= 8
        && b[..8].iter().enumerate().all(|(i, c)| match i {
            2 | 5 => *c == b':',
            _ => c.is_ascii_digit(),
        });
    if ok {
        8
    } else {
        0
    }
}

/// Level of a line, from whole words after the prefix (so `stderr` does not match `err`).
pub fn classify(line: &str) -> Level {
    let rest = &line[prefix_len(line)..];
    let mut level = Level::Info;
    for w in rest.split(|c: char| !c.is_alphanumeric()) {
        match w.to_lowercase().as_str() {
            "error" | "err" | "failed" | "erreur" | "échec" | "echec" => return Level::Error,
            "warn" | "warning" | "avertissement" => level = Level::Warn,
            _ => {}
        }
    }
    level
}

/// Case-insensitive substring filter; an empty filter keeps everything.
pub fn matches(line: &str, filter: &str) -> bool {
    filter.is_empty() || line.to_lowercase().contains(&filter.to_lowercase())
}

pub fn layout(line: &str, font: &FontId) -> LayoutJob {
    let n = prefix_len(line);
    let body = match classify(line) {
        Level::Error => ERR,
        Level::Warn => WARN,
        Level::Info => SOFT,
    };
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    if n > 0 {
        job.append(&line[..n], 0.0, TextFormat::simple(font.clone(), MUTED));
    }
    job.append(&line[n..], 0.0, TextFormat::simple(font.clone(), body));
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_levels() {
        assert_eq!(classify("[daemon] ERROR boom"), Level::Error);
        assert_eq!(classify("[x] save failed: nope"), Level::Error);
        assert_eq!(classify("12:00:01 WARN slow"), Level::Warn);
        assert_eq!(classify("[daemon err] listening"), Level::Info);
        assert_eq!(classify("[a] error and warning"), Level::Error);
        assert_eq!(classify("plain"), Level::Info);
    }

    #[test]
    fn prefix_and_filter() {
        assert_eq!(prefix_len("[a b] x"), 5);
        assert_eq!(prefix_len("12:00:01 x"), 8);
        assert_eq!(prefix_len("x [a]"), 0);
        assert!(matches("[Daemon] Hello", "daemon"));
        assert!(matches("abc", ""));
        assert!(!matches("abc", "z"));
    }
}
