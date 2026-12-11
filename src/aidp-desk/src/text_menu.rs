//! Right-click menu on text (fields and selectable labels): Cut / Copy / Paste / Select all / Undo / Redo.
//! One menu for the whole app: opened at the end of a frame when the pointer shows the text cursor and no other
//! menu opened; the chosen action is replayed as egui input events at the start of the next frame.
use crate::nav::Nav;
use crate::ui::toasts::Toasts;
use egui::{Context, Event, Key, Modifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAct {
    Cut,
    Copy,
    Paste,
    SelectAll,
    Undo,
    Redo,
}

const ACTS: [TextAct; 6] = [
    TextAct::Cut,
    TextAct::Copy,
    TextAct::Paste,
    TextAct::SelectAll,
    TextAct::Undo,
    TextAct::Redo,
];

impl TextAct {
    fn label(self) -> &'static str {
        match self {
            TextAct::Cut => "Couper",
            TextAct::Copy => "Copier",
            TextAct::Paste => "Coller",
            TextAct::SelectAll => "Tout sélectionner",
            TextAct::Undo => "Annuler",
            TextAct::Redo => "Rétablir",
        }
    }
    fn hint(self) -> &'static str {
        match self {
            TextAct::Cut => "Ctrl+X",
            TextAct::Copy => "Ctrl+C",
            TextAct::Paste => "Ctrl+V",
            TextAct::SelectAll => "Ctrl+A",
            TextAct::Undo => "Ctrl+Z",
            TextAct::Redo => "Ctrl+Y",
        }
    }
}

/// On a field everything applies; on read-only text only Copy, plus the app-level undo / redo.
pub fn enabled(a: TextAct, editable: bool, can_undo: bool, can_redo: bool) -> bool {
    match a {
        TextAct::Copy => true,
        TextAct::Cut | TextAct::Paste | TextAct::SelectAll => editable,
        TextAct::Undo => editable || can_undo,
        TextAct::Redo => editable || can_redo,
    }
}

struct Open {
    pos: egui::Pos2,
    editable: bool,
    focus: Option<egui::Id>,
}

#[derive(Default)]
pub struct TextMenu {
    open: Option<Open>,
    /// Where the enabled « Copier » button was drawn last frame (see `apply`).
    copy_rect: Option<egui::Rect>,
    pending: Vec<(TextAct, bool, Option<egui::Id>)>,
}

fn key(k: Key) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    }
}

impl TextMenu {
    /// Start of frame: replays the chosen actions, before any widget reads its input.
    pub fn apply(&mut self, ctx: &Context, nav: &mut Nav, toasts: &mut Toasts) {
        // A press outside any label drops the label selection at the end of this frame, before the click on
        // « Copier » is released: copy on press instead.
        let press = ctx.input(|i| {
            i.pointer
                .primary_pressed()
                .then(|| i.pointer.interact_pos())
                .flatten()
        });
        if let (Some(p), Some(r), Some(o)) = (press, self.copy_rect, &self.open) {
            if !o.editable && r.contains(p) {
                ctx.input_mut(|i| i.events.push(Event::Copy));
            }
        }
        for (act, editable, focus) in std::mem::take(&mut self.pending) {
            if let Some(id) = focus.filter(|_| editable) {
                ctx.memory_mut(|m| m.request_focus(id));
            }
            let ev = match act {
                TextAct::Copy if !editable => None,
                TextAct::Copy => Some(Event::Copy),
                TextAct::Cut => Some(Event::Cut),
                TextAct::Paste => match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                    Ok(t) => Some(Event::Paste(t)),
                    Err(_) => {
                        toasts.err("Presse-papiers inaccessible");
                        None
                    }
                },
                TextAct::SelectAll => Some(key(Key::A)),
                TextAct::Undo if editable => Some(key(Key::Z)),
                TextAct::Redo if editable => Some(key(Key::Y)),
                TextAct::Undo => {
                    nav.pending_hist = Some(false);
                    None
                }
                TextAct::Redo => {
                    nav.pending_hist = Some(true);
                    None
                }
            };
            if let Some(e) = ev {
                ctx.input_mut(|i| i.events.push(e));
            }
        }
    }

    /// End of frame: opens on a right click over text unless another popup took it, draws, closes.
    pub fn show(&mut self, ctx: &Context, nav: &Nav) {
        let over_text = ctx.output(|o| o.cursor_icon) == egui::CursorIcon::Text;
        if ctx.input(|i| i.pointer.secondary_clicked())
            && over_text
            && !ctx.memory(|m| m.any_popup_open())
        {
            // Editable only when the widget under the pointer is a text field (not merely a focused one elsewhere).
            let field = ctx.interaction_snapshot(|s| {
                s.hovered
                    .iter()
                    .copied()
                    .find(|id| egui::text_edit::TextEditState::load(ctx, *id).is_some())
            });
            self.open = ctx.input(|i| i.pointer.interact_pos()).map(|pos| Open {
                pos,
                editable: field.is_some(),
                focus: field,
            });
            return;
        }
        let Some(o) = &self.open else { return };
        let mut chosen = None;
        let mut copied_at = None;
        let area = egui::Area::new(egui::Id::new("text-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(o.pos)
            .show(ctx, |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    ui.set_min_width(200.0);
                    for a in ACTS {
                        if a == TextAct::Undo {
                            ui.separator();
                        }
                        let on = enabled(a, o.editable, nav.hist.can_undo(), nav.hist.can_redo());
                        let b = egui::Button::new(a.label()).shortcut_text(a.hint());
                        let r = ui.add_enabled(on, b);
                        if a == TextAct::Copy {
                            copied_at = Some(r.rect);
                        }
                        if r.clicked() {
                            chosen = Some(a);
                        }
                    }
                });
            });
        self.copy_rect = copied_at;
        if let Some(a) = chosen {
            self.pending.push((a, o.editable, o.focus));
            self.open = None;
            ctx.request_repaint();
        } else if ctx.input(|i| {
            i.key_pressed(Key::Escape)
                || (i.pointer.any_pressed() && !area.response.contains_pointer())
        }) {
            self.open = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn availability() {
        use TextAct::*;
        for a in ACTS {
            assert!(enabled(a, true, false, false), "field: all enabled");
        }
        assert!(enabled(Copy, false, false, false));
        for a in [Cut, Paste, SelectAll, Undo, Redo] {
            assert!(!enabled(a, false, false, false), "{a:?} read-only");
        }
        assert!(enabled(Undo, false, true, false) && !enabled(Redo, false, true, false));
        assert!(enabled(Redo, false, false, true));
    }
}
