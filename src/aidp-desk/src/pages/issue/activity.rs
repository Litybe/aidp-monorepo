//! « Activité »: one card per session of the flow, liveness, live feed and the reply forms.
use super::actions::feedback;
use super::flow::{run_session, session_refs, SessionRef};
use super::liveness::{ago_label, liveness_of, next_flip_ms, Liveness, LivenessInput};
use super::util::enc;
use crate::api::client::ApiError;
use crate::api::types::issue::{IssueRun, SessionRec};
use crate::api::types::AskQuestion;
use crate::cx::Cx;
use crate::format::{datetime_iso, elapsed, now_ms};
use crate::realtime::{LineKind, StreamLine, StreamStatus};
use crate::session_status::is_live;
use crate::store::State;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// Pixels from the bottom within which the feed counts as « following ».
const FOLLOW_SLACK_PX: f32 = 24.0;

#[derive(Default)]
pub struct ActivityState {
    /// Answers typed in question forms, by `session` + `question`.
    pub answers: HashMap<String, String>,
    /// Free-text replies by session.
    pub replies: HashMap<String, String>,
    /// Feeds whose « reprendre le suivi » was clicked.
    pub resume: HashMap<String, bool>,
}

/// Session record + what the SSE stream said (the stream opens only while the session runs, or when forced).
pub struct Activity {
    pub id: String,
    pub rec: Option<Arc<SessionRec>>,
    pub unavailable: bool,
    /// `None` while no stream is open.
    pub stream: Option<StreamStatus>,
    pub last_event_at: Option<f64>,
    pub awaiting_reply: bool,
    pub lines: Vec<StreamLine>,
}

impl Activity {
    pub fn input(&self, now: f64) -> LivenessInput<'_> {
        LivenessInput {
            status: self.rec.as_ref().map(|r| r.status.as_str()),
            awaiting_reply: self.awaiting_reply,
            last_event_at: self.last_event_at,
            started_at: self.rec.as_ref().and_then(|r| r.started_at.as_deref()),
            now,
        }
    }
    pub fn liveness(&self, now: f64) -> Liveness {
        liveness_of(&self.input(now))
    }
}

/// Loads the session record and, when the session runs (or `force`), reads its stream.
pub fn load(cx: &mut Cx, id: &str, force: bool, want_lines: bool) -> Activity {
    let q = cx.get::<SessionRec>(
        &format!("sessions/one/{id}/i"),
        &format!("/sessions/{}", enc(id)),
    );
    let rec = q.data.clone();
    let mut a = Activity {
        id: id.to_string(),
        unavailable: q.state == crate::store::State::Error && rec.is_none(),
        stream: None,
        last_event_at: None,
        awaiting_reply: rec.as_ref().is_some_and(|r| r.pending_question.is_some()),
        lines: vec![],
        rec,
    };
    let running = a.rec.as_ref().is_some_and(|r| is_live(&r.status));
    if a.rec.is_some() && (running || force) {
        let s = cx.session_stream(id);
        a.stream = Some(s.status());
        a.last_event_at = s.last_event_at();
        a.awaiting_reply |= running && s.last_kind() == Some(LineKind::Question);
        if want_lines {
            a.lines = s.lines();
        }
    }
    a
}

/// Re-evaluates once when the liveness (or a stuck flow) is due to flip: one-shot, no polling.
pub fn schedule_flip(ctx: &egui::Context, a: &Activity, now: f64) {
    if let Some(ms) = next_flip_ms(&a.input(now)) {
        ctx.request_repaint_after(Duration::from_millis(ms as u64));
    }
}

pub fn liveness_chip(ui: &mut Ui, l: Liveness) {
    ui::pill(ui, l.label(), l.tone()).on_hover_text("Activité de l'agent");
}

fn kind_color(k: LineKind) -> egui::Color32 {
    let t = theme::get();
    match k {
        LineKind::Text => t.ink,
        LineKind::Tool => t.accent,
        LineKind::Question => t.running,
        LineKind::Result => t.success,
        LineKind::Done => t.ink_faint,
    }
}

