//! « Déroulé »: jobs of the flow, step list with nested pipeline runs, doctor incidents.
use super::actions::{self};
use super::activity::{self, ActivityState};
use super::cost::{run_cost, stage_progress};
use super::flow::{
    build_jobs, default_job, default_open, flow_icon, flow_label, is_human_step, runs_of_step,
    session_of_step, step_icon, step_label, IconStatus, Job, JobStep,
};
use super::unblock::is_step_unblockable;
use super::util::{clip_chars, enc, status_dot};
use crate::api::types::issue::{FlowDoctor, IssueFlow, IssueRun};
use crate::api::types::RunStage;
use crate::cx::Cx;
use crate::format::{datetime_iso, elapsed, tokens, usd};
use crate::store::State;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{Align, Layout, RichText, Ui};
use serde_json::Value;
use std::collections::HashMap;

/// Longest value, output or signal shown; the full text stays on the daemon.
const MAX_VALUE_CHARS: usize = 800;
const MAX_OUTPUTS: usize = 20;

#[derive(Default)]
pub struct TimelineState {
    pub picked: Option<String>,
    /// Steps and stages the user opened (true) or closed (false) by hand.
    pub open: HashMap<String, bool>,
}

fn show_value(v: &Value) -> String {
    let t = match v {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    clip_chars(&t, MAX_VALUE_CHARS)
}

fn warnings_of(outputs: &HashMap<String, Value>) -> Vec<String> {
    match outputs.get("warnings").or_else(|| outputs.get("warning")) {
        Some(Value::Array(a)) => a.iter().map(show_value).collect(),
        Some(Value::String(s)) if !s.is_empty() => vec![s.clone()],
        _ => vec![],
    }
}

/// Elapsed label of a span (a running one is as of this frame).
fn dur(start: Option<&str>, end: Option<&str>, now: f64) -> String {
    elapsed(start, end, now)
}

fn chevron(open: bool) -> &'static str {
    if open {
        "v"
    } else {
        ">"
    }
}

fn badge(ui: &mut Ui, text: &str, tone: Tone) {
    ui::pill(ui, text, tone);
}

fn lines_warn(ui: &mut Ui, text: &str, color: egui::Color32) {
    ui.label(RichText::new(text).monospace().small().color(color));
}

// ---------- pipeline run of a step ----------

fn run_label(s: &str) -> &str {
    match s {
        "pending" => "en attente",
        "waiting_gate" => "attend une validation",
        "paused" => "en pause",
        "running" => "en cours",
        "done" => "terminé",
        "failed" => "échec",
        "cancelled" => "annulé",
        s => s,
    }
}

pub fn stage_icon(stage: &RunStage, pending_gate: Option<&str>) -> IconStatus {
    if pending_gate == Some(stage.name.as_str()) && stage.status == "pending" {
        return IconStatus::Human;
    }
    match stage.status.as_str() {
        "done" => IconStatus::Success,
        "failed" | "cancelled" => IconStatus::Failure,
        "running" => IconStatus::Running,
        "skipped" => IconStatus::Skipped,
        _ => IconStatus::Pending,
    }
}

pub fn run_icon(status: Option<&str>) -> IconStatus {
    match status {
        Some("done") => IconStatus::Success,
        Some("failed" | "cancelled") => IconStatus::Failure,
        Some("running") => IconStatus::Running,
        Some("waiting_gate" | "paused") => IconStatus::Human,
        _ => IconStatus::Pending,
    }
}

fn stage_default_open(s: &RunStage, gate: Option<&str>) -> bool {
    s.status == "running" || s.status == "failed" || Some(s.name.as_str()) == gate
}

