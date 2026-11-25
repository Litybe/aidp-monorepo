//! Port of `pages/inbox/items.tsx`: the rows of each group and their actions.
use super::groups::{GroupId, InboxGroups, GROUPS};
use crate::api::keys;
use crate::api::types::issue::IssueFlow;
use crate::api::types::{InboxEntry, SessionInfo, Ticket};
use crate::cx::Cx;
use crate::pages::home::columns::{blocked_reason, ticket_number};
use crate::pages::issue::unblock::context_lines;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use serde_json::json;
use std::collections::HashMap;

/// Reply drafts: session id -> question (`""` = free text) -> answer. Bounded by the open entries.
pub type Drafts = HashMap<String, HashMap<String, String>>;

pub enum Row<'a> {
    Decision(&'a super::groups::FlowDecision<'a>, GroupId),
    Question(&'a InboxEntry),
    Blocked(&'a Ticket),
    Other(&'a InboxEntry),
}

/// The rows of one group, in its order.
pub fn group_rows<'a>(g: &'a InboxGroups<'a>, id: GroupId) -> Vec<Row<'a>> {
    match id {
        GroupId::Merges => g.merges.iter().map(|d| Row::Decision(d, id)).collect(),
        GroupId::Budget => g.budget.iter().map(|d| Row::Decision(d, id)).collect(),
        GroupId::Decisions => g.decisions.iter().map(|d| Row::Decision(d, id)).collect(),
        GroupId::Questions => g.questions.iter().map(|e| Row::Question(e)).collect(),
        GroupId::Blocked => g.blocked.iter().map(|t| Row::Blocked(t)).collect(),
        GroupId::Others => g.others.iter().map(|e| Row::Other(e)).collect(),
    }
}

/// Every row, group after group (the order Home cuts into).
pub fn all_rows<'a>(g: &'a InboxGroups<'a>) -> Vec<Row<'a>> {
    GROUPS.iter().flat_map(|d| group_rows(g, d.id)).collect()
}

/// Percent-encodes a path segment.
pub fn seg(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A card with a coloured left edge.
fn item(ui: &mut Ui, tone: Tone, add: impl FnOnce(&mut Ui)) {
    let t = crate::theme::get();
    let r = egui::Frame::new()
        .fill(t.card)
        .stroke(egui::Stroke::new(1.0, t.line))
        .corner_radius(crate::theme::RADIUS)
        .inner_margin(egui::Margin {
            left: 14,
            right: 10,
            top: 8,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .response
        .rect;
    let edge = egui::Rect::from_min_max(r.min, egui::pos2(r.min.x + 3.0, r.max.y));
    ui.painter().rect_filled(edge, 2, tone.color());
}

pub fn draw_row(ui: &mut Ui, cx: &mut Cx, drafts: &mut Drafts, row: &Row) {
    match row {
        Row::Decision(d, id) => decision(ui, cx, d, *id),
        Row::Question(e) => question(ui, cx, drafts, e),
        Row::Blocked(t) => blocked(ui, cx, t),
        Row::Other(e) => item(ui, Tone::Muted, |ui| {
            ui.label(RichText::new(&e.title).family(crate::theme::bold_family()));
            if let Some(d) = &e.detail {
                ui.label(
                    RichText::new(d)
                        .small()
                        .color(crate::theme::get().ink_faint),
                );
            }
        }),
    }
    ui.add_space(4.0);
}

fn decision(ui: &mut Ui, cx: &mut Cx, d: &super::groups::FlowDecision, group: GroupId) {
    let (approve, reject, tone) = match group {
        GroupId::Merges => ("Merger", None, Tone::Accent),
        GroupId::Budget => ("Autoriser", Some("Refuser"), Tone::Danger),
        _ => ("Approuver", Some("Rejeter"), Tone::Human),
    };
    let base = format!("/flows/{}/steps/{}", seg(&d.key), seg(&d.step_id));
    let id = format!("step:{}:{}", d.key, d.step_id);
    item(ui, tone, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 200.0).max(120.0));
                if ui
                    .link(
                        RichText::new(&d.entry.title)
                            .family(crate::theme::bold_family())
                            .color(crate::theme::get().ink),
                    )
                    .clicked()
                {
                    cx.open_issue(&d.key);
                }
                ui.label(
                    RichText::new(format!("{} / {}", d.key, d.step_id))
                        .monospace()
                        .small()
                        .color(crate::theme::get().ink_faint),
                );
                let fq = cx.get::<IssueFlow>(
                    &format!("flow/{}/i", d.key),
                    &format!("/flows/{}", seg(&d.key)),
                );
                let lines = fq
                    .data
                    .as_deref()
                    .and_then(|f| f.inbox.iter().rfind(|i| i.step == d.step_id))
                    .and_then(|i| i.context.as_ref())
                    .map(context_lines)
                    .unwrap_or_default();
                crate::pages::issue::actions::context_block(ui, &lines);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(label) = reject {
                    let rid = format!("{id}:reject");
                    if ui::confirm_button(ui, &rid, label, Tone::Danger) {
                        cx.post(&rid, &format!("{base}/reject"), None, Some("Refusé"));
                    }
                    ui::settle::on_done(cx, &rid, &[keys::INBOX]);
                }
                let aid = format!("{id}:approve");
                cx.action_button(ui, &aid, approve, &format!("{base}/approve"), None, None);
                ui::settle::on_done(cx, &aid, &[keys::INBOX]);
            });
        });
    });
}