/// Live feed: tool calls on one line, follows the end until the user scrolls up (then « reprendre le suivi »).
fn feed(ui: &mut Ui, st: &mut ActivityState, id: &str, lines: &[StreamLine]) {
    let t = theme::get();
    let resume = st.resume.remove(id).unwrap_or(false);
    let out = egui::Frame::new()
        .fill(t.canvas)
        .stroke(egui::Stroke::new(1.0, t.line))
        .corner_radius(6)
        .inner_margin(6)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("feed", id))
                .max_height(288.0)
                .auto_shrink([false, true])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if lines.is_empty() {
                        ui::muted(ui, "Aucune activité reçue.");
                    }
                    for l in lines {
                        let text = match l.kind {
                            LineKind::Tool => format!("› {}", l.text),
                            LineKind::Question => format!("? {}", l.text),
                            _ => l.text.clone(),
                        };
                        let single = text.split_whitespace().collect::<Vec<_>>().join(" ");
                        ui.add(
                            egui::Label::new(
                                RichText::new(single)
                                    .monospace()
                                    .small()
                                    .color(kind_color(l.kind)),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&l.text);
                    }
                    if resume {
                        ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
                    }
                })
        })
        .inner;
    let away = out.content_size.y - out.state.offset.y - out.inner_rect.height();
    if away > FOLLOW_SLACK_PX
        && ui
            .link("Défilement en pause : reprendre le suivi")
            .clicked()
    {
        st.resume.insert(id.to_string(), true);
        ui.ctx().request_repaint();
    }
}

fn warn_frame<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(Tone::Warn.soft())
        .stroke(egui::Stroke::new(1.0, theme::get().running))
        .corner_radius(theme::RADIUS)
        .inner_margin(theme::PAD as i8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn reply_msg(e: &ApiError) -> String {
    e.to_string()
}

/// The questions the agent asked: options and free text, one answer each; posts `/sessions/{id}/reply`.
pub fn question_form(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut ActivityState,
    session: &str,
    questions: &[AskQuestion],
) {
    let id = format!("reply:{session}");
    let akey = |q: &str| format!("{session}\u{1f}{q}");
    warn_frame(ui, |ui| {
        for q in questions {
            ui.label(RichText::new(&q.question).color(theme::get().running));
            let answer = st.answers.entry(akey(&q.question)).or_default();
            ui.horizontal_wrapped(|ui| {
                for o in &q.options {
                    ui.radio_value(answer, o.label.clone(), &o.label);
                }
            });
            ui.add(
                egui::TextEdit::singleline(answer)
                    .hint_text("Réponse")
                    .desired_width(f32::INFINITY),
            );
        }
        let ready = questions.iter().all(|q| {
            st.answers
                .get(&akey(&q.question))
                .is_some_and(|a| !a.trim().is_empty())
        });
        ui.horizontal(|ui| {
            let pending = cx.action_state(&id) == crate::actions::ActionState::Pending;
            if ui
                .add_enabled(ready && !pending, egui::Button::new("Répondre"))
                .clicked()
            {
                let answers: serde_json::Map<_, _> = questions
                    .iter()
                    .map(|q| {
                        let a = st
                            .answers
                            .get(&akey(&q.question))
                            .cloned()
                            .unwrap_or_default();
                        (q.question.clone(), json!({ "answer": a }))
                    })
                    .collect();
                cx.post(
                    &id,
                    &format!("/sessions/{}/reply", enc(session)),
                    Some(json!({ "answers": answers })),
                    None,
                );
                cx.invalidate(&format!("sessions/one/{session}"));
            }
            feedback(ui, cx, &id, "Réponse envoyée", reply_msg);
        });
    });
}

/// Free-text reply to a running session whose last event is a question the record does not carry.
fn reply_box(ui: &mut Ui, cx: &mut Cx, st: &mut ActivityState, session: &str) {
    let id = format!("reply:{session}");
    let text = st.replies.entry(session.to_string()).or_default();
    warn_frame(ui, |ui| {
        ui.horizontal(|ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text("Réponse à l'agent")
                    .desired_width(320.0_f32.min(ui.available_width() - 90.0).max(120.0)),
            );
            let pending = cx.action_state(&id) == crate::actions::ActionState::Pending;
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let go = ui
                .add_enabled(
                    !text.trim().is_empty() && !pending,
                    egui::Button::new("Répondre"),
                )
                .clicked()
                || enter;
            if go && !text.trim().is_empty() {
                cx.post(
                    &id,
                    &format!("/sessions/{}/reply", enc(session)),
                    Some(json!({ "text": text.trim() })),
                    None,
                );
                cx.invalidate(&format!("sessions/one/{session}"));
                text.clear();
            }
            feedback(ui, cx, &id, "Réponse envoyée", reply_msg);
        });
    });
}

/// Live view of one session (nested under a step or a stage): pending question, then the feed.
pub fn session_panel(ui: &mut Ui, cx: &mut Cx, st: &mut ActivityState, id: &str) {
    let a = load(cx, id, true, true);
    activity_body(ui, cx, st, &a, true);
}