fn stage_detail(ui: &mut Ui, cx: &mut Cx, st: &mut ActivityState, stage: &RunStage) {
    let t = theme::get();
    let failed = stage.status == "failed" || stage.status == "cancelled";
    let signals = match &stage.signals {
        Value::Null => String::new(),
        Value::String(s) => clip_chars(s, MAX_VALUE_CHARS),
        v => clip_chars(
            &serde_json::to_string_pretty(v).unwrap_or_default(),
            MAX_VALUE_CHARS,
        ),
    };
    let session = stage.session_ids.last();
    let empty = stage.reason.is_none()
        && stage.started_at.is_none()
        && signals.is_empty()
        && session.is_none();
    egui::Frame::new()
        .fill(t.canvas)
        .inner_margin(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(r) = &stage.reason {
                lines_warn(ui, r, if failed { t.failure } else { t.running });
            }
            if let Some(s) = &stage.started_at {
                let end = stage
                    .finished_at
                    .as_deref()
                    .map_or(String::new(), |e| format!(" → {}", datetime_iso(Some(e))));
                let resumed = if stage.resumed {
                    " · reprise après interruption"
                } else {
                    ""
                };
                lines_warn(
                    ui,
                    &format!("{}{end}{resumed}", datetime_iso(Some(s))),
                    t.ink_faint,
                );
            }
            if !signals.is_empty() {
                ui.horizontal_top(|ui| {
                    lines_warn(ui, "signals", t.ink_faint);
                    lines_warn(ui, &signals, t.ink_soft);
                });
            }
            if empty {
                let m = if stage.status == "pending" {
                    "Pas encore exécutée."
                } else {
                    "Aucun détail."
                };
                lines_warn(ui, m, t.ink_faint);
            }
            if let Some(id) = session {
                if stage.session_ids.len() > 1 {
                    ui::muted(
                        ui,
                        &format!("Dernière session sur {}", stage.session_ids.len()),
                    );
                }
                activity::session_panel(ui, cx, st, id);
            }
        });
}

fn pipeline_view(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut TimelineState,
    ast: &mut ActivityState,
    run_id: &str,
    run: &IssueRun,
    now: f64,
) {
    let t = theme::get();
    let stages = run.stages.as_deref().unwrap_or(&[]);
    let (settled, total) = stage_progress(stages);
    let name = run.template_id.as_deref().unwrap_or(run_id);
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        row(ui, |ui, wide| {
            status_dot(ui, run_icon(run.status.as_deref()));
            ui.label(
                RichText::new("PIPELINE")
                    .small()
                    .family(crate::theme::bold_family())
                    .color(t.ink_faint),
            );
            ui.label(RichText::new(name).monospace().strong());
            ui::muted(ui, run_label(run.status.as_deref().unwrap_or("")));
            let mut m = vec![dur(run.started_at.as_deref(), run.ended_at.as_deref(), now)];
            if let Some(c) = run_cost(stages) {
                m.push(usd(c));
            }
            m.push(format!("{settled}/{total} phases"));
            metrics(ui, wide, m);
        });
        if let Some(r) = &run.reason {
            lines_warn(ui, r, t.failure);
        }
        if stages.is_empty() {
            ui::muted(ui, "Ce pipeline n'a pas encore de phases.");
        }
        for s in stages {
            let key = format!("{run_id}/{}", s.name);
            let open = st
                .open
                .get(&key)
                .copied()
                .unwrap_or_else(|| stage_default_open(s, run.pending_gate.as_deref()));
            let icon = stage_icon(s, run.pending_gate.as_deref());
            row(ui, |ui, wide| {
                if s.name.contains('#') {
                    ui.add_space(16.0);
                }
                status_dot(ui, icon);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{} {}", chevron(open), s.name)).monospace(),
                        )
                        .frame(false)
                        .truncate(),
                    )
                    .on_hover_text(&s.name)
                    .clicked()
                {
                    st.open.insert(key.clone(), !open);
                }
                if icon == IconStatus::Human {
                    badge(ui, "validation humaine", Tone::Human);
                }
                if s.attempts > 1 {
                    badge(ui, &format!("{} tentatives", s.attempts), Tone::Muted);
                }
                ui::muted(ui, icon.label());
                let mut m = vec![dur(s.started_at.as_deref(), s.finished_at.as_deref(), now)];
                if let Some(c) = s.cost_usd {
                    m.push(usd(c));
                }
                metrics(ui, wide, m);
            });
            if open {
                stage_detail(ui, cx, ast, s);
            }
        }
        ui.label(RichText::new(run_id).monospace().small().color(t.ink_faint));
    });
}

