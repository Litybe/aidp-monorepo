//! Shared widgets. Nothing here animates or repaints by itself.
pub mod gauge;
pub mod images;
pub mod session_meter;
pub mod settle;
pub mod toasts;

use crate::actions::{ActionState, Actions};
use crate::api::client::Method;
use crate::store::{Query, State};
use crate::theme;
use egui::{Color32, FontId, RichText, Ui};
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
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 36)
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

/// The page title lives in the top bar: only the breathing space stays.
pub fn page_title(ui: &mut Ui, _title: &str) {
    ui.add_space(4.0);
}

pub fn section_title(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(theme::bold(theme::SIZE_SECTION)));
}

pub fn section_label(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .font(theme::bold(theme::SIZE_LABEL))
            .extra_letter_spacing(0.7)
            .color(theme::get().ink_faint),
    );
}

pub fn dot(ui: &mut Ui, tone: Tone) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 14.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, tone.color());
}

/// Fixed-height (20 px), never-wrapping badge; the one place pills are drawn.
pub fn pill_with(ui: &mut Ui, text: &str, fill: Color32, fg: Color32) -> egui::Response {
    let g = ui.painter().layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(theme::SIZE_SMALL),
        fg,
    );
    let (rect, r) = ui.allocate_exact_size(
        egui::vec2((g.size().x + 16.0).max(20.0), 20.0),
        egui::Sense::hover(),
    );
    ui.painter().rect_filled(rect, 10.0, fill);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, fg);
    r
}

/// Rounded badge with a tone.
pub fn pill(ui: &mut Ui, text: &str, tone: Tone) -> egui::Response {
    pill_with(ui, text, tone.soft(), tone.color())
}

/// Neutral count badge.
pub fn count_pill(ui: &mut Ui, n: usize) {
    let t = theme::get();
    pill_with(ui, &n.to_string(), t.raised, t.ink_muted);
}

/// Padded surface.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let t = theme::get();
    egui::Frame::new()
        .fill(t.card)
        .stroke(egui::Stroke::new(1.0, t.line))
        .corner_radius(theme::RADIUS)
        .inner_margin(theme::CARD_PAD)
        // vertical: a card inside a row would otherwise lay its content out left to right.
        .show(ui, |ui| {
            // Frame margins sit outside the width asked from the parent: shrink to fit exactly.
            ui.set_width(ui.available_width());
            ui.vertical(add).inner
        })
        .inner
}

/// The one accent-filled action of a view.
pub fn primary_button(ui: &mut Ui, text: &str) -> egui::Response {
    let t = theme::get();
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .color(t.on_accent)
                .font(theme::bold(theme::SIZE_BODY)),
        )
        .fill(t.accent)
        .stroke(egui::Stroke::NONE)
        .min_size(egui::vec2(0.0, theme::BTN_H)),
    )
}

/// Flat button: no fill or stroke until hovered.
pub fn ghost_button(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add(
        egui::Button::new(text)
            .fill(Color32::TRANSPARENT)
            .stroke(egui::Stroke::NONE),
    )
}

/// One underline tab; `badge` paints a small accent dot at its top right.
pub fn tab_item(ui: &mut Ui, selected: bool, label: &str, badge: bool) -> egui::Response {
    let t = theme::get();
    let font = FontId::new(theme::SIZE_BODY, egui::FontFamily::Proportional);
    let w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), t.ink)
        .size()
        .x;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(w + 4.0, 32.0), egui::Sense::click());
    let color = if selected {
        t.ink
    } else if r.hovered() {
        t.ink_soft
    } else {
        t.ink_muted
    };
    let p = ui.painter();
    p.text(
        rect.center() - egui::vec2(0.0, 1.0),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        color,
    );
    if selected {
        p.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(rect.left(), rect.bottom() - 2.0),
                rect.right_bottom(),
            ),
            1.0,
            t.accent,
        );
    }
    if badge {
        p.circle_filled(rect.right_top() + egui::vec2(3.0, 8.0), 3.0, t.accent);
    }
    r
}

/// Hairline under a row of `tab_item`s.
pub fn tab_rule(ui: &mut Ui, y: f32) {
    let r = ui.max_rect();
    ui.painter()
        .hline(r.x_range(), y, egui::Stroke::new(1.0, theme::get().line));
}

/// Search box: magnifier, frameless input, 1px ring that turns accent on focus.
pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> egui::Response {
    let t = theme::get();
    let id = ui.make_persistent_id(("search", hint));
    let focused = ui.memory(|m| m.has_focus(id));
    egui::Frame::new()
        .fill(t.canvas)
        .stroke(egui::Stroke::new(
            1.0,
            if focused { t.accent } else { t.line_strong },
        ))
        .corner_radius(theme::RADIUS_INPUT)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_min_height(theme::INPUT_H - 14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(
                    RichText::new(egui_phosphor::regular::MAGNIFYING_GLASS).color(t.ink_faint),
                );
                ui.add(
                    egui::TextEdit::singleline(text)
                        .id(id)
                        .frame(false)
                        .hint_text(hint)
                        .desired_width(width.min(ui.available_width())),
                )
            })
            .inner
        })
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
        let first = if tone == Tone::Ok {
            let t = theme::get();
            egui::Button::new(
                RichText::new(label)
                    .color(t.on_accent)
                    .font(theme::bold(theme::SIZE_BODY)),
            )
            .fill(t.success)
        } else {
            egui::Button::new(label)
        };
        if ui.add(first).clicked() {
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

/// Underline tab bar over `(value, label)` pairs; true when the selection changed.
pub fn tab_bar<T: PartialEq + Clone>(ui: &mut Ui, current: &mut T, tabs: &[(T, &str)]) -> bool {
    let mut changed = false;
    let row = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (value, label) in tabs {
            if tab_item(ui, current == value, label, false).clicked() && current != value {
                *current = value.clone();
                changed = true;
            }
        }
    });
    tab_rule(ui, row.response.rect.bottom());
    changed
}

/// Content column of at most `max_w`, centred in the available width.
pub fn centered<R>(ui: &mut Ui, max_w: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let avail = ui.available_width();
    let w = avail.min(max_w);
    let side = ((avail - w) / 2.0).max(0.0);
    let gap = ui.spacing().item_spacing.x;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(side);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.set_width(w);
            add(ui)
        })
        .inner
    })
    .inner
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
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(if e.is_not_found() {
                        "bientôt disponible".to_string()
                    } else {
                        e.to_string()
                    })
                    .color(Tone::Danger.color()),
                )
                .wrap(),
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
        .frame(modal_frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(420.0_f32.min(ctx.screen_rect().width() - 32.0));
            modal_title(ui, title);
            add(ui);
        })
        .should_close()
}

/// Card surface of every dialog (modal, palette, run dialog).
pub fn modal_frame(ctx: &egui::Context) -> egui::Frame {
    let t = theme::get();
    egui::Frame::new()
        .fill(t.card)
        .stroke(egui::Stroke::new(1.0, t.line_strong))
        .corner_radius(theme::RADIUS_DIALOG)
        .inner_margin(theme::CARD_PAD)
        .shadow(ctx.style().visuals.window_shadow)
}

pub fn modal_title(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(theme::bold(15.0)));
    ui.add_space(theme::GAP);
}

/// Dialog footer: right-to-left, so `add` draws the primary button first, then the ghost "Annuler".
pub fn modal_footer(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(theme::GAP);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
}
