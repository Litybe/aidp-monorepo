//! Shared widgets. Nothing here animates or repaints by itself.
pub mod gauge;
pub mod images;
pub mod settle;
pub mod toasts;

use crate::actions::{ActionState, Actions};
use crate::api::client::Method;
use crate::store::{Query, State};
use crate::theme;
use egui::{Color32, RichText, Ui};
use serde_json::Value;

/// The four semantic tones of the app, plus accent and the human-step purple.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Warn,
    Danger,
    Muted,
    Accent,
    Human,
}

impl Tone {
    pub fn color(self) -> Color32 {
        let t = theme::get();
        match self {
            Tone::Ok => t.success,
            Tone::Warn => t.running,
            Tone::Danger => t.failure,
            Tone::Muted => t.pending,
            Tone::Accent => t.accent,
            Tone::Human => t.human,
        }
    }
    /// Translucent fill for badges.
    pub fn soft(self) -> Color32 {
        let c = self.color();
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 38)
    }
    /// Tone of a ticket / flow / run / session status string.
    pub fn of_status(status: &str) -> Tone {
        match status {
            "done" | "success" | "merged" | "allow" | "normal" => Tone::Ok,
            "running" | "in-progress" | "in-review" | "queued" | "waiting_external" | "pausing"
            | "conservative" | "waiting" | "waiting_gate" => Tone::Warn,
            "waiting_human" => Tone::Human,
            "failed" | "escalated" | "aborted" | "paused" | "blocked" | "cancelled" => Tone::Danger,
            s if s.starts_with("blocked") => Tone::Danger,
            _ => Tone::Muted,
        }
    }
}

pub fn page_title(ui: &mut Ui, title: &str) {
    ui.add_space(4.0);
    ui.heading(title);
    ui.add_space(theme::GAP);
}

/// Rounded badge with a tone.
pub fn pill(ui: &mut Ui, text: &str, tone: Tone) -> egui::Response {
    egui::Frame::new()
        .fill(tone.soft())
        .corner_radius(99)
        .inner_margin(egui::Margin::symmetric(8, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(tone.color()))
        })
        .response
}

/// Padded surface.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let t = theme::get();
    egui::Frame::new()
        .fill(t.card)
        .stroke(egui::Stroke::new(1.0, t.line))
        .corner_radius(theme::RADIUS)
        .inner_margin(theme::PAD as i8)
        // vertical: a card inside a row would otherwise lay its content out left to right.
        .show(ui, |ui| ui.vertical(add).inner)
        .inner
}

/// Dim secondary text.
pub fn muted(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(theme::get().ink_muted));
}

/// Two-step button: the first click arms it ("Confirmer ?" + cancel), the second fires. True on confirm.
pub fn confirm_button(ui: &mut Ui, id: &str, label: &str, tone: Tone) -> bool {
    let key = ui.make_persistent_id(("confirm", id));
    let armed = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    if !armed {
        if ui.button(label).clicked() {
            ui.data_mut(|d| d.insert_temp(key, true));
        }
        return false;
    }
    let mut fired = false;
    ui.horizontal(|ui| {
        if ui
            .button(RichText::new("Confirmer ?").color(tone.color()))
            .clicked()
        {
            fired = true;
        }
        if ui.button("Annuler").clicked() || fired {
            ui.data_mut(|d| d.insert_temp(key, false));
        }
    });
    fired
}

/// Button bound to a daemon call: "…" while pending, "✓" for 2 s after success, error as toast + red mark.
/// True when clicked (the call is already sent).
#[allow(clippy::too_many_arguments)]
pub fn action_button(
    ui: &mut Ui,
    actions: &mut Actions,
    id: &str,
    label: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
    ok_msg: Option<&str>,
) -> bool {
    let state = actions.state(id);
    let pending = state == ActionState::Pending;
    let suffix = match &state {
        ActionState::Pending => " …",
        ActionState::Done if actions.flash_left(id).is_some() => " ✓",
        ActionState::Failed(_) => " ✗",
        _ => "",
    };
    if let Some(left) = actions.flash_left(id) {
        ui.ctx().request_repaint_after(left); // one-shot: removes the mark
    }
    let clicked = ui
        .add_enabled(!pending, egui::Button::new(format!("{label}{suffix}")))
        .clicked();
    if clicked {
        actions.send(id, method, path, body, ok_msg);
    }
    clicked
}

/// Segmented tab bar over `(value, label)` pairs; true when the selection changed.
pub fn tab_bar<T: PartialEq + Clone>(ui: &mut Ui, current: &mut T, tabs: &[(T, &str)]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        for (value, label) in tabs {
            if ui.selectable_label(current == value, *label).clicked() && current != value {
                *current = value.clone();
                changed = true;
            }
        }
    });
    changed
}

/// Long list: only the visible rows are laid out (`ScrollArea::show_rows`).
pub fn virtual_list(
    ui: &mut Ui,
    row_height: f32,
    total: usize,
    mut row: impl FnMut(&mut Ui, usize),
) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, row_height, total, |ui, range| {
            for i in range {
                row(ui, i);
            }
        });
}

/// Loading / error / data view of a query. True when "Réessayer" was clicked (call `store.retry(key)`).
pub fn query_ui<T>(ui: &mut Ui, q: &Query<T>, add: impl FnOnce(&mut Ui, &T)) -> bool {
    let mut retry = false;
    if let (Some(e), State::Error) = (&q.error, q.state) {
        ui.horizontal(|ui| {
            ui.colored_label(
                Tone::Danger.color(),
                if e.is_not_found() {
                    "bientôt disponible".to_string()
                } else {
                    e.to_string()
                },
            );
            retry = ui.button("Réessayer").clicked();
        });
    }
    match &q.data {
        Some(d) => add(ui, d),
        None if q.state == State::Loading => muted(ui, "Chargement…"),
        None => {}
    }
    retry
}

/// Modal dialog; true when the user asked to close it (Escape / click outside). Draw only while open.
pub fn modal(ctx: &egui::Context, id: &str, title: &str, add: impl FnOnce(&mut Ui)) -> bool {
    egui::Modal::new(egui::Id::new(id))
        .show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading(title);
            ui.add_space(theme::GAP);
            add(ui);
        })
        .should_close()
}