/// The pipeline a flow step started: its stages with status, cost and session; the session stream when the id is a plain session.
pub fn pipeline_panel(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut TimelineState,
    ast: &mut ActivityState,
    run_id: &str,
    now: f64,
) {
    let q = cx.get::<IssueRun>(
        &format!("runs/detail/{run_id}/i"),
        &format!("/runs/{}", enc(run_id)),
    );
    if let Some(run) = q.data.as_ref().filter(|r| r.stages.is_some()) {
        pipeline_view(ui, cx, st, ast, run_id, run, now);
    } else if q.data.is_none() && q.state == State::Loading {
        ui::muted(ui, "Chargement du pipeline…");
    } else {
        activity::session_panel(ui, cx, ast, run_id);
    }
}

/// In a closed step row: the pipeline template and how many of its phases are settled.
fn pipeline_badge(ui: &mut Ui, cx: &mut Cx, run_id: &str) {
    let q = cx.get::<IssueRun>(
        &format!("runs/detail/{run_id}/i"),
        &format!("/runs/{}", enc(run_id)),
    );
    if let Some(stages) = q
        .data
        .as_ref()
        .and_then(|r| r.stages.as_ref().map(|s| (r, s)))
    {
        let (settled, total) = stage_progress(stages.1);
        let name = stages.0.template_id.as_deref().unwrap_or("pipeline");
        badge(ui, &format!("{name} · {settled}/{total}"), Tone::Muted);
    }
}

// ---------- steps ----------

fn step_detail(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut TimelineState,
    ast: &mut ActivityState,
    flow: &IssueFlow,
    step: &JobStep,
    now: f64,
) {
    let t = theme::get();
    let state = step.step.state;
    let mut outputs: Vec<(&String, &Value)> = state
        .map(|s| {
            s.outputs
                .iter()
                .filter(|(k, _)| *k != "warnings" && *k != "warning")
                .collect()
        })
        .unwrap_or_default();
    outputs.sort_by(|a, b| a.0.cmp(b.0));
    outputs.truncate(MAX_OUTPUTS);
    let warnings = state.map(|s| warnings_of(&s.outputs)).unwrap_or_default();
    let mut runs = runs_of_step(flow, step.step.id);
    runs.reverse(); // newest first: one pipeline per iteration
    let failed = matches!(step.step.status, "failed" | "escalated");
    let empty = state
        .is_none_or(|s| s.reason.is_none() && s.detail.is_none() && s.started_at.is_none())
        && outputs.is_empty()
        && warnings.is_empty()
        && runs.is_empty();
    egui::Frame::new()
        .fill(t.canvas)
        .inner_margin(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(r) = state.and_then(|s| s.reason.as_deref()) {
                lines_warn(ui, r, t.running);
            }
            if let Some(d) = state.and_then(|s| s.detail.as_deref()) {
                lines_warn(
                    ui,
                    &clip_chars(d, MAX_VALUE_CHARS),
                    if failed { t.failure } else { t.ink_soft },
                );
            }
            for w in &warnings {
                lines_warn(ui, &format!("! {w}"), t.running);
            }
            if !outputs.is_empty() {
                egui::Grid::new(("outputs", step.step.id))
                    .max_col_width((ui.available_width() - 120.0).max(160.0))
                    .show(ui, |ui| {
                        for (k, v) in &outputs {
                            lines_warn(ui, k, t.ink_faint);
                            lines_warn(ui, &show_value(v), t.ink_soft);
                            ui.end_row();
                        }
                    });
            }
            if let Some(s) = state.and_then(|s| s.started_at.as_deref()) {
                let end = state
                    .and_then(|s| s.finished_at.as_deref())
                    .map_or(String::new(), |e| format!(" → {}", datetime_iso(Some(e))));
                lines_warn(ui, &format!("{}{end}", datetime_iso(Some(s))), t.ink_faint);
            }
            if empty {
                let m = if step.step.status == "pending" {
                    "Pas encore exécutée."
                } else {
                    "Aucun détail."
                };
                lines_warn(ui, m, t.ink_faint);
            }
            for id in runs {
                pipeline_panel(ui, cx, st, ast, id, now);
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn step_list(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut TimelineState,
    ast: &mut ActivityState,
    flow: &IssueFlow,
    job: &Job,
    now: f64,
) {
    let current = flow.current.as_deref();
    let t = theme::get();
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        for js in &job.steps {
            let step = &js.step;
            let open = st
                .open
                .get(step.id)
                .copied()
                .unwrap_or_else(|| default_open(step, current));
            let human = is_human_step(step) && !matches!(step.status, "done" | "skipped");
            let show_iter = step.iteration > 1 || (js.children > 0 && step.iteration > 0);
            row(ui, |ui, wide| {
                if js.parent.is_some() {
                    ui.add_space(16.0);
                }
                status_dot(ui, step_icon(step.status));
                let mut title = RichText::new(format!("{} {}", chevron(open), step.id)).monospace();
                if Some(step.id) == current {
                    title = title.strong();
                }
                if ui
                    .add(egui::Button::new(title).frame(false).truncate())
                    .on_hover_text(step.id)
                    .clicked()
                {
                    st.open.insert(step.id.to_string(), !open);
                }
                if js.children > 0 {
                    badge(ui, "boucle", Tone::Muted);
                }
                if show_iter {
                    badge(ui, &format!("itération {}", step.iteration), Tone::Muted);
                }
                if human {
                    badge(ui, "validation humaine", Tone::Human);
                }
                if let Some(run) = session_of_step(flow, step.id) {
                    pipeline_badge(ui, cx, run);
                }
                if !matches!(step.status, "done" | "pending") {
                    ui::muted(ui, step_label(step.status));
                }
                let s = step.state;
                let mut m = vec![dur(
                    s.and_then(|s| s.started_at.as_deref()),
                    s.and_then(|s| s.finished_at.as_deref()),
                    now,
                )];
                if let Some(n) = step.tokens {
                    m.push(tokens(n));
                }
                metrics(ui, wide, m);
            });
            if is_step_unblockable(&flow.status, Some(step.status)) {
                ui.horizontal(|ui| {
                    ui.add_space(28.0);
                    actions::step_actions(ui, cx, &flow.key, step.id);
                });
            }
            if open {
                step_detail(ui, cx, st, ast, flow, js, now);
            }
            ui.separator();
        }
    });
    let _ = t;
}

/// Width from which a row's metrics are right-aligned; below it they wrap inline.
const WIDE_ROW_W: f32 = 520.0;

fn row(ui: &mut Ui, f: impl FnOnce(&mut Ui, bool)) {
    if ui.available_width() >= WIDE_ROW_W {
        ui.horizontal(|ui| f(ui, true));
    } else {
        ui.horizontal_wrapped(|ui| f(ui, false));
    }
}

/// `items` are given rightmost first (right-to-left order).
fn metrics(ui: &mut Ui, wide: bool, items: Vec<String>) {
    if wide {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for m in &items {
                ui::muted(ui, m);
            }
        });
    } else {
        for m in items.iter().rev() {
            ui::muted(ui, m);
        }
    }
}