fn activity_body(ui: &mut Ui, cx: &mut Cx, st: &mut ActivityState, a: &Activity, panel: bool) {
    if let Some(q) = a.rec.as_ref().and_then(|r| r.pending_question.as_ref()) {
        question_form(ui, cx, st, &a.id, &q.questions);
    } else if a.awaiting_reply && !panel {
        reply_box(ui, cx, st, &a.id);
    }
    if a.unavailable {
        ui::muted(ui, "Session indisponible (run natif ou route absente).");
    }
    if a.stream == Some(StreamStatus::Unavailable) {
        ui::muted(ui, "Flux indisponible.");
    }
    if a.rec.is_some() && a.stream.is_some() {
        feed(ui, st, &a.id, &a.lines);
    }
}

fn session_card(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut ActivityState,
    s: &SessionRef,
    a: &Activity,
    current: bool,
    now: f64,
) {
    let t = theme::get();
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Label::new(RichText::new(&s.step).monospace().strong()).truncate());
            if s.iteration > 1 {
                ui::muted(ui, &format!("itération {}", s.iteration));
            }
            if let Some(tpl) = a.rec.as_ref().and_then(|r| r.template_id.as_deref()) {
                ui.label(RichText::new(tpl).small().color(t.ink_faint));
            }
            if current {
                ui::pill(ui, "étape courante", Tone::Muted);
            }
            liveness_chip(ui, a.liveness(now));
        });
        if let Some(r) = &a.rec {
            ui.horizontal_wrapped(|ui| {
                let small =
                    |ui: &mut Ui, s: String| ui.label(RichText::new(s).small().color(t.ink_muted));
                small(
                    ui,
                    r.model
                        .as_ref()
                        .map_or("modèle par défaut".into(), |m| format!("modèle {m}")),
                );
                small(ui, format!("statut {}", r.status));
                if let Some(s) = &r.started_at {
                    small(ui, format!("début {}", datetime_iso(Some(s))));
                }
                small(
                    ui,
                    format!(
                        "durée {}",
                        elapsed(r.started_at.as_deref(), r.ended_at.as_deref(), now)
                    ),
                );
                if is_live(&r.status) {
                    small(
                        ui,
                        format!("dernière activité : {}", ago_label(a.last_event_at, now)),
                    );
                }
            });
            if let Some(c) = &r.context {
                ui::session_meter::context_gauge(ui, c);
            }
            ui::session_meter::task_checklist(ui, &r.tasks);
            ui.horizontal_wrapped(|ui| {
                if let (false, Some(cid)) = (is_live(&r.status), r.resume_id()) {
                    let cwd = r.cwd.as_deref().unwrap_or("");
                    let cwd = cwd.strip_prefix("\\\\?\\").unwrap_or(cwd);
                    if ui.button("Reprendre en session").clicked() {
                        cx.open_session_beside(crate::nav::SessionRequest::Resume {
                            cwd: cwd.into(),
                            provider: r.provider.clone().unwrap_or_default(),
                            id: cid.into(),
                            title: s.step.clone(),
                        });
                    }
                }
                crate::session_actions::buttons(ui, cx, &a.id, &r.status);
            });
        }
        activity_body(ui, cx, st, a, false);
    });
}

/// « Activité » tab: one card per session of the flow run, the current step first.
pub fn activity_tab(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut ActivityState,
    flow: &crate::api::types::issue::IssueFlow,
    current_id: Option<&str>,
) {
    let refs = session_refs(flow);
    if refs.is_empty() {
        ui::muted(ui, "Aucune session pour ce flow.");
        return;
    }
    let now = now_ms();
    for (i, s) in refs.iter().enumerate() {
        let is_current = Some(s.id.as_str()) == current_id;
        let q = cx.get::<IssueRun>(
            &format!("runs/detail/{}/i", s.id),
            &format!("/runs/{}", enc(&s.id)),
        );
        let session = match q.data.as_deref() {
            Some(run) if run.stages.is_some() => run_session(run).map(str::to_string),
            Some(_) => Some(s.id.clone()),
            None if q.state == State::Loading => {
                ui::card(ui, |ui| ui::muted(ui, "Chargement…"));
                continue;
            }
            None => Some(s.id.clone()),
        };
        let Some(session) = session else {
            ui::card(ui, |ui| {
                ui.label(RichText::new(&s.step).monospace().strong());
                ui::muted(ui, "Aucune session pour ce run.");
            });
            continue;
        };
        let a = load(cx, &session, !is_current && i == 0, true);
        schedule_flip(cx.ctx, &a, now);
        session_card(ui, cx, st, s, &a, is_current, now);
    }
}
