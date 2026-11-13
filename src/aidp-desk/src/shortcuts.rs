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
    fn palette() {
        let mut c = Chord::default();
        assert_eq!(c.feed("k", true, 0.0), Some(Shortcut::Palette));
        assert_eq!(c.feed("K", true, 0.0), Some(Shortcut::Palette));
        assert_eq!(c.feed("/", false, 0.0), Some(Shortcut::Palette));
        assert_eq!(c.feed("g", true, 0.0), None, "ctrl+g is not a chord");
    }
}