const SIDEBAR_W: f32 = 210.0;
/// Below this width the summary sidebar stacks above the step list.
const STACK_BELOW: f32 = 720.0;

fn is_stacked(avail: f32) -> bool {
    avail < STACK_BELOW
}

fn job_duration(job: &Job, now: f64) -> String {
    dur(job.started_at, job.ended_at, now)
}

/// The flow as a workflow run: summary and jobs on the left, job graph and step list on the right.
pub fn timeline(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut TimelineState,
    ast: &mut ActivityState,
    flow: &IssueFlow,
    now: f64,
) {
    let jobs = build_jobs(flow);
    if jobs.is_empty() {
        ui::muted(ui, "Ce flow n'a pas encore d'étapes.");
        return;
    }
    let selected: String = st
        .picked
        .as_ref()
        .filter(|p| jobs.iter().any(|j| &j.id == *p))
        .cloned()
        .or_else(|| default_job(&jobs).map(str::to_string))
        .unwrap_or_default();
    let Some(job) = jobs.iter().find(|j| j.id == selected).or(jobs.first()) else {
        return;
    };
    let t = theme::get();
    let stacked = is_stacked(ui.available_width());
    let side = |ui: &mut Ui, st: &mut TimelineState| {
        ui.set_width(if stacked {
            ui.available_width()
        } else {
            SIDEBAR_W.min(ui.available_width())
        });
        ui::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                status_dot(ui, flow_icon(&flow.status));
                ui.label(
                    RichText::new(flow_label(&flow.status)).family(crate::theme::bold_family()),
                );
            });
            let total: usize = jobs.iter().map(|j| j.steps.len()).sum();
            let finished: usize = jobs.iter().map(|j| j.finished).sum();
            egui::Grid::new("flow-summary")
                .num_columns(2)
                .show(ui, |ui| {
                    for (k, v) in [
                        ("Flow", flow.def.id.clone()),
                        ("Étapes", format!("{finished}/{total}")),
                        (
                            "Durée",
                            dur(flow.started_at.as_deref(), flow.ended_at.as_deref(), now),
                        ),
                        ("Début", datetime_iso(flow.started_at.as_deref())),
                    ] {
                        ui.label(RichText::new(k).small().color(t.ink_faint));
                        ui.label(RichText::new(v).small());
                        ui.end_row();
                    }
                });
            ui.separator();
            ui.label(
                RichText::new("JOBS")
                    .small()
                    .family(crate::theme::bold_family())
                    .color(t.ink_faint),
            );
            for j in &jobs {
                ui.horizontal(|ui| {
                    status_dot(ui, j.status);
                    if ui.selectable_label(j.id == selected, &j.id).clicked() {
                        st.picked = Some(j.id.clone());
                    }
                    ui::muted(ui, &job_duration(j, now));
                });
            }
        });
    };
    let main = |ui: &mut Ui, cx: &mut Cx, st: &mut TimelineState, ast: &mut ActivityState| {
        egui::ScrollArea::horizontal()
            .id_salt("job-graph")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, j) in jobs.iter().enumerate() {
                        if i > 0 {
                            let c = if jobs[i - 1].status == IconStatus::Success {
                                t.success
                            } else {
                                t.line_strong
                            };
                            ui.label(RichText::new("->").color(c));
                        }
                        status_dot(ui, j.status);
                        let text =
                            format!("{}\n{}  {}", j.id, j.status.label(), job_duration(j, now));
                        if ui
                            .add(
                                egui::Button::new(text)
                                    .selected(j.id == selected)
                                    .min_size(egui::vec2(150.0, 0.0)),
                            )
                            .clicked()
                        {
                            st.picked = Some(j.id.clone());
                        }
                    }
                });
            });
        ui.add_space(theme::GAP);
        step_list(ui, cx, st, ast, flow, job, now);
    };
    if stacked {
        ui.vertical(|ui| {
            side(ui, st);
            ui.add_space(theme::GAP);
            main(ui, cx, st, ast);
        });
    } else {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| side(ui, st));
            ui.vertical(|ui| main(ui, cx, st, ast));
        });
    }
}

