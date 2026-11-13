//! Buttons that post to the daemon: flow actions, gate, unblock, step retry / skip, force, manual and run launch.
use super::flow::is_active;
use super::pr::PrFacts;
use super::ticket::{column_of, ticket_number, FORCE_TARGETS};
use super::unblock::{
    can_abort, step_error_message, to_dev_body, to_test_body, FlowFacts, Recovery,
};
use super::util::enc;
use crate::actions::ActionState;
use crate::api::client::ApiError;
use crate::api::types::issue::IssueFlow;
use crate::api::types::Ticket;
use crate::cx::Cx;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use serde_json::{json, Value};

/// Where a two-call recovery stands: the abort goes first, the ticket moves only if it worked.
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chain {
    #[default]
    Idle,
    AwaitAbort,
}

#[derive(Default)]
pub struct ActionsState {
    pub chain: Chain,
    pub manual_pipeline: bool,
    pub manual_name: String,
    pub force_target: Option<&'static str>,
    pub launch: Option<LaunchForm>,
}

#[derive(Default)]
pub struct LaunchForm {
    pub template: bool,
    pub name: String,
    pub bug: bool,
    pub force: bool,
}

fn default_msg(e: &ApiError) -> String {
    e.to_string()
}

/// Inline result of action `id`: "…" while pending, `done` for 2 s, the error (mapped) until the next try.
pub fn feedback(ui: &mut Ui, cx: &mut Cx, id: &str, done: &str, map: fn(&ApiError) -> String) {
    match cx.action_state(id) {
        ActionState::Pending => ui::muted(ui, "…"),
        ActionState::Done => {
            if let Some(left) = cx.actions.flash_left(id) {
                ui.colored_label(Tone::Ok.color(), done);
                ui.ctx().request_repaint_after(left);
            }
        }
        ActionState::Failed(e) => {
            ui.colored_label(Tone::Danger.color(), map(&e));
        }
        ActionState::Idle => {}
    }
}

fn path_flow(key: &str, verb: &str) -> String {
    format!("/flows/{}/{verb}", enc(key))
}

fn path_step(key: &str, step: &str, verb: &str) -> String {
    format!("/flows/{}/steps/{}/{verb}", enc(key), enc(step))
}

/// A confirm-gated post. True when fired.
fn confirmed(
    ui: &mut Ui,
    cx: &mut Cx,
    id: &str,
    label: &str,
    path: &str,
    body: Option<Value>,
) -> bool {
    let fired = ui::confirm_button(ui, id, label, Tone::Danger);
    if fired {
        cx.post(id, path, body, None);
    }
    fired
}

/// Flow-level actions: pause / resume, abort, branch update, manual launch (retry / skip live on the step rows).
pub fn issue_actions(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut ActionsState,
    flow: &IssueFlow,
    recovery: &Recovery,
    pr: &PrFacts,
) {
    let key = flow.key.as_str();
    ui.horizontal_wrapped(|ui| {
        if is_active(&flow.status) {
            cx.action_button(
                ui,
                &format!("pause:{key}"),
                "Pause du flow",
                &path_flow(key, "pause"),
                None,
                None,
            );
        }
        if flow.status == "paused" || flow.status == "pausing" {
            cx.action_button(
                ui,
                &format!("resume:{key}"),
                "Reprendre le flow",
                &path_flow(key, "resume"),
                None,
                None,
            );
        }
        if can_abort(&flow.status) && !recovery.abort {
            confirmed(
                ui,
                cx,
                &format!("abort:{key}"),
                "Annuler le flow",
                &path_flow(key, "abort"),
                None,
            );
            feedback(ui, cx, &format!("abort:{key}"), "Flow annulé", default_msg);
        }
        if pr.updatable {
            let body = json!({"repo": pr.repo, "number": pr.number});
            cx.action_button(
                ui,
                &format!("update-branch:{key}"),
                "Mettre à jour la branche",
                "/prs/update-branch",
                Some(body),
                Some("Branche mise à jour"),
            );
        }
        for id in [format!("pause:{key}"), format!("resume:{key}")] {
            feedback(ui, cx, &id, "Fait", default_msg);
        }
    });
    egui::CollapsingHeader::new(RichText::new("Lancement manuel").small())
        .id_salt("manual-launch")
        .show(ui, |ui| manual_form(ui, cx, st, key));
}

