//! Widgets shared by the settings sections: chip lists, labelled fields, the bottom save bar.
use crate::actions::ActionState;
use crate::settings_form::{chips_add, chips_join, chips_of, chips_remove};
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};

/// A list of removable chips + an add field (Enter or « Ajouter ») + a menu of `suggestions`.
/// True when the list changed.
pub(super) fn chips_ui(
    ui: &mut Ui,
    salt: impl std::hash::Hash,
    items: &mut Vec<String>,
    suggestions: &[String],
    enabled: bool,
    hint: &str,
) -> bool {
    let id = ui.make_persistent_id(("chips", salt));
    let mut changed = false;
    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal_wrapped(|ui| {
            let mut rm = None;
            for (i, v) in items.iter().enumerate() {
                let chip =
                    egui::Button::new(RichText::new(format!("{v}  ×")).size(theme::SIZE_SMALL))
                        .small()
                        .corner_radius(theme::RADIUS);
                if ui.add(chip).on_hover_text("Retirer").clicked() {
                    rm = Some(i);
                }
            }
            if let Some(i) = rm {
                chips_remove(items, i);
                changed = true;
            }
            let mut buf: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
            let r = ui.add(
                egui::TextEdit::singleline(&mut buf)
                    .hint_text(hint)
                    .desired_width(150.0),
            );
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let click = ui
                .add_enabled(!buf.trim().is_empty(), egui::Button::new("Ajouter").small())
                .clicked();
            if enter || click {
                changed |= chips_add(items, &buf);
                buf.clear();
            }
            ui.data_mut(|d| d.insert_temp(id, buf));
            let free: Vec<&String> = suggestions.iter().filter(|s| !items.contains(s)).collect();
            if !free.is_empty() {
                egui::ComboBox::from_id_salt((id, "sugg"))
                    .selected_text("Suggestions")
                    .show_ui(ui, |ui| {
                        for s in free {
                            if ui.selectable_label(false, s).clicked() {
                                changed |= chips_add(items, s);
                            }
                        }
                    });
            }
        });
    });
    changed
}

/// `chips_ui` over a comma-separated text (the form drafts keep lists as text).
pub(super) fn chips_text_ui(
    ui: &mut Ui,
    salt: impl std::hash::Hash,
    text: &mut String,
    suggestions: &[String],
    hint: &str,
) -> bool {
    let mut items = chips_of(text);
    let changed = chips_ui(ui, salt, &mut items, suggestions, true, hint);
    if changed {
        *text = chips_join(&items);
    }
    changed
}

/// Plain-language label, the raw key small and muted, one line of help, then the control.
pub(super) fn field(ui: &mut Ui, label: &str, key: &str, help: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(label).family(theme::bold_family()));
        if !key.is_empty() {
            ui.label(
                RichText::new(key)
                    .size(theme::SIZE_LABEL)
                    .monospace()
                    .color(theme::get().ink_faint),
            );
        }
    });
    if !help.is_empty() {
        ui::muted(ui, help);
    }
    add(ui);
    ui.add_space(theme::GAP);
}

pub(super) fn warn_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(Tone::Warn.color()));
}

/// Bottom bar: « Annuler » / « Enregistrer », the unsaved marker and the outcome. `(save, cancel)` clicks.
pub(super) fn save_bar(ui: &mut Ui, dirty: bool, state: &ActionState, saved: &str) -> (bool, bool) {
    let pending = *state == ActionState::Pending;
    let mut out = (false, false);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        out.1 = ui
            .add_enabled(dirty && !pending, egui::Button::new("Annuler"))
            .clicked();
        out.0 = ui
            .add_enabled(dirty && !pending, egui::Button::new("Enregistrer"))
            .clicked();
        if dirty {
            warn_label(ui, "modifications non enregistrées");
        }
        super::settings::status_ui(ui, state, saved);
    });
    out
}
