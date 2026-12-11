//! Global shortcuts: Ctrl+K (palette hook), `/` (palette), chord `g` + page key within 1500 ms.
//! The caller skips them while a text field has focus (except Ctrl+K).
use crate::nav::{Route, NAV_ITEMS};

/// Second key of a `g` chord must follow within this window (checked on the next key: no timer).
pub const CHORD_MS: f64 = 1500.0;

#[derive(Debug, PartialEq, Eq)]
pub enum Shortcut {
    Palette,
    Go(Route),
    /// A lone `g`: waiting for the second key.
    Chord,
}

/// Page history and action history keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hist {
    Back,
    Forward,
    Undo,
    Redo,
}

/// Alt+←/→ and Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z only when no text field / terminal has focus (a field keeps its own
/// undo and cursor keys); auto-repeat is ignored.
pub fn resolve_key(key: egui::Key, m: egui::Modifiers, typing: bool, repeat: bool) -> Option<Hist> {
    use egui::Key::*;
    if typing || repeat {
        return None;
    }
    if m.alt {
        return match key {
            ArrowLeft => Some(Hist::Back),
            ArrowRight => Some(Hist::Forward),
            _ => None,
        };
    }
    if !m.command {
        return None;
    }
    match key {
        Z if m.shift => Some(Hist::Redo),
        Z => Some(Hist::Undo),
        Y if !m.shift => Some(Hist::Redo),
        _ => None,
    }
}

/// Side mouse buttons.
pub fn resolve_mouse(b: egui::PointerButton) -> Option<Hist> {
    match b {
        egui::PointerButton::Extra1 => Some(Hist::Back),
        egui::PointerButton::Extra2 => Some(Hist::Forward),
        _ => None,
    }
}

#[derive(Default)]
pub struct Chord {
    pending_since: Option<f64>,
}

impl Chord {
    /// `key`: the typed text of one key press (`"g"`, `"$"`, `"k"`); `now_ms` any monotonic clock.
    pub fn feed(&mut self, key: &str, ctrl: bool, now_ms: f64) -> Option<Shortcut> {
        let pending = self.pending_since.take();
        if ctrl {
            return key.eq_ignore_ascii_case("k").then_some(Shortcut::Palette);
        }
        if pending.is_some_and(|t| now_ms - t <= CHORD_MS) {
            let c = key.chars().next().filter(|_| key.chars().count() == 1)?;
            if let Some(item) = NAV_ITEMS
                .iter()
                .find(|i| i.key == Some(c.to_ascii_lowercase()))
            {
                return Some(Shortcut::Go(item.route.clone()));
            }
        }
        match key {
            "g" => {
                self.pending_since = Some(now_ms);
                Some(Shortcut::Chord)
            }
            "/" => Some(Shortcut::Palette),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord() {
        let mut c = Chord::default();
        assert_eq!(c.feed("g", false, 0.0), Some(Shortcut::Chord));
        assert_eq!(c.feed("b", false, 1000.0), Some(Shortcut::Go(Route::Board)));
        assert_eq!(c.feed("b", false, 1100.0), None, "chord consumed");
        c.feed("g", false, 0.0);
        assert_eq!(
            c.feed("$", false, 1500.0),
            Some(Shortcut::Go(Route::Budget))
        );
        c.feed("g", false, 0.0);
        assert_eq!(c.feed("h", false, 1501.0), None, "too late");
        c.feed("g", false, 0.0);
        assert_eq!(c.feed("x", false, 10.0), None, "unknown second key cancels");
        assert_eq!(c.feed("s", false, 20.0), None);
        c.feed("g", false, 0.0);
        assert_eq!(
            c.feed("g", false, 10.0),
            Some(Shortcut::Go(Route::Agents)),
            "g g opens the agents"
        );
        c.feed("g", false, 0.0);
        assert_eq!(c.feed("m", false, 20.0), Some(Shortcut::Go(Route::Memory)));
    }

    #[test]
    fn history_keys() {
        use egui::{Key, Modifiers as M};
        let r = |k, m, t| resolve_key(k, m, t, false);
        assert_eq!(r(Key::ArrowLeft, M::ALT, false), Some(Hist::Back));
        assert_eq!(r(Key::ArrowRight, M::ALT, false), Some(Hist::Forward));
        assert_eq!(r(Key::ArrowRight, M::ALT, true), None, "typing / terminal");
        assert_eq!(
            resolve_key(Key::ArrowLeft, M::ALT, false, true),
            None,
            "repeat"
        );
        assert_eq!(resolve_key(Key::Z, M::COMMAND, false, true), None, "repeat");
        assert_eq!(r(Key::Z, M::COMMAND, false), Some(Hist::Undo));
        assert_eq!(r(Key::Y, M::COMMAND, false), Some(Hist::Redo));
        assert_eq!(r(Key::Z, M::COMMAND | M::SHIFT, false), Some(Hist::Redo));
        assert_eq!(r(Key::Z, M::COMMAND, true), None, "field keeps its undo");
        assert_eq!(r(Key::Y, M::COMMAND | M::SHIFT, false), None);
        assert_eq!(r(Key::Z, M::NONE, false), None);
        assert_eq!(r(Key::ArrowLeft, M::NONE, false), None);
        assert_eq!(resolve_mouse(egui::PointerButton::Extra1), Some(Hist::Back));
        assert_eq!(
            resolve_mouse(egui::PointerButton::Extra2),
            Some(Hist::Forward)
        );
        assert_eq!(resolve_mouse(egui::PointerButton::Primary), None);
    }

    #[test]
    fn palette() {
        let mut c = Chord::default();
        assert_eq!(c.feed("k", true, 0.0), Some(Shortcut::Palette));
        assert_eq!(c.feed("K", true, 0.0), Some(Shortcut::Palette));
        assert_eq!(c.feed("/", false, 0.0), Some(Shortcut::Palette));
        assert_eq!(c.feed("g", true, 0.0), None, "ctrl+g is not a chord");
    }
}