fn manual_form(ui: &mut Ui, cx: &mut Cx, st: &mut ActionsState, key: &str) {
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("manual-mode")
            .selected_text(if st.manual_pipeline {
                "Pipeline"
            } else {
                "Action"
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut st.manual_pipeline, false, "Action");
                ui.selectable_value(&mut st.manual_pipeline, true, "Pipeline");
            });
        let name = ui.add(
            egui::TextEdit::singleline(&mut st.manual_name)
                .hint_text("ex. fix-review")
                .desired_width(180.0),
        );
        let ready = !st.manual_name.trim().is_empty();
        let submit = name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let id = format!("manual:{key}");
        let pending = cx.action_state(&id) == ActionState::Pending;
        if (ui
            .add_enabled(ready && !pending, egui::Button::new("Lancer"))
            .clicked()
            || submit)
            && ready
        {
            let field = if st.manual_pipeline {
                "pipeline"
            } else {
                "action"
            };
            let body = json!({ field: st.manual_name.trim() });
            cx.post(
                &id,
                &path_flow(key, "manual"),
                Some(body),
                Some("Lancement demandé"),
            );
        }
        feedback(ui, cx, &id, "Lancement demandé", default_msg);
    });
}

/// The gate decision (approve / reject) for the human step the flow waits on.
pub fn gate_actions(ui: &mut Ui, cx: &mut Cx, flow: &IssueFlow) {
    let Some(current) = flow.current.as_deref() else {
        return;
    };
    let key = flow.key.as_str();
    ui.horizontal_wrapped(|ui| {
        let ok = format!("approve:{key}:{current}");
        cx.action_button(
            ui,
            &ok,
            "Approuver",
            &path_step(key, current, "approve"),
            None,
            Some("Étape approuvée"),
        );
        let no = format!("reject:{key}:{current}");
        confirmed(
            ui,
            cx,
            &no,
            "Rejeter",
            &path_step(key, current, "reject"),
            None,
        );
        feedback(ui, cx, &ok, "Approuvé", default_msg);
        feedback(ui, cx, &no, "Rejeté", default_msg);
    });
}

/// The decision a human step waits for: prompt, then the buttons. Nothing otherwise.
pub fn gate_card(ui: &mut Ui, cx: &mut Cx, flow: &IssueFlow) {
    let Some(current) = flow.current.as_deref() else {
        return;
    };
    if flow.steps.get(current).map(|s| s.status.as_str()) != Some("waiting_human") {
        return;
    }
    let prompt = flow
        .inbox
        .iter()
        .rfind(|i| i.step == current)
        .and_then(|i| i.prompt.clone());
    let t = theme::get();
    egui::Frame::new()
        .fill(Tone::Human.soft())
        .stroke(egui::Stroke::new(1.0, t.human))
        .corner_radius(theme::RADIUS)
        .inner_margin(theme::PAD as i8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                super::util::status_dot(ui, super::flow::IconStatus::Human);
                ui.label(RichText::new("Validation requise : ").strong());
                ui.label(RichText::new(current).monospace());
            });
            if let Some(p) = prompt {
                ui.label(RichText::new(p).color(t.ink_soft));
            }
            gate_actions(ui, cx, flow);
        });
}

