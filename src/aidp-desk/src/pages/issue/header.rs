//! Compact header: back, route, `#n title`, GitHub, pills (column, flow, liveness, PR, merge state, cost), actions.
use super::actions::{self, ActionsState};
use super::activity::liveness_chip;
use super::flow::{flow_icon, flow_pill, is_active};
use super::liveness::Liveness;
use super::pr::{behind_label, merge_badge, pr_facts};
use super::ticket::{column_of, route_of, ticket_icon, ticket_number, Route};
use super::unblock::Recovery;
use super::util::{open_in_browser, status_dot, wrapped_label};
use crate::api::types::issue::{IssueFlow, TicketPr};
use crate::api::types::Ticket;
use crate::cx::Cx;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};

pub struct HeaderIn<'a> {
    pub ticket: &'a Ticket,
    pub flow: Option<&'a IssueFlow>,
    /// `None` when the daemon has no record of the current session.
    pub liveness: Option<Liveness>,
    pub pr: Option<&'a TicketPr>,
    pub cost: String,
    pub recovery: &'a Recovery,
}

fn route_tone(r: Route) -> Tone {
    match r {
        Route::Code => Tone::Accent,
        Route::Art => Tone::Human,
        Route::Map => Tone::Ok,
        Route::Doc => Tone::Warn,
        Route::Audio => Tone::Accent,
    }
}

pub fn header(ui: &mut Ui, cx: &mut Cx, st: &mut ActionsState, h: &HeaderIn) {
    let t = theme::get();
    let ticket = h.ticket;
    let flow_active = h.flow.is_some_and(|f| is_active(&f.status));
    let facts = pr_facts(h.pr, h.flow);
    let term_id = format!("term:{}", ticket.key);
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(ticket_number(ticket))
                    .monospace()
                    .color(t.ink_muted),
            );
            let route = route_of(ticket);
            ui::pill(ui, route.glyph(), route_tone(route)).on_hover_text(route.label());
            status_dot(
                ui,
                h.flow
                    .map_or_else(|| ticket_icon(ticket), |f| flow_icon(&f.status)),
            );
            if let Some(c) = column_of(ticket) {
                ui::pill(ui, c.label(), c.tone());
            }
            if let Some((label, tone)) = h.flow.and_then(|f| flow_pill(&f.status)) {
                ui::pill(ui, label, tone);
            }
            if let Some(l) = h.liveness {
                liveness_chip(ui, l);
            }
            if let Some(b) = merge_badge(h.pr) {
                ui::pill(ui, b.label, b.tone).on_hover_text(b.title);
                if let Some(behind) = behind_label(h.pr) {
                    ui::pill(ui, &behind, Tone::Warn)
                        .on_hover_text("La branche de base a avancé depuis la création de la PR");
                }
            }
            let right = |ui: &mut Ui| {
                if !h.cost.is_empty() {
                    ui.label(
                        RichText::new(format!("$ {}", h.cost))
                            .monospace()
                            .color(t.ink_muted),
                    )
                    .on_hover_text("Coût total");
                }
                if let Some(url) = ticket.url.as_deref() {
                    if ui
                        .button(crate::theme::icon_job(
                            &format!("{} GitHub", egui_phosphor::regular::GITHUB_LOGO),
                            egui::TextFormat {
                                color: egui::Color32::PLACEHOLDER,
                                ..Default::default()
                            },
                        ))
                        .on_hover_text("Ouvrir sur GitHub")
                        .clicked()
                    {
                        open_in_browser(url);
                    }
                }
                if let (Some(n), Some(url)) = (facts.number, &facts.url) {
                    if ui
                        .button(crate::theme::icon_job(
                            &format!("{} PR #{n}", egui_phosphor::regular::GIT_PULL_REQUEST),
                            egui::TextFormat {
                                color: egui::Color32::PLACEHOLDER,
                                ..Default::default()
                            },
                        ))
                        .clicked()
                    {
                        open_in_browser(url);
                    }
                }
                if cx.action_button(
                    ui,
                    &term_id,
                    &format!("{} Session Claude", egui_phosphor::regular::TERMINAL_WINDOW),
                    &format!("/tickets/{}/terminal", super::util::enc(&ticket.key)),
                    Some(serde_json::json!({"open": false})),
                    None,
                ) {
                    cx.open_session_beside(crate::nav::SessionRequest::ClaudePending {
                        action: term_id.clone(),
                        title: format!("{} claude", ticket.key),
                    });
                }
                if !flow_active && ui.button("▶ Lancer un run…").clicked() {
                    cx.open_ticket_run_dialog(&ticket.key);
                }
            };
            // Not enough room left on the current row for the buttons: start a new row.
            if ui.available_size_before_wrap().x < theme::BP_COMPACT {
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                    egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true),
                    right,
                );
            } else {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
            }
        });
        wrapped_label(
            ui,
            &ticket.summary,
            egui::FontId::new(crate::theme::SIZE_PAGE, crate::theme::bold_family()),
            ui.visuals().text_color(),
        );
        if let Some(f) = h.flow {
            actions::issue_actions(ui, cx, st, f, h.recovery, &facts);
        }
    });
}