// ---------- doctor ----------

fn doctor_status(s: &str) -> (&str, Tone) {
    match s {
        "detected" => ("détecté", Tone::Warn),
        "investigating" => ("en investigation", Tone::Warn),
        "fixed" => ("corrigé", Tone::Ok),
        "action_failed" => ("action en échec", Tone::Danger),
        "needs_human" => ("intervention humaine", Tone::Warn),
        "refused" => ("action refusée", Tone::Danger),
        "no_action" => ("sans action", Tone::Muted),
        "investigation_failed" => ("investigation en échec", Tone::Danger),
        "capped" => ("plafond atteint", Tone::Warn),
        s => (s, Tone::Muted),
    }
}

fn doctor_trigger(s: &str) -> &str {
    match s {
        "flow_failed" => "flow en échec",
        "flow_escalated" => "flow escaladé",
        "run_paused" => "run en pause",
        "step_stuck" => "étape bloquée",
        "waiting_too_long" => "attente externe trop longue",
        s => s,
    }
}

/// The « Docteur » section: incidents the daemon's doctor opened on this flow. Hidden when there are none.
pub fn doctor_panel(ui: &mut Ui, cx: &mut Cx, flow_key: &str) {
    let q = cx.get::<FlowDoctor>(
        &format!("flow/{flow_key}/doctor"),
        &format!("/flows/{}/doctor", enc(flow_key)),
    );
    let Some(d) = q.data.as_ref().filter(|d| !d.incidents.is_empty()) else {
        return;
    };
    let t = theme::get();
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Docteur").family(crate::theme::bold_family()));
        for inc in &d.incidents {
            ui.separator();
            let (label, tone) = doctor_status(&inc.status);
            ui.horizontal_wrapped(|ui| {
                ui::pill(ui, label, tone);
                ui::muted(ui, doctor_trigger(&inc.trigger));
                if let Some(s) = &inc.step {
                    ui.label(RichText::new(s).monospace().small().color(t.ink_soft));
                }
                ui.label(
                    RichText::new(datetime_iso(inc.detected_at.as_deref()))
                        .small()
                        .color(t.ink_faint),
                );
            });
            egui::Grid::new(("incident", &inc.id))
                .max_col_width((ui.available_width() - 110.0).max(240.0))
                .show(ui, |ui| {
                    let k = |ui: &mut Ui, s: &str| ui.label(RichText::new(s).color(t.ink_faint));
                    k(ui, "Cause");
                    let cause = inc
                        .diagnosis
                        .as_ref()
                        .map(|d| d.cause.as_str())
                        .filter(|c| !c.is_empty());
                    ui.label(cause.unwrap_or(&inc.detail));
                    ui.end_row();
                    if let Some(d) = &inc.diagnosis {
                        k(ui, "Diagnostic");
                        ui.label(format!(
                            "{} · confiance {} %",
                            d.category,
                            (d.confidence * 100.0).round()
                        ));
                        ui.end_row();
                    }
                    k(ui, "Action");
                    match (&inc.outcome, &inc.diagnosis) {
                        (Some(o), _) => ui.label(format!("{} — {}", o.action, o.detail)),
                        (None, Some(d)) => ui.label(&d.action),
                        _ => ui.label("—"),
                    };
                    ui.end_row();
                    if let Some(n) = &inc.note {
                        k(ui, "Résultat");
                        ui.label(n);
                        ui.end_row();
                    }
                });
            if let Some(p) = inc
                .diagnosis
                .as_ref()
                .and_then(|d| d.proposed_patch.as_deref())
            {
                egui::CollapsingHeader::new("Correctif du harness proposé (non appliqué)")
                    .id_salt(("patch", &inc.id))
                    .show(ui, |ui| {
                        egui::ScrollArea::horizontal()
                            .id_salt(("patch-s", &inc.id))
                            .show(ui, |ui| {
                                ui.label(RichText::new(p).monospace().small());
                            });
                    });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_clipped_and_warnings_read_both_keys() {
        assert_eq!(show_value(&Value::String("a".into())), "a");
        assert_eq!(show_value(&serde_json::json!({"a": 1})), "{\"a\":1}");
        assert!(show_value(&Value::String("x".repeat(900))).ends_with('…'));
        let mut o = HashMap::new();
        o.insert("warning".to_string(), Value::String("w".into()));
        assert_eq!(warnings_of(&o), vec!["w"]);
        o.insert("warnings".to_string(), serde_json::json!(["a", 2]));
        assert_eq!(warnings_of(&o), vec!["a", "2"]);
        assert!(warnings_of(&HashMap::new()).is_empty());
    }

    #[test]
    fn sidebar_stacks_when_narrow() {
        assert!(is_stacked(719.0));
        assert!(!is_stacked(720.0));
    }

    #[test]
    fn stage_and_run_icons() {
        let s = |name: &str, status: &str| RunStage {
            name: name.into(),
            status: status.into(),
            ..Default::default()
        };
        assert_eq!(
            stage_icon(&s("gate", "pending"), Some("gate")),
            IconStatus::Human
        );
        assert_eq!(stage_icon(&s("gate", "pending"), None), IconStatus::Pending);
        assert_eq!(stage_icon(&s("a", "cancelled"), None), IconStatus::Failure);
        assert_eq!(run_icon(Some("waiting_gate")), IconStatus::Human);
        assert_eq!(run_icon(None), IconStatus::Pending);
        assert!(stage_default_open(&s("a", "running"), None));
        assert!(!stage_default_open(&s("a", "done"), None));
        assert_eq!(doctor_status("fixed").0, "corrigé");
        assert_eq!(doctor_trigger("step_stuck"), "étape bloquée");
    }
}