/// Retry / skip of one step (the skip asks first), with the daemon refusals in French.
pub fn step_actions(ui: &mut Ui, cx: &mut Cx, flow_key: &str, step: &str) {
    let (retry, skip) = (
        format!("step:{flow_key}:{step}:retry"),
        format!("step:{flow_key}:{step}:skip"),
    );
    let busy = cx.action_state(&retry) == ActionState::Pending
        || cx.action_state(&skip) == ActionState::Pending;
    ui.horizontal_wrapped(|ui| {
        let r = ui.add_enabled(!busy, egui::Button::new("Relancer l'étape"));
        if r.clicked() {
            cx.post(&retry, &path_step(flow_key, step, "retry"), None, None);
        }
        if ui::confirm_button(ui, &skip, "Passer l'étape", Tone::Danger) {
            cx.post(&skip, &path_step(flow_key, step, "skip"), None, None);
        }
        feedback(ui, cx, &retry, "Étape relancée", step_error_message);
        feedback(ui, cx, &skip, "Étape passée", step_error_message);
    });
}

/// Abort the flow, put the ticket back in test or dev. Renders only what the state allows.
pub fn recovery_buttons(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut ActionsState,
    ticket: &Ticket,
    facts: Option<&FlowFacts>,
    r: &Recovery,
) {
    let tkey = ticket.key.as_str();
    let status_path = format!("/tickets/{}/status", enc(tkey));
    ui.horizontal_wrapped(|ui| {
        if let (Some(f), true) = (facts, r.abort_and_test) {
            let id = format!("recover-chain:{}", f.key);
            if ui::confirm_button(ui, &id, "Annuler le flow et remettre en test", Tone::Danger) {
                cx.post(&id, &path_flow(&f.key, "abort"), None, None);
                st.chain = Chain::AwaitAbort;
            }
        }
        if r.reset_ticket {
            if ui.button("Remettre en test").clicked() {
                cx.post(
                    "recover-status",
                    &status_path,
                    Some(to_test_body()),
                    Some("Remis en test"),
                );
            }
            if ui.button("Remettre en dev").clicked() {
                cx.post(
                    "recover-status",
                    &status_path,
                    Some(to_dev_body()),
                    Some("Remis en dev"),
                );
            }
        }
        if let (Some(f), true) = (facts, r.abort) {
            let id = format!("recover-abort:{}", f.key);
            confirmed(
                ui,
                cx,
                &id,
                "Annuler le flow",
                &path_flow(&f.key, "abort"),
                None,
            );
            feedback(ui, cx, &id, "Flow annulé", default_msg);
        }
        if let Some(f) = facts {
            feedback(
                ui,
                cx,
                &format!("recover-chain:{}", f.key),
                "Flow annulé",
                default_msg,
            );
        }
        feedback(ui, cx, "recover-status", "Ticket déplacé", default_msg);
    });
}

/// Runs the second call of « annuler puis remettre en test » once the abort succeeded; drops it on failure.
pub fn drive_chain(
    cx: &mut Cx,
    st: &mut ActionsState,
    facts: Option<&FlowFacts>,
    ticket_key: &str,
) {
    if st.chain != Chain::AwaitAbort {
        return;
    }
    let Some(f) = facts else {
        st.chain = Chain::Idle;
        return;
    };
    match cx.action_state(&format!("recover-chain:{}", f.key)) {
        ActionState::Done => {
            st.chain = Chain::Idle;
            cx.post(
                "recover-status",
                &format!("/tickets/{}/status", enc(ticket_key)),
                Some(to_test_body()),
                Some("Flow annulé, ticket remis en test"),
            );
        }
        ActionState::Failed(_) | ActionState::Idle => st.chain = Chain::Idle,
        ActionState::Pending => {}
    }
}

/// « Débloquer » block: only when the ticket is blocked or its flow is dead, pausing or stuck.
pub fn unblock_block(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut ActionsState,
    ticket: &Ticket,
    facts: Option<&FlowFacts>,
    r: &Recovery,
) {
    if !r.needed {
        return;
    }
    let t = theme::get();
    egui::Frame::new()
        .fill(Tone::Warn.soft())
        .stroke(egui::Stroke::new(1.0, t.running))
        .corner_radius(theme::RADIUS)
        .inner_margin(theme::PAD as i8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Débloquer").strong());
            ui::muted(ui, "Un flow mort empêche le dispatcher de reprendre le ticket tant qu'il existe : annule-le, puis remets le ticket dans la bonne voie.");
            recovery_buttons(ui, cx, st, ticket, facts, r);
        });
}