fn blocked(ui: &mut Ui, cx: &mut Cx, t: &Ticket) {
    let id = format!("unblock:{}", t.key);
    item(ui, Tone::Warn, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 160.0).max(120.0));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(ticket_number(t))
                            .monospace()
                            .small()
                            .color(crate::theme::get().ink_faint),
                    );
                    let r = ui
                        .scope(|ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                            ui.link(
                                RichText::new(&t.summary)
                                    .family(crate::theme::bold_family())
                                    .color(crate::theme::get().ink),
                            )
                        })
                        .inner;
                    if r.on_hover_text(&t.summary).clicked() {
                        cx.open_issue(&t.key);
                    }
                });
                if let Some(r) = blocked_reason(t) {
                    ui::pill(ui, &r, Tone::Warn);
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                cx.action_button(
                    ui,
                    &id,
                    "Remettre prête",
                    &format!("/tickets/{}/status", seg(&t.key)),
                    Some(json!({"status": "todo", "reason": "débloquée depuis l’Inbox"})),
                    None,
                );
                ui::settle::on_done(cx, &id, &[keys::INBOX, keys::TICKET_LIST]);
            });
        });
    });
}

/// Body of `POST /sessions/{id}/reply` for structured answers.
pub fn answers_body(answers: &[(&str, &str)]) -> serde_json::Value {
    let map: serde_json::Map<_, _> = answers
        .iter()
        .map(|(q, a)| (q.to_string(), json!({"answer": a})))
        .collect();
    json!({ "answers": map })
}

fn question(ui: &mut Ui, cx: &mut Cx, drafts: &mut Drafts, e: &InboxEntry) {
    item(ui, Tone::Warn, |ui| {
        ui.label(RichText::new(&e.title).family(crate::theme::bold_family()));
        if let Some(d) = &e.detail {
            ui.label(
                RichText::new(d)
                    .small()
                    .color(crate::theme::get().ink_faint),
            );
        }
        let Some(sid) = e.session_id.as_deref() else {
            return;
        };
        let q = cx.get::<SessionInfo>(&keys::session(sid), &format!("/sessions/{}", seg(sid)));
        let questions = q
            .data
            .as_deref()
            .and_then(|s| s.pending_question.as_ref())
            .map(|p| p.questions.as_slice())
            .unwrap_or(&[]);
        let draft = drafts.entry(sid.to_string()).or_default();
        let id = format!("reply:{sid}");
        let pending = cx.action_state(&id) == crate::actions::ActionState::Pending;
        let mut body = None;
        ui.add_space(4.0);
        if questions.is_empty() {
            let text = draft.entry(String::new()).or_default();
            ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text("Réponse")
                    .desired_width(f32::INFINITY),
            );
            if ui
                .add_enabled(
                    !pending && !text.trim().is_empty(),
                    egui::Button::new("Répondre"),
                )
                .clicked()
            {
                body = Some(json!({ "text": text.trim() }));
            }
        } else {
            for question in questions {
                ui.label(RichText::new(&question.question).color(Tone::Warn.color()));
                let ans = draft.entry(question.question.clone()).or_default();
                ui.horizontal_wrapped(|ui| {
                    for o in &question.options {
                        if ui.radio(*ans == o.label, &o.label).clicked() {
                            ans.clone_from(&o.label);
                        }
                    }
                });
                ui.add(
                    egui::TextEdit::singleline(ans)
                        .hint_text(format!("Réponse : {}", question.question))
                        .desired_width(f32::INFINITY),
                );
            }
            let ready = questions
                .iter()
                .all(|q| draft.get(&q.question).is_some_and(|a| !a.trim().is_empty()));
            if ui
                .add_enabled(!pending && ready, egui::Button::new("Répondre"))
                .clicked()
            {
                let pairs: Vec<(&str, &str)> = questions
                    .iter()
                    .map(|q| (q.question.as_str(), draft[&q.question].as_str()))
                    .collect();
                body = Some(answers_body(&pairs));
            }
        }
        if let Some(b) = body {
            cx.post(
                &id,
                &format!("/sessions/{}/reply", seg(sid)),
                Some(b),
                Some("Réponse envoyée"),
            );
            drafts.remove(sid);
        }
        ui::settle::on_done(cx, &id, &[keys::INBOX, &keys::session(sid)]);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_body_shape() {
        assert_eq!(
            answers_body(&[("Quel style ?", "pixel")]),
            json!({"answers": {"Quel style ?": {"answer": "pixel"}}})
        );
    }

    #[test]
    fn segments_are_encoded() {
        assert_eq!(seg("GH-1"), "GH-1");
        assert_eq!(seg("a b/c"), "a%20b%2Fc");
    }
}