/// Moves a stuck ticket to any column by hand: the daemon skips the steps before it.
pub fn force_move(ui: &mut Ui, cx: &mut Cx, st: &mut ActionsState, ticket: &Ticket) {
    let column = column_of(ticket);
    let options: Vec<_> = FORCE_TARGETS.iter().filter(|t| t.2 != column).collect();
    if st
        .force_target
        .is_some_and(|c| !options.iter().any(|o| o.0 == c))
    {
        st.force_target = None;
    }
    let chosen = options.iter().find(|o| Some(o.0) == st.force_target);
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("force-target")
            .selected_text(chosen.map_or("Forcer vers…", |c| c.1))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut st.force_target, None, "Forcer vers…");
                for o in &options {
                    ui.selectable_value(&mut st.force_target, Some(o.0), o.1);
                }
            });
        let id = format!("force:{}", ticket.key);
        if let Some(c) = chosen {
            let body = json!({"target": c.0, "reason": "forcée depuis le front"});
            let path = format!("/tickets/{}/force", enc(&ticket.key));
            if ui::confirm_button(ui, &id, "Forcer", Tone::Danger) {
                cx.post(&id, &path, Some(body), Some("Ticket forcé"));
            }
        }
        feedback(ui, cx, &id, "Ticket forcé", default_msg);
    });
}

/// « Lancer un run… » on one issue: a flow or a pipeline alone, track, force.
pub fn launch_modal(cx: &mut Cx, st: &mut ActionsState, ticket: &Ticket) {
    let Some(form) = st.launch.as_mut() else {
        return;
    };
    let id = format!("launch:{}", ticket.key);
    if cx.action_state(&id) == ActionState::Done {
        let key = match cx.actions.take_result(&id) {
            Some(v) => v
                .get("flowKey")
                .and_then(Value::as_str)
                .unwrap_or(&ticket.key)
                .to_string(),
            None => ticket.key.clone(),
        };
        st.launch = None;
        cx.open_issue(&key);
        return;
    }
    let ctx = cx.ctx;
    let state = cx.action_state(&id);
    let number = ticket_number(ticket);
    let (mut cancel, mut fire) = (false, false);
    let esc = ui::modal(
        ctx,
        "launch-run",
        &format!("Lancer un run — {number}"),
        |ui| {
            ui::muted(ui, &ticket.summary);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut form.template, false, "Flow");
                ui.selectable_value(&mut form.template, true, "Pipeline seul");
            });
            ui.add(
                egui::TextEdit::singleline(&mut form.name)
                    .hint_text(if form.template {
                        "id du pipeline"
                    } else {
                        "id du flow"
                    })
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal(|ui| {
                ui.label("Track");
                ui.selectable_value(&mut form.bug, false, "standard");
                ui.selectable_value(&mut form.bug, true, "bug");
            });
            ui.checkbox(
                &mut form.force,
                "Forcer (ticket bloqué, non prêt ou dispatcher en pause)",
            );
            if let ActionState::Failed(e) = &state {
                ui.colored_label(Tone::Danger.color(), e.to_string());
            }
            ui.horizontal(|ui| {
                fire = ui
                    .add_enabled(
                        !form.name.trim().is_empty() && state != ActionState::Pending,
                        egui::Button::new("Lancer"),
                    )
                    .clicked();
                cancel = ui.button("Annuler").clicked();
            });
        },
    );
    if fire {
        let mut body = json!({ "track": if form.bug { "bug" } else { "standard" } });
        body[if form.template { "template" } else { "flow" }] = json!(form.name.trim());
        if form.force {
            body["force"] = json!(true);
        }
        cx.post(
            &id,
            &format!("/tickets/{}/start", enc(&ticket.key)),
            Some(body),
            Some("Run lancé"),
        );
    }
    if esc || cancel {
        st.launch = None;
    }
}
